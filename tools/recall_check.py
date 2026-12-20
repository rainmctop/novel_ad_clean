#!/usr/bin/env python3
"""召回口径核对（**参考指标**，不作硬门禁分母）。

主门禁 = 自建金标准 fixture：
  - `wm/tests/fixtures/golden_wm.jsonl`（召回，长片段 eff_len≥8，IoU≥0.8）
  - `wm/tests/fixtures/golden_fp.jsonl`（精度，必须全 0）
  - `wm/tests/fixtures/golden_wm_confirmed.jsonl`（30 条人工确认，召回 ≥95%）
门禁实现见 `wm/crates/wm-assets/tests/{build_golden,fixture_scan,attribution}.rs`。

本工具把旧 `*.clean.report.txt` 的「删除清单」当作**弱标注**：逐条解析
`(行号, 删除内容, reason)`，在原始 TXT 对应行定位**码点 span**，再与
`wm scan` 输出的 `final_spans` 做 IoU≥0.8 覆盖判定，仅作参考对照。

口径：
  - 旧 report 的 reason 串与 span 边界均**不可信为真值**，只作五桶分解参考。
  - **长片段**（删除内容 ≥8 码点）与**短残骸**（<8 码点）分别统计，不设百分比门禁。

用法：
  wm scan corpus/dense_xianjian.txt > /tmp/scan.txt 2>/dev/null
  python3 tools/recall_check.py --report data/仙剑...report.txt \
      --book corpus/dense_xianjian.txt --scan /tmp/scan.txt

不自行放宽任何闸门；只做统计与样本输出。
"""

from __future__ import annotations

import argparse
import re
import sys

DEL_PREFIX = "  删除: "
CTX_PREFIX = "  上下文: "
LONG_MIN = 8  # 码点
IOU_TH = 0.8


def parse_report(path: str):
    """解析删除清单 → [dict(line=1-based, reason, decoded, deleted, ctx)]。"""
    text = open(path, encoding="utf-8", errors="replace").read()
    rows = text.split("\n")
    entries = []
    i = 0
    n = len(rows)
    while i < n:
        m = re.match(r"\[行(\d+)\]\s+(\S+)(?:\s+解码=(\S+))?", rows[i])
        if not m:
            i += 1
            continue
        ent = {
            "line": int(m.group(1)),
            "reason": m.group(2),
            "decoded": m.group(3) or "",
            "deleted": "",
            "ctx": "",
        }
        j = i + 1
        while j < n and not rows[j].startswith("[行"):
            if rows[j].startswith(DEL_PREFIX):
                ent["deleted"] = rows[j][len(DEL_PREFIX):]
            elif rows[j].startswith(CTX_PREFIX):
                ent["ctx"] = rows[j][len(CTX_PREFIX):]
            j += 1
        entries.append(ent)
        i = j
    return entries


def parse_scan(path: str):
    """解析 `wm scan` stdout → {0-based 行号: [ (start_cp, end_cp), ... ]}（仅 final_spans）。"""
    per_line = {}
    pat = re.compile(r"^L(\d+)\s.*?final=(.*?)\s+protected=")
    span_pat = re.compile(r"\[(\d+)\.\.(\d+)\]")
    for raw in open(path, encoding="utf-8", errors="replace"):
        m = pat.match(raw)
        if not m:
            continue
        line_no = int(m.group(1))
        field = m.group(2)
        spans = [(int(a), int(b)) for a, b in span_pat.findall(field)]
        if spans:
            per_line[line_no] = spans
    return per_line


def locate(line_text: str, ent) -> tuple[int, int] | None:
    """在原始行内定位删除的码点 span。优先直接匹配删除内容，失败回退上下文 ⟦…⟧。"""
    d = ent["deleted"]
    if d:
        p = line_text.find(d)
        if p >= 0:
            return (p, p + len(d))
    ctx = ent["ctx"]
    if "⟦" in ctx and "⟧" in ctx:
        pre, _, rest = ctx.partition("⟦")
        _, _, suf = rest.partition("⟧")
        ps = line_text.find(pre) if pre else 0
        if ps >= 0:
            start = ps + len(pre)
            es = line_text.find(suf, start) if suf else len(line_text)
            if es >= 0:
                return (start, es)
    return None


def iou(a, b) -> float:
    lo = max(a[0], b[0])
    hi = min(a[1], b[1])
    inter = max(0, hi - lo)
    union = (a[1] - a[0]) + (b[1] - b[0]) - inter
    return inter / union if union > 0 else 0.0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", required=True)
    ap.add_argument("--book", required=True)
    ap.add_argument("--scan", required=True)
    ap.add_argument("--max-show", type=int, default=20)
    args = ap.parse_args()

    book = open(args.book, encoding="utf-8", errors="replace").read().split("\n")
    entries = parse_report(args.report)
    scan = parse_scan(args.scan)

    long_total = long_hit = 0
    short_total = short_hit = 0
    unresolved = 0
    misses = []
    reason_long = {}

    for ent in entries:
        ln = ent["line"]
        if ln - 1 >= len(book):
            unresolved += 1
            continue
        line_text = book[ln - 1]
        span = locate(line_text, ent)
        if span is None:
            unresolved += 1
            continue
        spans = scan.get(ln - 1, [])
        hit = any(iou(span, s) >= IOU_TH for s in spans)
        is_long = len(ent["deleted"]) >= LONG_MIN
        if is_long:
            long_total += 1
            reason_long[ent["reason"]] = reason_long.get(ent["reason"], 0) + 1
            if hit:
                long_hit += 1
            else:
                misses.append((ln, ent["reason"], ent["deleted"], line_text, spans))
        else:
            short_total += 1
            if hit:
                short_hit += 1

    def pct(a, b):
        return (100.0 * a / b) if b else 0.0

    print(f"report      : {args.report}")
    print(f"book        : {args.book}")
    print(f"scan        : {args.scan}")
    print(f"清单条目    : {len(entries)}")
    print(f"无法定位    : {unresolved}")
    print("--- 长片段口径（删除内容 ≥%d 码点，P2 主口径）---" % LONG_MIN)
    print(f"  分母      : {long_total}")
    print(f"  命中      : {long_hit}")
    print(f"  召回率    : {pct(long_hit, long_total):.2f}%")
    print("  分母按 reason 拆分：")
    for k in sorted(reason_long):
        print(f"    {k:<20} {reason_long[k]}")
    print("--- 短残骸口径（<8 码点，P3 另列）---")
    print(f"  分母      : {short_total}")
    print(f"  命中      : {short_hit}")
    print(f"  召回率    : {pct(short_hit, short_total):.2f}%")

    if misses:
        print(f"--- 未召回长片段样本（前 {args.max_show} 条）---")
        for ln, reason, deleted, line_text, spans in misses[: args.max_show]:
            print(f"[行{ln}] reason={reason} 删除={deleted!r}")
            print(f"    原文 : {line_text[:120]}")
            print(f"    我方 : {spans}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
