//! 临时诊断基准（跑完即删）。
use wm_assets::load_assets;
use wm_core::arbiter::gate1;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Sch, Shadow};
use wm_core::engine::score::ScoreEngine;
use wm_core::engine::LineCtx;

const PROSE: &[&str] = &[
    "少年独自走在山间的小路上，风声掠过耳畔。",
    "他抬头望向远方的云海，心中忽然生出几分豪情。",
    "夜色渐深，灯火在窗纸上投下摇曳的影子。",
    "老人放下手中的茶盏，缓缓说起从前的事。",
    "剑光一闪，落叶被齐齐劈成两半，静静飘下。",
    "她轻声笑了，眉眼弯弯，像是春日里最暖的风。",
];

fn build_text(n_lines: usize) -> String {
    let mut text = String::with_capacity(n_lines * 30);
    for i in 0..n_lines {
        text.push_str(PROSE[i % PROSE.len()]);
        text.push('\n');
    }
    text
}

#[test]
#[ignore]
fn scratch() {
    let assets = load_assets().expect("assets");
    let tables = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold).expect("tables");
    let text = build_text(120_000);
    let nchars = text.chars().count();
    let nl = text.lines().count();
    println!("chars={} lines={}", nchars, nl);

    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        let c = text.chars().count();
        println!("chars().count() = {c}  {:?}", t0.elapsed());
    }
    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        let c = text.as_bytes().iter().filter(|&&b| (b & 0xC0) != 0x80).count();
        println!("byte count = {c}  {:?}", t0.elapsed());
    }

    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        let sh = Shadow::build(&text, &tables);
        let el = t0.elapsed();
        println!("Shadow::build {:?}  ns/char={:.2}", el, el.as_nanos() as f64 / nchars as f64);
        std::hint::black_box(&sh);
    }

    let sh = Shadow::build(&text, &tables);
    let mut lines: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(sh.lines.len());
    for l in 0..sh.lines.len() {
        let s = sh.lines.starts[l] as usize;
        let mut e = sh.lines.starts[l + 1] as usize;
        if e > s && sh.chars[e - 1].orig == '\n' {
            e -= 1;
        }
        let bs = sh.lines.byte_starts[l] as usize;
        let be: usize = sh.chars[s..e].iter().map(|c| c.orig.len_utf8()).sum();
        lines.push((s, e, bs, bs + be));
    }

    // D. per-line: string rebuild
    let t0 = std::time::Instant::now();
    let mut total = 0usize;
    for &(s, e, _, _) in &lines {
        let t: String = sh.chars[s..e].iter().map(|c| c.orig).collect();
        total += t.len();
    }
    println!("string rebuild {:?} total={}", t0.elapsed(), total);

    // C. per-line: gate1 with real text slice
    let t0 = std::time::Instant::now();
    let mut acc = 0usize;
    for &(s, e, bs, be) in &lines {
        let t = &text[bs..be];
        let g = gate1::run_gate1(t, &sh.chars[s..e]);
        acc += g.protected.len();
    }
    println!("gate1 loop {:?} acc={}", t0.elapsed(), acc);

    // E. per-line: score_line (with text slice, no rebuild)
    let eng = ScoreEngine::default();
    let t0 = std::time::Instant::now();
    let mut cands = 0usize;
    for &(s, e, bs, be) in &lines {
        let t = &text[bs..be];
        let ctx = LineCtx { no: 0, text: t, chars: &sh.chars[s..e], byte_base: bs as u32, sig: Class::NONE };
        cands += eng.score_line(&ctx).candidates.len();
    }
    let dt = t0.elapsed();
    println!("score_line loop {:?}  {:.3} us/line  cands={}", dt, dt.as_secs_f64() * 1e6 / nl as f64, cands);

    println!("size_of::<Sch>() = {}", std::mem::size_of::<Sch>());

    // H. breakdown: score-side pieces on a fixed line
    use wm_core::engine::score::{candidates, contrib, families};
    let c: Vec<Sch> = sh.chars[lines[0].0..lines[0].1].to_vec();
    let cfg = wm_core::config::ScoreConfig::default();
    let origs: Vec<char> = c.iter().map(|s| s.orig).collect();
    let mask = vec![false; c.len()];
    let reps = 200_000;
    {
        let t0 = std::time::Instant::now();
        for _ in 0..reps {
            let mut h = Vec::new();
            families::scan_all(&origs, true, &mut h);
            std::hint::black_box(&h);
        }
        println!("families::scan_all  {:?}  {:.3} us", t0.elapsed(), t0.elapsed().as_secs_f64() * 1e6 / reps as f64);
    }
    {
        let t0 = std::time::Instant::now();
        for _ in 0..reps {
            std::hint::black_box(contrib::char_contributions(&c, &mask, &cfg));
        }
        println!("char_contributions  {:?}  {:.3} us", t0.elapsed(), t0.elapsed().as_secs_f64() * 1e6 / reps as f64);
    }
    {
        let t0 = std::time::Instant::now();
        for _ in 0..reps {
            std::hint::black_box(candidates::enumerate_candidates(&c, &[], &mask, &cfg));
        }
        println!("enumerate_candidates {:?}  {:.3} us", t0.elapsed(), t0.elapsed().as_secs_f64() * 1e6 / reps as f64);
    }
}
