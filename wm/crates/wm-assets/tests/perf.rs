//! P2 性能 / 召回基准（`#[ignore]`，手动 `cargo test -p wm-assets --release --test perf -- --ignored --nocapture`）。
//!
//! 目标：`Shadow::build` ≤ 5 ns/char；233 万字全管线 ≤ 300 ms 单线程。
//! 同时用合成「密集注入书」测嫌疑行召回（合成书有地面真值）。

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::Corpus;
use wm_core::engine::score::ScoreEngine;
use wm_core::engine::LineCtx;

/// 目标规模：233 万字。
const TARGET_CHARS: usize = 2_330_000;

/// 普通散文句（无同音水印）。
const PROSE: &[&str] = &[
    "少年独自走在山间的小路上，风声掠过耳畔。",
    "他抬头望向远方的云海，心中忽然生出几分豪情。",
    "夜色渐深，灯火在窗纸上投下摇曳的影子。",
    "老人放下手中的茶盏，缓缓说起从前的事。",
    "剑光一闪，落叶被齐齐劈成两半，静静飘下。",
    "她轻声笑了，眉眼弯弯，像是春日里最暖的风。",
];

/// 密集注入水印行（CORE 同音字，模拟 QQ 群号逐位混淆）。
const DENSE: &str = "他踏步而行吴巴拔令异起气奇竟无人察觉。";

/// 构造规模文本；返回 (文本, 水印行号集合)。
fn build_book() -> (String, Vec<usize>) {
    let mut text = String::with_capacity(TARGET_CHARS * 3);
    let mut watermark_lines: Vec<usize> = Vec::new();
    let mut line_no = 0usize;
    while text.chars().count() < TARGET_CHARS {
        // 每 10 行注入 1 行密集水印。
        if line_no % 10 == 3 {
            text.push_str(DENSE);
            watermark_lines.push(line_no);
        } else {
            text.push_str(PROSE[line_no % PROSE.len()]);
        }
        text.push('\n');
        line_no += 1;
    }
    (text, watermark_lines)
}

fn fmt_report(tag: &str, chars: usize, dt: std::time::Duration) {
    let ns = dt.as_nanos() as f64 / chars as f64;
    println!(
        "{tag:<24} chars={chars:<9} 耗时={:>9.3} ms  {ns:>7.3} ns/char",
        dt.as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore = "性能基准：手动运行"]
fn perf_pipeline_233w() {
    let assets = load_assets().expect("assets");
    let (text, _wm) = build_book();
    let chars = text.chars().count();
    let lines = text.lines().count();
    println!("\n==== P2 性能基准 ====");
    println!("chars={chars} lines={lines} bytes={}", text.len());

    // 1. 建表（一次性，设为主要开销之外）。
    let t0 = std::time::Instant::now();
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    fmt_report("BmpTables::build", 1, t0.elapsed());

    // 2. Shadow::build（目标 ≤5 ns/char）。
    let t0 = std::time::Instant::now();
    let shadow = wm_core::corpus::shadow::Shadow::build(&text, &tables);
    fmt_report("Shadow::build", chars, t0.elapsed());

    // 3. 全管线：prepare + 全行计分 + 候选枚举。
    let cfg = Config::default();
    let t0 = std::time::Instant::now();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare");
    let engine = ScoreEngine::default();
    let profile = wm_core::profile::pass_a::analyze(
        &corpus.text,
        &corpus.shadow,
        &corpus.lines,
        &cfg,
        &engine,
    )
    .expect("profile");
    let lineno = corpus.lines.len();
    let mut cands = 0usize;
    for l in 0..lineno {
        let s = corpus.lines.starts[l] as usize;
        let mut e = corpus.lines.starts[l + 1] as usize;
        if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
            e -= 1;
        }
        let chs = &corpus.shadow.chars[s..e];
        let t: String = chs.iter().map(|c| c.orig).collect();
        let ctx = LineCtx {
            no: l as u32,
            text: &t,
            chars: chs,
            byte_base: corpus.lines.byte_starts[l],
            sig: corpus.lines.sigs[l],
        };
        cands += engine.score_line(&ctx, &assets, &profile).candidates.len();
    }
    fmt_report("全管线(含建表)", chars, t0.elapsed());

    let shadow_bytes = shadow.chars.len() * std::mem::size_of::<wm_core::corpus::shadow::Sch>();
    println!(
        "内存: Sch 数组≈{} MiB, 原文≈{} MiB, 比例≈{:.2}×",
        shadow_bytes / (1 << 20),
        text.len() / (1 << 20),
        shadow_bytes as f64 / text.len() as f64
    );
    println!("候选总数={cands}");
}

#[test]
#[ignore = "诊断：真实书 min-of-N 基准"]
fn bench_real_books() {
    use std::time::{Duration, Instant};
    let assets = load_assets().expect("assets");
    let cfg = Config::default();
    for path in [
        "/workspace/corpus/clean_qixueji.txt",
        "/workspace/corpus/dense_xianjian.txt",
        "/workspace/corpus/tech_fanpai.txt",
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).to_string();
        let tables =
            BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).unwrap();
        // Shadow::build：min of 5
        let mut best_shadow = Duration::MAX;
        let mut nchars = 0usize;
        for _ in 0..5 {
            let t = Instant::now();
            let sh = wm_core::corpus::shadow::Shadow::build(&text, &tables);
            let d = t.elapsed();
            nchars = sh.chars.len();
            best_shadow = best_shadow.min(d);
            std::hint::black_box(&sh);
        }
        // 全管线：min of 3；各阶段也分别取最小值，便于定位波动。
        let mut best_full = Duration::MAX;
        let mut best_prepare = Duration::MAX;
        let mut best_profile = Duration::MAX;
        let mut best_score = Duration::MAX;
        let mut final_spans = 0usize;
        let mut cands = 0usize;
        for _ in 0..3 {
            let t = Instant::now();
            let corpus = Corpus::prepare(&bytes, &assets, &cfg).expect("prepare");
            best_prepare = best_prepare.min(t.elapsed());
            let mut engine = ScoreEngine::default();
            engine.whitelist = assets.whitelist.entries.clone();
            let t_profile = Instant::now();
            let profile = wm_core::profile::pass_a::analyze(
                &corpus.text,
                &corpus.shadow,
                &corpus.lines,
                &cfg,
                &engine,
            )
            .expect("profile");
            if best_full == Duration::MAX {
                println!(
                    "  profile: pairs={} bigrams={} (cap={}) unigrams={} (cap={}) cohesive={} common={}",
                    profile.cohesion.total_pairs,
                    profile.cohesion.bigrams.len(),
                    profile.cohesion.bigrams.capacity(),
                    profile.cohesion.unigrams.len(),
                    profile.cohesion.unigrams.capacity(),
                    profile.cohesion.cohesive.len(),
                    profile.cohesion.common.len(),
                );
            }
            best_profile = best_profile.min(t_profile.elapsed());
            let t_score = Instant::now();
            let mut fs = 0usize;
            let mut cd = 0usize;
            let nl = corpus.lines.len();
            for l in 0..nl {
                let s = corpus.lines.starts[l] as usize;
                let mut e = corpus.lines.starts[l + 1] as usize;
                if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
                    e -= 1;
                }
                let chs = &corpus.shadow.chars[s..e];
                let bs = corpus.lines.byte_starts[l] as usize;
                let be = if e < corpus.shadow.chars.len() {
                    corpus.shadow.chars[e].byte as usize
                } else {
                    corpus.text.len()
                };
                let ctx = LineCtx {
                    no: l as u32,
                    text: &corpus.text[bs..be],
                    chars: chs,
                    byte_base: corpus.lines.byte_starts[l],
                    sig: corpus.lines.sigs[l],
                };
                let out = engine.score_line(&ctx, &assets, &profile);
                fs += out.final_spans.len();
                cd += out.candidates.len();
            }
            best_score = best_score.min(t_score.elapsed());
            final_spans = fs;
            cands = cd;
            best_full = best_full.min(t.elapsed());
        }
        println!(
            "{:<28} chars={:<9} lines={:<7} shadow={:>7.3} ns/char | full={:>8.3} ms ({:>6.2} ns/char) | prep={:>7.3} profile={:>7.3} score={:>7.3} ms | final={} cand={}",
            path.rsplit('/').next().unwrap(),
            nchars,
            text.lines().count(),
            best_shadow.as_nanos() as f64 / nchars as f64,
            best_full.as_secs_f64() * 1000.0,
            best_full.as_nanos() as f64 / nchars as f64,
            best_prepare.as_secs_f64() * 1000.0,
            best_profile.as_secs_f64() * 1000.0,
            best_score.as_secs_f64() * 1000.0,
            final_spans,
            cands,
        );
    }
}

#[test]
#[ignore = "诊断：真实书计分阶段拆分"]
fn diag_phase_breakdown() {
    use std::time::{Duration, Instant};
    let assets = load_assets().expect("assets");
    let cfg = Config::default();
    let scfg = wm_core::config::ScoreConfig::default();
    for path in [
        "/workspace/corpus/clean_qixueji.txt",
        "/workspace/corpus/dense_xianjian.txt",
        "/workspace/corpus/tech_fanpai.txt",
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let t0 = Instant::now();
        let corpus = Corpus::prepare(&bytes, &assets, &cfg).expect("prepare");
        let t_prep = t0.elapsed();
        // gate, fam, mask, contrib, cand, filt(候选保护), review, gate2(加固闸门)
        let mut ts = [Duration::ZERO; 8];
        let nl = corpus.lines.len();
        for l in 0..nl {
            let s = corpus.lines.starts[l] as usize;
            let mut e = corpus.lines.starts[l + 1] as usize;
            if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
                e -= 1;
            }
            let chs = &corpus.shadow.chars[s..e];
            let bs = corpus.lines.byte_starts[l] as usize;
            let be = if e < corpus.shadow.chars.len() {
                corpus.shadow.chars[e].byte as usize
            } else {
                corpus.text.len()
            };
            let text = &corpus.text[bs..be];
            let t = Instant::now();
            let g = wm_core::arbiter::gate1::run_gate1(text, chs);
            ts[0] += t.elapsed();
            if g.line_exempt {
                continue;
            }
            let mut hits: Vec<wm_core::engine::RegexHit> = Vec::new();
            let t = Instant::now();
            wm_core::engine::score::families::scan_all(chs, false, true, &mut hits);
            ts[1] += t.elapsed();
            let t = Instant::now();
            let mut mask = vec![false; chs.len()];
            let mut regions: Vec<(usize, usize)> = Vec::new();
            for h in &hits {
                let hs = (h.start as usize).min(chs.len());
                let he = (h.end as usize).min(chs.len());
                regions.push((hs, he));
                for m in mask.iter_mut().take(he).skip(hs) {
                    *m = true;
                }
            }
            ts[2] += t.elapsed();
            let t = Instant::now();
            let _ = wm_core::engine::score::contrib::char_contributions(chs, &mask, &scfg);
            ts[3] += t.elapsed();
            let t = Instant::now();
            let raw = wm_core::engine::score::candidates::enumerate_candidates(
                chs, &regions, &mask, &scfg,
            );
            ts[4] += t.elapsed();
            // 候选保护过滤（含 span_of String 构造）
            let t = Instant::now();
            let span_marks: Vec<(u32, u32, wm_core::arbiter::gate1::ProtectReason)> = g
                .protected
                .iter()
                .map(|h| (h.start, h.end, h.reason))
                .collect();
            let mut cands: Vec<(usize, usize)> = Vec::new();
            for (cs, ce) in raw {
                let (cs, ce) = (cs as usize, ce as usize);
                if cs >= ce {
                    continue;
                }
                let homo = wm_core::arbiter::gate1::cjk_homophone_count(chs, cs, ce);
                let has_brand = chs[cs..ce]
                    .iter()
                    .any(|s| s.cls.contains(wm_core::corpus::shadow::Class::BRAND));
                let veto = span_marks.iter().find(|&&(s, e, reason)| {
                    (cs as u32) < e
                        && (ce as u32) > s
                        && !(reason == wm_core::arbiter::gate1::ProtectReason::PureAscii
                            && (homo >= 3 || has_brand))
                });
                if veto.is_some() {
                    continue;
                }
                cands.push((cs, ce));
            }
            ts[5] += t.elapsed();
            let t = Instant::now();
            let (kept, _rej) = wm_core::engine::score::review::review_spans(
                chs,
                &cands,
                &mask,
                &regions,
                wm_core::engine::score::REJECTS_MAX,
            );
            ts[6] += t.elapsed();
            let t = Instant::now();
            let wl = std::collections::HashSet::new();
            for r in &kept {
                let _ = wm_core::engine::score::review::gate(chs, r.ns, r.ne, &wl);
            }
            ts[7] += t.elapsed();
        }
        std::hint::black_box(ts);
        println!(
            "{path:<40} prep={:>6.1} gate={:>6.1} fam={:>6.1} mask={:>6.1} contrib={:>6.1} cand={:>6.1} filt={:>6.1} rev={:>6.1} gateB={:>6.1} ms | sum={:>6.1}",
            t_prep.as_secs_f64() * 1000.0,
            ts[0].as_secs_f64() * 1000.0,
            ts[1].as_secs_f64() * 1000.0,
            ts[2].as_secs_f64() * 1000.0,
            ts[3].as_secs_f64() * 1000.0,
            ts[4].as_secs_f64() * 1000.0,
            ts[5].as_secs_f64() * 1000.0,
            ts[6].as_secs_f64() * 1000.0,
            ts[7].as_secs_f64() * 1000.0,
            (t_prep + ts.iter().sum::<Duration>()).as_secs_f64() * 1000.0,
        );
    }
}

#[test]
#[ignore = "召回基准：手动运行"]
fn recall_on_synthetic_dense() {
    let assets = load_assets().expect("assets");
    let cfg = Config::default();
    let (text, wm_lines) = build_book();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare");
    let engine = ScoreEngine::default();
    let profile = wm_core::profile::pass_a::analyze(
        &corpus.text,
        &corpus.shadow,
        &corpus.lines,
        &cfg,
        &engine,
    )
    .expect("profile");
    let wm_set: std::collections::HashSet<u32> = wm_lines.iter().map(|&x| x as u32).collect();

    let mut hit = 0usize;
    for l in 0..corpus.lines.len() {
        let s = corpus.lines.starts[l] as usize;
        let mut e = corpus.lines.starts[l + 1] as usize;
        if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
            e -= 1;
        }
        let chs = &corpus.shadow.chars[s..e];
        let t: String = chs.iter().map(|c| c.orig).collect();
        let ctx = LineCtx {
            no: l as u32,
            text: &t,
            chars: chs,
            byte_base: corpus.lines.byte_starts[l],
            sig: corpus.lines.sigs[l],
        };
        let out = engine.score_line(&ctx, &assets, &profile);
        if wm_set.contains(&(l as u32)) && (out.suspect || !out.candidates.is_empty()) {
            hit += 1;
        }
    }
    let recall = hit as f64 / wm_lines.len().max(1) as f64;
    println!(
        "\n==== 合成密集书召回 ====\n水印行={} 命中={} 召回={:.1}%",
        wm_lines.len(),
        hit,
        recall * 100.0
    );
    assert!(
        recall >= 0.9,
        "合成密集书召回应 ≥90%，实际 {:.1}%",
        recall * 100.0
    );
}
