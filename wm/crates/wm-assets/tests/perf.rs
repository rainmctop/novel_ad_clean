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
    let tables = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold).expect("tables");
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
        cands += engine.score_line(&ctx).candidates.len();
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
#[ignore = "召回基准：手动运行"]
fn recall_on_synthetic_dense() {
    let assets = load_assets().expect("assets");
    let cfg = Config::default();
    let (text, wm_lines) = build_book();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare");
    let engine = ScoreEngine::default();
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
        let out = engine.score_line(&ctx);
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
