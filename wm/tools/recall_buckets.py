#!/usr/bin/env python3
"""S5.1 四桶分解（只读诊断，不改判定逻辑）。

对 report 中 len>=8 且未召回（IoU<0.8）的条目，按判定顺序 B3→B4→B1→B2a/b/c 分类：

  B3 分母污染·过吞   : report span 首/尾字符 ∈ CUTOFF_SET（旧工具错，我方对 → 剔除）
  B4 分母污染·过分裂 : >=2 条 report 条目落在同一 raw candidate 内（旧工具错 → 合并为 1）
  B1 真缺口          : 无任何 raw candidate 与 report span 相交
  B2a 我方过吞       : 存在 raw candidate ⊃ report span
  B2b 我方过窄/分裂  : raw candidate ⊂ report span，或多 candidate 拼合才覆盖
  B2c 部分重叠       : 相交但互不包含

用法：
  python3 wm/tools/recall_buckets.py \
      --report data/仙剑少女也能养出个女魔尊完本.clean.report.txt \
      --txt corpus/dense_xianjian.txt \
      --json /tmp/dense_xianjian.json \
      --out wm/tools/recall_buckets.json
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

LINE_RE = re.compile(r"^\[行(\d+)\]")
DEL_RE = re.compile(r"^\s*删除[:：]\s?(.*)$")


def parse_report(path: Path):
    """返回 [(行号1基, 删除串)]。"""
    entries = []
    cur = None
    for raw in path.read_text(encoding="utf-8").splitlines():
        m = LINE_RE.match(raw)
        if m:
            cur = int(m.group(1))
            continue
        m = DEL_RE.match(raw)
        if m and cur is not None:
            entries.append((cur, m.group(1)))
            cur = None
    return entries


def locate(line: str, target: str):
    for cand in (target, target.strip()):
        if not cand:
            continue
        idx = line.find(cand)
        if idx >= 0:
            return (idx, idx + len(cand))
    return None


def iou(a, b):
    inter = max(0, min(a[1], b[1]) - max(a[0], b[0]))
    union = (a[1] - a[0]) + (b[1] - b[0]) - inter
    return inter / union if union > 0 else 0.0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", type=Path, required=True)
    ap.add_argument("--txt", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--cutoff", type=Path,
                    default=Path("/workspace/data/cutoff_cache.json"))
    ap.add_argument("--iou", type=float, default=0.8)
    ap.add_argument("--sample", type=int, default=10)
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()

    cutoff = set(json.loads(args.cutoff.read_text(encoding="utf-8"))["chars"])

    entries = parse_report(args.report)
    txt_lines = args.txt.read_text(encoding="utf-8").splitlines()
    data = json.loads(args.json.read_text(encoding="utf-8"))
    by_line = {rec["line"]: rec for rec in data["lines"]}

    # 预处理：定位全部条目，按行分组（供 B4 使用）。
    located = []  # (ln1, deleted, span, raw_cands)
    for (ln1, deleted) in entries:
        if ln1 - 1 >= len(txt_lines):
            continue
        line = txt_lines[ln1 - 1]
        span = locate(line, deleted)
        if span is None:
            continue
        rec = by_line.get(ln1 - 1, {})
        rws = [(s["start"], s["end"]) for s in rec.get("raw_candidates", [])]
        fs = [(s["start"], s["end"]) for s in rec.get("final_spans", [])]
        located.append({"ln": ln1, "deleted": deleted, "span": span,
                        "raw": rws, "final": fs, "line": line})

    # 每行的已定位条目（用于 B4 共现判定）。
    per_line = {}
    for e in located:
        per_line.setdefault(e["ln"], []).append(e)

    buckets = {"B1": [], "B2a": [], "B2b": [], "B2c": [],
               "B3": [], "B4": []}

    for e in located:
        d = e["deleted"]
        if len(d) < 8:
            continue
        best = max((iou(e["span"], f) for f in e["final"]), default=0.0)
        if best >= args.iou:
            continue  # 已召回
        span = e["span"]
        s0, s1 = span
        # ---- B3 ----
        first = e["line"][s0] if s0 < len(e["line"]) else ""
        last = e["line"][s1 - 1] if 0 <= s1 - 1 < len(e["line"]) else ""
        if first in cutoff or last in cutoff:
            buckets["B3"].append(e)
            continue
        # ---- B4 ----
        grp = None
        for cand in e["raw"]:
            inside = [o for o in per_line.get(e["ln"], [])
                      if len(o["deleted"]) >= 8
                      and cand[0] <= o["span"][0] and cand[1] >= o["span"][1]]
            if len(inside) >= 2:
                grp = cand
                break
        if grp is not None:
            buckets["B4"].append({**e, "merged_in": grp})
            continue
        # ---- 相交性 ----
        inter = [c for c in e["raw"]
                 if c[0] < s1 and c[1] > s0]
        if not inter:
            buckets["B1"].append(e)
            continue
        # B2a：candidate ⊃ span
        if any(c[0] <= s0 and c[1] >= s1 and (c[1] - c[0]) > (s1 - s0)
               for c in inter):
            buckets["B2a"].append(e)
            continue
        # B2b：candidate ⊂ span，或拼接覆盖
        if any(c[0] >= s0 and c[1] <= s1 for c in inter):
            buckets["B2b"].append(e)
            continue
        merged = sorted(inter)
        cov_lo, cov_hi = merged[0]
        covered = False
        for c in merged[1:]:
            if c[0] <= cov_hi:
                cov_hi = max(cov_hi, c[1])
        if cov_lo <= s0 and cov_hi >= s1:
            buckets["B2b"].append(e)
            continue
        buckets["B2c"].append(e)

    n_total = sum(len(v) for v in buckets.values())
    summary = {
        "report": str(args.report),
        "txt": str(args.txt),
        "len_ge_8_unrecalled": n_total,
        "buckets": {k: len(v) for k, v in buckets.items()},
        "samples": {
            k: [{"line": x["ln"], "deleted": x["deleted"], "span": list(x["span"])}
                for x in v[:args.sample]]
            for k, v in buckets.items()
        },
    }

    # 终端汇总
    print(f"report 条目(定位后): {len(located)}")
    print(f"len>=8 且未召回(IoU<0.8): {n_total}")
    print("=== 四桶分解 ===")
    for k in ("B1", "B2a", "B2b", "B2c", "B3", "B4"):
        print(f"  {k:<4} {len(buckets[k]):4d}")
    print("--- 样本（各 %d）---" % args.sample)
    for k in ("B1", "B2a", "B2b", "B2c", "B3", "B4"):
        print(f"[{k}]")
        for x in buckets[k][:args.sample]:
            print(f"   行{x['ln']} 删除={x['deleted']!r} span={x['span']}")

    if args.out:
        args.out.write_text(json.dumps(summary, ensure_ascii=False, indent=2),
                            encoding="utf-8")
        print(f"\nrecall_buckets.json -> {args.out}")


if __name__ == "__main__":
    main()
