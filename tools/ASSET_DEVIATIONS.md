# ASSET_DEVIATIONS · 资产有意偏离登记（P6.0 S6）

`tools/asset_expected.py` 从 `data/ad_scan.py` 导出权威字符集，`wm-assets/tests/asset_parity.rs`
逐字符比对并打印 missing/extra（含码点）。以下偏离为 **intentional**，测试允许但必须打印。

## 1. `倭` `虾` `陾` 置 SUPP 而非 CORE

- ad_scan 侧：`倭`/`虾` 属 `SPECIAL_SYMBOLS`（→ CORE），`陾` 属 `EXTRA_WORDS['人']`（→ CORE）。
- Rust 侧：三者都在 `supp.tsv`，即 `Class::SUPP`（`陾` 同时也在 `extra_words.tsv` → CORE）。
- 理由：CORE 在 Rust 计分权重为 1.0、SUPP 为 0；若把 `倭`/`虾` 直接升 CORE，会让含这两个
  常见字的散文行普涨分，扩大候选面。`is_strong` 语义等价（CORE∪SUPP 均为强字），
  homo/strong_ratio 分子照常计入，故行为差异仅限于权重。
- 证据：P5.9 曾试删这三字，tech final 893→870、anchor 864→845、mixed 829→801，
  即它们承载真实水印信号，不能简单删除。

## 2. phrases 增补 4 条

`“是`、`是。”`、`尤其是`、`“是。`

- ad_scan v6.1.9d 注释把这几条列为「候选但停用」；Rust `phrases.toml` 保留。
- 理由：P3 边界精修的词组切割/尾吸收依赖它们；实测删除会使 anchor/mixed final 各掉 20+，
  属于召回回归而非 parity 收益。
- 后续若要对齐 ad_scan，需先替代这 4 条在 P3 中的作用，再单独回归。

## 3. CUTOFF 保留 14 个 CORE/SUPP 字（intentional，FP 免疫优先于 parity）

- 权威口径：`(cutoff_cache.chars ∪ CUTOFF_EXTRA) − CORE − SUPP`（3296 字），
  P6.0 已改走 `cutoff_cache.json`，**CUTOFF 可验证**，不再 UNVERIFIABLE。
- 但逐字对齐会剔除 `倭冥君户梦猛球盈笼羊萌虾霓鸥` 这 14 字。实测剔除后：
  - 召回确实上升（anchor 74.88%→84.48%、mixed 79.85%→85.32%）；
  - **golden_fp 同时破 6 条**：fp0009（球）、fp0010（冥）、fp0051（梦）、fp0054（冥）、
    fp0055（霓）、fp0062（球）产出 final。
- 按铁律「golden_fp 非全 0 立即回退」，这 14 字**保留 CUTOFF 标志**，登记为 intentional。
- 含义：FP 免疫是一票否决级约束，优先级高于与 ad_scan 的资产逐字一致；
  若要彻底对齐，必须先为「无锚点 + 强混编」设计出**不依赖 CUTOFF** 的 FP 规则。

