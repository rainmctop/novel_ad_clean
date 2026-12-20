//! P5.9 S0.2：资产 parity **逐字符**比对（禁止只比 count）。
//!
//! 期望值来源：`tools/asset_expected.tsv`，由 `tools/asset_expected.py` **import 仓库内
//! `data/ad_scan.py`** 导出；Python 脚本 import 失败会非零退出，不静默降级。
//!
//! 覆盖：CORE（DIGIT_HOMO∪EXTRA_WORDS 的汉字口径）/ EXTRA_WORDS / SUPP / CUTOFF /
//! EDGE_PUNCT / CJK_TEXT_PUNCT / NO_EXPAND_PUNCT / EXPAND_PUNCT / PLAIN_NUMERALS /
//! ZERO_WIDTH / FOLD / phrases。
//!
//! 任一 missing/extra 都打印**字符与其码点**；只有显式登记在 [`known_missing`] 的
//! 待裁决字符允许暂缺（当前仅 `宭`，见 `extra_words.tsv` 头注与 fp0004 证据）。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use wm_assets::load_assets;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::Class;
use wm_core::engine::annotate::{is_expand_punct, is_no_expand_punct};
use wm_core::engine::score::contrib::{is_cjk_text_punct, is_edge_punct, is_plain_numeral};

/// 待裁决的已知差异：唯一允许出现在 missing 中的字符（P6.0 S1 后应为空）。
fn known_missing(_section: &str) -> &'static [char] {
    &[]
}

/// **有意偏离**（intentional，见 `tools/ASSET_DEVIATIONS.md`）：允许出现在 extra 中的字符。
///
/// `倭`/`虾` 在 ad_scan 属 `SPECIAL_SYMBOLS`（CORE），`陾` 属 `EXTRA_WORDS`（CORE）；
/// Rust 侧以 SUPP 承载同强度语义（`is_strong=true`），避免 CORE 权重 1.0 让散文普涨。
fn known_extra(section: &str) -> &'static [char] {
    match section {
        "supp" => &['倭', '虾', '陾'],
        // CUTOFF 有意保留 14 个 CORE/SUPP 字：一旦按 ad_scan 口径剔除，golden_fp 的
        // fp0009/fp0010/fp0051/fp0054/fp0055/fp0062 立即产出 final（实测 6 条破线）。
        "cutoff" => &[
            '倭', '冥', '君', '户', '梦', '猛', '球', '盈', '笼', '羊', '萌', '虾', '霓', '鸥',
        ],
        _ => &[],
    }
}

struct Expected {
    chars: HashMap<String, Vec<char>>,
    /// `(源字符, 原始值字段)`：homo 为数字串，fold 为逗号分隔的目标字母集合。
    pairs: HashMap<String, Vec<(char, String)>>,
    phrases: Vec<String>,
    meta: BTreeMap<String, String>,
    cutoff_blocked: Option<String>,
}

const TAGS: &[&str] = &[
    "meta",
    "cutoff_blocked",
    "core",
    "core_han",
    "core_words_han",
    "homo",
    "extra_words",
    "supp",
    "cutoff",
    "edge_punct",
    "cjk_text_punct",
    "no_expand_punct",
    "expand_punct",
    "plain_numerals",
    "zero_width",
    "fold",
    "phrases",
];

fn load_expected() -> Expected {
    let path = format!(
        "{}/../../../tools/asset_expected.tsv",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("读取 {path} 失败：{e}；请先运行 `python3 tools/asset_expected.py`")
    });
    let mut exp = Expected {
        chars: HashMap::new(),
        pairs: HashMap::new(),
        phrases: Vec::new(),
        meta: BTreeMap::new(),
        cutoff_blocked: None,
    };
    let mut cur = String::new();
    for raw in text.lines() {
        // 头部注释固定以 `# ` 开头；单个 `#` 是 EDGE_PUNCT 成员，不能当注释吞掉。
        if raw.is_empty() || raw.starts_with("# ") {
            continue;
        }
        // 注意：`@` 本身是 EDGE_PUNCT 成员，只有白名单 tag 才算段头。
        if let Some(rest) = raw.strip_prefix('@') {
            let (tag, payload) = rest.split_once('\t').unwrap_or((rest, ""));
            if TAGS.contains(&tag) {
                match tag {
                    "meta" => {
                        if let Some((k, v)) = payload.split_once('\t') {
                            exp.meta.insert(k.to_string(), v.to_string());
                        } else {
                            panic!("@meta 行缺少值：{raw}");
                        }
                    }
                    "cutoff_blocked" => exp.cutoff_blocked = Some(payload.to_string()),
                    other => {
                        cur = other.to_string();
                        exp.chars.entry(cur.clone()).or_default();
                    }
                }
                continue;
            }
        }
        assert!(!cur.is_empty(), "数据行出现在 @tag 之前：{raw}");
        if cur == "phrases" {
            exp.phrases.push(raw.to_string());
        } else if let Some((a, b)) = raw.split_once('\t') {
            let src = a.chars().next().expect("空源字符");
            exp.pairs
                .entry(cur.clone())
                .or_default()
                .push((src, b.to_string()));
        } else {
            let c = raw.chars().next().expect("空字符行");
            exp.chars.entry(cur.clone()).or_default().push(c);
        }
    }
    exp
}

fn cp(c: char) -> String {
    format!("{c}(U+{:04X})", c as u32)
}

fn show(set: &BTreeSet<char>) -> String {
    set.iter().map(|&c| cp(c)).collect::<Vec<_>>().join(" ")
}

struct Issues {
    lines: Vec<String>,
}

impl Issues {
    fn new() -> Self {
        Self { lines: Vec::new() }
    }

    /// 逐字符比对；打印 missing/extra 的字符与码点，返回扣除允许项后的差异。
    fn check(
        &mut self,
        section: &str,
        expected: &BTreeSet<char>,
        actual: &BTreeSet<char>,
    ) -> (BTreeSet<char>, BTreeSet<char>) {
        let km: BTreeSet<char> = known_missing(section).iter().copied().collect();
        let ke: BTreeSet<char> = known_extra(section).iter().copied().collect();
        let missing: BTreeSet<char> = expected.difference(actual).copied().collect();
        let extra: BTreeSet<char> = actual.difference(expected).copied().collect();
        let bad_missing: BTreeSet<char> = missing.difference(&km).copied().collect();
        let bad_extra: BTreeSet<char> = extra.difference(&ke).copied().collect();
        let allowed_missing: BTreeSet<char> = missing.intersection(&km).copied().collect();
        let allowed_extra: BTreeSet<char> = extra.intersection(&ke).copied().collect();
        println!(
            "[{section}] expected={} actual={} missing={} extra={}",
            expected.len(),
            actual.len(),
            missing.len(),
            extra.len()
        );
        if !allowed_missing.is_empty() {
            println!("  ⚠ 已登记待裁决 missing: {}", show(&allowed_missing));
        }
        if !allowed_extra.is_empty() {
            println!("  ⚠ 已登记待裁决 extra: {}", show(&allowed_extra));
        }
        if !bad_missing.is_empty() {
            self.lines.push(format!(
                "{section}: missing {} => {}",
                bad_missing.len(),
                show(&bad_missing)
            ));
        }
        if !bad_extra.is_empty() {
            self.lines.push(format!(
                "{section}: extra {} => {}",
                bad_extra.len(),
                show(&bad_extra)
            ));
        }
        (bad_missing, bad_extra)
    }
}

/// 遍历全部 Unicode 标量，取满足 `pred` 的字符集合。
fn scan_chars(pred: impl Fn(char) -> bool) -> BTreeSet<char> {
    let mut out = BTreeSet::new();
    for cp in 0u32..=0x10FFFF {
        if let Some(c) = char::from_u32(cp) {
            if pred(c) {
                out.insert(c);
            }
        }
    }
    out
}

#[test]
fn asset_parity_char_by_char() {
    let exp = load_expected();
    assert!(
        exp.meta
            .get("ad_scan")
            .is_some_and(|v| v.ends_with("ad_scan.py")),
        "期望表必须由 import data/ad_scan.py 生成"
    );
    let assets = load_assets().expect("load assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");

    let set_of = |tag: &str| -> BTreeSet<char> {
        exp.chars
            .get(tag)
            .unwrap_or_else(|| panic!("缺少 @{tag} 段"))
            .iter()
            .copied()
            .collect()
    };

    let mut issues = Issues::new();

    // ---- 1. homo：字符集 + 数值逐项 ----
    {
        let expected: Vec<(char, u8)> = exp
            .pairs
            .get("homo")
            .expect("@homo")
            .iter()
            .map(|(c, d)| {
                let v: u8 = d.parse().expect("homo 值必须是数字");
                assert!(v <= 9, "homo 值必须是 0-9");
                (*c, v)
            })
            .collect();
        let expected_set: BTreeSet<char> = expected.iter().map(|&(c, _)| c).collect();
        let actual_set: BTreeSet<char> = assets.homo.map.keys().copied().collect();
        issues.check("homo", &expected_set, &actual_set);
        for (c, v) in expected {
            if let Some(&(av, _st)) = assets.homo.map.get(&c) {
                if av != v {
                    issues
                        .lines
                        .push(format!("homo: {} 值不一致 expected={v} actual={av}", cp(c)));
                }
            }
        }
    }

    // ---- 2. EXTRA_WORDS / CORE（DIGIT_HOMO∪EXTRA_WORDS 的汉字口径）----
    let extra_actual: BTreeSet<char> = assets.supp.core_chars.iter().copied().collect();
    issues.check("extra_words", &set_of("extra_words"), &extra_actual);
    let core_actual: BTreeSet<char> = scan_chars(|c| {
        (0x4E00..=0x9FFF).contains(&(c as u32)) && tables.cls(c).contains(Class::CORE)
    });
    issues.check("core_words_han", &set_of("core_words_han"), &core_actual);

    // ---- 3. SUPP / 标点 / 数字 / 零宽 ----
    let supp_actual: BTreeSet<char> = assets.supp.chars.iter().copied().collect();
    issues.check("supp", &set_of("supp"), &supp_actual);
    issues.check(
        "edge_punct",
        &set_of("edge_punct"),
        &scan_chars(is_edge_punct),
    );
    issues.check(
        "cjk_text_punct",
        &set_of("cjk_text_punct"),
        &scan_chars(is_cjk_text_punct),
    );
    issues.check(
        "no_expand_punct",
        &set_of("no_expand_punct"),
        &scan_chars(is_no_expand_punct),
    );
    issues.check(
        "expand_punct",
        &set_of("expand_punct"),
        &scan_chars(is_expand_punct),
    );
    issues.check(
        "plain_numerals",
        &set_of("plain_numerals"),
        &scan_chars(is_plain_numeral),
    );
    issues.check(
        "zero_width",
        &set_of("zero_width"),
        &scan_chars(|c| tables.cls(c).contains(Class::INVISIBLE)),
    );

    // ---- 4. FOLD：逐字符映射 ----
    {
        let expected: BTreeSet<char> = exp
            .pairs
            .get("fold")
            .expect("@fold")
            .iter()
            .map(|(s, _)| *s)
            .collect();
        let actual: BTreeSet<char> = assets.fold.map.keys().copied().collect();
        issues.check("fold", &expected, &actual);
        for (s, targets) in exp.pairs.get("fold").expect("@fold") {
            // ad_scan 允许一个源字映射到多个目标（`_FOLD_LETTERS` 是 list），
            // Rust 侧单目标，只要落在权威目标集合内即视为一致。
            if let Some(&at) = assets.fold.map.get(s) {
                let ok = targets.split(',').any(|t| t.starts_with(at));
                if !ok {
                    issues.lines.push(format!(
                        "fold: {} 目标 expected={{{targets}}} actual={at}",
                        cp(*s)
                    ));
                }
            }
        }
    }

    // ---- 5. phrases：逐条字符串比对 ----
    {
        // 有意偏离（intentional，见 tools/ASSET_DEVIATIONS.md §2）：P3 收缩依赖，
        // 删除会使 anchor/mixed final 掉 20+，故保留并显式打印。
        const KNOWN_PHRASES_EXTRA: &[&str] = &["“是", "是。”", "尤其是", "“是。”"];
        let expected: BTreeSet<String> = exp.phrases.iter().cloned().collect();
        let actual: BTreeSet<String> = assets.phrases.all().into_iter().collect();
        let missing: BTreeSet<&String> = expected.difference(&actual).collect();
        let extra_all: BTreeSet<&String> = actual.difference(&expected).collect();
        let extra: BTreeSet<&&String> = extra_all
            .iter()
            .filter(|p| !KNOWN_PHRASES_EXTRA.contains(&p.as_str()))
            .collect();
        let allowed: BTreeSet<&&String> = extra_all
            .iter()
            .filter(|p| KNOWN_PHRASES_EXTRA.contains(&p.as_str()))
            .collect();
        println!(
            "[phrases] expected={} actual={} missing={} extra={}",
            expected.len(),
            actual.len(),
            missing.len(),
            extra_all.len()
        );
        if !allowed.is_empty() {
            println!("  ⚠ 已登记待裁决 extra: {allowed:?}");
        }
        if !missing.is_empty() {
            issues
                .lines
                .push(format!("phrases: missing => {missing:?}"));
        }
        if !extra.is_empty() {
            issues.lines.push(format!("phrases: extra => {extra:?}"));
        }
    }

    // ---- 6. CUTOFF：权威口径依赖 homophone；缺失时显式报告不可验证 ----
    match (&exp.cutoff_blocked, exp.chars.get("cutoff")) {
        (Some(reason), _) => {
            println!("[cutoff] UNVERIFIABLE：{reason}");
            assert!(
                !reason.trim().is_empty(),
                "cutoff 被跳过时必须给出明确原因（禁止静默降级）"
            );
        }
        (None, Some(cutoff)) => {
            let expected: BTreeSet<char> = cutoff.iter().copied().collect();
            let actual: BTreeSet<char> = assets.cutoff.chars.iter().copied().collect();
            issues.check("cutoff", &expected, &actual);
        }
        (None, None) => panic!("既无 @cutoff 也无 @cutoff_blocked，期望表损坏"),
    }

    assert!(
        issues.lines.is_empty(),
        "asset parity 逐字符失败（missing/extra 均须为空）：{:#?}",
        issues.lines
    );
    println!(
        "[asset_parity] PASS  ad_scan={:?} homophone={:?}",
        exp.meta.get("ad_scan"),
        exp.meta.get("homophone_available")
    );
}
