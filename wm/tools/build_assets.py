#!/usr/bin/env python3
"""由 asset_expected.json 重建冻结资产；不在 Python 侧另建分类语义。"""

from __future__ import annotations

import argparse
import json
from pathlib import Path


def data_lines(path: Path):
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line and not line.startswith("#"):
            yield raw


def write_wrapped(path: Path, header: str, chars: list[str], width: int = 100):
    rows = [header]
    rows.extend("".join(chars[i : i + width]) for i in range(0, len(chars), width))
    path.write_text("\n".join(rows) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--expected",
        type=Path,
        default=Path(__file__).with_name("asset_expected.json"),
    )
    args = parser.parse_args()
    exp = json.loads(args.expected.read_text(encoding="utf-8"))
    args.out.mkdir(parents=True, exist_ok=True)

    # 数字强度沿用既有冻结映射；参考集合只负责字符成员，不另造强度规则。
    homo_path = args.out / "homo.tsv"
    strength = {}
    if homo_path.exists():
        for raw in data_lines(homo_path):
            parts = raw.split("\t")
            if len(parts) == 3 and parts[1] != "-":
                strength[parts[0]] = (int(parts[1]), int(parts[2]))

    digit_rows = []
    digit_chars = set()
    for digit, chars in exp["DIGIT_HOMO"].items():
        value = int(digit)
        for c in dict.fromkeys(chars):
            digit_chars.add(c)
            old_value, old_strength = strength.get(c, (value, 2 if not c.isascii() else 1))
            assert old_value == value, (c, old_value, value)
            digit_rows.append((c, value, old_strength))
    core_only = sorted(set(exp["CORE"]) - digit_chars)
    homo_rows = [
        "# CORE = DIGIT_HOMO ∪ EXTRA_WORDS ∪ SPECIAL_SYMBOLS；digit='-' 表示仅 CORE、无数字值",
        "# 格式：字<TAB>digit<TAB>强度(st)",
    ]
    homo_rows.extend(f"{c}\t{value}\t{st}" for c, value, st in digit_rows)
    homo_rows.extend(f"{c}\t-\t0" for c in core_only)
    homo_path.write_text("\n".join(homo_rows) + "\n", encoding="utf-8")

    supp = sorted(exp["SUPP"])
    (args.out / "supp.tsv").write_text(
        "# 补充强字表（照抄 ad_scan SUPPLEMENT_STR）\n# 格式：字<TAB>强度(st)\n"
        + "".join(f"{c}\t1\n" for c in supp),
        encoding="utf-8",
    )

    cutoff = sorted(exp["CUTOFF_SET"])
    write_wrapped(
        args.out / "cutoff.txt",
        "# cutoff_cache.json(chars) ∪ CUTOFF_EXTRA − CORE − SUPP；每行可含多字",
        cutoff,
    )

    fold_rows = []
    seen = set()
    for target, chars in exp["FOLD"].items():
        for src in chars:
            if src not in seen:
                seen.add(src)
                fold_rows.append(f"{src}\t{target}")
    (args.out / "fold.tsv").write_text("\n".join(fold_rows) + "\n", encoding="utf-8")

    phrases = exp["EDGE_BIGRAM_MANUAL"]
    phrase_rows = ["# 冻结自 ad_scan.py EDGE_BIGRAM_MANUAL。", "p1 = ["]
    phrase_rows.extend(f"  {json.dumps(p, ensure_ascii=False)}," for p in phrases)
    phrase_rows.extend(["]", "p2 = []", "p3 = []", "p4 = []"])
    (args.out / "phrases.toml").write_text("\n".join(phrase_rows) + "\n", encoding="utf-8")

    print(
        f"assets: CORE={len(exp['CORE'])} digit={len(digit_chars)} core_only={len(core_only)} "
        f"SUPP={len(supp)} CUTOFF={len(cutoff)} FOLD={len(fold_rows)} phrases={len(phrases)}"
    )
    print(f"written: {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
