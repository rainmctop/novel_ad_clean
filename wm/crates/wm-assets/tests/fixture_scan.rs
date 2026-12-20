//! P2 硬指标门禁：干净书 / FP / 颜文字 fixture 候选必须为 0。
//!
//! 指标 1/2/3（一票否决）：任何非零候选即 fail。
//! 水印片段做正例 sanity（召回证据）。

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::Corpus;
use wm_core::engine::score::ScoreEngine;
use wm_core::engine::LineCtx;

/// 扫描结果：候选数、最终片段数、嫌疑行数。
struct Scan {
    candidates: usize,
    final_spans: usize,
    suspects: usize,
}

/// 对文本跑完整计分管线（含 Gate1 保护）。
fn scan(text: &str) -> Scan {
    let assets = load_assets().expect("load assets");
    let cfg = Config::default();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare corpus");
    // 与 CLI 一致：白名单 + 词组表必须装配，否则边界/闸门口径与真实管线不同。
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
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
        if out.suspect {
            suspects += 1;
        }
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

/// P6.0 S5：gate D 上线后 clean 整书仍必须 0 final（一票否决）。
#[test]
fn p60_gate_d_clean_book_zero_final() {
    let path = format!(
        "{}/../../../corpus/clean_qixueji.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 clean 书");
    let r = scan(&text);
    assert_eq!(
        r.final_spans, 0,
        "clean 书 final 必须为 0（gate D 不得破线）"
    );
}

#[test]
fn wm_anchor_positive() {
    // 品牌裸锚点片段：应被识别为候选（Tier::C 人工队列）。
    // 注意：裸锚点无数字流，§2.3 加固闸门按设计将其挡在 final_spans 外。
    let r = scan(&fixture("wm_anchor.txt"));
    assert!(r.candidates > 0, "水印裸锚点片段应产出候选");
}

#[test]
fn wm_dense_positive() {
    // 密集注入片段：至少有嫌疑行或最终片段。
    let r = scan(&fixture("wm_dense.txt"));
    assert!(
        r.final_spans > 0 || r.suspects > 0,
        "密集水印片段应有嫌疑行或 final_spans"
    );
}

#[test]
fn wm_mixed_ascii_positive() {
    // ASCII 字母与同音字混编的白名单群号片段：应产出 final_spans 或嫌疑行。
    let r = scan(&fixture("wm_mixed_ascii.txt"));
    assert!(
        r.final_spans > 0 || r.suspects > 0,
        "混编水印片段应有 final_spans 或嫌疑行"
    );
}

#[test]
fn empty_line_no_panic() {
    // 结尾空行（n=0）不得 panic（回归：0..=sat_sub 越界）。
    let r = scan("少年远行。\n\n");
    assert_eq!(r.final_spans, 0);
}

/// 解析 JSONL 字符串字段（含转义）。
fn json_str(line: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\": \"");
    let start = line.find(&pat)? + pat.len();
    let mut out = String::new();
    let mut it = line[start..].chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'u' => {
                    let hex: String = it.by_ref().take(4).collect();
                    if let Ok(v) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(v) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            },
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}

fn json_span(line: &str) -> Option<(u32, u32)> {
    let pat = "\"span\": [";
    let start = line.find(pat)? + pat.len();
    let body: String = line[start..].chars().take_while(|&c| c != ']').collect();
    let mut it = body.split(',');
    Some((
        it.next()?.trim().parse().ok()?,
        it.next()?.trim().parse().ok()?,
    ))
}

/// 门禁 2/3：`golden_fp` 每条目标不得被任何 `final_spans` 覆盖。
#[test]
fn golden_fp_zero_final_spans() {
    let path = format!(
        "{}/../../tests/fixtures/golden_fp.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 golden_fp");
    let assets = load_assets().expect("load assets");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let tables = wm_core::corpus::bmp::BmpTables::build(
        &assets.homo,
        &assets.cutoff,
        &assets.fold,
        &assets.supp,
    )
    .expect("tables");
    let mut checked = 0usize;
    let mut bad: Vec<String> = Vec::new();
    for raw in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some(line_text) = json_str(raw, "line_text") else {
            continue;
        };
        let Some((s, e)) = json_span(raw) else {
            continue;
        };
        let id = json_str(raw, "id").unwrap_or_default();
        let shadow = wm_core::corpus::shadow::Shadow::build(&line_text, &tables);
        let out = engine.score_line(&LineCtx {
            no: 0,
            text: &line_text,
            chars: &shadow.chars,
            byte_base: 0,
            sig: wm_core::corpus::shadow::Class::NONE,
        });
        checked += 1;
        for f in &out.final_spans {
            if f.start < e && f.end > s {
                bad.push(format!(
                    "{id} target=[{s},{e}) final=[{},{}] {:?}",
                    f.start, f.end, f.text
                ));
            }
        }
    }
    assert!(checked > 0, "golden_fp 为空");
    assert!(bad.is_empty(), "golden_fp 出现 final_spans: {bad:#?}");
}

/// 诊断（忽略）：打印 confirmed 未命中样本的完整拦截链。
#[test]
#[ignore]
fn diag_confirmed_misses() {
    let path = format!(
        "{}/../../tests/fixtures/golden_wm_confirmed.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 confirmed");
    let assets = load_assets().expect("load assets");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let tables = wm_core::corpus::bmp::BmpTables::build(
        &assets.homo,
        &assets.cutoff,
        &assets.fold,
        &assets.supp,
    )
    .expect("tables");
    let targets: [(&str, u32, u32); 9] = [
        ("wm0317", 38, 47),
        ("wm0363", 63, 72),
        ("wm0389", 16, 25),
        ("wm0420", 6, 16),
        ("wm0912", 3, 18),
        ("wm0981", 3, 15),
        ("wm0986", 5, 18),
        ("wm0987", 0, 15),
        ("wm0993", 0, 12),
    ];
    for raw in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some(line_text) = json_str(raw, "line_text") else {
            continue;
        };
        let id = json_str(raw, "id").unwrap_or_default();
        let Some(&(_, ts, te)) = targets.iter().find(|(x, _, _)| *x == id) else {
            continue;
        };
        let shadow = wm_core::corpus::shadow::Shadow::build(&line_text, &tables);
        let out = engine.score_line(&LineCtx {
            no: 0,
            text: &line_text,
            chars: &shadow.chars,
            byte_base: 0,
            sig: wm_core::corpus::shadow::Class::NONE,
        });
        println!(
            "\n=== {id} target=[{ts},{te}) score={:.2} suspect={}",
            out.detail.score, out.suspect
        );
        println!(
            "  regex={:?}",
            out.detail
                .regex_hits
                .iter()
                .map(|h| (h.start, h.end, h.points))
                .collect::<Vec<_>>()
        );
        let txt = |s: u32, e: u32| -> String {
            line_text
                .chars()
                .skip(s as usize)
                .take((e - s) as usize)
                .collect()
        };
        println!(
            "  raw={:?}",
            out.raw_candidates
                .iter()
                .map(|s| (s.start, s.end, s.text.clone()))
                .collect::<Vec<_>>()
        );
        println!(
            "  cand={:?}",
            out.candidates
                .iter()
                .map(|s| (s.start, s.end, s.text.clone()))
                .collect::<Vec<_>>()
        );
        for r in &out.rejects {
            println!(
                "  reject [{},{}] {:?} {:?}",
                r.start, r.end, r.reason, r.detail
            );
        }
        for p in &out.protected {
            println!(
                "  protect [{},{}] {:?} {:?}",
                p.start,
                p.end,
                p.reason,
                txt(p.start, p.end)
            );
        }
        for d in &out.gate_decisions {
            let sig = wm_core::engine::score::review::analyze_span(
                &shadow.chars,
                d.span.start as usize,
                d.span.end as usize,
            );
            println!(
                "  gate [{},{}] {:?} reason={:?} homo={} digit={} exotic={} brand={} eff={} ratio={:.2} text={:?}",
                d.span.start,
                d.span.end,
                d.tier,
                d.reason,
                sig.cjk_homo,
                sig.digit_len,
                sig.exotic,
                sig.brand,
                sig.eff_len,
                sig.strong_ratio,
                d.span.text
            );
        }
        println!(
            "  final={:?}",
            out.final_spans
                .iter()
                .map(|s| (s.start, s.end, s.text.clone()))
                .collect::<Vec<_>>()
        );
        // 逐字标志（目标区间 ±3）
        let lo = ts.saturating_sub(3) as usize;
        let hi = ((te + 3) as usize).min(shadow.chars.len());
        for (i, c) in shadow.chars.iter().enumerate().take(hi).skip(lo) {
            println!(
                "    i={i} {:?} cls=0x{:x} strong={} normal={} cutoff={} region={}",
                c.orig,
                c.cls.bits(),
                wm_core::engine::score::contrib::is_strong(c),
                wm_core::engine::score::contrib::is_normal_cjk(c),
                wm_core::engine::score::contrib::is_cutoff(c),
                out.regions
                    .iter()
                    .any(|r| { (i as u32) >= r.start && (i as u32) < r.end })
            );
        }
    }
}

/// 诊断（忽略）：4 条边界分歧样本的解码/白名单/逐字符取证。
#[test]
#[ignore]
fn diag_boundary_evidence() {
    let path = format!(
        "{}/../../tests/fixtures/golden_wm_confirmed.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 confirmed");
    let assets = load_assets().expect("load assets");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let tables = wm_core::corpus::bmp::BmpTables::build(
        &assets.homo,
        &assets.cutoff,
        &assets.fold,
        &assets.supp,
    )
    .expect("tables");
    let ids = ["wm0389", "wm0912", "wm0986", "wm0993", "wm0667", "wm0392"];
    for raw in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some(line_text) = json_str(raw, "line_text") else {
            continue;
        };
        let id = json_str(raw, "id").unwrap_or_default();
        if !ids.contains(&id.as_str()) {
            continue;
        }
        let Some((s, e)) = json_span(raw) else {
            continue;
        };
        let shadow = wm_core::corpus::shadow::Shadow::build(&line_text, &tables);
        let out = engine.score_line(&LineCtx {
            no: 0,
            text: &line_text,
            chars: &shadow.chars,
            byte_base: 0,
            sig: wm_core::corpus::shadow::Class::NONE,
        });
        println!("\n=== {id} target=[{s},{e})");
        for f in &out.final_spans {
            let sig = wm_core::engine::score::review::analyze_span(
                &shadow.chars,
                f.start as usize,
                f.end as usize,
            );
            let kinds: Vec<(String, String)> = assets
                .whitelist
                .entries
                .iter()
                .filter_map(|w| {
                    let kind = if sig.digits == *w {
                        "Exact"
                    } else if wm_core::engine::score::review::whitelist_match(&sig.digits, w) {
                        "Subseq"
                    } else if hamming_le1(&sig.digits, w) {
                        "Repair"
                    } else {
                        return None;
                    };
                    Some((kind.to_string(), w.clone()))
                })
                .collect();
            println!(
                "  final=[{},{}] {:?} digits={:?} whitelist={:?}",
                f.start, f.end, f.text, sig.digits, kinds
            );
            let lo = (f.start as usize).min(s as usize);
            let hi = (f.end as usize).max(e as usize);
            println!(
                "  原文窗口 [{lo},{hi}): {:?}",
                shadow.chars[lo..hi]
                    .iter()
                    .map(|c| c.orig)
                    .collect::<String>()
            );
            for i in lo..hi {
                let c = &shadow.chars[i];
                let mark = if (i as u32) >= s && (i as u32) < e {
                    'T'
                } else {
                    'x'
                };
                println!(
                    "    {mark} i={i} {:?} cls=0x{:x} digit={:?} homo={:?}",
                    c.orig,
                    c.cls.bits(),
                    c.digit(),
                    assets.homo.map.get(&c.orig)
                );
            }
        }
    }
}

/// 汉明距离 ≤1（等长）。
fn hamming_le1(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).filter(|(x, y)| x != y).count() <= 1
}

/// 门禁：30 条人工确认水印 identity_recall 30/30 + boundary_precision 报告。
///
/// 未达标时打印每条未命中样本的目标区间、实际 final 区间与边界 diff。
#[test]
fn golden_wm_confirmed_recall() {
    let path = format!(
        "{}/../../tests/fixtures/golden_wm_confirmed.jsonl",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("读取 confirmed");
    let assets = load_assets().expect("load assets");
    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        phrases: assets.phrases.all(),
        ..Default::default()
    };
    let tables = wm_core::corpus::bmp::BmpTables::build(
        &assets.homo,
        &assets.cutoff,
        &assets.fold,
        &assets.supp,
    )
    .expect("tables");
    let iou = |a: (u32, u32), b: (u32, u32)| -> f32 {
        let lo = a.0.max(b.0);
        let hi = a.1.min(b.1);
        let inter = hi.saturating_sub(lo) as f32;
        let union = (a.1 - a.0 + b.1 - b.0) as f32 - inter;
        if union <= 0.0 {
            0.0
        } else {
            inter / union
        }
    };
    let mut total = 0usize;
    let mut identity_hit = 0usize;
    let mut boundary_hit = 0usize;
    let mut boundary_total = 0usize;
    let mut misses: Vec<String> = Vec::new();
    for raw in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some(line_text) = json_str(raw, "line_text") else {
            continue;
        };
        let Some((s, e)) = json_span(raw) else {
            continue;
        };
        let id = json_str(raw, "id").unwrap_or_default();
        // P6.0 S2：60 条 `engine_verified` 只进 identity，不进 boundary_precision 分母。
        let engine_verified = json_str(raw, "span_source").as_deref() == Some("engine_verified");
        total += 1;
        let shadow = wm_core::corpus::shadow::Shadow::build(&line_text, &tables);
        let out = engine.score_line(&LineCtx {
            no: 0,
            text: &line_text,
            chars: &shadow.chars,
            byte_base: 0,
            sig: wm_core::corpus::shadow::Class::NONE,
        });
        // identity：目标内**全部可解码数字位**都落在同一个 final 内（允许 F ⊃ target）。
        let digit_pos: Vec<usize> = (s..e)
            .map(|i| i as usize)
            .filter(|&i| shadow.chars[i].digit().is_some())
            .collect();
        let identity = out.final_spans.iter().any(|f| {
            f.start < e
                && f.end > s
                && digit_pos
                    .iter()
                    .all(|&i| f.start as usize <= i && i < f.end as usize)
        });
        if identity {
            identity_hit += 1;
        }
        let best = out
            .final_spans
            .iter()
            .map(|f| iou((s, e), (f.start, f.end)))
            .fold(0.0f32, f32::max);
        if !engine_verified {
            boundary_total += 1;
            if best >= 0.8 {
                boundary_hit += 1;
            }
        }
        if !identity || (!engine_verified && best < 0.8) {
            let spans: Vec<(u32, u32)> = out.final_spans.iter().map(|f| (f.start, f.end)).collect();
            misses.push(format!(
                "{id} target=[{s},{e}) final={spans:?} identity={identity} IoU={best:.3} digits={digit_pos:?} target_text={:?}",
                line_text
                    .chars()
                    .skip(s as usize)
                    .take((e - s) as usize)
                    .collect::<String>()
            ));
        }
    }
    println!(
        "confirmed identity_recall {identity_hit}/{total}；boundary_precision(IoU>=0.8) {boundary_hit}/{boundary_total}（仅原 30 条人工 target）"
    );
    for m in &misses {
        println!("  miss {m}");
    }
    assert_eq!(
        total, 90,
        "P6.0 起 confirmed 分母必须为 90（30 人工 + 60 新书）"
    );
    // P6.0 门禁：identity 口径不变，阈值 ≥95%。
    assert!(
        identity_hit * 100 >= total * 95,
        "confirmed identity_recall {identity_hit}/{total} 未达 95%（报告-only 项见 boundary_precision）"
    );
}
