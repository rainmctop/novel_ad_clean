//! P2 硬指标门禁：干净书 / FP / 颜文字 fixture 候选必须为 0。
//!
//! 指标 1/2/3（一票否决）：任何非零候选即 fail。
//! 水印片段做正例 sanity（召回证据）。

use wm_assets::load_assets;
use wm_core::config::Config;
use wm_core::corpus::Corpus;
use wm_core::engine::score::{ScoreEngine, ScoreOut};
use wm_core::engine::LineCtx;

/// 扫描结果：候选数、最终片段数、嫌疑行数。
struct Scan {
    candidates: usize,
    final_spans: usize,
    suspects: usize,
}

/// 对文本逐行跑完整计分管线（含 Gate1 与 CLI 同源白名单）。
fn score_lines(text: &str) -> Vec<ScoreOut> {
    let assets = load_assets().expect("load assets");
    let cfg = Config::default();
    let corpus = Corpus::prepare(text.as_bytes(), &assets, &cfg).expect("prepare corpus");
    let mut engine = ScoreEngine::default();
    engine.whitelist = assets.whitelist.entries.clone();
    engine.annotate_cfg = cfg.annotate.clone();
    let profile = wm_core::profile::pass_a::analyze(
        &corpus.text,
        &corpus.shadow,
        &corpus.lines,
        &cfg,
        &engine,
    )
    .expect("profile");
    let lines = &corpus.lines;
    let mut out = Vec::with_capacity(lines.len());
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
        let bs = lines.byte_starts[l] as usize;
        let be = if e < corpus.shadow.chars.len() {
            corpus.shadow.chars[e].byte as usize
        } else {
            corpus.text.len()
        };
        let ctx = LineCtx {
            no: l as u32,
            text: &corpus.text[bs..be],
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        };
        out.push(engine.score_line(&ctx, &assets, &profile));
    }
    out
}

/// 对文本跑完整计分管线（含 Gate1 保护）。
fn scan(text: &str) -> Scan {
    let mut r = Scan {
        candidates: 0,
        final_spans: 0,
        suspects: 0,
    };
    for out in score_lines(text) {
        r.candidates += out.candidates.len();
        r.final_spans += out.final_spans.len();
        r.suspects += usize::from(out.suspect);
    }
    r
}

fn fixture(name: &str) -> String {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("读取 {path} 失败: {e}"))
}

struct Golden {
    id: String,
    line_text: String,
    span: (u32, u32),
}

fn golden(name: &str) -> Vec<Golden> {
    fixture(name)
        .lines()
        .enumerate()
        .map(|(i, line)| parse_golden(line).unwrap_or_else(|e| panic!("{name} 第{}行: {e}", i + 1)))
        .collect()
}

/// 读取生成器固定字段顺序的 JSONL；只反转义 `build_golden::jstr` 会产生的转义。
fn parse_golden(line: &str) -> Result<Golden, String> {
    let rest = line.strip_prefix("{\"id\": \"").ok_or("缺少 id")?;
    let (id, rest) = rest
        .split_once("\", \"line_text\": \"")
        .ok_or("缺少 line_text")?;
    let (text, rest) = rest.split_once("\", \"span\": [").ok_or("缺少 span")?;
    let (span, _) = rest.split_once(']').ok_or("span 未闭合")?;
    let nums: Vec<u32> = span
        .split(',')
        .map(|v| {
            v.trim()
                .parse::<u32>()
                .map_err(|_| "span 非整数".to_string())
        })
        .collect::<Result<_, _>>()?;
    if nums.len() != 2 {
        return Err("span 必须有两个元素".into());
    }
    Ok(Golden {
        id: id.to_string(),
        line_text: unescape_json(text)?,
        span: (nums[0], nums[1]),
    })
}

fn unescape_json(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next().ok_or("孤立反斜杠")? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let hex: String = (0..4)
                    .map(|_| it.next().ok_or("短 Unicode 转义"))
                    .collect::<Result<_, _>>()?;
                let cp = u32::from_str_radix(&hex, 16).map_err(|_| "非法 Unicode 转义")?;
                out.push(char::from_u32(cp).ok_or("非法 Unicode 码点")?);
            }
            other => return Err(format!("不支持的转义 \\{other}")),
        }
    }
    Ok(out)
}

fn score_fixtures(fixtures: &[Golden]) -> Vec<ScoreOut> {
    let text = fixtures
        .iter()
        .map(|f| f.line_text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let out = score_lines(&text);
    assert_eq!(out.len(), fixtures.len(), "fixture 行数必须保持一致");
    out
}

fn iou(a: (u32, u32), b: (u32, u32)) -> f64 {
    let inter = b.1.min(a.1).saturating_sub(b.0.max(a.0)) as f64;
    let union = (a.1 - a.0 + b.1 - b.0) as f64 - inter;
    if union > 0.0 {
        inter / union
    } else {
        0.0
    }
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
    let fixtures = golden("golden_fp.jsonl");
    assert!(!fixtures.is_empty(), "golden_fp 不得为空");
    let outputs = score_fixtures(&fixtures);
    let failures: Vec<String> = fixtures
        .iter()
        .zip(&outputs)
        .filter(|(_, out)| !out.final_spans.is_empty())
        .map(|(f, out)| format!("{}: {:?}", f.id, out.final_spans))
        .collect();
    assert!(
        failures.is_empty(),
        "golden_fp 必须全部 final_spans=0；失败 {} 条：\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
#[ignore = "自动筛选正样本须先完成 tools/golden_sample_review.txt 人工确认"]
fn golden_wm_recall_at_least_95_percent() {
    let fixtures = golden("golden_wm.jsonl");
    assert!(fixtures.len() >= 100, "golden_wm 至少需要 100 条");
    let outputs = score_fixtures(&fixtures);
    let failures: Vec<String> = fixtures
        .iter()
        .zip(&outputs)
        .filter(|(f, out)| {
            !out.final_spans
                .iter()
                .any(|s| iou(f.span, (s.start, s.end)) >= 0.8)
        })
        .map(|(f, out)| {
            let target = &f.line_text;
            format!(
                "{}: span={:?} raw={:?} candidates={:?} final={:?} tier_c={} protected={:?} rejects={:?} line={target}",
                f.id,
                f.span,
                out.raw_candidates,
                out.candidates,
                out.final_spans,
                out.tier_c_count,
                out.protected,
                out.rejects
            )
        })
        .collect();
    let recalled = fixtures.len() - failures.len();
    let recall = recalled as f64 / fixtures.len() as f64;
    assert!(
        recall >= 0.95,
        "golden_wm 召回 {recalled}/{} = {:.2}% (<95%)；失败样本（最多10条）：\n{}",
        fixtures.len(),
        recall * 100.0,
        failures
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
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
