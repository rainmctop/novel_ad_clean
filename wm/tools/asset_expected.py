#!/usr/bin/env python3
"""从仓库内 ad_scan.py 导出资产 parity 的唯一参考值。"""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "data"
sys.path.insert(0, str(DATA))

# ad_scan 在 homophone 缺失时会于派生 CUTOFF_SET 处触发 NameError；仅在依赖
# 确实不存在时注入会抛 ImportError 的占位，使其进入自身手写表分支，随后再按
# 任务书使用冻结 cutoff_cache.json。CORE/SUPP 等仍全部直接来自 ad_scan。
try:
    import homophone as _homophone  # noqa: F401
except ImportError:
    import types

    _homophone = types.ModuleType("homophone")
    _homophone.COMMON_3500 = set()

    def _unavailable(*_args, **_kwargs):
        raise ImportError("homophone unavailable; use cutoff_cache.json")

    _homophone.non_pinyin_chars = _unavailable
    sys.modules["homophone"] = _homophone

spec = importlib.util.spec_from_file_location("adref", DATA / "ad_scan.py")
m = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(m)

trailing = [repr(k) for k in m.CONFIG if k != k.strip()]
print(f"CONFIG trailing-space keys: {trailing}")
assert m.CORE, "ad_scan CORE 为空"

cutoff = set(m.CUTOFF_SET)
cutoff_source = m.CUTOFF_FROM
if len(cutoff) <= 3000:
    d = json.loads((DATA / "cutoff_cache.json").read_text(encoding="utf-8"))
    key = next(k for k in d if k.strip() == "chars")
    base = set(d[key])
    assert len(base) == 3290, len(base)
    cutoff = (base | set(m.CUTOFF_EXTRA)) - m.CORE - m.SUPP
    cutoff_source = f"cutoff_cache.json + CUTOFF_EXTRA - CORE - SUPP ({m.CUTOFF_FROM})"

exp = {
    "CORE": "".join(sorted(m.CORE)),
    "SUPP": "".join(sorted(m.SUPP)),
    "CUTOFF_SET": "".join(sorted(cutoff)),
    "SPECIAL_SYMBOLS": "".join(sorted(set(m.SPECIAL_SYMBOLS))),
    "EDGE_PUNCT": "".join(sorted(m.EDGE_PUNCT)),
    "CJK_TEXT_PUNCT": "".join(sorted(m.CJK_TEXT_PUNCT)),
    "NO_EXPAND_PUNCT": "".join(sorted(m.NO_EXPAND_PUNCT)),
    "EXPAND_PUNCT": "".join(sorted(m.EXPAND_PUNCT)),
    "PLAIN_NUMERALS": "".join(sorted(m.PLAIN_NUMERALS)),
    "ZERO_WIDTH": "".join(sorted(m.ZERO_WIDTH)),
    "GRAMMAR_RIGHT_CUT": "".join(sorted(m.GRAMMAR_RIGHT_CUT)),
    "SENTENCE_INITIAL_CUT": "".join(sorted(m.SENTENCE_INITIAL_CUT)),
    "EDGE_BIGRAM_MANUAL": sorted(m.EDGE_BIGRAM_MANUAL),
    "FOLD": dict(m._FOLD_GROUPS),
    "DIGIT_HOMO": m.DIGIT_HOMO,
    "EXTRA_WORDS": m.EXTRA_WORDS,
}

out = Path(__file__).with_name("asset_expected.json")
out.write_text(json.dumps(exp, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(f"ad_scan: {DATA / 'ad_scan.py'}")
print(f"cutoff source: {cutoff_source}")
print({k: len(v) for k, v in exp.items()})
print(f"written: {out}")
