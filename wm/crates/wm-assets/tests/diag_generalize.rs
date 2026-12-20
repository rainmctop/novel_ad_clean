//! 只读诊断：导出某本书全部 final 的信号与解码，供泛化评审与白名单缺口统计。
//!
//! 不修改任何判定逻辑；输出 TSV 到 stdout：
//! `book<TAB>line<TAB>tier<TAB>homo<TAB>digit<TAB>exotic<TAB>wl<TAB>decode<TAB>text`
//!
//! ```text
//! BOOK=/workspace/corpus/anchor_zhengpai.txt cargo test -p wm-assets --release \
//!   --test diag_generalize -- --ignored --nocapture
//! ```

use std::collections::HashSet;

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Shadow};
use wm_core::corpus::Corpus;
use wm_core::engine::score::{review, ScoreEngine};
use wm_core::engine::LineCtx;

fn hamming_le1(a: &str, b: &str) -> bool {
    a.chars().count() == b.chars().count()
        && a.chars().zip(b.chars()).filter(|(x, y)| x != y).count() <= 1
}

#[test]
#[ignore]
fn dump_finals() {
    let book = std::env::var("BOOK").expect("设置 BOOK");
    let short = std::path::Path::new(&book)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("book")
        .to_string();
    let assets = load_assets().expect("assets");
    let wl: HashSet<String> = assets.whitelist.entries.clone();
    let engine = ScoreEngine {
        whitelist: wl.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let raw = std::fs::read(&book).expect("book");
    let cfg = Config::default();
    let corpus = Corpus::prepare(&raw, &assets, &cfg).expect("corpus");
    let tables = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp)
        .expect("tables");
    let shadow = &corpus.shadow;
    let lines = &corpus.lines;
    for l in 0..lines.len() {
        let s = lines.starts[l] as usize;
        let mut ce = lines.starts[l + 1] as usize;
        if ce > s && shadow.chars[ce - 1].orig == '\n' {
            ce -= 1;
        }
        if ce > s && shadow.chars[ce - 1].orig == '\r' {
            ce -= 1;
        }
        let chars = &shadow.chars[s..ce];
        let bs = lines.byte_starts[l] as usize;
        let be = if ce < shadow.chars.len() {
            shadow.chars[ce].byte as usize
        } else {
            corpus.text.len()
        };
        let out = engine.score_line(&LineCtx {
            no: l as u32,
            text: &corpus.text[bs..be],
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        });
        if out.gate_decisions.is_empty() {
            continue;
        }
        for d in &out.gate_decisions {
            let (ds, de) = (d.span.start as usize, d.span.end as usize);
            if ds >= de {
                continue;
            }
            let sig = review::analyze_span(chars, ds, de);
            let wl_kind = if wl.contains(&sig.digits) {
                "Exact"
            } else if wl.iter().any(|w| review::whitelist_match(&sig.digits, w)) {
                "Subseq"
            } else if wl.iter().any(|w| hamming_le1(&sig.digits, w)) {
                "Repair"
            } else {
                "None"
            };
            let text: String = chars[ds..de].iter().map(|c| c.orig).collect();
            let before: String = chars[ds.saturating_sub(30)..ds]
                .iter()
                .map(|c| c.orig)
                .collect();
            let after: String = chars[de..(de + 30).min(chars.len())]
                .iter()
                .map(|c| c.orig)
                .collect();
            println!(
                "{short}\t{}\t{:?}\t{}\t{}\t{}\t{wl_kind}\t{}\t{}\t{}\t{}",
                l + 1,
                d.tier,
                sig.cjk_homo,
                sig.digit_len,
                sig.exotic,
                sig.digits,
                text,
                before,
                after
            );
        }
    }
    let _ = Shadow::build("", &tables);
    let _ = Class::NONE;
}
