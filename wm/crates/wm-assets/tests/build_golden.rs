//! P2.8 金标准 fixture 同源生成器（`#[ignore]`，手动运行）。
//!
//! 所有 CORE/SUPP/homo/Gate1/闸门信号均直接调用 wm-core；Python 仅导出 ad_scan
//! 的冻结资产参考值，不参与 fixture 分类。

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use serde_json::{json, Value};
use wm_assets::load_assets;
use wm_core::arbiter::gate1::{self, ProtectReason};
use wm_core::assets::Assets;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Sch, Shadow};
use wm_core::engine::score::{review, ScoreEngine, ScoreOut};
use wm_core::engine::LineCtx;

#[derive(Debug)]
struct Entry {
    line: usize,
    deleted: String,
    ctx: String,
    reason_raw: String,
}

fn parse_report(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut cur: Option<Entry> = None;
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix("[行") {
            if let Some(e) = cur.take() {
                out.push(e);
            }
            if let Some(rb) = rest.find(']') {
                if let Ok(no) = rest[..rb].trim().parse::<usize>() {
                    cur = Some(Entry {
                        line: no,
                        deleted: String::new(),
                        ctx: String::new(),
                        reason_raw: rest[rb + 1..].trim().to_string(),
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

fn cp(s: &str) -> usize {
    s.chars().count()
}

/// 先定位 report 删除子串；直接定位失败时才使用 `前文⟦…⟧后文` 兜底。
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
    if let (Some(a), Some(z)) = (ctx.find('⟦'), ctx.find('⟧')) {
        let pre = &ctx[..a];
        let suf = &ctx[z + '⟧'.len_utf8()..];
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

fn eff_len(chars: &[Sch], s: usize, e: usize) -> usize {
    let mut len = 0;
    let mut prev_ws = false;
    for sch in &chars[s..e] {
        let ws = sch.orig.is_whitespace();
        if !ws || !prev_ws {
            len += 1;
        }
        prev_ws = ws;
    }
    len
}

fn hits_gate1_fp(line: &str, chars: &[Sch], s: usize, e: usize, homo: usize, brand: bool) -> bool {
    let g1 = gate1::run_gate1(line, chars);
    if g1.line_exempt {
        return true;
    }
    g1.protected.iter().any(|h| {
        let (hs, he) = (h.start as usize, h.end as usize);
        hs < e && he > s && !(h.reason == ProtectReason::PureAscii && (homo >= 3 || brand))
    })
}

fn layer(homo: usize) -> &'static str {
    match homo {
        0 => "N1",
        1..=3 => "N2",
        _ => "N3",
    }
}

fn overlapping_reasons(chars: &[Sch], s: usize, e: usize) -> Vec<ProtectReason> {
    let text: String = chars.iter().map(|c| c.orig).collect();
    let g1 = gate1::run_gate1(&text, chars);
    let mut reasons: Vec<_> = g1
        .protected
        .iter()
        .filter(|h| (h.start as usize) < e && (h.end as usize) > s)
        .map(|h| h.reason)
        .collect();
    reasons.sort_by_key(|r| format!("{r:?}"));
    reasons.dedup();
    reasons
}

fn pattern(text: &str, reasons: &[ProtectReason]) -> &'static str {
    if text.contains("<img") || text.contains("http://") || text.contains("https://") {
        return "url";
    }
    for reason in reasons {
        match reason {
            ProtectReason::VersionNumber => return "version",
            ProtectReason::Measurement => return "unit",
            ProtectReason::DatePlaceholder => return "date",
            ProtectReason::ItemCount => return "item_count",
            ProtectReason::EmoticonParen
            | ProtectReason::EmoticonMirror
            | ProtectReason::EmoticonGrammar => return "emoticon",
            ProtectReason::Japanese => return "japanese",
            ProtectReason::RomanLabel => return "roman_label",
            ProtectReason::MathFormula => return "formula",
            _ => {}
        }
    }
    let has_alpha = text.chars().any(|c| c.is_ascii_alphabetic());
    let has_digit = text.chars().any(|c| c.is_ascii_digit());
    if has_alpha && has_digit {
        "author_id"
    } else if has_alpha {
        "ascii_word"
    } else {
        "prose"
    }
}

fn score_text(text: &str, tables: &BmpTables, assets: &Assets) -> (Vec<Sch>, ScoreOut) {
    let shadow = Shadow::build(text, tables);
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        ..Default::default()
    };
    let out = engine.score_line(&LineCtx {
        no: 0,
        text,
        chars: &shadow.chars,
        byte_base: 0,
        sig: Class::NONE,
    });
    (shadow.chars, out)
}

fn reject_by(text: &str, tables: &BmpTables, assets: &Assets) -> String {
    let (chars, out) = score_text(text, tables, assets);
    if !out.final_spans.is_empty() {
        return "UNREJECTED".to_string();
    }
    if !out.protected.is_empty() {
        let mut reasons: Vec<String> = out
            .protected
            .iter()
            .map(|p| format!("{:?}", p.reason))
            .collect();
        reasons.sort();
        reasons.dedup();
        return reasons.join("|");
    }
    if !out.rejects.is_empty() {
        let mut reasons: Vec<String> = out
            .rejects
            .iter()
            .map(|r| format!("{:?}", r.reason))
            .collect();
        reasons.sort();
        reasons.dedup();
        return format!("review:{}", reasons.join("|"));
    }
    if out.tier_c_count > 0 {
        return "gate:TierC".to_string();
    }
    if out.candidates.is_empty() {
        let reasons = overlapping_reasons(&chars, 0, chars.len());
        if !reasons.is_empty() {
            return reasons
                .iter()
                .map(|r| format!("{r:?}"))
                .collect::<Vec<_>>()
                .join("|");
        }
        return "candidate:none".to_string();
    }
    "unknown".to_string()
}

#[allow(clippy::too_many_arguments)]
fn wm_row(
    id: &mut usize,
    line_text: &str,
    s: usize,
    e: usize,
    book: &str,
    line: usize,
    chars: &[Sch],
    reason_raw: &str,
) -> Value {
    *id += 1;
    let sig = review::analyze_span(chars, s, e);
    json!({
        "id": format!("wm{:04}", *id),
        "line_text": line_text,
        "span": [s, e],
        "source_book": book,
        "source_line": line,
        "homo": sig.cjk_homo,
        "digit_len": sig.digit_len,
        "exotic": sig.exotic,
        "reason_raw": reason_raw,
        "source": "report"
    })
}

#[derive(Default)]
struct Stats {
    total: usize,
    located: usize,
    eff_len: usize,
    cutoff: usize,
    gate1_fp: usize,
    homo: usize,
    signal: usize,
    duplicate: usize,
    kept: usize,
}

fn gen_wm(
    book: &str,
    book_name: &str,
    report: &str,
    tables: &BmpTables,
    whitelist: &HashSet<String>,
    id: &mut usize,
) -> (Vec<Value>, Stats) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let mut st = Stats {
        total: entries.len(),
        ..Default::default()
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1]
            .strip_suffix('\r')
            .unwrap_or(lines[ent.line - 1]);
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        st.located += 1;
        let chars = Shadow::build(line_text, tables).chars;
        if eff_len(&chars, s, e) < 8 {
            st.eff_len += 1;
            continue;
        }
        if chars[s].cls.contains(Class::CUTOFF) || chars[e - 1].cls.contains(Class::CUTOFF) {
            st.cutoff += 1;
            continue;
        }
        let homo = gate1::cjk_homophone_count(&chars, s, e);
        let brand = chars[s..e].iter().any(|c| c.cls.contains(Class::BRAND));
        if hits_gate1_fp(line_text, &chars, s, e, homo, brand) {
            st.gate1_fp += 1;
            continue;
        }
        if homo < 4 {
            st.homo += 1;
            continue;
        }
        let sig = review::analyze_span(&chars, s, e);
        let wl_hit = whitelist
            .iter()
            .any(|w| review::whitelist_match(&sig.digits, w));
        if sig.exotic == 0 && !wl_hit {
            st.signal += 1;
            continue;
        }
        if !seen.insert((book_name, ent.line, s, e)) {
            st.duplicate += 1;
            continue;
        }
        st.kept += 1;
        out.push(wm_row(
            id,
            line_text,
            s,
            e,
            book_name,
            ent.line,
            &chars,
            &ent.reason_raw,
        ));
    }
    (out, st)
}

#[allow(clippy::too_many_arguments)]
fn fp_row(
    id: &mut usize,
    line_text: &str,
    s: usize,
    e: usize,
    book: &str,
    line: usize,
    source: &str,
    reason_raw: &str,
    tables: &BmpTables,
    assets: &Assets,
) -> Value {
    *id += 1;
    let chars = Shadow::build(line_text, tables).chars;
    let homo = gate1::cjk_homophone_count(&chars, s, e);
    let sig = review::analyze_span(&chars, s, e);
    let text: String = chars[s..e].iter().map(|c| c.orig).collect();
    let reasons = overlapping_reasons(&chars, s, e);
    let pat = if source == "synthetic" {
        reason_raw
    } else {
        pattern(&text, &reasons)
    };
    json!({
        "id": format!("fp{:04}", *id),
        "line_text": line_text,
        "span": [s, e],
        "source_book": book,
        "source_line": line,
        "homo": homo,
        "digit_len": sig.digit_len,
        "exotic": sig.exotic,
        "reason_raw": reason_raw,
        "layer": layer(homo),
        "pattern": pat,
        "reject_by": reject_by(line_text, tables, assets),
        "source": source
    })
}

fn gen_fp_report(
    book: &str,
    book_name: &str,
    report: &str,
    tables: &BmpTables,
    assets: &Assets,
    id: &mut usize,
) -> (Vec<Value>, usize, usize) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let mut out = Vec::new();
    let mut located = 0;
    let mut seen = HashSet::new();
    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1]
            .strip_suffix('\r')
            .unwrap_or(lines[ent.line - 1]);
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        located += 1;
        // 人工已确认同一 report 条目所属 [1,13) 为真水印；旧删除子串 [6,9)
        // 不得继续作为独立 FP。仅限该精确条目，见 fixture_corrections.md。
        if book_name == "tech_fanpai" && ent.line == 7542 && (s, e) == (6, 9) {
            continue;
        }
        let chars = Shadow::build(line_text, tables).chars;
        let homo = gate1::cjk_homophone_count(&chars, s, e);
        let brand = chars[s..e].iter().any(|c| c.cls.contains(Class::BRAND));
        let gated = hits_gate1_fp(line_text, &chars, s, e, homo, brand);
        // N1 全量保留；N2/N3 仅抽取有 Gate1 FP 证据者。其余 N3 可能正是 WM，
        // 不得把整份旧 report 无差别当反例。N2/N3 非 Gate1 覆盖由人工合成样例承担。
        if homo > 0 && !gated {
            continue;
        }
        if !seen.insert((book_name, ent.line, s, e)) {
            continue;
        }
        out.push(fp_row(
            id,
            line_text,
            s,
            e,
            book_name,
            ent.line,
            "report",
            &ent.reason_raw,
            tables,
            assets,
        ));
    }
    let kept = out.len();
    (out, located, kept)
}

const SYNTHETIC: &[(&str, &str)] = &[
    ("version", "V1.0.32"),
    ("version", "V1.0.02"),
    ("version", "V1.0.01"),
    ("version", "V1.314"),
    ("version", "V3.012"),
    ("version", "ver.2.333"),
    ("version", "Ver2.02.32"),
    ("ascii_word", "user10086"),
    ("ascii_word", "X154154154"),
    ("ascii_word", "EXP"),
    ("ascii_word", "MAX"),
    ("ascii_word", "proMax"),
    ("ascii_word", "ProMax"),
    ("ascii_word", "Dr.X"),
    ("ascii_word", "getdaze√"),
    ("ascii_word", "RFArix"),
    ("formula", "cos2acos2a-sin2a2cos2a-11-2sin2a"),
    ("formula", "cos2a"),
    ("formula", "sin2a"),
    ("unit", "23℃"),
    ("unit", "16℃"),
    ("unit", "43℃"),
    ("unit", "500ml"),
    ("unit", "360px"),
    ("unit", "224μg/m3"),
    ("unit", "12.5%"),
    ("date", "X月X"),
    ("date", "XX年5月28"),
    ("date", "XX科研XX"),
    ("date", "X年X月"),
    ("date", "X1"),
    ("date", "X2"),
    ("date", "X3"),
    ("date", "X4"),
    ("date", "X10"),
    ("date", "X12"),
    ("date", "X20"),
    ("date", "XN"),
    ("date", "XO"),
    ("date", "XV"),
    ("date", "XP"),
    ("date", "xp"),
    ("item_count", "×3"),
    ("item_count", "!!×2"),
    ("item_count", "10x10x10"),
    ("emoticon", "Σ(°△°|||)"),
    ("emoticon", "!(;OдO)"),
    ("emoticon", "(இ д இ)"),
    ("emoticon", "(` へ ´)"),
    ("emoticon", "(⊙.⊙)ა"),
    ("emoticon", "⊙?⊙"),
    ("emoticon", "⊙▽⊙"),
    ("emoticon", "⊙﹏⊙"),
    ("emoticon", "X﹏X"),
    ("emoticon", "→_→"),
    ("emoticon", "≧▽≦"),
    ("emoticon", "ψ(｀′)ψ"),
    ("emoticon", "Ｏ(≧▽≦)Ｏ"),
    ("emoticon", "ヽ(≧Д≦)ノ"),
    ("emoticon", "(˃ ⌑ ˂ഃ )"),
    ("emoticon", "Ciallo(∠・ω<)⌒☆"),
    ("emoticon", "~☆ ♡"),
    ("emoticon", "( ˘ω˘ )"),
    ("emoticon", "・`ω´・)"),
    ("emoticon", "(›´ω`‹ )"),
    ("emoticon", "-ω-)zzz"),
    ("emoticon", "ヾ(@^▽^@)ノ"),
    ("emoticon", "(′⊙ω⊙`)"),
    ("emoticon", "(((φ(◎ロ◎;)φ)))"),
    ("emoticon", "ε==(づ′▽`)づ"),
    ("emoticon", "✧(≖ ◡ ≖✿)"),
    ("emoticon", "⸜₍๑•⌔•๑₎⸝"),
    ("emoticon", "┌П┐"),
    ("emoticon", "ヘ(>_<ヘ)"),
    ("japanese", "スサノオ"),
    ("japanese", "時雨しずく"),
    ("japanese", "かり升る"),
    ("japanese", "灯る"),
    ("japanese", "祭囃子の合図"),
    ("japanese", "兄长の威严"),
    ("japanese", "希望の花"),
    ("japanese", "光与暗の殇"),
    ("roman_label", "partⅡ"),
    ("roman_label", "Ⅰ⑹"),
    ("roman_label", "探路者Ⅲ型"),
    ("roman_label", "房车Ⅳ型"),
    ("roman_label", "药剂α"),
    ("roman_label", "药剂β"),
    ("roman_label", "α或是β"),
    ("roman_label", "α和β"),
    ("roman_label", "心轮Ⅱ"),
    ("author_id", "XXX702"),
    ("author_id", "4X19"),
    ("author_id", "XY7852"),
    ("author_id", "X87"),
    ("author_id", "YX"),
    ("author_id", "XPD"),
    ("author_id", "wsxrfvyni"),
    ("author_id", "coco31"),
    ("author_id", "Nxunge"),
    ("author_id", "xiaotou2"),
    ("url", "<img src=\"https://rss.sfacg.com/a.jpg\">"),
    ("url", "<img src=\"https://rss.sfacg.com/b.jpg\">"),
    ("url", "<img src=\"https://rss.sfacg.com/c.jpg\">"),
    ("prose", "魔力流动"),
    ("prose", "还是一点成长"),
    ("prose", "当务之急"),
    ("prose", "那些人的视线"),
    ("prose", "刺破猎物皮肤"),
    ("prose", "尤拉莉亚赶紧转移话题"),
    ("prose", "排斥任何植物的味道"),
    ("prose", "闪过一抹明悟"),
    ("prose", "他一流二流三流地数着"),
    ("prose", "第一百七十六章"),
    ("prose", "大结局"),
];

fn review_seed(id: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64 ^ 20261220;
    for b in id.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn write_sample_review(rows: &[Value]) {
    let mut selected = Vec::new();
    for book in ["dense_xianjian", "tech_fanpai"] {
        let mut groups: BTreeMap<(u64, u64), Vec<Value>> = BTreeMap::new();
        for row in rows.iter().filter(|r| r["source_book"] == book) {
            let homo = row["homo"].as_u64().unwrap();
            let digit_len = row["digit_len"].as_u64().unwrap();
            let hb = match homo {
                4..=5 => 0,
                6..=7 => 1,
                _ => 2,
            };
            let db = match digit_len {
                0..=4 => 0,
                5..=7 => 1,
                _ => 2,
            };
            groups.entry((hb, db)).or_default().push(row.clone());
        }
        let mut groups: Vec<_> = groups
            .into_values()
            .map(|mut group| {
                group.sort_by_key(|row| review_seed(row["id"].as_str().unwrap()));
                group.into_iter()
            })
            .collect();
        let mut count = 0;
        'sample: loop {
            let mut progressed = false;
            for group in &mut groups {
                if let Some(row) = group.next() {
                    selected.push(row);
                    count += 1;
                    progressed = true;
                    if count == 15 {
                        break 'sample;
                    }
                }
            }
            assert!(progressed, "{book} 不足以抽取 15 条");
        }
    }
    assert_eq!(selected.len(), 30);

    let mut txt = String::from(
        "golden_wm 人工抽检（种子 20261220；dense/tech 各15；homo/digit_len 分桶；待人工勾选）\n",
    );
    let mut md = String::from(
        "# golden_wm 人工抽检\n\n固定种子 20261220；dense/tech 各 15 条。勾选后需同步移入 confirmed。\n\n| 编号 | 原 id | 书 | 行 | homo | digit_len | exotic | 目标 | 上下文 | 判定 | 理由 |\n|---|---|---|---:|---:|---:|---:|---|---|---|---|\n",
    );
    for (i, row) in selected.iter().enumerate() {
        let line = row["line_text"].as_str().unwrap();
        let chars: Vec<char> = line.chars().collect();
        let s = row["span"][0].as_u64().unwrap() as usize;
        let e = row["span"][1].as_u64().unwrap() as usize;
        let before: String = chars[s.saturating_sub(20)..s].iter().collect();
        let target: String = chars[s..e].iter().collect();
        let after: String = chars[e..chars.len().min(e + 20)].iter().collect();
        let book = row["source_book"].as_str().unwrap();
        let source_line = row["source_line"].as_u64().unwrap();
        let id = row["id"].as_str().unwrap();
        let homo = row["homo"].as_u64().unwrap();
        let digit_len = row["digit_len"].as_u64().unwrap();
        let exotic = row["exotic"].as_u64().unwrap();
        writeln!(
            txt,
            "\n[WM-{:03}] {id} {book} L{source_line} homo={homo} digit_len={digit_len} exotic={exotic}",
            i + 1
        )
        .unwrap();
        writeln!(txt, "  原文: {before}【{target}】{after}").unwrap();
        writeln!(txt, "  目标: {target}").unwrap();
        txt.push_str("  判定: □真水印  □误标  理由:______\n");
        writeln!(
            md,
            "| WM-{:03} | {} | {} | {} | {} | {} | {} | {} | {}【{}】{} | □真 □误 |  |",
            i + 1,
            id,
            book,
            source_line,
            homo,
            digit_len,
            exotic,
            target.replace('|', "\\|"),
            before.replace('|', "\\|"),
            target.replace('|', "\\|"),
            after.replace('|', "\\|")
        )
        .unwrap();
    }
    let txt_path = format!(
        "{}/../../tools/golden_sample_review.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let md_path = format!(
        "{}/../../tools/golden_sample_review.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::write(&txt_path, txt).expect("write review txt");
    std::fs::write(&md_path, md).expect("write review md");
    println!("review samples=30 written: {txt_path} + {md_path}");
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {path} 失败: {e}"))
}

fn out_path(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn write_jsonl(path: &str, rows: &[Value]) {
    let mut text = String::new();
    for row in rows {
        text.push_str(&serde_json::to_string(row).expect("json"));
        text.push('\n');
    }
    std::fs::write(path, text).expect("write jsonl");
}

fn tables(assets: &Assets) -> BmpTables {
    BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables")
}

#[test]
fn report_context_location() {
    let line = "靈尹笼伊器丝{$_韭死久扒";
    let ctx = "靈尹笼伊器丝⟦…⟧韭死久扒";
    assert_eq!(locate(line, "{$_", ctx), Some((6, 9)));
    assert_eq!(locate("前文后文", "不存在", "前文⟦…⟧后文"), None);
    assert_eq!(
        locate("前文甲乙后文", "不存在", "前文⟦…⟧后文"),
        Some((2, 4))
    );
    assert_eq!(locate("前文甲乙后文", "甲", "无标记"), Some((2, 3)));
    let report = read("/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt");
    let ent = parse_report(&report)
        .into_iter()
        .find(|e| e.line == 7542)
        .expect("fp0041 report entry");
    assert_eq!(ent.ctx, ctx);
    assert_eq!(locate(line, &ent.deleted, &ent.ctx), Some((6, 9)));
}

#[test]
#[ignore = "金标准生成：手动运行"]
fn gen_golden() {
    let assets = load_assets().expect("assets");
    let tables = tables(&assets);
    let mut rows = Vec::new();
    let mut id = 0;
    let mut totals = Stats::default();
    for (book_path, book_name, rep_path) in [
        (
            "/workspace/corpus/dense_xianjian.txt",
            "dense_xianjian",
            "/workspace/data/仙剑少女也能养出个女魔尊完本.clean.report.txt",
        ),
        (
            "/workspace/corpus/tech_fanpai.txt",
            "tech_fanpai",
            "/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt",
        ),
    ] {
        let (mut book_rows, st) = gen_wm(
            &read(book_path),
            book_name,
            &read(rep_path),
            &tables,
            &assets.whitelist.entries,
            &mut id,
        );
        println!("[wm] {book_name}: total={} located={} kept={} | eff_len={} cutoff={} gate1_fp={} homo={} no_signal={} duplicate={}",
            st.total, st.located, st.kept, st.eff_len, st.cutoff, st.gate1_fp, st.homo, st.signal, st.duplicate);
        totals.total += st.total;
        totals.located += st.located;
        totals.eff_len += st.eff_len;
        totals.cutoff += st.cutoff;
        totals.gate1_fp += st.gate1_fp;
        totals.homo += st.homo;
        totals.signal += st.signal;
        totals.duplicate += st.duplicate;
        totals.kept += st.kept;
        rows.append(&mut book_rows);
    }

    // S2 人工纠错：即使旧 report 的数字流字段与当前解码不一致，人工确真结论优先；
    // 该例外必须在 fixture_corrections.md 留痕，不能反向修改筛选条件。
    let correction_line = read("/workspace/corpus/tech_fanpai.txt")
        .lines()
        .nth(7541)
        .unwrap()
        .to_string();
    if !rows.iter().any(|r| {
        r["source_book"] == "tech_fanpai" && r["source_line"] == 7542 && r["span"] == json!([1, 13])
    }) {
        let chars = Shadow::build(&correction_line, &tables).chars;
        rows.push(wm_row(
            &mut id,
            &correction_line,
            1,
            13,
            "tech_fanpai",
            7542,
            &chars,
            "人工确真纠错（原 fp0041；见 tools/fixture_corrections.md）",
        ));
    }
    write_jsonl(&out_path("golden_wm.jsonl"), &rows);
    write_jsonl(&out_path("golden_wm_pending.jsonl"), &rows);
    write_jsonl(&out_path("golden_wm_confirmed.jsonl"), &[]);
    write_sample_review(&rows);
    println!(
        "=== golden_wm: total={} located={} kept={} + correction => {} ===",
        totals.total,
        totals.located,
        totals.kept,
        rows.len()
    );
    println!(
        "淘汰: eff_len={} cutoff={} gate1_fp={} homo={} no_signal={} duplicate={}",
        totals.eff_len,
        totals.cutoff,
        totals.gate1_fp,
        totals.homo,
        totals.signal,
        totals.duplicate
    );
    println!(
        "written: {} (pending={} confirmed=0)",
        out_path("golden_wm.jsonl"),
        rows.len()
    );
}

#[test]
#[ignore = "金标准生成：手动运行"]
fn gen_golden_fp() {
    let assets = load_assets().expect("assets");
    let tables = tables(&assets);
    let mut id = 0;
    let (mut rows, located, report_kept) = gen_fp_report(
        &read("/workspace/corpus/tech_fanpai.txt"),
        "tech_fanpai",
        &read("/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt"),
        &tables,
        &assets,
        &mut id,
    );
    let report_rows = rows.len();
    for (index, &(pat, text)) in SYNTHETIC.iter().enumerate() {
        let end = text.chars().count();
        rows.push(fp_row(
            &mut id,
            text,
            0,
            end,
            "synthetic",
            index + 1,
            "synthetic",
            pat,
            &tables,
            &assets,
        ));
    }
    let synthetic_count = rows.len() - report_rows;

    let mut matrix = BTreeMap::new();
    let mut unrejected = Vec::new();
    for row in &rows {
        *matrix
            .entry((
                row["layer"].as_str().unwrap().to_string(),
                row["pattern"].as_str().unwrap().to_string(),
            ))
            .or_insert(0usize) += 1;
        if row["reject_by"] == "UNREJECTED" {
            unrejected.push((row["id"].clone(), row["line_text"].clone()));
        }
    }
    println!("=== golden_fp: report located={located} kept={report_kept}; synthetic={synthetic_count}; total={} ===", rows.len());
    println!("layer | pattern | count");
    for ((lay, pat), count) in &matrix {
        println!("{lay} | {pat} | {count}");
    }
    println!("UNREJECTED={}: {:?}", unrejected.len(), unrejected);

    let wm_text =
        std::fs::read_to_string(out_path("golden_wm.jsonl")).expect("generate golden_wm first");
    let wm: HashSet<(String, usize, usize, usize)> = wm_text
        .lines()
        .map(|line| {
            let v: Value = serde_json::from_str(line).expect("wm row");
            (
                v["source_book"].as_str().unwrap().to_string(),
                v["source_line"].as_u64().unwrap() as usize,
                v["span"][0].as_u64().unwrap() as usize,
                v["span"][1].as_u64().unwrap() as usize,
            )
        })
        .collect();
    let intersections: Vec<Value> = rows
        .iter()
        .filter(|row| {
            wm.contains(&(
                row["source_book"].as_str().unwrap().to_string(),
                row["source_line"].as_u64().unwrap() as usize,
                row["span"][0].as_u64().unwrap() as usize,
                row["span"][1].as_u64().unwrap() as usize,
            ))
        })
        .cloned()
        .collect();
    println!("golden_wm ∩ golden_fp = {}", intersections.len());
    if !intersections.is_empty() {
        println!("交叉污染（全部）: {intersections:#?}");
        panic!("交叉污染必须暂停等待人工裁决");
    }

    write_jsonl(&out_path("golden_fp.jsonl"), &rows);
    println!("written: {}", out_path("golden_fp.jsonl"));
}
