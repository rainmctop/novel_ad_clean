//! 冻结资产与仓库内 ad_scan.py 导出的参考值逐字符对齐。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use wm_assets::load_assets;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::Class;
use wm_core::engine::annotate::{
    is_expand_punct, is_grammar_right_cut, is_no_expand_punct, is_sentence_initial_cut,
};
use wm_core::engine::score::contrib::{is_cjk_text_punct, is_edge_punct, is_plain_numeral};

fn expected() -> Value {
    serde_json::from_str(include_str!("../../../tools/asset_expected.json"))
        .expect("asset_expected.json")
}

fn expected_chars(exp: &Value, key: &str) -> BTreeSet<char> {
    exp[key].as_str().unwrap().chars().collect()
}

fn show(chars: &BTreeSet<char>) -> String {
    chars
        .iter()
        .map(|c| format!("{c:?}(U+{:04X})", *c as u32))
        .collect::<Vec<_>>()
        .join(" ")
}

fn assert_set_eq(name: &str, expected: BTreeSet<char>, actual: BTreeSet<char>) {
    let missing = expected.difference(&actual).copied().collect();
    let extra = actual.difference(&expected).copied().collect();
    eprintln!(
        "{name}: expected_len={} actual_len={}\nmissing_chars={}\nextra_chars={}",
        expected.len(),
        actual.len(),
        show(&missing),
        show(&extra)
    );
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{name} 与 ad_scan 不一致"
    );
}

fn unicode_set(mut predicate: impl FnMut(char) -> bool) -> BTreeSet<char> {
    (0..=0x10FFFF)
        .filter_map(char::from_u32)
        .filter(|&c| predicate(c))
        .collect()
}

#[test]
fn asset_parity() {
    let exp = expected();
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");

    assert_set_eq(
        "CORE",
        expected_chars(&exp, "CORE"),
        unicode_set(|c| tables.cls(c).contains(Class::CORE)),
    );
    assert_set_eq(
        "SUPP",
        expected_chars(&exp, "SUPP"),
        assets.supp.chars.iter().copied().collect(),
    );
    assert_set_eq(
        "CUTOFF_SET",
        expected_chars(&exp, "CUTOFF_SET"),
        assets.cutoff.chars.iter().copied().collect(),
    );
    assert_set_eq(
        "EDGE_PUNCT",
        expected_chars(&exp, "EDGE_PUNCT"),
        unicode_set(is_edge_punct),
    );
    assert_set_eq(
        "CJK_TEXT_PUNCT",
        expected_chars(&exp, "CJK_TEXT_PUNCT"),
        unicode_set(is_cjk_text_punct),
    );
    assert_set_eq(
        "PLAIN_NUMERALS",
        expected_chars(&exp, "PLAIN_NUMERALS"),
        unicode_set(is_plain_numeral),
    );
    assert_set_eq(
        "ZERO_WIDTH",
        expected_chars(&exp, "ZERO_WIDTH"),
        unicode_set(|c| tables.cls(c).contains(Class::INVISIBLE)),
    );
    assert_set_eq(
        "NO_EXPAND_PUNCT",
        expected_chars(&exp, "NO_EXPAND_PUNCT"),
        unicode_set(is_no_expand_punct),
    );
    assert_set_eq(
        "EXPAND_PUNCT",
        expected_chars(&exp, "EXPAND_PUNCT"),
        unicode_set(is_expand_punct),
    );
    assert_set_eq(
        "GRAMMAR_RIGHT_CUT",
        expected_chars(&exp, "GRAMMAR_RIGHT_CUT"),
        unicode_set(is_grammar_right_cut),
    );
    assert_set_eq(
        "SENTENCE_INITIAL_CUT",
        expected_chars(&exp, "SENTENCE_INITIAL_CUT"),
        unicode_set(is_sentence_initial_cut),
    );

    let digit_chars: BTreeSet<char> = exp["DIGIT_HOMO"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|v| v.as_str().unwrap().chars())
        .collect();
    assert_set_eq(
        "DIGIT_HOMO",
        digit_chars.clone(),
        assets.homo.map.keys().copied().collect(),
    );
    assert_set_eq(
        "CORE_ONLY",
        expected_chars(&exp, "CORE")
            .difference(&digit_chars)
            .copied()
            .collect(),
        assets.homo.core_only.iter().copied().collect(),
    );
    for (digit, chars) in exp["DIGIT_HOMO"].as_object().unwrap() {
        let value = digit.parse::<u8>().unwrap();
        for c in chars.as_str().unwrap().chars() {
            assert_eq!(
                assets.homo.map.get(&c).map(|v| v.0),
                Some(value),
                "数字值错误: {c}"
            );
        }
    }

    let order = [
        "y", "b", "a", "v", "j", "i", "l", "u", "r", "n", "e", "q", "s", "x", "w",
    ];
    let mut expected_fold = BTreeMap::new();
    for target in order {
        for src in exp["FOLD"][target].as_str().unwrap().chars() {
            expected_fold
                .entry(src)
                .or_insert(target.chars().next().unwrap());
        }
    }
    let actual_fold: BTreeMap<_, _> = assets.fold.map.iter().map(|(&s, &t)| (s, t)).collect();
    let missing: BTreeSet<char> = expected_fold
        .keys()
        .filter(|c| !actual_fold.contains_key(*c))
        .copied()
        .collect();
    let extra: BTreeSet<char> = actual_fold
        .keys()
        .filter(|c| !expected_fold.contains_key(*c))
        .copied()
        .collect();
    let wrong: Vec<String> = expected_fold
        .iter()
        .filter_map(|(c, target)| {
            actual_fold.get(c).and_then(|actual| {
                (actual != target).then(|| {
                    format!(
                        "{c:?}(U+{:04X}): expected={target} actual={actual}",
                        *c as u32
                    )
                })
            })
        })
        .collect();
    eprintln!(
        "FOLD: expected_len={} actual_len={} missing={} extra={} wrong={:?}",
        expected_fold.len(),
        actual_fold.len(),
        show(&missing),
        show(&extra),
        wrong
    );
    assert_eq!(expected_fold, actual_fold, "FOLD 与声明序首个映射不一致");

    let expected_phrases: BTreeSet<String> = exp["EDGE_BIGRAM_MANUAL"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let actual_phrases: BTreeSet<String> = assets.phrases.p1.iter().cloned().collect();
    let missing: Vec<_> = expected_phrases.difference(&actual_phrases).collect();
    let extra: Vec<_> = actual_phrases.difference(&expected_phrases).collect();
    eprintln!(
        "EDGE_BIGRAM_MANUAL: expected_len={} actual_len={} missing={missing:?} extra={extra:?}",
        expected_phrases.len(),
        actual_phrases.len()
    );
    assert!(missing.is_empty() && extra.is_empty(), "手写词组未全量并入");
}

#[test]
fn special_symbol_double_flags() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    for c in "°~∞〈〉〔〕〇冥引悦虾".chars() {
        let cls = tables.cls(c);
        assert!(
            cls.contains(Class::CORE | Class::EMOTICON),
            "{c:?}(U+{:04X}) 应同时含 CORE|EMOTICON，actual={:?}",
            c as u32,
            cls
        );
    }
    let cls = tables.cls('⊙');
    assert!(cls.contains(Class::CORE | Class::ENCODED));
    assert!(!cls.contains(Class::EMOTICON));
    for c in ['了', '说', '也', '难'] {
        assert!(assets.cutoff.chars.contains(&c), "CUTOFF 缺少 {c}");
        assert!(tables.cls(c).contains(Class::CUTOFF));
    }
}
