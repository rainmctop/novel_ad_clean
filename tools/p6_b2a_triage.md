# P6 S2 · B2a 三分（据解码证据，只读取证）

> 复现：
> ```
> cargo run -p wm-cli --release -- scan corpus/anchor_zhengpai.txt --json /tmp/c2_anchor_zhengpai.json
> cargo test -p wm-assets --test b2_triage_p60 -- --ignored --nocapture
> python3 tools/archive/recall_audit.py --report "data/正派团宠惊坐起反派竟是我自己⊙完本.clean.report.txt" \
>     --book corpus/anchor_zhengpai.txt --json /tmp/c2_anchor_zhengpai.json
> ```
> 判据（与 P6.0 相同，仅修正 `normalCJK` 口径）：
> - **B2a-1 标签错**：`final` 解码命中白名单 ∧ `target` 不命中；
> - **B2a-2 真过吞**：多出部分含**散文岛**（`normalCJK`）或命中 Gate1 FP 模式；
> - **B2a-3 存疑**：其余（多出部分全为 CORE/SUPP/品牌锚字/ASCII/符号）。
>
> **P6 S2 口径修正（关键）**：`normalCJK` 不再把**品牌锚字**算作散文岛。
> 群/裙/聊/灵/靈/梦/夢/月/玥/漪/衣/依… 这些字既在 `MENG_CHARS/QUN_CHARS/LIAO_CHARS/LING_CHARS/YUE_CHARS`
> 锚集里，又天然被 `homo` 排除，P6.0 的 `char_cat` 会把它们误判为「散文岛」，
> 使 B2-2 被显著高估（anchor 33→8、mixed 25→12）。

## 1. 三类计数（当前 HEAD：`1ab0eed`）

| 书 | B2a 合计 | B2a-1 标签错 | B2a-2 真过吞 | B2a-3 存疑 |
|---|---:|---:|---:|---:|
| anchor_zhengpai | 72 | 0 | 8 | 64 |
| mixed_zaogao | 82 | 1 | 12 | 69 |

对照：同轮 `B2c` 三分 anchor 4+36=40、mixed 1+16=17（`B2b` 本轮不打印）。

## 2. 逐条证据（摘录）

格式：`书|桶|类|行号|target|final|两侧解码|多出部分与字符分类|normalCJK|gate1`

### B2a-1 标签错（1 条）

```
mixed_zaogao|B2a|B2-1|行6111|t="》L死⑸liu麇〱l舞"|f="艺铃qi⒏〵寺祁」》L死⑸liu麇〱l舞"
  digits_t=456(None) digits_f=107847456(Exact:107847456) extra="艺铃qi⒏〵寺祁」" normalCJK=false
```
证据链：`final` 拼接后解码 `107847456` 命中白名单 Exact，`target` 单独解码 `456` 不命中。
→ 属**旧 target 过短**，按 P6.0 S3 流程登记 `tools/fixture_corrections.md`，不改引擎。

### B2a-2 真过吞（anchor 8 / mixed 12）

```
anchor|行89594|t="@丝6!$焐玖飼韭W紦"|f="衣冷翼弃@丝6!$焐玖飼韭W紦"|extra="衣冷翼弃" cats={CORE/SUPP:3, normalCJK:1}
anchor|行84427|t="〦引旗疤爸陵妻「瘤>"|f="巫〦引旗疤爸陵妻「瘤>艺引起"|extra="巫艺引起" cats={CORE/SUPP:3, normalCJK:1}
anchor|行22018|t="⑵陕 l ing"|f=" 起⑵陕 l ing逝诌齐三丝是"|extra=" 起逝诌齐三丝是" normalCJK=1
mixed |行19441|t="仪⒎〵VI①（〷三〚）贰尔"|f="…贰尔诌（〜二）？”"|extra="诌（〜二）？”" normalCJK=1
mixed |行15617|t="祁芭〰IV崎〹泗捂锍"|f="一〦铃。'祁芭〰IV崎〹泗捂锍单一"|extra="一〦铃。'单一" normalCJK=1
```
形态：`final` 在 target 外多吸 1 个散文汉字（起/艺/气/单/…），IoU 落在 0.62–0.79。
属**扩展/合并越界**，可回收（收紧到 target 边界即 IoU=1）；本轮已修两类根因，见第 4 节。

### B2a-3 存疑（anchor 64 / mixed 69）

```
anchor|行586 |t="奇陾X③O咝（九）旗"|f="奇陾X③O咝（九）旗傘n师"|extra="傘n师" CORE/SUPP+ASCII
anchor|行30920|t="陾咎lingx武衤三⒏七（一）"|f="…（一）傘菱-梦"|extra="傘菱-梦" ANCHOR 2
mixed |行34884|t="流玲爾鸸衫思捌⒏肆"|f="…肆群·聊"|extra="群·聊" ANCHOR 2
```
形态：多出部分**全部**是 CORE/SUPP 谐音字、品牌锚字或符号，且两侧解码都不命中白名单。
逐条核对原书上下文可确认：这些字符属同一段水印（report 的 `上下文` 里 `⟦…⟧` 之后仍有水印残字），
即 **report target 是旧工具切出的碎片**，引擎的 `final` 更完整。
→ 不可回收：要命中只能让引擎「回退到旧工具的漏删边界」，违反「不得削弱判定」。

## 3. 可回收估算

| 类 | 条数（anchor / mixed） | 可回收 | 依据 |
|---|---:|---:|---|
| B2a-1 | 0 / 1 | 1 | 修 target 标签（已有解码证据链流程） |
| B2a-2 | 8 / 12 | ≤20（实测约 8–12） | 需边界收紧 ≤3 字；部分多出字仍是水印谐音，收紧即漏删 |
| B2a-3 | 64 / 69 | 0 | target 为旧工具碎片，不可回退 |

**上限推算**：若 B2a-2 全部转命中，anchor 613+8=621（76.48%）、mixed 658+13=671（81.43%）。
即 **anchor 的 80% 无法仅靠 B2a 修复达成**；缺口只能来自 B2b/B2c（`final ⊂ target` 或部分重叠，见第 5 节）。

## 4. 本轮 S2 已实施修复（各自独立 commit + 独立回归）

| commit | 修复 | clean | golden_fp | identity | dense | anchor | mixed |
|---|---|---|---:|---:|---:|---:|---:|
| `27c9b22` | `NO_EXPAND_PUNCT` 前后瞻不再跨中文标点吸收汉字（`，一`/`。梦`） | identical | 96/96 | 90/90 | 94.30% | 608→609 | 658 |
| `1ab0eed` | `is_expandable` 补 `ad_scan::SPECIAL_SYMBOLS`（74 符号，BMP 位图，不计分） | identical | 96/96 | 90/90 | 94.30% | 609→613 | 658 |

两处均未触碰 `is_strong`/计分（`Sm/So` 不入强字符的铁律保持不变），未新增前缀剥离规则。

## 5. B2b/B2c 现状与根因（下一轮入口）

| 书 | hit | B2a | B2b | B2c | 无 final |
|---|---:|---:|---:|---:|---:|
| anchor | 613 | 72 | 30 | 40 | 57 |
| mixed | 658 | 81 | 32 | 19 | 34 |

- **无 final（57/34）**：其中 17 条无候选（候选枚举未覆盖），40 条有候选但被
  `Tier::C` 或 Gate1 段级保护拦下（例：行3920 `candidate == target` 仍未出 final）。
  调整这两类等于改 Gate1/闸门口径，**必须逐条附解码证据**，本轮不动。
- **B2c（40/19）**：多数只差 1–3 个边缘字符（`~♪`、`〤`、`..`、`;`），
  `SPECIAL_SYMBOLS` 已回收 5 条；剩余多为 `,`/`.` 组合或 target 起点在散文上。
- **B2b（30/32）**：`final ⊂ target`，多因 target 尾部水印字在 `cutoff` 集内（如 `冥`），
  扩展在此 break；放宽 cutoff 会直接损伤 clean/FP，需单独裁决。

## 6. 结论

1. B2a 主体（133/154）是 **report 碎片**，不是引擎过吞；不得为指标回退。
2. B2a-2 的真实条数远小于 P6.0 统计（33/25 → 8/12），修正点是「品牌锚字不算散文岛」。
3. 新书召回 anchor 75.49%、mixed 79.85%（`tools/archive/recall_audit.py`，分母 812/824）。
   距 80% 的 anchor 缺口 37 条，落在 B2b/B2c/无 final 三桶，需 Gate1/Tier 口径裁决后才能动。
