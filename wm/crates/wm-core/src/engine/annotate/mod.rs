//! Annotate 引擎（边界）。**有否决权无发起权**。
//!
//! 12 规则迭代收缩（上限 10 轮，命中即 restart，顺序固定）：
//! `A常规 → B标点空白 → C2叠字广告头 → P1L → P1R → P2R → P2L → P2LR → P3R → P3L → P4角组合 → C4b语法字 → C5叠词 → C4句首虚词`
//!
//! 强边收束（关键修复）：可作边界锚点 = 异体/编码/罗马/ASCII/非空白符号/品牌/生僻变体(st=2 且非标准数词)；
//! **常用同音字(st=1) 与标准数词（〇零一二三四五六七八九）不可作锚点**。
//!
//! 散文岛截断：区间内 ≥3 连续未知汉字 → 截断至该岛之前，再收束。

use crate::assets::Assets;
use crate::engine::{Engine, EngineOut, LineCtx};
use crate::profile::Profile;

/// 不参与扩展的标点（照抄 ad_scan `NO_EXPAND_PUNCT`）。
#[inline]
pub fn is_no_expand_punct(c: char) -> bool {
    matches!(
        c,
        '!' | '！'
            | ','
            | '，'
            | '.'
            | '。'
            | '?'
            | '？'
            | ';'
            | '；'
            | '\''
            | '"'
            | '‘'
            | '’'
            | '“'
            | '”'
    )
}

/// 可扩展标点：`EDGE_PUNCT - NO_EXPAND_PUNCT` 加 `^&|\\``。
#[inline]
pub fn is_expand_punct(c: char) -> bool {
    (crate::engine::score::contrib::is_edge_punct(c) && !is_no_expand_punct(c))
        || matches!(c, '^' | '&' | '|' | '\\' | '`')
}

#[inline]
pub fn is_grammar_right_cut(c: char) -> bool {
    matches!(c, '是' | '一' | '起')
}

#[inline]
pub fn is_sentence_initial_cut(c: char) -> bool {
    c == '是'
}

/// Annotate 引擎实现。
#[derive(Default)]
pub struct AnnotateEngine;

impl Engine for AnnotateEngine {
    fn name(&self) -> &'static str {
        "annotate"
    }

    fn run(&mut self, _ctx: &LineCtx<'_>, _assets: &Assets, _profile: &Profile) -> EngineOut {
        todo!("P3: 12 规则收缩 + 复核 + 扩展 + 尾吸收 + 强边收束 + 散文岛截断")
    }
}

/// 收缩规则枚举（顺序即执行序；命中即 restart 回到 A）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShrinkRule {
    AGeneral,
    BPunctSpace,
    C2StackAdHead,
    P1L,
    P1R,
    P2R,
    P2L,
    P2LR,
    P3R,
    P3L,
    P4Corner,
    C4bGrammar,
    C5Redup,
    C4SentenceHead,
}

/// 固定执行序（供实现与测试比对）。
pub const SHRINK_ORDER: [ShrinkRule; 14] = [
    ShrinkRule::AGeneral,
    ShrinkRule::BPunctSpace,
    ShrinkRule::C2StackAdHead,
    ShrinkRule::P1L,
    ShrinkRule::P1R,
    ShrinkRule::P2R,
    ShrinkRule::P2L,
    ShrinkRule::P2LR,
    ShrinkRule::P3R,
    ShrinkRule::P3L,
    ShrinkRule::P4Corner,
    ShrinkRule::C4bGrammar,
    ShrinkRule::C5Redup,
    ShrinkRule::C4SentenceHead,
];
