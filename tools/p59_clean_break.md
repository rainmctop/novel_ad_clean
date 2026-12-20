# P5.9 S1 · clean 破线取证（P5.8 整块 region 口径回放）

> 只读诊断，复现命令：
> `cargo test -p wm-assets --test diag_p59 -- --ignored --nocapture`
> 数据：`corpus/clean_qixueji.txt`（3897 行），P5.8 口径 = `is_strong(line[i]) ∨ region_mask[i]`。

## 1. 结论（先给归因）

| 项 | 值 |
|---|---|
| 被 P5.8 整块口径抬过 `ratio≥0.4` 的 clean `Tier::C` 片段 | **1 条** |
| 行号 | **2055**（1-based） |
| span | `[6,19)`，原文 `死! 呜呜呜......  ` |
| homo / eff_len | 4 / 13 |
| ratio：仅 is_strong | **0.308** |
| ratio：整块 region（P5.8） | **0.462**（过 0.4 → 产出 final） |
| ratio：仅 Strong region（S2） | **0.308**（不过 0.4 → clean 保持 0） |

**元凶 = Whitespace 族**（不是裸 `er`）：span 内两个空格命中 `Whitespace`，被 P5.8 当作
强证据计入分子，把 4/13 抬到 6/13。裸 `er` 在该行未命中（`her/very/water/other` 均无词边界）。

## 2. 完整原文（span 用 【】 标注）

```
 “吾不许汝【死! 呜呜呜......  】等把村民都安顿好, 
```

## 3. 逐字符表

`in_region` = 该位是否落在任一族命中区间；`region 来源族` = 覆盖该位的族。

| idx | orig | cls | is_strong | in_region | region 来源族 |
|---:|---|---|:-:|:-:|---|
| 0 | ` ` | 0x00000060 | false | true | Whitespace |
| 1 | `“` | 0x00000240 | false | false | — |
| 2 | `吾` | 0x00000002 | true | false | — |
| 3 | `不` | 0x00000004 | false | false | — |
| 4 | `许` | 0x00000004 | false | false | — |
| 5 | `汝` | 0x00000004 | false | false | — |
| **6** | `死` | 0x00002001 | true | false | — |
| **7** | `!` | 0x00000060 | false | false | — |
| **8** | ` ` | 0x00000060 | false | **true** | Whitespace |
| **9** | `呜` | 0x00002001 | true | false | — |
| **10** | `呜` | 0x00002001 | true | false | — |
| **11** | `呜` | 0x00002001 | true | false | — |
| **12** | `.` | 0x00000060 | false | false | — |
| **13** | `.` | 0x00000060 | false | false | — |
| **14** | `.` | 0x00000060 | false | false | — |
| **15** | `.` | 0x00000060 | false | false | — |
| **16** | `.` | 0x00000060 | false | false | — |
| **17** | `.` | 0x00000060 | false | false | — |
| **18** | ` ` | 0x00000060 | false | **true** | Whitespace |
| 19 | `等` | 0x00000004 | false | false | — |
| 20 | `把` | 0x00002001 | true | false | — |

span 内强字：`死`(6) + `呜`(9/10/11) = 4。整块 region 另加 idx 8、18 两个空格。

## 4. ratio 三算

| 口径 | 分子 | 分母 eff_len | ratio | 结果 |
|---|---:|---:|---:|---|
| 仅 `is_strong` | 4 | 13 | 0.308 | Tier::C（现状，clean=0） |
| 整块 region（P5.8） | 6 | 13 | 0.462 | **Tier::B（clean 破线 1 条）** |
| 仅 Strong region（S2） | 4 | 13 | 0.308 | Tier::C（clean=0） |

## 5. S2 结论

`Whitespace` 是 Weak：不进 `strong_region`。S2 落地后该行 ratio 回到 0.308，
clean 输出仍逐字节 identical。`analysis` 单测 `s2_clean_line_ratio_below_040` 固化此证据。
