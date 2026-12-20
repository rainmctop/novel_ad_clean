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
