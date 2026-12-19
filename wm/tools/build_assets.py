#!/usr/bin/env python3
"""构建资产：拼音表 / 反选截断字 / 指纹。产出供 Rust 侧 include_bytes!。

调用：python tools/build_assets.py --out crates/wm-assets/data
"""
import argparse


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    # TODO(P8): 生成 cutoff/phrases/homo/fold/whitelist + 指纹 + 版本戳
    print(f"[build_assets] out={args.out} (stub)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
