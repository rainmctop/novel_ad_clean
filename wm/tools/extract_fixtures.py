#!/usr/bin/env python3
"""按报告行号从语料 TXT 中提取测试 fixture 片段。

水印检测系统在自测（selftest）后会输出一份报告，其中记录了命中
命中/误判的行号区间。本脚本据此从 corpus/ 下的原始小说 TXT 中抽取
对应行，落成可复现的测试 fixture，供 wm-testkit 回归使用。

用法示例：
    python tools/extract_fixtures.py corpus/novel.txt \\
        --lines 12-30,45,90-120 --out tests/fixtures/wm_extract.txt

注意：语料 TXT 尚未就位，本脚本目前仅为骨架，抽取逻辑待语料到齐后完善。
"""

import argparse
from pathlib import Path


def parse_line_ranges(spec: str):
    """把 '12-30,45,90-120' 解析为 [(12, 30), (45, 45), (90, 120)]。"""
    ranges = []
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            start, end = part.split("-", 1)
            ranges.append((int(start), int(end)))
        else:
            n = int(part)
            ranges.append((n, n))
    return ranges


def extract(corpus_path: Path, ranges, out_path: Path) -> None:
    """从 corpus_path 中按 ranges（1 基、闭区间）抽取行写入 out_path。"""
    lines = corpus_path.read_text(encoding="utf-8").splitlines()
    selected = []
    for start, end in ranges:
        selected.extend(lines[start - 1:end])
    out_path.write_text("\n".join(selected) + "\n", encoding="utf-8")


def main() -> None:
    """入口：解析参数并执行抽取。"""
    parser = argparse.ArgumentParser(
        description="按报告行号从语料 TXT 提取 fixture 片段"
    )
    parser.add_argument("corpus", type=Path, help="语料 TXT 文件路径")
    parser.add_argument("--lines", required=True, help="行号区间，如 12-30,45,90-120")
    parser.add_argument("--out", type=Path, required=True, help="输出 fixture 路径")
    args = parser.parse_args()

    ranges = parse_line_ranges(args.lines)
    extract(args.corpus, ranges, args.out)


if __name__ == "__main__":
    main()
