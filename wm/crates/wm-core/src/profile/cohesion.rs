//! 凝聚度统计（bigram）：区分「水印残骸」与「正常搭配」。
//! 低分行的正则命中区间 ±1 不参与统计；筛选使用整数比较，避免浮点误差。

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// 确定性轻量哈希器：仅用于内部字符/bigram 集合，不参与任何判定权重。
pub struct FastHasher(u64);

impl Default for FastHasher {
    fn default() -> Self {
        Self(0xcbf29ce484222325)
    }
}

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.0 ^= i as u64;
        self.0 = self.0.wrapping_mul(0x100000001b3);
    }

    fn write_u32(&mut self, i: u32) {
        self.0 ^= i as u64;
        self.0 = self.0.wrapping_mul(0x100000001b3);
    }

    fn write_u64(&mut self, i: u64) {
        self.0 ^= i;
        self.0 = self.0.wrapping_mul(0x100000001b3);
    }

    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }

    fn write_u128(&mut self, i: u128) {
        self.write_u64(i as u64);
        self.write_u64((i >> 64) as u64);
    }
}

pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;
pub type FastSet<T> = std::collections::HashSet<T, BuildHasherDefault<FastHasher>>;

/// 凝聚度模型。
#[derive(Clone, Debug)]
pub struct Cohesion {
    /// 每行 token 数量（低分行）。
    pub line_lens: Vec<u32>,
    /// bigram 计数：(a,b) → freq。
    pub bigrams: FastMap<(char, char), u32>,
    /// 单字频次。
    pub unigrams: FastMap<char, u32>,
    /// 总 pair 数。
    pub total_pairs: u64,
    /// 倍数因子（默认 20）。
    pub factor: u32,
    /// 最小频次（默认 3）。
    pub freq_min: u32,
    /// 满足全部凝聚度条件的 bigram。
    pub cohesive: FastSet<(char, char)>,
    /// 自统计新增的扩展保护 bigram（不含手写表）。
    pub common: FastSet<(char, char)>,
}

impl Default for Cohesion {
    fn default() -> Self {
        Self {
            line_lens: Vec::new(),
            bigrams: FastMap::default(),
            unigrams: FastMap::default(),
            total_pairs: 0,
            factor: 20,
            freq_min: 3,
            cohesive: FastSet::default(),
            common: FastSet::default(),
        }
    }
}

impl Cohesion {
    /// 判定 (a,b) 是否为高凝聚搭配（属正常词，不应删）。
    #[inline]
    pub fn is_cohesive(&self, a: char, b: char) -> bool {
        self.cohesive.contains(&(a, b))
    }

    #[inline]
    pub fn is_common(&self, a: char, b: char) -> bool {
        self.common.contains(&(a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_thresholds_match_authority() {
        let c = Cohesion::default();
        assert_eq!(c.factor, 20);
        assert_eq!(c.freq_min, 3);
        assert!(!c.is_cohesive('激', '灵'));
    }
}
