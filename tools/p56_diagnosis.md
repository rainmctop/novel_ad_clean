# P5.6 S1 诊断（只读）

## 1. gate C 六条件：与我方核算的偏差

| 条目 | 实际状态 |
|---|---|
| wm0667 | **有 final** `[31,42)`（target `[31,43)`），gate C 未拦截；属**右边界少 1 字（麇）** |
| wm0392 | **有 final** `[5,15)`（target `[4,16)`），左右各少 1 字（囷 / `,`）；属边界 |

结论：两条**不是** gate C 掉档，而是边界偏窄（B2b）。我此前把「identity 失败」误归因到 gate C。

## 2. identity 实际未命中（28/30）

```text
wm0987 target=[0,15) final=[] digits=[0,1,3,8,12] "霖覇?物ling揪san瘤裙〆"
wm0993 target=[0,12) final=[] digits=[3,4,5,6,11] "liu芭镹邬VIII另私"
```

根因：P5.5 把拼音从 `exotic` 移除后，这两条的 `exotic` 归零 → gate B 失败；`homo` 分别为 3/3 → gate C（`homo≥4`）失败 → 无 final。**不是 gate C bug**，是 exotic 口径纠正的真实代价，T1 接入亦未回收（仍空）。

处置：按铁律不回调 exotic、不改阈值，记入 debt 等裁决。

## 3. T1 苏州码接入（已执行）

```text
suspect/raw 与接入前完全一致：
clean 937/9718  dense 1386/1826  tech 1900/4344  anchor 970/2379  mixed 836/1578
final：dense 920  tech 871  anchor 860(-2)  mixed 826(-1)  clean 0
```

`〡…〩` 现按 st=3 提供数字值，`〸〹〺` 未接入。

## 4. 五桶 / B5b 直方图

本轮未采集：新书五桶需要把 `attribution.rs` 从 `golden_wm` 切换到 report 目标，属新增诊断代码，未在本窗口完成。可修空间估算因此缺失。
