//! Pass A 画像：复用唯一计分实现，统计密度、周期、字符浓度与 bigram 凝聚度。

use std::collections::HashMap;

use crate::config::Config;
use crate::corpus::line::LineIndex;
use crate::corpus::shadow::{Class, Shadow};
use crate::engine::score::{ScoreEngine, SUSPECT_THRESHOLD};
use crate::engine::LineCtx;
use crate::error::Result;
use crate::profile::cohesion::{FastMap, FastSet};
use crate::profile::{Cohesion, Profile, RunMode};

#[inline]
fn char_kind(sch: &crate::corpus::shadow::Sch) -> u8 {
    if sch.cls.intersects(Class::CORE | Class::SUPP) {
        2
    } else if crate::engine::score::contrib::is_normal_cjk(sch) {
        1
    } else {
        0
    }
}

#[inline]
fn kind_of(bmp: &[u8], high: &FastMap<char, u8>, c: char) -> u8 {
    let cp = c as usize;
    if cp < 0x10000 {
        bmp[cp]
    } else {
        high.get(&c).copied().unwrap_or(0)
    }
}

/// 执行 Pass A 画像分析（全书一次）。BasicScore 留在引擎缓存中供正式扫描取走。
pub fn analyze(
    text: &str,
    shadow: &Shadow,
    lines: &LineIndex,
    cfg: &Config,
    engine: &ScoreEngine,
) -> Result<Profile> {
    let line_count = if cfg.profile.sample_lines == 0 {
        lines.len()
    } else {
        lines.len().min(cfg.profile.sample_lines as usize)
    };
    let mut cohesion = Cohesion {
        factor: cfg.profile.cohesion_factor,
        freq_min: cfg.profile.cohesion_freq_min,
        ..Default::default()
    };
    // 按全书规模预留桶，避免逐字统计时多次重哈希；不改变任何计数或筛选语义。
    cohesion.bigrams.reserve(shadow.chars.len() / 14);
    cohesion.unigrams.reserve(shadow.chars.len() / 512);
    // 字符语义在全书 Sch 中一致：0=其他，1=正常汉字，2=CORE/SUPP。
    let mut kinds = vec![0u8; 0x10000];
    let mut kinds_high = FastMap::default();
    let mut suspects = Vec::new();
    let mut ascii = 0u64;
    let mut emoticon = 0u64;
    let mut exotic = 0u64;
    let mut encoded = FastSet::default();
    let mut brands = FastSet::default();
    let mut total_cp = 0u64;
    let mut mask = Vec::<bool>::new();

    for l in 0..line_count {
        let s = lines.starts[l] as usize;
        let mut e = lines.starts[l + 1] as usize;
        if e > s && shadow.chars[e - 1].orig == '\n' {
            e -= 1;
        }
        if e > s && shadow.chars[e - 1].orig == '\r' {
            e -= 1;
        }
        let chars = &shadow.chars[s..e];
        let bs = lines.byte_starts[l] as usize;
        let be = if e < shadow.chars.len() {
            shadow.chars[e].byte as usize
        } else {
            text.len()
        };
        let ctx = LineCtx {
            no: l as u32,
            text: &text[bs..be],
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        };
        total_cp += chars.len() as u64;
        let mut strong_total = 0u32;
        let mut foreign_total = 0u32;
        for sch in chars {
            strong_total += u32::from(sch.cls.contains(Class::STRONG));
            foreign_total += u32::from(sch.cls.contains(Class::FOREIGN));
            ascii += u64::from(sch.cls.contains(Class::ASCII));
            emoticon += u64::from(sch.cls.contains(Class::EMOTICON));
            exotic += u64::from(sch.cls.contains(Class::EXOTIC));
            if sch.cls.contains(Class::ENCODED) {
                encoded.insert(sch.orig as u32);
            }
            if sch.cls.contains(Class::BRAND) {
                brands.insert(sch.orig);
            }
            let kind = char_kind(sch);
            let cp = sch.orig as usize;
            if cp < 0x10000 {
                if kinds[cp] != kind {
                    kinds[cp] = kind;
                }
            } else {
                kinds_high.insert(sch.orig, kind);
            }
        }

        engine.with_basic(&ctx, (strong_total, foreign_total), |basic| {
            let score = basic.detail.score;
            if score >= SUSPECT_THRESHOLD {
                suspects.push(l as u32);
                return;
            }
            let n = chars.len();
            cohesion.line_lens.push(n as u32);
            if basic.regions.is_empty() {
                if let Some((first, rest)) = chars.split_first() {
                    let mut a = first.orig;
                    let mut a_kind = char_kind(first);
                    for sch in rest {
                        let b = sch.orig;
                        let b_kind = char_kind(sch);
                        if a_kind != 0 && b_kind != 0 {
                            *cohesion.bigrams.entry((a, b)).or_default() += 1;
                            cohesion.total_pairs += 1;
                        }
                        a = b;
                        a_kind = b_kind;
                    }
                }
                return;
            }
            let guard = cfg.profile.cohesion_regex_guard as usize;
            mask.clear();
            mask.resize(n, false);
            for &(rs, re) in &basic.regions {
                mask[rs.saturating_sub(guard)..(re + guard).min(n)].fill(true);
            }
            for i in 0..n.saturating_sub(1) {
                if mask[i] || mask[i + 1] {
                    continue;
                }
                let a = chars[i].orig;
                let b = chars[i + 1].orig;
                if char_kind(&chars[i]) == 0 || char_kind(&chars[i + 1]) == 0 {
                    continue;
                }
                *cohesion.bigrams.entry((a, b)).or_default() += 1;
                cohesion.total_pairs += 1;
            }
        });
    }

    let mut cohesive_set = FastSet::default();
    let mut common_set = FastSet::default();
    let mut eligible = Vec::new();
    // chcnt[a]/chcnt[b] 恰为所有相关 bigram 频次之和；叠字经两端各计一次。
    for (&(a, b), &freq) in &cohesion.bigrams {
        *cohesion.unigrams.entry(a).or_default() += freq;
        *cohesion.unigrams.entry(b).or_default() += freq;
        if freq < cohesion.freq_min {
            continue;
        }
        let a_core = kind_of(&kinds, &kinds_high, a) == 2;
        let b_core = kind_of(&kinds, &kinds_high, b) == 2;
        if !a_core && !b_core {
            continue;
        }
        let a_normal = kind_of(&kinds, &kinds_high, a) == 1;
        let b_normal = kind_of(&kinds, &kinds_high, b) == 1;
        if a_normal != b_normal {
            common_set.insert((a, b));
        }
        if a_core != b_core && a_normal != b_normal {
            eligible.push((a, b, freq));
        }
    }
    for (a, b, freq) in eligible {
        let (Some(&ca), Some(&cb)) = (cohesion.unigrams.get(&a), cohesion.unigrams.get(&b)) else {
            continue;
        };
        if ca != 0
            && cb != 0
            && freq as u128 * cohesion.total_pairs as u128
                >= cohesion.factor as u128 * ca as u128 * cb as u128
        {
            cohesive_set.insert((a, b));
        }
    }
    cohesion.cohesive = cohesive_set;
    cohesion.common = common_set;

    let density = suspects.len() as f32 / line_count.max(1) as f32;
    let period_ratio = period_strength(&suspects);
    let denom = total_cp.max(1) as f32;
    let ascii_ratio = ascii as f32 / denom;
    let mut brand_set: Vec<String> = brands.into_iter().map(|c| c.to_string()).collect();
    brand_set.sort();
    Ok(Profile {
        mode: pick_mode(density, period_ratio, ascii_ratio, cfg),
        density,
        period_ratio,
        brand_set,
        encoded_alphabet: encoded.into_iter().collect(),
        ascii_ratio,
        emoticon_ratio: emoticon as f32 / denom,
        tech_symbol_ratio: exotic as f32 / denom,
        group_spectrum: Vec::new(),
        cohesion,
    })
}

fn period_strength(suspects: &[u32]) -> f32 {
    if suspects.len() < 2 {
        return 0.0;
    }
    let mut hist: HashMap<i64, u32> = HashMap::new();
    for pair in suspects.windows(2) {
        *hist.entry(pair[1] as i64 - pair[0] as i64).or_default() += 1;
    }
    let total: u32 = hist.values().sum();
    let max = hist.values().copied().max().unwrap_or(0);
    max as f32 / total.max(1) as f32
}

/// 依据密度/周期/ASCII 浓度判定运行模式。
pub fn pick_mode(density: f32, period_ratio: f32, ascii_ratio: f32, cfg: &Config) -> RunMode {
    if density <= cfg.profile.density_clean_max {
        RunMode::Clean
    } else if density >= cfg.profile.density_dense_min
        || period_ratio >= cfg.profile.period_ratio_dense
    {
        RunMode::Dense
    } else if ascii_ratio >= cfg.profile.ascii_ratio_technical {
        RunMode::Technical
    } else {
        RunMode::Standard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_thresholds_are_stable() {
        let cfg = Config::default();
        assert_eq!(pick_mode(0.0, 0.0, 0.0, &cfg), RunMode::Clean);
        assert_eq!(pick_mode(0.1, 0.0, 0.0, &cfg), RunMode::Dense);
        assert_eq!(pick_mode(0.01, 0.0, 0.2, &cfg), RunMode::Technical);
        assert_eq!(pick_mode(0.01, 0.0, 0.0, &cfg), RunMode::Standard);
    }
}
