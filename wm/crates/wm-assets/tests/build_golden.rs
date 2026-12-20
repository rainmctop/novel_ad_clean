//! 金标准 fixture 生成器（手动、Rust 集成测试）。
//!
//! ```text
//! cargo test -p wm-assets --release --test build_golden -- --ignored --nocapture
//! ```
//!
//! 所有分类、homo、Gate1、品牌与白名单判定均直接调用 `wm-core`，不在 Python 另建口径。
//! 旧 report 只提供弱标注；行级守卫会先把高置信水印从 FP 候选中剔除并转入 WM 候选池。

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use wm_assets::load_assets;
use wm_core::arbiter::gate1::{self, ProtectReason};
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Sch, Shadow};
use wm_core::engine::score::{review, ScoreEngine};
use wm_core::engine::LineCtx;

const CONFIRMED_IDS: &[&str] = &[
    "wm0317", "wm0345", "wm0386", "wm0363", "wm0389", "wm0388", "wm0383", "wm0387", "wm0420",
    "wm0358", "wm0398", "wm0667", "wm0384", "wm0396", "wm0392", "wm0893", "wm0985", "wm0982",
    "wm0906", "wm0987", "wm0997", "wm0993", "wm0986", "wm0989", "wm0850", "wm0981", "wm0912",
    "wm0969", "wm0980", "wm0928",
];

const CONFIRMED_DECODES: &[(&str, &str)] = &[
    ("wm0386", "723049734"),
    ("wm0389", "830907958"),
    ("wm0396", "120320748"),
    ("wm0392", "120320748"),
    ("wm0912", "208509369"),
];

const PATTERNS: &[&str] = &[
    "version",
    "ascii_word",
    "formula",
    "unit",
    "date",
    "item_count",
    "emoticon",
    "japanese",
    "roman_label",
    "author_id",
    "url",
    "prose",
];

/// 裁决书的外部审核 ID 从旧序列 0314 起整体领先当前自动序列 3 位。
/// 保留 0314–0316 空号，禁止因重新生成而改动已人工审核样本的身份。
fn external_wm_id(sequence: usize) -> usize {
    if sequence >= 314 {
        sequence + 3
    } else {
        sequence
    }
}

#[derive(Clone, Debug)]
struct WmRecord {
    id: String,
    line_text: String,
    s: usize,
    e: usize,
    source_book: String,
    source_line: usize,
    corrected_from: Option<&'static str>,
}

#[derive(Clone, Debug)]
struct FpRecord {
    id: String,
    line_text: String,
    s: usize,
    e: usize,
    source_book: String,
    source_line: usize,
    source: &'static str,
    reason_raw: String,
    homo: usize,
    layer: &'static str,
    pattern: &'static str,
    reject_by: String,
}

/// 报告条目。
#[derive(Default)]
struct Entry {
    line: usize,
    deleted: String,
    ctx: String,
    reason: String,
}

/// 解析旧 report：`[行N] <reason> 解码=...` + `  删除: ` + `  上下文: `。
fn parse_report(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut cur: Option<Entry> = None;
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix("[行") {
            if let Some(e) = cur.take() {
                out.push(e);
            }
            if let Some(rb) = rest.find(']') {
                if let Ok(no) = rest[..rb].trim().parse::<usize>() {
                    let reason = rest[rb + 1..]
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_string();
                    cur = Some(Entry {
                        line: no,
                        reason,
                        ..Default::default()
                    });
                }
            }
        } else if let Some(e) = cur.as_mut() {
            if let Some(d) = line.strip_prefix("  删除: ") {
                e.deleted = d.to_string();
            } else if let Some(c) = line.strip_prefix("  上下文: ") {
                e.ctx = c.to_string();
            }
        }
    }
    if let Some(e) = cur.take() {
        out.push(e);
    }
    out
}

/// 字节前缀 → 码点数。
#[inline]
fn cp(b: &str) -> usize {
    b.chars().count()
}

/// 在行内定位删除串，返回码点 span `[s, e)`。先精确、再 strip，最后 `⟦…⟧` 上下文兜底。
fn locate(line: &str, deleted: &str, ctx: &str) -> Option<(usize, usize)> {
    for cand in [deleted, deleted.trim()] {
        if cand.is_empty() {
            continue;
        }
        if let Some(b) = line.find(cand) {
            let s = cp(&line[..b]);
            return Some((s, s + cp(cand)));
        }
    }
    if let (Some(a), Some(_)) = (ctx.find('⟦'), ctx.find('⟧')) {
        let pre = &ctx[..a];
        let rest = &ctx[a + 3..];
        let suf = rest.split('⟧').next().unwrap_or("");
        let ps = if pre.is_empty() {
            Some(0)
        } else {
            line.find(pre)
        };
        if let Some(ps) = ps {
            let start_b = ps + pre.len();
            let s = cp(&line[..start_b]);
            let e = if suf.is_empty() {
                cp(line)
            } else {
                match line[start_b..].find(suf) {
                    Some(k) => cp(&line[..start_b + k]),
                    None => return None,
                }
            };
            if s < e {
                return Some((s, e));
            }
        }
    }
    None
}

#[inline]
fn overlaps(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && a.1 > b.0
}

fn run_line<'a>(
    engine: &ScoreEngine,
    line: &'a str,
    chars: &'a [Sch],
) -> wm_core::engine::score::ScoreOut {
    engine.score_line(&LineCtx {
        no: 0,
        text: line,
        chars,
        byte_base: 0,
        sig: Class::NONE,
    })
}

/// Fix B 的唯一生成器入口：与 ScoreEngine 使用相同三条件。
fn pure_ascii_bypass(sig: &review::SpanSignals, whitelist: &HashSet<String>) -> bool {
    sig.cjk_homo >= 3
        || (sig.brand && sig.cjk_homo >= 2)
        || whitelist
            .iter()
            .any(|w| review::whitelist_match(&sig.digits, w))
}

fn hits_gate1_fp(
    line: &str,
    chars: &[Sch],
    s: usize,
    e: usize,
    whitelist: &HashSet<String>,
) -> bool {
    let g1 = gate1::run_gate1(line, chars);
    if g1.line_exempt {
        return true;
    }
    let sig = review::analyze_span(chars, s, e);
    g1.protected.iter().any(|h| {
        let hit = (h.start as usize, h.end as usize);
        overlaps((s, e), hit)
            && !(h.reason == ProtectReason::PureAscii && pure_ascii_bypass(&sig, whitelist))
    })
}

#[derive(Default)]
struct Stats {
    total: usize,
    located: usize,
    cond1: usize,
    cond5: usize,
    cond4: usize,
    cond2: usize,
    cond3: usize,
    kept: usize,
}

/// 从旧 report 自动生成高置信 WM（pending；只有裁决书 30 条会进入 confirmed）。
fn gen_wm(
    book: &str,
    book_name: &str,
    report: &str,
    tables: &BmpTables,
    whitelist: &HashSet<String>,
    next_sequence: &mut usize,
) -> (Vec<WmRecord>, Stats) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let mut st = Stats {
        total: entries.len(),
        ..Default::default()
    };
    let mut out = Vec::new();
    let mut seen: HashSet<(String, usize, usize)> = HashSet::new();

    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1];
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        st.located += 1;
        let chars: Vec<Sch> = Shadow::build(line_text, tables).chars;
        if e - s < 8 {
            st.cond1 += 1;
            continue;
        }
        if chars[s].cls.contains(Class::CUTOFF) || chars[e - 1].cls.contains(Class::CUTOFF) {
            st.cond5 += 1;
            continue;
        }
        if hits_gate1_fp(line_text, &chars, s, e, whitelist) {
            st.cond4 += 1;
            continue;
        }
        let homo = gate1::cjk_homophone_count(&chars, s, e);
        if homo < 4 {
            st.cond2 += 1;
            continue;
        }
        let sig = review::analyze_span(&chars, s, e);
        let wl_hit = whitelist
            .iter()
            .any(|w| review::whitelist_match(&sig.digits, w));
        if sig.exotic == 0 && !wl_hit {
            st.cond3 += 1;
            continue;
        }
        let key = (line_text.to_string(), s, e);
        if !seen.insert(key) {
            continue;
        }
        st.kept += 1;
        *next_sequence += 1;
        let id = format!("wm{:04}", external_wm_id(*next_sequence));
        if CONFIRMED_IDS.contains(&id.as_str()) {
            let reviewed_decode = CONFIRMED_DECODES
                .iter()
                .find(|(rid, _)| *rid == id)
                .map(|(_, d)| *d)
                .unwrap_or("-");
            println!(
                "[confirmed-map] {id} {book_name}:{} [{s},{e}) homo={} engine_digits={} reviewed_decode={reviewed_decode}",
                ent.line, sig.cjk_homo, sig.digits
            );
        }
        out.push(WmRecord {
            id,
            line_text: line_text.to_string(),
            s,
            e,
            source_book: book_name.to_string(),
            source_line: ent.line,
            corrected_from: None,
        });
    }
    (out, st)
}

/// 单条纠错记录：旧 FP id、来源行、report 原 span、新 WM span、固定 WM id、人工解码。
type Correction = (
    &'static str,
    usize,
    (usize, usize),
    (usize, usize),
    &'static str,
    Option<&'static str>,
);

/// 四条已裁决错标。
const CORRECTIONS: &[Correction] = &[
    ("fp0022", 34894, (6, 18), (0, 22), "wm1351", None),
    (
        "fp0079",
        66000,
        (0, 5),
        (0, 12),
        "wm1352",
        Some("290538713"),
    ),
    ("fp0066", 86314, (2, 26), (2, 46), "wm1353", None),
    ("fp0041", 7542, (6, 9), (1, 13), "wm1371", Some("101749498")),
];

fn correction_for(book: &str, line: usize, span: (usize, usize)) -> bool {
    book == "tech_fanpai"
        && CORRECTIONS
            .iter()
            .any(|(_, no, old, _, _, _)| *no == line && *old == span)
}

fn append_corrections(book: &str, wm: &mut Vec<WmRecord>) {
    let lines: Vec<&str> = book.split('\n').collect();
    for (old_id, no, _, (s, e), new_id, decoded) in CORRECTIONS {
        let line_text = lines[*no - 1];
        assert!(line_text.chars().count() >= *e, "纠错行 {no} 长度异常");
        println!(
            "[correction] {old_id} tech_fanpai:{no} old={:?} -> {new_id} [{s},{e}) text={:?} decoded={}",
            CORRECTIONS
                .iter()
                .find(|(oid, _, _, _, _, _)| oid == old_id)
                .map(|(_, _, old, _, _, _)| *old)
                .unwrap(),
            line_text.chars().skip(*s).take(e - s).collect::<String>(),
            decoded.unwrap_or("-")
        );
        wm.push(WmRecord {
            id: (*new_id).to_string(),
            line_text: line_text.to_string(),
            s: *s,
            e: *e,
            source_book: "tech_fanpai".to_string(),
            source_line: *no,
            corrected_from: Some(old_id),
        });
    }
}

fn layer_of(homo: usize) -> &'static str {
    match homo {
        0 => "N1",
        1..=3 => "N2",
        _ => "N3",
    }
}

fn gate1_pattern(reason: ProtectReason) -> Option<(&'static str, &'static str)> {
    match reason {
        ProtectReason::VersionNumber => Some(("version", "Gate1:Version")),
        ProtectReason::Measurement => Some(("unit", "Gate1:Unit")),
        ProtectReason::DatePlaceholder => Some(("date", "Gate1:Date")),
        ProtectReason::ItemCount => Some(("item_count", "Gate1:ItemCount")),
        ProtectReason::PureAscii | ProtectReason::Honorific => {
            Some(("ascii_word", "Gate1:PureAscii/Honorific"))
        }
        ProtectReason::MathFormula => Some(("formula", "Gate1:Formula")),
        ProtectReason::Japanese => Some(("japanese", "Gate1:Japanese")),
        ProtectReason::RomanLabel => Some(("roman_label", "Gate1:RomanLabel")),
        ProtectReason::EmoticonParen
        | ProtectReason::EmoticonMirror
        | ProtectReason::EmoticonGrammar => Some(("emoticon", "Gate1:Emoticon")),
        ProtectReason::LineExempt | ProtectReason::NoCjkHomophone => None,
    }
}

fn classify_fp(
    line: &str,
    chars: &[Sch],
    s: usize,
    e: usize,
    out: &wm_core::engine::score::ScoreOut,
) -> (&'static str, String) {
    let target = (s, e);
    if line.contains("http://") || line.contains("https://") || line.contains("<img") {
        return ("url", "Gate1:Url".to_string());
    }
    if out
        .protected
        .iter()
        .any(|p| p.reason == ProtectReason::LineExempt)
    {
        return ("author_id", "Gate1:AuthorId".to_string());
    }
    for reason in [
        ProtectReason::VersionNumber,
        ProtectReason::Measurement,
        ProtectReason::DatePlaceholder,
        ProtectReason::ItemCount,
        ProtectReason::MathFormula,
        ProtectReason::Japanese,
        ProtectReason::RomanLabel,
        ProtectReason::EmoticonParen,
        ProtectReason::EmoticonMirror,
        ProtectReason::EmoticonGrammar,
        ProtectReason::Honorific,
        ProtectReason::PureAscii,
    ] {
        if out
            .protected
            .iter()
            .any(|p| p.reason == reason && overlaps(target, (p.start as usize, p.end as usize)))
        {
            if let Some((pattern, reject)) = gate1_pattern(reason) {
                return (pattern, reject.to_string());
            }
        }
    }

    let target_chars = &chars[s..e];
    let pattern = if target_chars
        .iter()
        .any(|c| (0x3040..=0x30FF).contains(&(c.orig as u32)))
    {
        "japanese"
    } else if target_chars.iter().any(|c| c.cls.contains(Class::ROMAN))
        || target_chars.iter().all(|c| matches!(c.orig, 'X' | 'x'))
    {
        "roman_label"
    } else if target_chars.iter().all(|c| c.orig.is_ascii()) {
        "ascii_word"
    } else if target_chars.iter().all(|c| {
        !wm_core::engine::score::contrib::is_cjk(c.orig) && !c.orig.is_ascii_alphanumeric()
    }) {
        "emoticon"
    } else {
        "prose"
    };
    let reject = if !out
        .raw_candidates
        .iter()
        .any(|c| overlaps(target, (c.start as usize, c.end as usize)))
    {
        "NoCandidate"
    } else if out
        .rejects
        .iter()
        .any(|r| overlaps(target, (r.start as usize, r.end as usize)))
    {
        "Review"
    } else if !out
        .final_spans
        .iter()
        .any(|c| overlaps(target, (c.start as usize, c.end as usize)))
    {
        "TierC"
    } else {
        "UNREJECTED"
    };
    (pattern, reject.to_string())
}

/// 每模式至少三条；report 不足时按顺序补入以下人工构造样本。
const SYNTHETIC: &[(&str, &str, &str)] = &[
    ("version", "当前版本V1.0.02。", "V1.0.02"),
    ("version", "当前版本ver.2.333。", "ver.2.333"),
    ("version", "补丁V3.012已发布。", "V3.012"),
    ("ascii_word", "用户user10086在线。", "user10086"),
    ("ascii_word", "Dr.X 到访。", "Dr.X"),
    ("ascii_word", "XP 系统。", "XP"),
    ("formula", "公式cos2a+sin2a=1。", "cos2a+sin2a=1"),
    ("formula", "公式log10x=1。", "log10x"),
    ("formula", "求导dy/dx=0。", "dy/dx"),
    ("unit", "温度23℃。", "23℃"),
    ("unit", "宽度360px。", "360px"),
    ("unit", "容量500ml。", "500ml"),
    ("date", "日期X月X。", "X月X"),
    ("date", "XX年5月28日更新。", "XX年"),
    ("date", "日期X年X月。", "X年X月"),
    ("item_count", "光幕10x10x10。", "10x10x10"),
    ("item_count", "道具X1。", "X1"),
    ("item_count", "道具×2。", "×2"),
    ("emoticon", "表情→_→。", "→_→"),
    ("emoticon", "表情⊙▽⊙。", "⊙▽⊙"),
    ("emoticon", "表情(◕‿◕)。", "(◕‿◕)"),
    ("japanese", "假名の。", "の"),
    ("japanese", "假名これは。", "これは"),
    ("japanese", "漢字の漢字。", "漢字の漢字"),
    ("roman_label", "partⅡ。", "partⅡ"),
    ("roman_label", "Ⅲ型。", "Ⅲ型"),
    ("roman_label", "α药剂。", "α药剂"),
    (
        "author_id",
        "作者的话：感谢X154154154的月票和打赏",
        "X154154154",
    ),
    ("author_id", "p站ID12345", "p站ID12345"),
    ("author_id", "友情作画ID998", "友情作画ID998"),
    ("url", "https://example.com", "https://example.com"),
    ("url", "http://example.org/a", "http://example.org/a"),
    (
        "url",
        "<img src=\"https://example.com/x.png\">",
        "<img src=\"https://example.com/x.png\">",
    ),
    ("prose", "他一流二流三流地数着", "他一流二流三流地数着"),
    ("prose", "还是一点成长", "还是一点成长"),
    ("prose", "那些人的视线", "那些人的视线"),
    ("prose", "她穿着舞衣在柳树下散步", "她穿着舞衣在柳树下散步"),
    ("prose", "五六个人一起溜达散心", "五六个人一起溜达散心"),
    ("prose", "零散的柳絮随风飘舞", "零散的柳絮随风飘舞"),
];

/// N3 散文白名单：仅这些人工构造的正常散文允许 `homo≥4` 进入 FP。
///
/// 报告来源的条目一旦 `homo≥4` 或白名单解码命中，一律视为真水印转 WM 候选池。
const N3_PROSE: &[&str] = &[
    "她穿着舞衣在柳树下散步",
    "五六个人一起溜达散心",
    "零散的柳絮随风飘舞",
];

fn next_fp_id(next: &mut usize) -> String {
    loop {
        *next += 1;
        if !matches!(*next, 22 | 41 | 66 | 79) {
            return format!("fp{:04}", *next);
        }
    }
}

fn gen_fp(
    book: &str,
    book_name: &str,
    report: &str,
    tables: &BmpTables,
    whitelist: &HashSet<String>,
) -> (Vec<FpRecord>, Vec<WmRecord>) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let engine = ScoreEngine {
        whitelist: whitelist.clone(),
        ..Default::default()
    };
    let mut out = Vec::new();
    let mut rejected_to_wm = Vec::new();
    let mut seen = HashSet::new();
    let mut next_id = 0usize;
    let mut located = 0usize;

    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1];
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        located += 1;
        if correction_for(book_name, ent.line, (s, e)) {
            println!(
                "[fp-remove] {book_name}:{} [{s},{e}) 已裁决移入 WM",
                ent.line
            );
            continue;
        }
        if !seen.insert((line_text.to_string(), s, e)) {
            continue;
        }
        let chars: Vec<Sch> = Shadow::build(line_text, tables).chars;
        let scan = run_line(&engine, line_text, &chars);

        // 硬守卫 1（P2.9）：目标区间自身 `homo≥4` 或白名单解码命中 → 判为真水印，拒绝入 FP。
        let target_sig = review::analyze_span(&chars, s, e);
        let target_text: String = chars[s..e].iter().map(|c| c.orig).collect();
        let target_wl = whitelist
            .iter()
            .any(|w| review::whitelist_match(&target_sig.digits, w));
        if !N3_PROSE.contains(&target_text.as_str()) && (target_wl || target_sig.cjk_homo >= 4) {
            println!(
                "[fp-guard-target] {book_name}:{} target=[{s},{e}) homo={} digits={} wl={target_wl}",
                ent.line, target_sig.cjk_homo, target_sig.digits
            );
            rejected_to_wm.push(WmRecord {
                id: String::new(),
                line_text: line_text.to_string(),
                s,
                e,
                source_book: book_name.to_string(),
                source_line: ent.line,
                corrected_from: None,
            });
            continue;
        }

        // 硬守卫 2（E2）：任何重叠候选具有白名单/homo/品牌证据时，该目标不得成为 FP。
        // 硬守卫 3（P2.9）：目标 5 字内命中品牌族正则（Brand/Lingmeng/Qunliao）→ 真水印铁证。
        let guard = scan.raw_candidates.iter().find_map(|c| {
            let cs = c.start as usize;
            let ce = c.end as usize;
            if !overlaps((s, e), (cs, ce)) {
                return None;
            }
            let sig = review::analyze_span(&chars, cs, ce);
            let wl_hit = whitelist
                .iter()
                .any(|w| review::whitelist_match(&sig.digits, w));
            let brand_homo = sig.brand && sig.cjk_homo >= 2;
            (wl_hit || sig.cjk_homo >= 4 || brand_homo).then_some((cs, ce, sig))
        });
        if let Some((cs, ce, sig)) = guard {
            println!(
                "[fp-guard-reject] {book_name}:{} target=[{s},{e}) candidate=[{cs},{ce}) homo={} brand={} digits={}",
                ent.line, sig.cjk_homo, sig.brand, sig.digits
            );
            rejected_to_wm.push(WmRecord {
                id: String::new(),
                line_text: line_text.to_string(),
                s,
                e,
                source_book: book_name.to_string(),
                source_line: ent.line,
                corrected_from: None,
            });
            continue;
        }

        // 品牌族正则命中（含 ±5 字邻域）→ 该目标属真水印，转 WM 候选池。
        let brand_hit = scan.detail.regex_hits.iter().find(|h| {
            matches!(
                h.family,
                wm_core::engine::RegexFamily::Brand
                    | wm_core::engine::RegexFamily::Lingmeng
                    | wm_core::engine::RegexFamily::Qunliao
            ) && (h.start as i64) < (e as i64 + 5)
                && (h.end as i64) > (s as i64 - 5)
        });
        if let Some(h) = brand_hit {
            println!(
                "[fp-guard-brand] {book_name}:{} target=[{s},{e}) brand_hit=[{},{}] {:?}",
                ent.line, h.start, h.end, h.family
            );
            rejected_to_wm.push(WmRecord {
                id: String::new(),
                line_text: line_text.to_string(),
                s,
                e,
                source_book: book_name.to_string(),
                source_line: ent.line,
                corrected_from: None,
            });
            continue;
        }

        let homo = gate1::cjk_homophone_count(&chars, s, e);
        let (pattern, reject_by) = classify_fp(line_text, &chars, s, e, &scan);
        out.push(FpRecord {
            id: next_fp_id(&mut next_id),
            line_text: line_text.to_string(),
            s,
            e,
            source_book: book_name.to_string(),
            source_line: ent.line,
            source: "report",
            reason_raw: ent.reason.clone(),
            homo,
            layer: layer_of(homo),
            pattern,
            reject_by,
        });
    }

    for &pattern in PATTERNS {
        let mut count = out.iter().filter(|r| r.pattern == pattern).count();
        let mut n3_count = out
            .iter()
            .filter(|r| r.pattern == pattern && r.layer == "N3")
            .count();
        for &(_, line_text, target) in SYNTHETIC.iter().filter(|(p, _, _)| *p == pattern) {
            let byte = line_text.find(target).expect("synthetic target");
            let s = cp(&line_text[..byte]);
            let e = s + cp(target);
            let chars = Shadow::build(line_text, tables).chars;
            let homo = gate1::cjk_homophone_count(&chars, s, e);
            let layer = layer_of(homo);
            // 补足策略：每模式 ≥3 条；prose 另需 ≥3 条 N3（homo≥4 的正常散文）。
            let need = count < 3 || (pattern == "prose" && layer == "N3" && n3_count < 3);
            if !need {
                if count >= 3 && (pattern != "prose" || n3_count >= 3) {
                    break;
                }
                continue;
            }
            let scan = run_line(&engine, line_text, &chars);
            let (_, reject_by) = classify_fp(line_text, &chars, s, e, &scan);
            out.push(FpRecord {
                id: next_fp_id(&mut next_id),
                line_text: line_text.to_string(),
                s,
                e,
                source_book: "synthetic".to_string(),
                source_line: 0,
                source: "synthetic",
                reason_raw: "synthetic".to_string(),
                homo,
                layer,
                pattern,
                reject_by,
            });
            count += 1;
            if layer == "N3" {
                n3_count += 1;
            }
        }
        assert!(count >= 3, "FP 模式 {pattern} 不足 3 条");
        if pattern == "prose" {
            assert!(n3_count >= 3, "prose 模式 N3 层不足 3 条");
        }
    }
    println!(
        "=== golden_fp：report 定位 {located}，保留 {}，守卫转 WM {} ===",
        out.len(),
        rejected_to_wm.len()
    );
    (out, rejected_to_wm)
}

/// JSON 字符串字面量转义。
fn jstr(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn wm_json(r: &WmRecord) -> String {
    let correction = r
        .corrected_from
        .map(|id| format!(", \"corrected_from\": \"{id}\""));
    format!(
        "{{\"id\": \"{}\", \"line_text\": {}, \"span\": [{}, {}], \"source_book\": {}, \"source_line\": {}{}}}",
        r.id,
        jstr(&r.line_text),
        r.s,
        r.e,
        jstr(&r.source_book),
        r.source_line,
        correction.unwrap_or_default()
    )
}

fn confirmed_json(r: &WmRecord) -> String {
    let mut base = wm_json(r);
    base.pop();
    let decoded = CONFIRMED_DECODES
        .iter()
        .find(|(id, _)| *id == r.id)
        .map(|(_, d)| format!(", \"decoded\": \"{d}\""))
        .unwrap_or_default();
    format!(
        "{base}, \"reviewed\": true, \"review_seed\": 20261220, \"verdict\": \"true_wm\"{decoded}}}"
    )
}

fn fp_json(r: &FpRecord) -> String {
    format!(
        "{{\"id\": \"{}\", \"line_text\": {}, \"span\": [{}, {}], \"source_book\": {}, \"source_line\": {}, \"source\": \"{}\", \"reason_raw\": {}, \"homo\": {}, \"layer\": \"{}\", \"pattern\": \"{}\", \"reject_by\": {}}}",
        r.id,
        jstr(&r.line_text),
        r.s,
        r.e,
        jstr(&r.source_book),
        r.source_line,
        r.source,
        jstr(&r.reason_raw),
        r.homo,
        r.layer,
        r.pattern,
        jstr(&r.reject_by)
    )
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {path} 失败: {e}"))
}

fn out_path(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn write_jsonl(name: &str, rows: impl Iterator<Item = String>) {
    let mut text = rows.collect::<Vec<_>>().join("\n");
    text.push('\n');
    std::fs::write(out_path(name), text).expect("write fixture");
    println!("写入 {}", out_path(name));
}

#[test]
#[ignore = "金标准生成：手动运行"]
fn gen_golden() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let wl = assets.whitelist.entries.clone();
    let dense = read("/workspace/corpus/dense_xianjian.txt");
    let tech = read("/workspace/corpus/tech_fanpai.txt");
    let dense_report = read("/workspace/data/仙剑少女也能养出个女魔尊完本.clean.report.txt");
    let tech_report = read("/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt");

    let mut sequence = 0usize;
    let mut wm = Vec::new();
    for (book, name, report) in [
        (&dense, "dense_xianjian", &dense_report),
        (&tech, "tech_fanpai", &tech_report),
    ] {
        let (mut rows, st) = gen_wm(book, name, report, &tables, &wl, &mut sequence);
        println!(
            "[wm] {name:<16} 条目={:<5} 定位={:<5} 入选={} | 淘汰 len<8={} cutoff={} gate1_fp={} homo<4={} 无信号={}",
            st.total, st.located, st.kept, st.cond1, st.cond5, st.cond4, st.cond2, st.cond3
        );
        wm.append(&mut rows);
    }
    append_corrections(&tech, &mut wm);

    let (fp, rejected) = gen_fp(&tech, "tech_fanpai", &tech_report, &tables, &wl);
    let mut next_wm = wm
        .iter()
        .filter_map(|r| r.id.strip_prefix("wm")?.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    let existing: HashSet<(String, usize, usize, usize)> = wm
        .iter()
        .map(|r| (r.source_book.clone(), r.source_line, r.s, r.e))
        .collect();
    for mut r in rejected {
        let key = (r.source_book.clone(), r.source_line, r.s, r.e);
        if existing.contains(&key) {
            continue;
        }
        next_wm += 1;
        r.id = format!("wm{next_wm:04}");
        wm.push(r);
    }

    let wm_ids: HashSet<&str> = wm.iter().map(|r| r.id.as_str()).collect();
    let fp_ids: HashSet<&str> = fp.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(wm_ids.len(), wm.len(), "WM id 必须唯一");
    assert_eq!(fp_ids.len(), fp.len(), "FP id 必须唯一");
    for old_id in ["fp0022", "fp0041", "fp0066", "fp0079"] {
        assert!(!fp_ids.contains(old_id), "{old_id} 必须移出 FP");
    }

    let fp_keys: HashSet<(String, usize, usize, usize)> = fp
        .iter()
        .map(|r| (r.source_book.clone(), r.source_line, r.s, r.e))
        .collect();
    let pollution: Vec<String> = wm
        .iter()
        .filter(|r| fp_keys.contains(&(r.source_book.clone(), r.source_line, r.s, r.e)))
        .map(|r| r.id.clone())
        .collect();
    if !pollution.is_empty() {
        panic!("golden_wm ∩ golden_fp 非空，暂停等待裁决：{pollution:?}");
    }

    let confirmed: Vec<&WmRecord> = CONFIRMED_IDS
        .iter()
        .map(|id| {
            wm.iter()
                .find(|r| r.id == *id)
                .unwrap_or_else(|| panic!("confirmed id {id} 不存在"))
        })
        .collect();
    assert_eq!(confirmed.len(), 30);
    println!("confirmed=30 pending={}", wm.len() - 30);

    let mut matrix = BTreeMap::new();
    for r in &fp {
        *matrix.entry((r.pattern, r.layer)).or_insert(0usize) += 1;
    }
    println!("=== FP 分层×模式覆盖矩阵 ===");
    for &pattern in PATTERNS {
        let n1 = matrix.get(&(pattern, "N1")).copied().unwrap_or(0);
        let n2 = matrix.get(&(pattern, "N2")).copied().unwrap_or(0);
        let n3 = matrix.get(&(pattern, "N3")).copied().unwrap_or(0);
        println!(
            "{pattern:<14} N1={n1:<3} N2={n2:<3} N3={n3:<3} total={}",
            n1 + n2 + n3
        );
        assert!(n1 + n2 + n3 >= 3, "模式 {pattern} 不足 3 条");
    }

    write_jsonl("golden_wm.jsonl", wm.iter().map(wm_json));
    write_jsonl("golden_fp.jsonl", fp.iter().map(fp_json));
    write_jsonl(
        "golden_wm_confirmed.jsonl",
        confirmed.iter().map(|r| confirmed_json(r)),
    );
}
