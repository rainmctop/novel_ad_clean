//! fixture 硬门禁：clean/FP blocking；WM confirmed blocking、pending report-only。

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;

use serde_json::Value;
use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Sch, Shadow};
use wm_core::corpus::Corpus;
use wm_core::engine::score::{review, ScoreEngine, ScoreOut};
use wm_core::engine::LineCtx;
use wm_core::report::{Span, Tier};

struct Scan {
    candidates: usize,
    final_spans: usize,
    suspects: usize,
}

fn scan(text: &str) -> Scan {
    let assets = load_assets().expect("load assets");
    let cfg = Config::default();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare corpus");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        ..Default::default()
    };
    let lines = &corpus.lines;
    let mut candidates = 0usize;
    let mut final_spans = 0usize;
    let mut suspects = 0usize;
    for l in 0..lines.len() {
        let s = lines.starts[l] as usize;
        let mut e = lines.starts[l + 1] as usize;
        if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
            e -= 1;
        }
        if e > s && corpus.shadow.chars[e - 1].orig == '\r' {
            e -= 1;
        }
        let chars = &corpus.shadow.chars[s..e];
        let t: String = chars.iter().map(|c| c.orig).collect();
        let ctx = LineCtx {
            no: l as u32,
            text: &t,
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        };
        let out = engine.score_line(&ctx);
        candidates += out.candidates.len();
        final_spans += out.final_spans.len();
        suspects += usize::from(out.suspect);
    }
    Scan {
        candidates,
        final_spans,
        suspects,
    }
}

fn fixture(name: &str) -> String {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("读取 {path} 失败: {e}"))
}

#[derive(Clone, Debug)]
struct Golden {
    id: String,
    line_text: String,
    span: (usize, usize),
    source_book: String,
    source_line: usize,
}

fn golden(name: &str) -> Vec<Golden> {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        if name == "golden_wm_confirmed.jsonl" {
            return Vec::new();
        }
        panic!("读取 {path} 失败");
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let v: Value = serde_json::from_str(line).expect("golden jsonl");
            Golden {
                id: v["id"].as_str().unwrap().to_string(),
                line_text: v["line_text"].as_str().unwrap().to_string(),
                span: (
                    v["span"][0].as_u64().unwrap() as usize,
                    v["span"][1].as_u64().unwrap() as usize,
                ),
                source_book: v["source_book"].as_str().unwrap().to_string(),
                source_line: v["source_line"].as_u64().unwrap() as usize,
            }
        })
        .collect()
}

struct GoldenRun {
    fixture: Golden,
    chars: Vec<Sch>,
    out: ScoreOut,
}

fn run_golden(fixtures: Vec<Golden>) -> Vec<GoldenRun> {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        ..Default::default()
    };
    fixtures
        .into_iter()
        .map(|fixture| {
            let chars = Shadow::build(&fixture.line_text, &tables).chars;
            let out = engine.score_line(&LineCtx {
                no: fixture.source_line as u32,
                text: &fixture.line_text,
                chars: &chars,
                byte_base: 0,
                sig: Class::NONE,
            });
            GoldenRun {
                fixture,
                chars,
                out,
            }
        })
        .collect()
}

fn iou(a: (usize, usize), b: (usize, usize)) -> f64 {
    let inter = a.1.min(b.1).saturating_sub(a.0.max(b.0));
    let union = (a.1 - a.0) + (b.1 - b.0) - inter;
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

fn span_pair(s: &Span) -> (usize, usize) {
    (s.start as usize, s.end as usize)
}

fn recalled(run: &GoldenRun) -> bool {
    run.out
        .final_spans
        .iter()
        .any(|s| iou(run.fixture.span, span_pair(s)) >= 0.8)
}

fn print_recall(name: &str, runs: &[GoldenRun]) {
    let mut per_book = BTreeMap::new();
    for run in runs {
        let st = per_book
            .entry(run.fixture.source_book.clone())
            .or_insert((0usize, 0usize));
        st.0 += 1;
        st.1 += usize::from(recalled(run));
    }
    for (book, (total, hit)) in &per_book {
        eprintln!(
            "{name} book={book} total={total} recalled={hit} recall={:.2}%",
            100.0 * *hit as f64 / *total as f64
        );
    }
    let total = runs.len();
    let hit = runs.iter().filter(|r| recalled(r)).count();
    eprintln!(
        "{name} total={total} recalled={hit} recall={:.2}%",
        100.0 * hit as f64 / total.max(1) as f64
    );
}

#[test]
fn clean_sample_zero_candidates() {
    let r = scan(&fixture("clean_sample.txt"));
    assert_eq!(r.candidates, 0, "干净正文候选必须为 0");
    assert_eq!(
        r.final_spans, 0,
        "干净正文 final_spans 必须为 0（一票否决）"
    );
}

#[test]
fn fp_fixtures_zero_candidates() {
    for name in [
        "fp_ascii.txt",
        "fp_date.txt",
        "fp_unit.txt",
        "fp_formula.txt",
        "fp_japanese.txt",
        "fp_author.txt",
        "fp_emoticon.txt",
        "fp_prose.txt",
        "fp_url.txt",
        "fp_roman_label.txt",
    ] {
        let r = scan(&fixture(name));
        assert_eq!(r.final_spans, 0, "FP fixture {name} final_spans 必须为 0");
    }
}

#[test]
fn golden_fp_zero_final_spans() {
    let runs = run_golden(golden("golden_fp.jsonl"));
    assert!(!runs.is_empty(), "golden_fp 不得为空");
    let failures: Vec<String> = runs
        .iter()
        .filter(|r| !r.out.final_spans.is_empty())
        .map(|r| {
            let path = format!(
                "{}/../../tests/fixtures/golden_fp.jsonl",
                env!("CARGO_MANIFEST_DIR")
            );
            let raw = std::fs::read_to_string(path).expect("golden_fp");
            let v: Value = serde_json::from_str(
                raw.lines()
                    .find(|line| line.contains(&format!("\"id\":\"{}\"", r.fixture.id)))
                    .unwrap(),
            )
            .unwrap();
            format!(
                "{} layer={} pattern={} reject_by={} source={}:{} span={:?} final={:?}",
                r.fixture.id,
                v["layer"].as_str().unwrap(),
                v["pattern"].as_str().unwrap(),
                v["reject_by"].as_str().unwrap(),
                r.fixture.source_book,
                r.fixture.source_line,
                r.fixture.span,
                r.out.final_spans
            )
        })
        .collect();
    assert!(
        failures.is_empty(),
        "golden_fp 必须全部 final=0；失败 {} 条：\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn golden_fp_pattern_coverage() {
    let text = fixture("golden_fp.jsonl");
    let mut patterns = BTreeMap::new();
    let mut layers = BTreeSet::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        *patterns
            .entry(v["pattern"].as_str().unwrap().to_string())
            .or_insert(0usize) += 1;
        layers.insert(v["layer"].as_str().unwrap().to_string());
        total += 1;
    }
    for (pattern, count) in &patterns {
        eprintln!("FP coverage pattern={pattern} count={count}");
    }
    assert!(total >= 75, "golden_fp 总数 {total}<75");
    for pattern in [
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
    ] {
        assert!(
            patterns.get(pattern).copied().unwrap_or(0) >= 3,
            "模式 {pattern} 不足 3 条"
        );
    }
    assert_eq!(
        layers,
        BTreeSet::from(["N1".to_string(), "N2".to_string(), "N3".to_string()])
    );
}

#[test]
fn golden_wm_confirmed_recall_blocking() {
    let runs = run_golden(golden("golden_wm_confirmed.jsonl"));
    let pending = golden("golden_wm_pending.jsonl").len();
    eprintln!("confirmed={} pending={pending}", runs.len());
    if runs.is_empty() {
        eprintln!("警示：confirmed=0，95% blocking 门禁尚未生效");
        return;
    }
    print_recall("confirmed", &runs);
    let hit = runs.iter().filter(|r| recalled(r)).count();
    assert!(
        hit as f64 / runs.len() as f64 >= 0.95,
        "confirmed 召回 {hit}/{}<95%",
        runs.len()
    );
}

#[test]
fn golden_wm_pending_recall_report_only() {
    let runs = run_golden(golden("golden_wm_pending.jsonl"));
    print_recall("pending(report-only)", &runs);
}

#[test]
fn golden_no_cross_contamination() {
    let wm = golden("golden_wm.jsonl");
    let fp = golden("golden_fp.jsonl");
    let fp_keys: HashSet<_> = fp
        .iter()
        .map(|f| (&f.source_book, f.source_line, f.span))
        .collect();
    let both: Vec<_> = wm
        .iter()
        .filter(|f| fp_keys.contains(&(&f.source_book, f.source_line, f.span)))
        .collect();
    assert!(
        both.is_empty(),
        "golden_wm ∩ golden_fp = {}：{:?}",
        both.len(),
        both
    );
}

#[test]
#[ignore = "五桶诊断：手动运行并写 tools/golden_wm_diagnostics.txt"]
fn golden_wm_five_bucket_diagnostics() {
    let assets = load_assets().expect("assets");
    let runs = run_golden(golden("golden_wm_pending.jsonl"));
    let mut buckets: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for run in runs.iter().filter(|r| !recalled(r)) {
        let target = run.fixture.span;
        let raw: Vec<(usize, usize)> = run.out.raw_candidates.iter().map(span_pair).collect();
        let candidates: Vec<(usize, usize)> = run.out.candidates.iter().map(span_pair).collect();
        let best_raw = raw
            .iter()
            .copied()
            .max_by(|a, b| iou(target, *a).total_cmp(&iou(target, *b)));
        let b5 = candidates.iter().any(|&c| iou(target, c) >= 0.8)
            || best_raw.is_some_and(|c| {
                iou(target, c) >= 0.8
                    && run
                        .out
                        .protected
                        .iter()
                        .any(|p| (p.start as usize) < c.1 && (p.end as usize) > c.0)
            });
        let inter: Vec<_> = raw
            .iter()
            .copied()
            .filter(|c| c.0 < target.1 && c.1 > target.0)
            .collect();
        // 多段裁剪到目标后的并集完整覆盖目标，且至少两段实际推进覆盖。
        let mut pieces: Vec<_> = inter
            .iter()
            .map(|c| (c.0.max(target.0), c.1.min(target.1)))
            .collect();
        pieces.sort_unstable();
        let mut covered = target.0;
        let mut used = 0usize;
        for (s, e) in pieces {
            if e <= covered {
                continue;
            }
            if s > covered {
                break;
            }
            covered = e;
            used += 1;
            if covered >= target.1 {
                break;
            }
        }
        let multi_piece_cover = used >= 2 && covered >= target.1;
        let bucket = if b5 {
            "B5"
        } else if inter.is_empty() {
            "B1"
        } else if inter
            .iter()
            .any(|c| c.0 <= target.0 && c.1 >= target.1 && (c.1 - c.0) > (target.1 - target.0))
        {
            "B2a"
        } else if multi_piece_cover || inter.iter().any(|c| c.0 >= target.0 && c.1 <= target.1) {
            "B2b"
        } else {
            "B2c"
        };
        let mut detail = format!(
            "{} {}:{} target={:?} bucket={} raw={:?} candidates={:?} final={:?} protected={:?} rejects={:?}",
            run.fixture.id, run.fixture.source_book, run.fixture.source_line, target, bucket,
            raw, candidates, run.out.final_spans, run.out.protected, run.out.rejects
        );
        if bucket == "B5" {
            let c = candidates
                .into_iter()
                .find(|&c| iou(target, c) >= 0.8)
                .or(best_raw)
                .unwrap();
            let sig = review::analyze_span(&run.chars, c.0, c.1);
            let strong = run.chars[c.0..c.1]
                .iter()
                .filter(|s| wm_core::engine::score::is_strong(s))
                .count();
            let brand = run.chars[c.0..c.1]
                .iter()
                .any(|s| s.cls.contains(Class::BRAND));
            let (tier, _) = review::gate(&run.chars, c.0, c.1, &assets.whitelist.entries);
            let reasons: BTreeSet<String> = run
                .out
                .protected
                .iter()
                .filter(|p| (p.start as usize) < c.1 && (p.end as usize) > c.0)
                .map(|p| format!("{:?}", p.reason))
                .collect();
            write!(detail, " | gate1_reason={reasons:?} tier={tier:?} homo={} digit_len={} exotic={} strong_ratio={:.4} brand_anchor={brand}",
                sig.cjk_homo, sig.digit_len, sig.exotic, strong as f64 / (c.1 - c.0).max(1) as f64).unwrap();
            if tier == Tier::A {
                detail.push_str(" | note=TierA 当前 score_line 未纳入 final");
            }
        }
        buckets.entry(bucket).or_default().push(detail);
    }
    let mut output = String::from("golden_wm 五桶诊断；B5→B1→B2a→B2b→B2c；仅诊断不改闸门。\n");
    print_recall("five-bucket", &runs);
    let total = runs.len();
    let hit = runs.iter().filter(|r| recalled(r)).count();
    writeln!(
        output,
        "total={total} recalled={hit} unrecalled={} recall={:.2}%",
        total - hit,
        100.0 * hit as f64 / total.max(1) as f64
    )
    .unwrap();
    for bucket in ["B1", "B2a", "B2b", "B2c", "B5"] {
        let rows = buckets.get(bucket).cloned().unwrap_or_default();
        writeln!(
            output,
            "\n[{bucket}] count={} samples={}",
            rows.len(),
            rows.len().min(10)
        )
        .unwrap();
        for row in rows.iter().take(10) {
            writeln!(output, "{row}").unwrap();
        }
    }
    // B5 全量逐条附加在样本之后，满足逐条 gate 诊断。
    output.push_str("\n[B5 全量]\n");
    for row in buckets.get("B5").into_iter().flatten() {
        writeln!(output, "{row}").unwrap();
    }
    let path = format!(
        "{}/../../tools/golden_wm_diagnostics.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::write(&path, output).expect("write diagnostics");
    println!("written: {path}");
}

#[test]
fn wm_anchor_positive() {
    let r = scan(&fixture("wm_anchor.txt"));
    assert!(r.candidates > 0, "水印裸锚点片段应产出候选");
}

#[test]
fn wm_dense_positive() {
    let r = scan(&fixture("wm_dense.txt"));
    assert!(
        r.final_spans > 0 || r.suspects > 0,
        "密集水印片段应有嫌疑行或 final_spans"
    );
}

#[test]
fn wm_mixed_ascii_positive() {
    let r = scan(&fixture("wm_mixed_ascii.txt"));
    assert!(
        r.final_spans > 0 || r.suspects > 0,
        "混编水印片段应有 final_spans 或嫌疑行"
    );
}

#[test]
fn empty_line_no_panic() {
    let r = scan("少年远行。\n\n");
    assert_eq!(r.final_spans, 0);
}
