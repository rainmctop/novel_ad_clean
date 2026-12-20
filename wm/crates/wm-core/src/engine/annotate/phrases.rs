//! 可信词组精确匹配：手写表 ∪ 凝聚度 bigram；支持非连续切片且零分配。

use crate::assets::Assets;
use crate::corpus::shadow::Sch;
use crate::profile::Profile;

pub const MAX_LEN: usize = 6;

pub fn contiguous(
    chars: &[Sch],
    start: usize,
    end: usize,
    assets: &Assets,
    profile: &Profile,
) -> bool {
    parts(chars, &[(start, end)], assets, profile)
}

pub fn common_bigram(chars: &[Sch], start: usize, assets: &Assets, profile: &Profile) -> bool {
    let a = chars[start].orig;
    let b = chars[start + 1].orig;
    profile.cohesion.is_common(a, b) || assets.phrases.is_common_bigram(a, b)
}

pub fn parts(chars: &[Sch], ranges: &[(usize, usize)], assets: &Assets, profile: &Profile) -> bool {
    let len: usize = ranges.iter().map(|&(s, e)| e - s).sum();
    if !(2..=MAX_LEN).contains(&len) {
        return false;
    }
    if len == 2 {
        let mut it = ranges.iter().flat_map(|&(s, e)| chars[s..e].iter());
        let a = it.next().expect("len=2").orig;
        let b = it.next().expect("len=2").orig;
        if profile.cohesion.is_cohesive(a, b) {
            return true;
        }
    }
    let mut key = 0u128;
    let mut shift = 0;
    for &(s, e) in ranges {
        for sch in &chars[s..e] {
            key |= (sch.orig as u128) << shift;
            shift += 21;
        }
    }
    assets.phrases.matches_packed(len, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::PhraseTable;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    #[test]
    fn noncontiguous_parts_match_exact_phrase() {
        let sh = Shadow::build("尤其是", &tables());
        let assets = Assets {
            phrases: PhraseTable {
                p1: HashSet::from(["尤其是".to_string()]),
                ..Default::default()
            },
            ..Default::default()
        };
        let ranges = [(0, 1), (1, 2), (2, 3), (3, 3)];
        assert!(parts(&sh.chars, &ranges, &assets, &Profile::default()));
        assert!(!parts(
            &sh.chars,
            &[(0, 1), (2, 3)],
            &assets,
            &Profile::default()
        ));
    }

    use std::collections::HashSet;
}
