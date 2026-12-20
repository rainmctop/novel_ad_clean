//! P5.9 S1：clean 破线取证（**只读诊断**）。
//!
//! 重放 P5.8 的「整块 region 计入 ratio」口径，找出干净书中会被抬过
//! `homo≥4 ∧ eff_len≥8 ∧ ratio≥0.4` 的行，并输出：
//! - 行号 + 完整原文（标注 span）
//! - 逐字符表（idx/orig/cls/is_strong/in_region/region 来源族）
//! - ratio 三算：仅 is_strong / 整块 region（P5.8）/ 仅 Strong region（S2 口径）
//!
//! 运行：`cargo test -p wm-assets --test diag_p59 -- --ignored --nocapture`

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::Corpus;
use wm_core::engine::score::contrib::is_strong;
use wm_core::engine::score::review;
use wm_core::engine::score::ScoreEngine;
use wm_core::engine::{LineCtx, RegexFamily, RegexHit};
use wm_core::report::Tier;

/// S2 口径：该族是否计入 strong_region。
fn family_strong(h: &RegexHit, text: &str) -> bool {
    match h.family {
        RegexFamily::Brand
        | RegexFamily::Lingmeng
        | RegexFamily::Qunliao
        | RegexFamily::Shoufa
        | RegexFamily::Site => true,
        RegexFamily::PinyinDigit => text != "er",
        // 扫描器只产出纯核心（无分隔），多字符核心才算强。
        RegexFamily::Roman => text.chars().count() >= 2,
        RegexFamily::Whitespace => false,
    }
}

fn eff_len(chars: &[wm_core::corpus::shadow::Sch]) -> u32 {
    let mut n = 0u32;
    let mut prev_ws = false;
    for c in chars {
        let ws = c.orig.is_whitespace();
        if !ws || !prev_ws {
            n += 1;
        }
        prev_ws = ws;
    }
    n
}

fn ratio(chars: &[wm_core::corpus::shadow::Sch], s: usize, e: usize, mask: &[bool]) -> f32 {
    let sub = &chars[s..e];
    let hit = sub
        .iter()
        .enumerate()
        .filter(|(k, c)| is_strong(c) || mask.get(s + k).copied().unwrap_or(false))
        .count() as f32;
    hit / eff_len(sub).max(1) as f32
}

fn mask_of(len: usize, hits: &[RegexHit]) -> Vec<bool> {
    let mut m = vec![false; len];
    for h in hits {
        let s = (h.start as usize).min(len);
        let e = (h.end as usize).min(len);
        for x in m.iter_mut().take(e).skip(s) {
            *x = true;
        }
    }
    m
}

fn families_at(hits: &[RegexHit], i: usize) -> String {
    let mut v: Vec<String> = Vec::new();
    for h in hits {
        if (h.start as usize) <= i && i < (h.end as usize) {
            v.push(format!("{:?}", h.family));
        }
    }
    v.join("+")
}

#[test]
#[ignore = "P5.9 S1 只读取证"]
fn diag_clean_break_p58() {
    let path = format!(
        "{}/../../../corpus/clean_qixueji.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 clean 书");
    let assets = load_assets().expect("assets");
    let cfg = Config::default();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("corpus");
    let _tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let lines = &corpus.lines;
    let mut flipped = 0usize;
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
        let out = engine.score_line(&LineCtx {
            no: l as u32,
            text: &t,
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        });
        let hits = &out.detail.regex_hits;
        let whole = mask_of(chars.len(), hits);
        let strong_hits: Vec<RegexHit> = hits
            .iter()
            .filter(|h| {
                let ht: String = chars[h.start as usize..h.end as usize]
                    .iter()
                    .map(|c| c.orig)
                    .collect();
                family_strong(h, &ht)
            })
            .copied()
            .collect();
        let strong = mask_of(chars.len(), &strong_hits);
        for d in &out.gate_decisions {
            if d.tier != Tier::C {
                continue;
            }
            let (gs, ge) = (d.span.start as usize, d.span.end as usize);
            let sig = review::analyze_span(chars, gs, ge);
            if sig.cjk_homo < 4 || sig.eff_len < 8 {
                continue;
            }
            let r0 = ratio(chars, gs, ge, &vec![false; chars.len()]);
            let r1 = ratio(chars, gs, ge, &whole);
            let r2 = ratio(chars, gs, ge, &strong);
            if r1 < 0.4 {
                continue;
            }
            flipped += 1;
            println!(
                "\n=== clean line {} span=[{gs},{ge}) homo={} eff={} ratio: strong_only={r0:.3} whole_region(P5.8)={r1:.3} strong_region(S2)={r2:.3}",
                l + 1,
                sig.cjk_homo,
                sig.eff_len
            );
            let lo = gs.saturating_sub(10);
            let hi = (ge + 10).min(chars.len());
            let ctx: String = chars[lo..hi].iter().map(|c| c.orig).collect();
            println!("  原文窗口[{lo},{hi}): {ctx:?}");
            println!("  idx  orig  cls        strong region family");
            for i in lo..hi {
                let c = &chars[i];
                let mark = if i >= gs && i < ge { 'T' } else { ' ' };
                println!(
                    "  {mark}{i:4} {:?}  0x{:08x} {:<6} {:<6} {}",
                    c.orig,
                    c.cls.bits(),
                    is_strong(c),
                    whole[i],
                    families_at(hits, i)
                );
            }
        }
    }
    println!("\n[S1] clean 中被 P5.8 整块口径抬过 0.4 的 Tier::C 片段数 = {flipped}");
}

/// P5.9 S3：相对 P5.8 回退基线的**新增 final** 抽样定性。
///
/// 输入：`/tmp/delta_<book>.tsv`（Python 侧由 baseline/new JSON 求差生成）。
/// 输出字段：行号 / 原文±30 / span / tier / homo / digit_len / exotic / strong_ratio /
/// 解码值 / strong_region 来源族。
#[test]
#[ignore = "P5.9 S3 增量定性"]
fn diag_delta_review() {
    let plan = [
        ("tech_fanpai", 15usize),
        ("anchor_zhengpai", 10usize),
        ("mixed_zaogao", 10usize),
    ];
    for (book, want) in plan {
        let delta_path = format!("/tmp/delta_{book}.tsv");
        let raw = std::fs::read_to_string(&delta_path)
            .unwrap_or_else(|e| panic!("读取 {delta_path} 失败：{e}"));
        let mut rows: Vec<(usize, usize, usize)> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let mut it = l.split('\t');
                (
                    it.next().unwrap().parse().unwrap(),
                    it.next().unwrap().parse().unwrap(),
                    it.next().unwrap().parse().unwrap(),
                )
            })
            .collect();
        rows.sort();
        if rows.is_empty() {
            println!("\n### {book}: 无新增 final");
            continue;
        }
        let step = (rows.len() / want).max(1);
        let picked: Vec<(usize, usize, usize)> =
            rows.iter().copied().step_by(step).take(want).collect();

        let path = format!("{}/../../../corpus/{book}.txt", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).expect("读取语料");
        let assets = load_assets().expect("assets");
        let cfg = Config::default();
        let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("corpus");
        let engine = ScoreEngine {
            whitelist: assets.whitelist.entries.clone(),
            phrases: assets.phrases.all(),
            ..Default::default()
        };
        let lines = &corpus.lines;

        println!(
            "\n### {book}：新增 final {} 条，抽 {} 条",
            rows.len(),
            picked.len()
        );
        for (ln, gs, ge) in picked {
            let s = lines.starts[ln] as usize;
            let mut e = lines.starts[ln + 1] as usize;
            if e > s && corpus.shadow.chars[e - 1].orig == '\n' {
                e -= 1;
            }
            if e > s && corpus.shadow.chars[e - 1].orig == '\r' {
                e -= 1;
            }
            let chars = &corpus.shadow.chars[s..e];
            let t: String = chars.iter().map(|c| c.orig).collect();
            let out = engine.score_line(&LineCtx {
                no: ln as u32,
                text: &t,
                chars,
                byte_base: lines.byte_starts[ln],
                sig: lines.sigs[ln],
            });
            let hits = &out.detail.regex_hits;
            let strong = mask_of(chars.len(), &{
                let sh: Vec<RegexHit> = hits
                    .iter()
                    .filter(|h| {
                        let ht: String = chars[h.start as usize..h.end as usize]
                            .iter()
                            .map(|c| c.orig)
                            .collect();
                        family_strong(h, &ht)
                    })
                    .copied()
                    .collect();
                sh
            });
            let sig = review::analyze_span_with_region(chars, gs, ge, &strong);
            let tier = out
                .gate_decisions
                .iter()
                .find(|d| d.span.start as usize == gs && d.span.end as usize == ge)
                .map(|d| d.tier)
                .unwrap_or_else(|| review::tier_for(&sig, &engine.whitelist));
            let span_text: String = chars[gs..ge].iter().map(|c| c.orig).collect();
            let lo = gs.saturating_sub(30);
            let hi = (ge + 30).min(chars.len());
            let ctx: String = chars[lo..hi].iter().map(|c| c.orig).collect();
            let mut fams: Vec<String> = Vec::new();
            for i in gs..ge {
                for h in hits {
                    if (h.start as usize) <= i && i < (h.end as usize) {
                        let ht: String = chars[h.start as usize..h.end as usize]
                            .iter()
                            .map(|c| c.orig)
                            .collect();
                        let st = if family_strong(h, &ht) { "S" } else { "w" };
                        let f = format!("{st}:{:?}", h.family);
                        if !fams.contains(&f) {
                            fams.push(f);
                        }
                    }
                }
            }
            println!(
                "- 行{} [{}..{}) tier={:?} homo={} digit_len={} exotic={} eff={} ratio={:.3} digits={} fams=[{}]\n  ctx={ctx:?}\n  span={span_text:?}",
                ln + 1,
                gs,
                ge,
                tier,
                sig.cjk_homo,
                sig.digit_len,
                sig.exotic,
                sig.eff_len,
                sig.strong_ratio,
                sig.digits,
                fams.join(", ")
            );
        }
    }
}
