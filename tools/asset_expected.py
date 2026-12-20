#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""导出 ad_scan.py 的权威字符集合，供 Rust `asset_parity.rs` 逐字符比对。

铁律（P5.9 S0.2）：
1. **必须 import 仓库内 data/ad_scan.py**，不得在本脚本里抄写/近似任何字符表。
2. import 失败必须非零退出并打印原因，**禁止静默降级**。
3. CUTOFF：环境缺 `homophone` 时走 `data/cutoff_cache.json` 的冻结 `chars`（3290），
   按 `(cache ∪ CUTOFF_EXTRA) − CORE − SUPP` 重建，**不得输出 UNVERIFIABLE**。

输出：`tools/asset_expected.tsv`（UTF-8，段式；`@tag` 后逐行字符，或 `字<TAB>值`）。
"""
from __future__ import annotations

import importlib.util
import json
import os
import sys
import types

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
AD_SCAN = os.path.join(ROOT, "data", "ad_scan.py")
OUT = os.path.join(ROOT, "tools", "asset_expected.tsv")


def _load_ad_scan():
    """加载 ad_scan.py；缺 homophone 时注入显式失败桩。"""
    homophone_ok = True
    try:
        import homophone  # noqa: F401
    except ImportError:
        homophone_ok = False
        stub = types.ModuleType("homophone")

        def _missing(*_a, **_kw):
            raise ImportError("homophone unavailable (stub)")

        stub.non_pinyin_chars = _missing
        stub.COMMON_3500 = set()
        sys.modules["homophone"] = stub

    if not os.path.isfile(AD_SCAN):
        raise RuntimeError(f"ad_scan.py 不存在：{AD_SCAN}")
    spec = importlib.util.spec_from_file_location("wm_ad_scan_authority", AD_SCAN)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"无法为 {AD_SCAN} 建立 import spec")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)  # 失败直接向上抛，由 main 非零退出
    return mod, homophone_ok


def _chars(s: str) -> list[str]:
    return sorted(set(s))


def main() -> int:
    try:
        m, homophone_ok = _load_ad_scan()
    except Exception as e:  # noqa: BLE001 - 必须显式报错
        print(f"[asset_expected] 导入 ad_scan.py 失败：{type(e).__name__}: {e}", file=sys.stderr)
        return 1

    # CORE：ad_scan 的最终口径（DIGIT_HOMO ∪ EXTRA_WORDS ∪ SPECIAL_SYMBOLS）。
    core = set(m.CORE)
    core_han = sorted(c for c in core if "\u4e00" <= c <= "\u9fff")

    homo: dict[str, int] = {}
    for digit, chars in m.DIGIT_HOMO.items():
        v = int(digit)
        for c in chars:
            homo[c] = v

    extra_words = set()
    for chars in m.EXTRA_WORDS.values():
        extra_words.update(chars)

    # Rust `Class::CORE` 的权威口径 = DIGIT_HOMO ∪ EXTRA_WORDS（SPECIAL_SYMBOLS 在 Rust
    # 由 SUPP/BRAND/ENCODED 等专用标志建模，不并入 CORE，故此处单列）。
    core_words = set()
    for chars in m.DIGIT_HOMO.values():
        core_words.update(chars)
    core_words.update(extra_words)
    core_words_han = sorted(c for c in core_words if "\u4e00" <= c <= "\u9fff")

    # P6.0 S6：CUTOFF 必须可验证。环境无 homophone 时走 cutoff_cache.json 的冻结字符集。
    cutoff = None
    cutoff_error = None
    if homophone_ok and str(m.CUTOFF_FROM).startswith("常用字内反选"):
        cutoff = _chars(m.CUTOFF_SET)
    else:
        cache_path = os.path.join(ROOT, "data", "cutoff_cache.json")
        try:
            with open(cache_path, encoding="utf-8") as cf:
                cache = json.load(cf)
            key = next(k for k in cache if k.strip() == "chars")  # 键可能带尾随空格
            base = set(cache[key])
            assert len(base) == 3290, f"cutoff_cache chars 应为 3290，实测 {len(base)}"
            extra = set(getattr(m, "CUTOFF_EXTRA", set()))
            cutoff = sorted((base | extra) - set(m.CORE) - set(m.SUPP))
        except Exception as e:  # noqa: BLE001 - 必须显式报错
            cutoff_error = f"cutoff_cache.json 不可用：{type(e).__name__}: {e}"
            print(f"[asset_expected] ERROR: {cutoff_error}", file=sys.stderr)
            return 1

    fold: dict[str, list[str]] = {}
    for tgt, srcs in m._FOLD_GROUPS.items():
        fold[tgt] = sorted(set(srcs))

    data = {
        "meta": {
            "ad_scan": os.path.relpath(AD_SCAN, ROOT),
            "homophone_available": homophone_ok,
            "cutoff_from": str(m.CUTOFF_FROM),
        },
        "core": _chars("".join(core)),
        "core_han": core_han,
        "core_words_han": core_words_han,
        "homo": {k: homo[k] for k in sorted(homo)},
        "extra_words": _chars("".join(extra_words)),
        "supp": _chars(m.SUPPLEMENT_STR),
        "cutoff": cutoff,
        "cutoff_error": cutoff_error,
        "edge_punct": _chars("".join(m.EDGE_PUNCT)),
        "cjk_text_punct": _chars("".join(m.CJK_TEXT_PUNCT)),
        "no_expand_punct": _chars("".join(m.NO_EXPAND_PUNCT)),
        "expand_punct": _chars("".join(m.EXPAND_PUNCT)),
        "plain_numerals": _chars("".join(m.PLAIN_NUMERALS)),
        "zero_width": _chars("".join(m.ZERO_WIDTH)),
        "fold": {k: fold[k] for k in sorted(fold)},
        "phrases": sorted(set(m.EDGE_COMMON_BIGRAMS)),
    }

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# P5.9 S0.2 权威字符集（由 tools/asset_expected.py 从 data/ad_scan.py 导出）\n")
        f.write(f"@meta\tad_scan\t{os.path.relpath(AD_SCAN, ROOT)}\n")
        f.write(f"@meta\thomophone_available\t{int(homophone_ok)}\n")
        f.write(f"@meta\tcutoff_from\t{m.CUTOFF_FROM}\n")

        def dump_chars(tag: str, seq) -> None:
            f.write(f"@{tag}\n")
            for c in seq:
                f.write(f"{c}\n")

        def dump_pairs(tag: str, pairs) -> None:
            f.write(f"@{tag}\n")
            for a, b in pairs:
                f.write(f"{a}\t{b}\n")

        dump_chars("core", data["core"])
        dump_chars("core_han", data["core_han"])
        dump_chars("core_words_han", data["core_words_han"])
        dump_pairs("homo", sorted(homo.items()))
        dump_chars("extra_words", data["extra_words"])
        dump_chars("supp", data["supp"])
        if cutoff is None:
            f.write("@cutoff_blocked\t" + (cutoff_error or "").replace("\t", " ") + "\n")
        else:
            dump_chars("cutoff", cutoff)
        dump_chars("edge_punct", data["edge_punct"])
        dump_chars("cjk_text_punct", data["cjk_text_punct"])
        dump_chars("no_expand_punct", data["no_expand_punct"])
        dump_chars("expand_punct", data["expand_punct"])
        dump_chars("plain_numerals", data["plain_numerals"])
        dump_chars("zero_width", data["zero_width"])
        # FOLD：一个源字可能映射到多个目标字母（ad_scan `_FOLD_LETTERS` 是 list），
        # 用逗号聚合，避免 dump 出重复源行让 Rust 侧误判。
        rev: dict[str, list[str]] = {}
        for tgt, srcs in fold.items():
            for src in srcs:
                rev.setdefault(src, []).append(tgt)
        f.write("@fold\n")
        for src in sorted(rev):
            f.write(f"{src}\t{','.join(sorted(rev[src]))}\n")
        dump_chars("phrases", data["phrases"])

    print(
        f"[asset_expected] core={len(data['core'])} core_han={len(core_han)} "
        f"homo={len(homo)} extra={len(data['extra_words'])} supp={len(data['supp'])} "
        f"cutoff={'blocked' if cutoff is None else len(cutoff)} "
        f"edge={len(data['edge_punct'])} cjk={len(data['cjk_text_punct'])} "
        f"noexp={len(data['no_expand_punct'])} exp={len(data['expand_punct'])} "
        f"plain={len(data['plain_numerals'])} zw={len(data['zero_width'])} "
        f"fold={sum(len(v) for v in fold.values())} phrases={len(data['phrases'])}"
    )
    if cutoff_error:
        print(f"[asset_expected] WARN: {cutoff_error}", file=sys.stderr)
    print(f"[asset_expected] 写入 {os.path.relpath(OUT, ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
