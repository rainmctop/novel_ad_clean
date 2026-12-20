# P5.7 S2 · homo 逐字符取证

## wm0987（tech:16316）

```text
原文整行：霖覇?物ling揪san瘤裙〆聊〡
idx orig  codepoint  cls_bits        core  supp  cjk  digit
0   霖    U+9716     10000000000001  ✓     ✗     ✓    0
1   覇    U+8987     10000000000001  ✓     ✗     ✓    8
3   物    U+7269     10000000000001  ✓     ✗     ✓    5
8   揪    U+63EA     10000000000001  ✓     ✗     ✓    9
12  瘤    U+7624     10000000000001  ✓     ✗     ✓    6
13  裙    U+88D9     00000000        ✗     ✗     ✓    -
14  〆    U+3006     00000000        ✗     ✗     ✗    -
```
raw=(0,16) cand=(0,16) final=[]；`cjk_homophone_count=5`，
`sig: homo=5 eff_len=16 ratio≈0.31 digit_len=7 exotic=0 stream=0850936`。

## wm0993（tech:16856）

```text
原文整行：liu芭镹邬VIII另私」林污?灵?梦
3  芭 U+82AD CORE ✓ digit 8
4  镹 U+9579 CORE ✓ digit 9
5  邬 U+90AC CORE ✓ digit 5
10 另 U+53E6 SUPP ✓（不计 homo，非 U+4E00..9FFF 交集外的 CORE/SUPP）
11 私 U+79C1 CORE ✓ digit 4
```
`homo=5`，`sig: eff_len=12 ratio=0.417 digit_len=7 exotic=1 stream=6895534`。

## 结论

1. **homo 不是 3**：两条实测均为 **5**（我方 P5.6 报 3 有误）；你核算的 6 里 `裙` 在 Rust 侧不属 CORE（ad_scan 的 `EXTRA_WORDS['群']` 未含「裙」），`〡` 为 U+3006 外的苏州码已计数字但不计 homo。
2. **掉档原因**：`wm0987` gate C 的 `strong_ratio≈0.31 < 0.4`；`wm0993` 在整行更宽候选上 ratio 被稀释。gate B 因 `exotic` 仅 0/1（`<2`）不成立。
3. 因此**不是 gate C 未执行**，也不是 homo 谓词 bug；属「候选含前后缀稀释比例」的边界/口径问题。按铁律未改阈值、未改身份口径，等待裁决。
