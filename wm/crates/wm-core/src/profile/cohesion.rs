//! 凝聚度统计（bigram）：区分「水印残骸」与「正常搭配」。
//!
//! 整数比较 `freq*total >= factor*cnt_a*cnt_b` 规避浮点；`freq >= freq_min`；
//! 正则命中区间 ±guard 不参与统计（防污染）。

use std::collections::HashMap;

/// 凝聚度模型。
#[derive(Clone, Debug, Default)]
pub struct Cohesion {
    /// 每行 token 数量（低分行）。
    pub line_lens: Vec<u32>,
    /// bigram 计数：(a,b) → freq。
    pub bigrams: HashMap<(char, char), u32>,
    /// 单字频次。
    pub unigrams: HashMap<char, u32>,
    /// 总 pair 数。
    pub total_pairs: u64,
    /// 倍数因子（默认 20）。
    pub factor: u32,
    /// 最小频次（默认 3）。
    pub freq_min: u32,
}

impl Cohesion {
    /// 判定 (a,b) 是否为高凝聚搭配（属正常词，不应删）。
    #[inline]
    pub fn is_cohesive(&self, _a: char, _b: char) -> bool {
        todo!("P4: 整数比较，避免浮点")
    }
}
