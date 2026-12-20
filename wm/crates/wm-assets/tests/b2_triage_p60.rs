//! P6.0 S3：B2a/B2c 三分（**只读**，不改引擎）。
//!
//! 判据：
//! - B2-1 标签错：final 解码命中白名单 ∧ target 解码不命中；
//! - B2-2 引擎过宽：多出/错位部分含 normal CJK 或命中 Gate1 FP 模式；
//! - B2-3 存疑：两者皆不命中白名单，且多出部分全为 CORE/SUPP/符号。
//!
//! 运行：`cargo test -p wm-assets --test b2_triage_p60 -- --ignored --nocapture`

use std::collections::{BTreeMap, HashMap, HashSet};

use wm_assets::load_assets;
use wm_core::arbiter::gate1::run_gate1;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::Class;
use wm_core::corpus::Corpus;
use wm_core::engine::score::review::WlKind;
use wm_core::engine::score::{review, ScoreEngine, ScoreOut};
use wm_core::engine::{LineCtx, RegexFamily, RegexHit};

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

fn best_wl(digits: &str, wl: &HashSet<String>) -> (String, WlKind) {
    let mut best = (String::new(), WlKind::None);
    for p in wl {
        let k = review::whitelist_kind(digits, p);
        let rank = |k: WlKind| match k {
            WlKind::Exact => 4,
            WlKind::Subseq => 3,
            WlKind::RepairSame => 2,
            WlKind::RepairMissing => 1,
            WlKind::None => 0,
        };
        if rank(k) > rank(best.1) {
            best = (p.clone(), k);
        }
    }
    best
}

fn char_cat(c: char, tables: &BmpTables) -> &'static str {
    use wm_core::engine::score::families::{
        LIAO_CHARS, LING_CHARS, MENG_CHARS, QUN_CHARS, YUE_CHAR, YUE_CHARS,
    };
    // P6 S2：品牌锚字（群/聊/灵/梦/月/漪…）本身是水印用字，不能算「散文岛」。
    let anchor = QUN_CHARS.contains(&c)
        || LIAO_CHARS.contains(&c)
        || LING_CHARS.contains(&c)
        || MENG_CHARS.contains(&c)
        || c == YUE_CHAR
        || YUE_CHARS.contains(&c)
        || "漪怡仪椅已乙以衣依亿医首发発裠帬羣逡陾亻".contains(c);
    let cls = tables.cls(c);
    if cls.contains(Class::CORE) || cls.contains(Class::SUPP) {
        "CORE/SUPP"
    } else if anchor {
        "ANCHOR"
    } else if (0x4E00..=0x9FFF).contains(&(c as u32)) {
        "normalCJK"
    } else if c.is_ascii() {
        "ASCII"
    } else {
        "符号"
    }
}

#[test]
#[ignore = "P6 S2 单行闸门诊断：WM_BOOK/WM_LINE 指定"]
fn diag_gate_line() {
    let book = std::env::var("WM_BOOK").unwrap_or_else(|_| "anchor_zhengpai".into());
    let line_no: usize = std::env::var("WM_LINE").expect("WM_LINE").parse().unwrap();
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let path = format!("{}/../../../corpus/{book}.txt", env!("CARGO_MANIFEST_DIR"));
    let raw = std::fs::read(&path).expect("book");
    let corpus = Corpus::prepare(&raw, &assets, &Config::default()).expect("corpus");
    let li = line_no - 1;
    let s = *corpus.lines.starts.get(li).expect("line") as usize;
    let mut e = corpus
        .lines
        .starts
        .get(li + 1)
        .copied()
        .unwrap_or(corpus.shadow.chars.len() as u32) as usize;
    while e > s && matches!(corpus.shadow.chars[e - 1].orig, '\n' | '\r') {
        e -= 1;
    }
    let chars = &corpus.shadow.chars[s..e];
    let ltext: String = chars.iter().map(|c| c.orig).collect();
    let out = engine.score_line(&LineCtx {
        no: li as u32,
        text: &ltext,
        chars,
        byte_base: corpus.lines.byte_starts[li],
        sig: corpus.lines.sigs[li],
    });
    println!(
        "行{line_no} score={} suspect={}",
        out.detail.score, out.suspect
    );
    println!("text={ltext:?}");
    let mask = strong_mask(chars, &out.detail.regex_hits);
    for c in &out.candidates {
        let sig = review::analyze_span_with_region(chars, c.start as usize, c.end as usize, &mask);
        let t = review::tier_for(&sig, &engine.whitelist);
        println!(
            "  cand=[{},{})= {:?} homo={} digit={} exotic={} brand={} eff={} ratio={:.2} normal={} tier={:?}",
            c.start,
            c.end,
            c.text,
            sig.cjk_homo,
            sig.digit_len,
            sig.exotic,
            sig.brand,
            sig.eff_len,
            sig.strong_ratio,
            sig.normal_cjk,
            t
        );
    }
    for d in &out.gate_decisions {
        println!(
            "  decision=[{},{})= {:?} tier={:?} reason={:?}",
            d.span.start, d.span.end, d.span.text, d.tier, d.reason
        );
    }
    for p in &out.protected {
        println!(
            "  protected=[{},{})= {:?} reason={:?}",
            p.start,
            p.end,
            &ltext[p.start as usize..p.end as usize],
            p.reason
        );
    }
    for f in &out.final_spans {
        println!("  final=[{},{})= {:?}", f.start, f.end, f.text);
    }
}

#[test]
#[ignore = "P6.0 S3 B2 三分"]
fn b2_triage() {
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
        let mut out_cache: HashMap<usize, ScoreOut> = HashMap::new();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();

        for t in &targets {
            let guess = t
                .line_no
                .saturating_sub(1)
                .min(corpus.lines.len().saturating_sub(1));
            let mut li = guess;
            let mut ts_opt = line_find(&corpus, guess, &t.text);
            if ts_opt.is_none() {
                li = match starts.binary_search(&t.s) {
                    Ok(i) => i,
                    Err(i) => i.saturating_sub(1),
                };
                ts_opt = line_find(&corpus, li, &t.text);
            }
            let Some(ts) = ts_opt else { continue };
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
            if best_final >= 0.8 {
                continue; // 已命中，不在 B2 范围
            }
            let finals: Vec<(u32, u32)> =
                out.final_spans.iter().map(|f| (f.start, f.end)).collect();
            if finals.is_empty() {
                continue; // B1/B5，不在 B2
            }
            let Some(&f) = finals
                .iter()
                .max_by(|a, b| iou(target, **a).total_cmp(&iou(target, **b)))
            else {
                continue;
            };
            let covers = f.0 <= ts && f.1 >= te;
            let inside = finals.iter().any(|&x| x.0 >= ts && x.1 <= te && x.0 < x.1);
            let union_cover = {
                let mut lo = u32::MAX;
                let mut hi = 0u32;
                let mut any = false;
                for &x in finals.iter().filter(|&&x| overlaps(target, x)) {
                    lo = lo.min(x.0);
                    hi = hi.max(x.1);
                    any = true;
                }
                any && lo <= ts && hi >= te
            };
            let b2 = if covers {
                "B2a"
            } else if inside || union_cover {
                "B2b"
            } else {
                "B2c"
            };
            if b2 == "B2b" {
                continue; // 本轮只三分 B2a/B2c
            }

            let mask = strong_mask(chars, &out.detail.regex_hits);
            let sig_f = review::analyze_span_with_region(chars, f.0 as usize, f.1 as usize, &mask);
            let sig_t = review::analyze_span_with_region(chars, ts as usize, te as usize, &mask);
            let (wl_f, kind_f) = best_wl(&sig_f.digits, &engine.whitelist);
            let (wl_t, kind_t) = best_wl(&sig_t.digits, &engine.whitelist);

            // 多出部分 = final \ target（码点级）。
            let extra: Vec<usize> = (f.0 as usize..f.1 as usize)
                .filter(|&i| i < ts as usize || i >= te as usize)
                .collect();
            let extra_text: String = extra.iter().map(|&i| chars[i].orig).collect();
            let cats: BTreeMap<&str, usize> = {
                let mut m = BTreeMap::new();
                for &i in &extra {
                    *m.entry(char_cat(chars[i].orig, &tables)).or_insert(0) += 1;
                }
                m
            };
            let has_normal_cjk = cats.get("normalCJK").copied().unwrap_or(0) > 0;
            let gate1_hit = if extra_text.is_empty() {
                false
            } else {
                let sh = wm_core::corpus::shadow::Shadow::build(&extra_text, &tables);
                let g = run_gate1(&extra_text, &sh.chars);
                g.line_exempt || !g.protected.is_empty()
            };
            let cls = if kind_f != WlKind::None && kind_t == WlKind::None {
                "B2-1"
            } else if has_normal_cjk || gate1_hit {
                "B2-2"
            } else {
                "B2-3"
            };
            *counts.entry(format!("{b2}/{cls}")).or_insert(0) += 1;

            let f_text: String = chars[f.0 as usize..f.1 as usize]
                .iter()
                .map(|c| c.orig)
                .collect();
            println!(
                "{book}|{b2}|{cls}|行{}(engine{})|t=[{ts},{te}) {:?}|f=[{},{}) {:?}|digits_t={}({:?}:{}) digits_f={}({:?}:{})|extra={:?} cats={:?} normalCJK={} gate1={}",
                t.line_no,
                li + 1,
                t.text,
                f.0,
                f.1,
                f_text,
                sig_t.digits,
                kind_t,
                wl_t,
                sig_f.digits,
                kind_f,
                wl_f,
                extra_text,
                cats,
                has_normal_cjk,
                gate1_hit
            );
        }
        println!("###COUNTS {book} {counts:?}");
    }
}
