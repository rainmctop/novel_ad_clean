# boundary_debt（引擎过宽，本轮不修）

判定依据：多出部分含 **normal CJK**，或含颜文字/ASCII 标识 → 记为引擎过宽，留 P5。

## wm0986 · tech_fanpai:16306
- target `[5,18)`；final `[0,17)` `" 群 ?聊 意貳冷衫倭溜〔泣IV爸"`
- 多出前缀 `i=0..5`：`' '`、`群`(cls=0x0 **normal CJK**)、`' '`、`'?'`、`聊`(cls=0x0 **normal CJK**)
- 解码：final digits=`1234`，白名单无匹配
- 结论：前缀含 normal CJK，属候选起点过宽 → boundary_debt

## wm0912 · tech_fanpai:8283
- target `[3,18)`；final `[0,17)` `凌?梦壹尔|\溜叄亻?尔陵VII斯`
- 多出前缀 `i=0..3`：`凌`(cls=0x0 **normal CJK**)、`'?'`、`梦`
- 另：右端少 1 字 `〧`(i=17)
- 解码：final digits=`1232524`，白名单无匹配
- 结论：前缀含 normal CJK 且右端偏窄 → boundary_debt

## wm0993 · tech_fanpai:16856
- target `[0,12)`；final `[0,19)` `liu芭镹邬VIII另私」林污?灵?梦`
- 多出后缀 `i=12..19`：`」`、`林`(cls=0x0 **normal CJK**)、`污`、`'?'`、`灵`、`'?'`、`梦`
- 解码：final digits=`68955340`，白名单无匹配
- 结论：后缀为独立同源残片但含 normal CJK `林`，按规则不改 target → boundary_debt

## P7 backlog · 性能优化（暂缓）

- 原 P6 S3 目标：dense / tech 全书端到端 median-of-7 均 ≤250ms。
- 当前已观测 dense 约 250ms、tech 约 351ms；WASM 通过 Worker 调用，已满足浏览器交互需求。
- **v1.0.0 不做性能优化**：避免在交付收口期引入判定回归；性能不得作为放宽边界或门禁的理由。
- 恢复工作时按以下顺序逐项独立验证，且优化前后所有 span 必须逐字节相同：
  1. 消除 score / annotate / gate1 的逐行 `Vec<char>` 分配，直接消费 `&[Sch]`。
  2. `no_regrow` / `dead_regions` / `seen` 评估栈上位图。
  3. region 覆盖判定评估差分前缀和。
  4. `PHRASES` 查询评估定长滚动哈希（词长 ≤6）。
  5. Gate1 段级扫描仅对 `line_anchor_sig` 非空行启动。
- 每项均须单独 commit，并重新通过 clean identical、golden_fp 96/96、identity 90/90、dense 94.30% 与 WASM 一致性回归。
