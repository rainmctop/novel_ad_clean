//! P2.9 · S4 归因诊断（**只读，不改任何闸门**）。
//!
//! ```text
//! cargo test -p wm-assets --release --test attribution -- --ignored --nocapture
//! ```
//!
//! 对 `golden_wm.jsonl` 每条目标计算与 `final_spans` 的最佳 IoU（阈值 0.8），
//! 未召回者按 B1/B2a/B2b/B2c/B5 分桶，并输出表A（拦截来源）与表B（TierC 子条件）。
//! 全部判定直接调用 `wm-core`，不在 Python 另建口径。

use std::collections::{BTreeMap, HashSet};

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::Shadow;
use wm_core::corpus::Corpus;
use wm_core::engine::score::{review, ScoreEngine, ScoreOut};
use wm_core::engine::LineCtx;

const IOU_TH: f32 = 0.8;

struct Wm {
    id: String,
    line_text: String,
    s: u32,
    e: u32,
    book: String,
    line: usize,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let hex: String = it.by_ref().take(4).collect();
                if let Ok(v) = u32::from_str_radix(&hex, 16) {
                    if let Some(ch) = char::from_u32(v) {
                        out.push(ch);
                    }
                }
            }
            Some(other) => out.push(other),
            None => break,
        }
    }
    out
}

/// 从一行 JSONL 中取字符串字段。
fn field_str(line: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat)? + pat.len();
    let mut out = String::new();
    let mut esc = false;
    for c in line[start..].chars() {
        if esc {
            out.push('\\');
            out.push(c);
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '"' => return Some(unescape(&out)),
            other => out.push(other),
        }
    }
    None
}

fn field_usize(line: &str, key: &str) -> Option<usize> {
    let pat = format!("\"{key}\": ");
    let start = line.find(&pat)? + pat.len();
    let digits: String = line[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn field_span(line: &str) -> Option<(u32, u32)> {
    let pat = "\"span\": [";
    let start = line.find(pat)? + pat.len();
    let body: String = line[start..].chars().take_while(|&c| c != ']').collect();
    let mut it = body.split(',');
    let s = it.next()?.trim().parse().ok()?;
    let e = it.next()?.trim().parse().ok()?;
    Some((s, e))
}

fn load_wm(path: &str) -> Vec<Wm> {
    let text = std::fs::read_to_string(path).expect("读取 golden_wm");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (s, e) = field_span(l).expect("span");
            Wm {
                id: field_str(l, "id").expect("id"),
                line_text: field_str(l, "line_text").expect("line_text"),
                s,
                e,
                book: field_str(l, "source_book").expect("source_book"),
                line: field_usize(l, "source_line").expect("source_line"),
            }
        })
        .collect()
}

fn iou(a: (u32, u32), b: (u32, u32)) -> f32 {
    let lo = a.0.max(b.0);
    let hi = a.1.min(b.1);
    let inter = hi.saturating_sub(lo) as f32;
    let union = (a.1 - a.0) as f32 + (b.1 - b.0) as f32 - inter;
    if union > 0.0 {
        inter / union
    } else {
        0.0
    }
}

fn overlaps(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 < b.1 && a.1 > b.0
}

fn scan_line(engine: &ScoreEngine, text: &str, chars: &[wm_core::corpus::shadow::Sch]) -> ScoreOut {
    engine.score_line(&LineCtx {
        no: 0,
        text,
        chars,
        byte_base: 0,
        sig: wm_core::corpus::shadow::Class::NONE,
    })
}

#[test]
#[ignore = "S4 归因报告：手动运行"]
fn s4_attribution() {
    let assets = load_assets().expect("assets");
    let wl: HashSet<String> = assets.whitelist.entries.clone();
    let engine = ScoreEngine {
        whitelist: wl.clone(),
        ..Default::default()
    };
    let wm = load_wm(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/golden_wm.jsonl"
    ));

    let mut books: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, path) in [
        ("dense_xianjian", "/workspace/corpus/dense_xianjian.txt"),
        ("tech_fanpai", "/workspace/corpus/tech_fanpai.txt"),
    ] {
        let raw = std::fs::read(path).expect("book");
        let cfg = Config::default();
        let corpus = Corpus::prepare(&raw, &assets, &cfg).expect("corpus");
        let lines: Vec<String> = corpus.text.split('\n').map(|s| s.to_string()).collect();
        books.insert(name.to_string(), lines);
    }
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");

    let mut buckets: BTreeMap<&str, usize> = BTreeMap::new();
    let mut hits = 0usize;
    let mut b5_rows: Vec<String> = Vec::new();
    let mut gate_a: BTreeMap<String, usize> = BTreeMap::new();
    let mut tier_b: BTreeMap<&str, usize> = BTreeMap::new();
    let mut samples: BTreeMap<&str, Vec<String>> = BTreeMap::new();

    for rec in &wm {
        let lines = books.get(&rec.book).expect("book entry");
        let Some(line_text) = lines.get(rec.line.saturating_sub(1)) else {
            continue;
        };
        let shadow = Shadow::build(line_text, &tables);
        let out = scan_line(&engine, line_text, &shadow.chars);
        let target = (rec.s, rec.e);
        let best = out
            .final_spans
            .iter()
            .map(|f| iou(target, (f.start, f.end)))
            .fold(0.0f32, f32::max);
        if best >= IOU_TH {
            hits += 1;
            continue;
        }

        // 候选层面归因：B5 以**最终判定区间**的 IoU 为准（与输出同口径）。
        let cands: Vec<(u32, u32)> = out
            .raw_candidates
            .iter()
            .map(|c| (c.start, c.end))
            .collect();
        let best_dec_iou = out
            .gate_decisions
            .iter()
            .map(|d| iou(target, (d.span.start, d.span.end)))
            .fold(0.0f32, f32::max);
        let bucket = if best_dec_iou >= IOU_TH {
            "B5"
        } else if !cands.iter().any(|&c| overlaps(target, c)) {
            "B1"
        } else if cands.iter().any(|&c| c.0 <= target.0 && c.1 >= target.1) {
            "B2a"
        } else if cands.iter().any(|&c| c.0 >= target.0 && c.1 <= target.1)
            || cands
                .iter()
                .filter(|&&c| overlaps(target, c))
                .map(|&c| (c.0, c.1))
                .fold((u32::MAX, 0u32), |acc, c| (acc.0.min(c.0), acc.1.max(c.1)))
                .pipe_covers(target)
        {
            "B2b"
        } else {
            "B2c"
        };
        *buckets.entry(bucket).or_insert(0) += 1;
        samples.entry(bucket).or_default().push(format!(
            "{} {}:{} [{},{}] {:?}",
            rec.id,
            rec.book,
            rec.line,
            rec.s,
            rec.e,
            rec.line_text
                .chars()
                .skip(rec.s as usize)
                .take((rec.e - rec.s) as usize)
                .collect::<String>()
        ));

        if bucket == "B5" {
            // 直接读取引擎的候选级最终判定（零推断）。
            let Some(dec) = out.gate_decisions.iter().max_by(|a, b| {
                iou(target, (a.span.start, a.span.end))
                    .total_cmp(&iou(target, (b.span.start, b.span.end)))
            }) else {
                *buckets.entry("B5-无判定记录").or_insert(0) += 1;
                continue;
            };
            let dspan = (dec.span.start, dec.span.end);
            let sig = review::analyze_span(&shadow.chars, dspan.0 as usize, dspan.1 as usize);
            let tier = match dec.reason {
                Some(r) => format!("{r:?}"),
                None => match dec.tier {
                    wm_core::report::Tier::C => "TierC".to_string(),
                    other => format!("{other:?}(未产出)"),
                },
            };
            *gate_a.entry(tier.clone()).or_insert(0) += 1;
            if tier == "TierC" {
                let mut why: Vec<&str> = Vec::new();
                if sig.cjk_homo < 4 {
                    why.push("homo<4");
                }
                if sig.eff_len < 8 {
                    why.push("eff_len<8");
                }
                if sig.strong_ratio < 0.5 {
                    why.push("strong_ratio<0.5");
                }
                let key = if why.is_empty() {
                    "未命中已知子条件"
                } else {
                    why[0]
                };
                *tier_b.entry(key).or_insert(0) += 1;
                b5_rows.push(format!(
                    "{} {}:{} final=[{},{}] homo={} digit_len={} exotic={} brand={} eff_len={} strong_ratio={:.3} tier={tier} why={why:?}",
                    rec.id,
                    rec.book,
                    rec.line,
                    dspan.0,
                    dspan.1,
                    sig.cjk_homo,
                    sig.digit_len,
                    sig.exotic,
                    sig.brand,
                    sig.eff_len,
                    sig.strong_ratio
                ));
            } else {
                b5_rows.push(format!(
                    "{} {}:{} final=[{},{}] homo={} eff_len={} strong_ratio={:.3} tier={tier}",
                    rec.id,
                    rec.book,
                    rec.line,
                    dspan.0,
                    dspan.1,
                    sig.cjk_homo,
                    sig.eff_len,
                    sig.strong_ratio
                ));
            }
        }
    }

    let total = wm.len();
    println!("=== S4 五桶分解（golden_wm 共 {total} 条，IoU≥{IOU_TH} 记命中）===");
    println!(
        "命中         {hits}  召回 {:.2}%",
        100.0 * hits as f64 / total as f64
    );
    for b in ["B1", "B2a", "B2b", "B2c", "B5"] {
        println!(
            "{b:<4}         {}  占比 {:.2}%",
            buckets.get(b).copied().unwrap_or(0),
            100.0 * buckets.get(b).copied().unwrap_or(0) as f64 / total as f64
        );
    }
    print!("未分桶       {}", total - hits);
    for v in buckets.values() {
        print!(" minus {v}");
    }
    println!();

    if !gate_a.is_empty() {
        println!("\n=== 表A · B5 拦截来源 ===");
        for (k, v) in &gate_a {
            println!("{k:<22} {v}");
        }
    }
    if !tier_b.is_empty() {
        println!("\n=== 表B · TierC 子条件（按首条未满足项）===");
        for (k, v) in &tier_b {
            println!("{k:<28} {v}");
        }
    }
    if !b5_rows.is_empty() {
        println!("\n=== B5 明细（前 60 条）===");
        for r in b5_rows.iter().take(60) {
            println!("{r}");
        }
    }
    println!("\n=== 未召回样本（各桶前 5 条）===");
    for (b, v) in &samples {
        println!("[{b}]");
        for s in v.iter().take(5) {
            println!("    {s}");
        }
    }
}

/// 便捷：判断区间并集是否覆盖目标（B2b 分裂判据）。
trait PipeCovers {
    fn pipe_covers(self, target: (u32, u32)) -> bool;
}

impl PipeCovers for (u32, u32) {
    fn pipe_covers(self, target: (u32, u32)) -> bool {
        self.0 <= target.0 && self.1 >= target.1
    }
}
