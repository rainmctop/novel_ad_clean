#!/usr/bin/env python3
"""LightGBM 侧车（可选 ML）。阈值按 f64 位模式导出，供 Rust `feature = "ml"` 树推理复用。"""


def main() -> int:
    # TODO(P8): 训练 labeler + 冻结导出
    print("[train_labeler] stub")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
