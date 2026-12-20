//! P5.9 S4：新书五桶归因（数据源 = report **目标**，非 golden_wm）。
//!
//! 口径：`RECALL_SPEC.md` 冻结（eff_len≥8 且全书唯一定位的 report 条目）。
//! 目标 TSV 由 `tools/archive/recall_audit.py --out` 生成（`行号<TAB>原文<TAB>起<TAB>止`，码点）。
//!
//! 运行：
//! ```text
//! python3 tools/archive/recall_audit.py --report ... --book ... --json ... --out /tmp/uniq_anchor.tsv
//! cargo test -p wm-assets --release --test buckets_p59 -- --ignored --nocapture
//! ```

use std::collections::{BTreeMap, HashMap};

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::Corpus;
use wm_core::engine::score::contrib::is_edge_punct;
use wm_core::engine::score::{review, ScoreEngine, ScoreOut};
use wm_core::engine::{LineCtx, RegexFamily, RegexHit};
use wm_core::report::Tier;

const IOU_TH: f32 = 0.8;

struct Target {
    line_no: usize,
    text: String,
    s: usize,
}

fn load_targets(path: &str) -> Vec<Target> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("读取 {path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut it = l.split('\t');
            Target {
                line_no: it.next().unwrap().parse().unwrap(),
                text: it.next().unwrap().to_string(),
                s: it.next().unwrap().parse().unwrap(),
            }
        })
        .collect()
}

/// 在第 `li` 行内定位 `needle`，返回该行内的**码点**起点。
fn line_find(corpus: &Corpus, li: usize, needle: &str) -> Option<usize> {
    let s = *corpus.lines.starts.get(li)? as usize;
    let mut e = corpus
        .lines
        .starts
        .get(li + 1)
        .copied()
        .unwrap_or(corpus.shadow.chars.len() as u32) as usize;
    while e > s && matches!(corpus.shadow.chars[e - 1].orig, '\n' | '\r') {
        e -= 1;
    }
    let text: String = corpus.shadow.chars[s..e].iter().map(|c| c.orig).collect();
    let byte_pos = text.find(needle)?;
    Some(text[..byte_pos].chars().count())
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

fn family_strong(h: &RegexHit, text: &str) -> bool {
    match h.family {
        RegexFamily::Brand
        | RegexFamily::Lingmeng
        | RegexFamily::Qunliao
        | RegexFamily::Shoufa
        | RegexFamily::Site => true,
        RegexFamily::PinyinDigit => text != "er",
        RegexFamily::Roman => text.chars().count() >= 2,
        RegexFamily::Whitespace => false,
    }
}

fn strong_mask(chars: &[wm_core::corpus::shadow::Sch], hits: &[RegexHit]) -> Vec<bool> {
    let mut m = vec![false; chars.len()];
    for h in hits {
        let ht: String = chars[h.start as usize..h.end as usize]
            .iter()
            .map(|c| c.orig)
            .collect();
        if family_strong(h, &ht) {
            for x in m
                .iter_mut()
                .take((h.end as usize).min(chars.len()))
                .skip((h.start as usize).min(chars.len()))
            {
                *x = true;
            }
        }
    }
    m
}

fn char_cat(c: char, tables: &BmpTables) -> &'static str {
    use wm_core::corpus::shadow::Class;
    let cls = tables.cls(c);
    if cls.contains(Class::INVISIBLE) {
        "零宽"
    } else if c.is_ascii() {
        "ASCII"
    } else if is_edge_punct(c) {
        "EDGE_PUNCT"
    } else if cls.contains(Class::CORE) {
        "CORE汉字"
    } else if cls.contains(Class::SUPP) {
        "SUPP汉字"
    } else if (0x4E00..=0x9FFF).contains(&(c as u32)) {
        "正常汉字"
    } else {
        "其它"
    }
}

struct Bucket {
    count: usize,
    samples: Vec<String>,
}

impl Bucket {
    fn add(&mut self, s: String) {
        self.count += 1;
        if self.samples.len() < 10 {
            self.samples.push(s);
        }
    }
}

#[test]
#[ignore = "P5.9 S4 五桶归因"]
#[allow(clippy::needless_range_loop)] // 缺失字符统计需同时读 chars[i] 与目标位号
fn s4_new_book_buckets() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };

    for (book, tsv) in [
        ("anchor_zhengpai", "/tmp/uniq_anchor.tsv"),
        ("mixed_zaogao", "/tmp/uniq_mixed.tsv"),
    ] {
        let path = format!("{}/../../../corpus/{book}.txt", env!("CARGO_MANIFEST_DIR"));
        let raw = std::fs::read(&path).expect("book");
        let corpus = Corpus::prepare(&raw, &assets, &Config::default()).expect("corpus");
        let targets = load_targets(tsv);
        let starts: Vec<usize> = corpus.lines.starts.iter().map(|&x| x as usize).collect();

        let mut buckets: BTreeMap<&str, Bucket> = BTreeMap::new();
        for b in ["B1", "B5a", "B5b", "B2a", "B2b", "B2c"] {
            buckets.insert(
                b,
                Bucket {
                    count: 0,
                    samples: Vec::new(),
                },
            );
        }
        let mut hits = 0usize;
        let mut b5a_reasons: BTreeMap<String, usize> = BTreeMap::new();
        let mut b5b_hist: BTreeMap<&str, usize> = BTreeMap::new();
        let mut b2b_cats: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut out_cache: HashMap<usize, ScoreOut> = HashMap::new();

        for t in &targets {
            // report 行号 1-based；优先在该行内直接定位目标原文（Corpus 可能清除隐形字符
            // 导致全局偏移漂移，不能盲信 Python 的全局 char offset）。
            let guess = t
                .line_no
                .saturating_sub(1)
                .min(corpus.lines.len().saturating_sub(1));
            let mut li = guess;
            let mut ts_opt = line_find(&corpus, guess, &t.text);
            if ts_opt.is_none() {
                // 回退：按 Python 全局偏移二分定位（仅在无隐形字符漂移时可靠）。
                li = match starts.binary_search(&t.s) {
                    Ok(i) => i,
                    Err(i) => i.saturating_sub(1),
                };
                ts_opt = line_find(&corpus, li, &t.text);
            }
            let Some(ts) = ts_opt else {
                eprintln!("[skip] report行{} 无法在该行定位：{:?}", t.line_no, t.text);
                continue;
            };
            let line_start = starts[li];
            let mut line_end = starts
                .get(li + 1)
                .copied()
                .unwrap_or(corpus.shadow.chars.len());
            while line_end > line_start
                && matches!(corpus.shadow.chars[line_end - 1].orig, '\n' | '\r')
            {
                line_end -= 1;
            }
            let chars = &corpus.shadow.chars[line_start..line_end];
            let ltext: String = chars.iter().map(|c| c.orig).collect();
            let out = out_cache.entry(li).or_insert_with(|| {
                engine.score_line(&LineCtx {
                    no: li as u32,
                    text: &ltext,
                    chars,
                    byte_base: corpus.lines.byte_starts[li],
                    sig: corpus.lines.sigs[li],
                })
            });
            let ts = ts as u32;
            let te = ts + t.text.chars().count() as u32;
            let target = (ts, te);
            let best_final = out
                .final_spans
                .iter()
                .map(|f| iou(target, (f.start, f.end)))
                .fold(0.0f32, f32::max);
            if best_final >= IOU_TH {
                hits += 1;
                continue;
            }

            let sig_mask = strong_mask(chars, &out.detail.regex_hits);
            let raws: Vec<(u32, u32)> = out
                .raw_candidates
                .iter()
                .map(|c| (c.start, c.end))
                .collect();
            let no_raw_overlap = !raws.iter().any(|&c| overlaps(target, c));
            let best_dec = out.gate_decisions.iter().max_by(|a, b| {
                iou(target, (a.span.start, a.span.end))
                    .total_cmp(&iou(target, (b.span.start, b.span.end)))
            });
            let dec_iou = best_dec
                .map(|d| iou(target, (d.span.start, d.span.end)))
                .unwrap_or(0.0);
            let dec_span = best_dec.map(|d| (d.span.start as usize, d.span.end as usize));

            let bucket: &str;
            if no_raw_overlap {
                bucket = "B1";
            } else if dec_iou >= IOU_TH {
                match best_dec {
                    Some(d) if d.reason.is_some() => {
                        bucket = "B5a";
                        *b5a_reasons
                            .entry(format!("{:?}", d.reason.unwrap()))
                            .or_insert(0) += 1;
                    }
                    Some(d) if d.tier == Tier::C => {
                        bucket = "B5b";
                        let (gs, ge) = dec_span.unwrap();
                        let sig = review::analyze_span_with_region(chars, gs, ge, &sig_mask);
                        let key = if sig.cjk_homo < 4 {
                            "homo<4"
                        } else if sig.eff_len < 8 {
                            "eff_len<8"
                        } else if sig.strong_ratio < 0.4 {
                            "strong_ratio<0.4"
                        } else {
                            "其它"
                        };
                        *b5b_hist.entry(key).or_insert(0) += 1;
                    }
                    _ => bucket = "B2c",
                }
            } else {
                let finals: Vec<(u32, u32)> =
                    out.final_spans.iter().map(|f| (f.start, f.end)).collect();
                let covers = finals.iter().any(|&f| f.0 <= ts && f.1 >= te);
                let inside = finals.iter().any(|&f| f.0 >= ts && f.1 <= te && f.0 < f.1);
                let union_cover = {
                    let mut lo = u32::MAX;
                    let mut hi = 0u32;
                    let mut any = false;
                    for &f in finals.iter().filter(|&&f| overlaps(target, f)) {
                        lo = lo.min(f.0);
                        hi = hi.max(f.1);
                        any = true;
                    }
                    any && lo <= ts && hi >= te
                };
                bucket = if covers {
                    "B2a"
                } else if inside || union_cover {
                    "B2b"
                } else {
                    "B2c"
                };
                if bucket == "B2b" {
                    for i in ts as usize..te as usize {
                        if !finals
                            .iter()
                            .any(|&f| f.0 as usize <= i && i < f.1 as usize)
                        {
                            let cat = char_cat(chars[i].orig, &tables);
                            *b2b_cats.entry(cat).or_insert(0) += 1;
                        }
                    }
                }
            }

            let span_text: String = chars[ts as usize..te as usize]
                .iter()
                .map(|c| c.orig)
                .collect();
            let detail = match dec_span {
                Some((gs, ge)) => {
                    let sig = review::analyze_span_with_region(chars, gs, ge, &sig_mask);
                    format!(
                        "dec=[{gs},{ge}) tier={:?} reason={:?} homo={} eff={} ratio={:.2} digit_len={} exotic={}",
                        best_dec.map(|d| d.tier),
                        best_dec.and_then(|d| d.reason),
                        sig.cjk_homo,
                        sig.eff_len,
                        sig.strong_ratio,
                        sig.digit_len,
                        sig.exotic
                    )
                }
                None => "dec=∅".to_string(),
            };
            buckets.get_mut(bucket).unwrap().add(format!(
                "report行{} engine行{} target=[{ts},{te}) {:?} | {detail}",
                t.line_no,
                li + 1,
                span_text
            ));
        }

        let total = targets.len();
        println!(
            "\n=== {book} · 五桶（分母 {total}，命中 {hits}，召回 {:.2}%）===",
            100.0 * hits as f64 / total as f64
        );
        for b in ["B1", "B5a", "B5b", "B2a", "B2b", "B2c"] {
            let x = &buckets[b];
            println!(
                "{b:<4} {:5}  占比 {:5.2}%",
                x.count,
                100.0 * x.count as f64 / total as f64
            );
        }
        println!("未召回合计 {}", total - hits);
        if !b5a_reasons.is_empty() {
            println!("B5a 保护来源: {b5a_reasons:?}");
        }
        if !b5b_hist.is_empty() {
            println!("B5b 失败条件直方图: {b5b_hist:?}");
        }
        if !b2b_cats.is_empty() {
            println!("B2b 缺失字符类别: {b2b_cats:?}");
        }
        for b in ["B1", "B5a", "B5b", "B2a", "B2b", "B2c"] {
            println!("--- {b} 样本（≤10）---");
            for s in &buckets[b].samples {
                println!("  {s}");
            }
        }
        let fixable = buckets["B2a"].count + buckets["B2b"].count;
        println!(
            "可修空间估算: B2a+B2b={fixable}（边界类），B5b={}（闸门类），B1={}（证据缺失类）",
            buckets["B5b"].count, buckets["B1"].count
        );
    }
}
