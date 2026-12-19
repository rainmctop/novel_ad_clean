#!/usr/bin/env python3
"""dense_xianjian 召回对照：用 report 的删除清单核对 `wm scan` 的 final_spans。

流程：
1. 解析 report（`[行N] ...` + `  删除: <串>`）得到 (行号1基, 删除串)；
2. 在原始 TXT 对应行定位该串 → 得到码点 span；
3. 读 `wm scan --json` 的每行 final_spans，对每个删除目标求最大 IoU；
4. IoU≥0.8 记为召回。输出召回率与未召回样本。

用法：
    python3 tools/recall_report.py \
        --report /workspace/data/仙剑少女也能养出个女魔尊完本.clean.report.txt \
        --txt    /workspace/wm/corpus/dense_xianjian.txt \
        --json   /tmp/dense.json \
        --iou 0.8
"""

import argparse
import json
import re
from pathlib import Path

LINE_RE = re.compile(r"^\[行(\d+)\]")
DEL_RE = re.compile(r"^\s*删除[:：]\s?(.*)$")


def parse_report(path: Path):
    """返回 [(行号1基, 删除串)]。"""
    entries = []
    cur_line = None
    for raw in path.read_text(encoding="utf-8").splitlines():
        m = LINE_RE.match(raw)
        if m:
            cur_line = int(m.group(1))
            continue
        m = DEL_RE.match(raw)
        if m and cur_line is not None:
            entries.append((cur_line, m.group(1)))
            cur_line = None
    return entries


def iou(a, b):
    """两个 (start,end) 的 IoU。"""
    inter = max(0, min(a[1], b[1]) - max(a[0], b[0]))
    union = (a[1] - a[0]) + (b[1] - b[0]) - inter
    return inter / union if union > 0 else 0.0


def locate(line: str, target: str):
    """在行文本中定位删除串，返回 (start,end) 码点 span 或 None。

    先精确匹配，再退回 strip 后匹配（report 串常含首尾空格）。
    """
    for cand in (target, target.strip()):
        if not cand:
            continue
        idx = line.find(cand)
        if idx >= 0:
            return (idx, idx + len(cand))
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", type=Path, required=True)
    ap.add_argument("--txt", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--iou", type=float, default=0.8)
    ap.add_argument("--sample", type=int, default=20)
    args = ap.parse_args()

    entries = parse_report(args.report)
    txt_lines = args.txt.read_text(encoding="utf-8").splitlines()
    data = json.loads(args.json.read_text(encoding="utf-8"))
    by_line = {rec["line"]: rec for rec in data["lines"]}

    total = 0
    located = 0
    covered = 0
    missed = []
    # 未召回根因分类
    cats = {}

    def bump(k):
        cats[k] = cats.get(k, 0) + 1

    for (ln1, deleted) in entries:
        total += 1
        if ln1 - 1 >= len(txt_lines):
            missed.append((ln1, deleted, "行号越界", []))
            bump("行号越界")
            continue
        line = txt_lines[ln1 - 1]
        span = locate(line, deleted)
        if span is None:
            missed.append((ln1, deleted, "未定位到删除串", [deleted]))
            bump("未定位到删除串")
            continue
        located += 1
        rec = by_line.get(ln1 - 1, {})
        fs = rec.get("final_spans", [])
        pr = rec.get("protected", [])
        cds = rec.get("candidates", [])
        rws = rec.get("raw_candidates", [])
        best = max((iou(span, (s["start"], s["end"])) for s in fs), default=0.0)
        if best >= args.iou:
            covered += 1
            bump("召回")
            continue
        # 分类未召回根因
        best_p = max((iou(span, (s["start"], s["end"])) for s in pr), default=0.0)
        g1 = "|".join(sorted(set(rec.get("gate1", [])))) or "?"
        if best_p >= 0.5:
            cat = f"被保护删除({g1})"
        elif cds:
            cat = "复核通过但闸门判 Tier::C"
        elif rws:
            cat = "仅原始候选(复核前被剔除)"
        else:
            cat = "候选枚举未覆盖"
        bump(cat)
        missed.append((ln1, deleted, cat, [s["text"] for s in fs]))

    print(f"report 条目        : {total}")
    print(f"成功定位(位于原文) : {located}")
    print(f"final_spans 覆盖   : {covered}")
    denom = located if located else 1
    print(f"召回率(覆盖/定位)  : {covered / denom * 100:.2f}%")
    print(f"召回率(覆盖/条目)  : {covered / total * 100:.2f}%")
    print("\n=== 未召回根因分布 ===")
    for k, v in sorted(cats.items(), key=lambda x: -x[1]):
        print(f"  {v:5d}  {k}")
    print(f"\n未召回样本（前 {args.sample} 条）:")
    for (ln, deleted, why, outs) in missed[: args.sample]:
        print(f"  [行{ln}] {why}")
        print(f"    原文删除串: {deleted!r}")
        print(f"    我方输出  : {outs}")


if __name__ == "__main__":
    main()
