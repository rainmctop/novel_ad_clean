//! wm-wasm：浏览器/Worker 宿主。
//!
//! **硬约束**：判定全部委托 `wm-core`（`ScoreEngine` + `tier_for` + `interval`），
//! 本层只做「构造语境 → 收集判定 → 一次性重建 → 序列化」，不重写任何判定。
//!
//! 删改边界只在码点：`span` 一律码点下标，另导出 `cp_to_utf16` / `utf16_to_cp`
//! 供 JS 侧换算（JS 字符串是 UTF-16）。

#![cfg(feature = "wasm")]

use std::collections::BTreeMap;

use serde::Serialize;
use wasm_bindgen::prelude::*;

use wm_core::config::Config;
use wm_core::corpus::Corpus;
use wm_core::engine::score::review;
use wm_core::engine::score::ScoreEngine;
use wm_core::engine::LineCtx;
use wm_core::interval;
use wm_core::report::Tier;

/// 单条判定。
#[derive(Serialize)]
struct Verdict {
    line: u32,
    span: [u32; 2],
    tier: String,
    decoded: String,
    reason: String,
    context: [String; 2],
}

/// 统计。
#[derive(Serialize, Default)]
struct StatsDto {
    total_cp: u32,
    total_lines: u32,
    removed_cp: u32,
    removed_pct: f64,
    tier_counts: [u32; 4],
    elapsed_ms: f64,
}

/// `clean` 返回体。
#[derive(Serialize)]
struct CleanDto {
    output: String,
    report: String,
    learn: String,
    stats: StatsDto,
    verdicts: Vec<Verdict>,
}

/// `scan` 返回体。
#[derive(Serialize)]
struct ScanDto {
    stats: StatsDto,
    verdicts: Vec<Verdict>,
}

#[wasm_bindgen]
pub struct WmEngine {
    assets: wm_core::assets::Assets,
    whitelist: std::collections::HashSet<String>,
}

#[wasm_bindgen]
impl WmEngine {
    /// `artifact_json` 预留（P6 资产管线）；为空时用内置嵌入资产。
    #[wasm_bindgen(constructor)]
    pub fn new(artifact_json: Option<String>) -> Result<WmEngine, JsValue> {
        if let Some(s) = artifact_json.as_deref() {
            if !s.trim().is_empty() {
                return Err(JsValue::from_str("artifact_json 暂未实现，请留空"));
            }
        }
        let assets = wm_assets::load_assets().map_err(|e| JsValue::from_str(&e.to_string()))?;
        let whitelist = assets.whitelist.entries.clone();
        Ok(WmEngine { assets, whitelist })
    }

    /// 清洗：返回 `{output, report, learn, stats, verdicts}`。
    pub fn clean(&self, input: &str, conservative: bool, learn_db: &str) -> Result<JsValue, JsValue> {
        let (corpus, verdicts, mut stats, recs) = self.analyze(input)?;
        let merged = interval::sort_merge(recs);
        let output = interval::apply_once(&corpus.text, &corpus.shadow.chars, &merged, |t| {
            match t {
                Tier::A => true,
                Tier::B => !conservative,
                _ => false,
            }
        });
        stats.removed_cp = merged
            .iter()
            .filter(|r| matches!(r.tier, Tier::A | Tier::B))
            .map(|r| r.hi - r.lo)
            .sum();
        stats.removed_pct = if stats.total_cp == 0 {
            0.0
        } else {
            100.0 * stats.removed_cp as f64 / stats.total_cp as f64
        };
        let learn = update_learn(learn_db, &verdicts);
        let report = render_report(&verdicts, &stats);
        serde_wasm_bindgen::to_value(&CleanDto {
            output,
            report,
            learn,
            stats,
            verdicts,
        })
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// 仅检测：返回 `{stats, verdicts}`。
    pub fn scan(&self, input: &str, learn_db: &str) -> Result<JsValue, JsValue> {
        let (_, verdicts, stats, _) = self.analyze(input)?;
        let _ = update_learn(learn_db, &verdicts);
        serde_wasm_bindgen::to_value(&ScanDto { stats, verdicts })
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// 版本（含资产指纹，便于前端缓存失效）。
    pub fn version(&self) -> String {
        format!("wm-wasm {}", env!("CARGO_PKG_VERSION"))
    }
}

impl WmEngine {
    /// 公共分析路径：构造语料 → 逐行判定 → 汇总（与 CLI 同一条代码路径）。
    fn analyze(
        &self,
        input: &str,
    ) -> Result<(Corpus, Vec<Verdict>, StatsDto, Vec<interval::SpanRec>), JsValue> {
        let t0 = js_now();
        let cfg = Config::default();
        let corpus = Corpus::prepare(input.as_bytes(), &self.assets, &cfg)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut engine = ScoreEngine::default();
        engine.whitelist = self.whitelist.clone();
        engine.phrases = self.assets.phrases.all();

        let shadow = &corpus.shadow;
        let lines = &corpus.lines;
        let mut recs = Vec::new();
        let mut verdicts = Vec::new();
        let mut counts = [0u32; 4];
        for l in 0..lines.len() {
            let s = lines.starts[l] as usize;
            let mut ce = lines.starts[l + 1] as usize;
            if ce > s && shadow.chars[ce - 1].orig == '\n' {
                ce -= 1;
            }
            if ce > s && shadow.chars[ce - 1].orig == '\r' {
                ce -= 1;
            }
            let chars = &shadow.chars[s..ce];
            let bs = lines.byte_starts[l] as usize;
            let be = if ce < shadow.chars.len() {
                shadow.chars[ce].byte as usize
            } else {
                corpus.text.len()
            };
            let out = engine.score_line(&LineCtx {
                no: l as u32,
                text: &corpus.text[bs..be],
                chars,
                byte_base: lines.byte_starts[l],
                sig: lines.sigs[l],
            });
            for d in &out.gate_decisions {
                let (ds, de) = (d.span.start, d.span.end);
                if ds >= de {
                    continue;
                }
                let idx = match d.tier {
                    Tier::A => 0,
                    Tier::B => 1,
                    Tier::C => 2,
                    _ => 3,
                };
                counts[idx] += 1;
                let sig = review::analyze_span(chars, ds as usize, de as usize);
                let before: String = chars[ds.saturating_sub(20) as usize..ds as usize]
                    .iter()
                    .map(|c| c.orig)
                    .collect();
                let after: String = chars[de as usize..(de as usize + 20).min(chars.len())]
                    .iter()
                    .map(|c| c.orig)
                    .collect();
                let reason = match d.reason {
                    Some(r) => format!("{r:?}"),
                    None => match d.tier {
                        Tier::A => "白名单群号".to_string(),
                        Tier::B => "混编水印".to_string(),
                        _ => "低置信".to_string(),
                    },
                };
                if matches!(d.tier, Tier::A | Tier::B) {
                    recs.push(interval::SpanRec {
                        lo: lines.starts[l] + ds,
                        hi: lines.starts[l] + de,
                        tier: d.tier,
                        reason: reason.clone(),
                        decode: sig.digits.clone(),
                    });
                }
                verdicts.push(Verdict {
                    line: l as u32 + 1,
                    span: [ds, de],
                    tier: format!("{:?}", d.tier),
                    decoded: sig.digits,
                    reason,
                    context: [before, after],
                });
            }
        }
        let stats = StatsDto {
            total_cp: shadow.chars.len() as u32,
            total_lines: lines.len() as u32,
            removed_cp: 0,
            removed_pct: 0.0,
            tier_counts: counts,
            elapsed_ms: js_now() - t0,
        };
        Ok((corpus, verdicts, stats, recs))
    }
}

/// 学习库：按调用方传入的 TSV 累加（`群号<TAB>count`），count≥2 转正。
fn update_learn(db: &str, verdicts: &[Verdict]) -> String {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for line in db.lines() {
        let mut p = line.split('\t');
        if let (Some(g), Some(c)) = (p.next(), p.next()) {
            if let Ok(n) = c.parse::<u32>() {
                counts.insert(g.to_string(), n);
            }
        }
    }
    for v in verdicts {
        if v.tier == "A" && (9..=10).contains(&v.decoded.len()) {
            *counts.entry(v.decoded.clone()).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .map(|(g, c)| format!("{g}\t{c}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 与 CLI 报告同构（五段简版：删除/人工队列/画像）。
fn render_report(verdicts: &[Verdict], stats: &StatsDto) -> String {
    let mut s = String::new();
    let ab: Vec<&Verdict> = verdicts.iter().filter(|v| v.tier == "A" || v.tier == "B").collect();
    s.push_str(&format!("== 删除清单（共 {} 处）==\n", ab.len()));
    for v in &ab {
        s.push_str(&format!(
            "[行{}] {} 解码={}\n删除: {}\n\n",
            v.line, v.reason, v.decoded, v.decoded
        ));
    }
    let c: Vec<&Verdict> = verdicts.iter().filter(|v| v.tier == "C").collect();
    s.push_str(&format!("\n== 人工队列（Tier C，{} 处）==\n", c.len()));
    for v in c.iter().take(200) {
        s.push_str(&format!("[行{}] {}\n", v.line, v.reason));
    }
    s.push_str(&format!(
        "\n== 画像摘要 ==\n码点 {} / 行 {} / 删除 {}（{:.3}%）/ 耗时 {:.1}ms\n",
        stats.total_cp, stats.total_lines, stats.removed_cp, stats.removed_pct, stats.elapsed_ms
    ));
    s
}

fn js_now() -> f64 {
    js_sys_now()
}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn js_sys_now() -> f64 {
    // 浏览器：performance.now()；Node 亦有 performance。
    web_time()
}

#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
fn js_sys_now() -> f64 {
    0.0
}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn web_time() -> f64 {
    // 不引入 js-sys 依赖：用 Date.now() 通过 wasm_bindgen 内联 JS。
    #[wasm_bindgen(inline_js = "export function now() { return (typeof performance !== 'undefined' ? performance.now() : Date.now()); }")]
    extern "C" {
        fn now() -> f64;
    }
    unsafe { now() }
}

/// 码点 → UTF-16 下标（JS 字符串单位）。
#[wasm_bindgen]
pub fn cp_to_utf16(text: &str, cp: u32) -> u32 {
    text.chars()
        .take(cp as usize)
        .map(|c| c.len_utf16() as u32)
        .sum()
}

/// UTF-16 下标 → 码点（越界或落在代理对中间时返回最近的码点边界）。
#[wasm_bindgen]
pub fn utf16_to_cp(text: &str, u16: u32) -> u32 {
    let mut u = 0u32;
    for (i, c) in text.chars().enumerate() {
        if u >= u16 {
            return i as u32;
        }
        u += c.len_utf16() as u32;
    }
    text.chars().count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp_utf16_roundtrip_astral() {
        let text = "a𝝇b𐌍cᏅdᖇe𝛴f";
        let n = text.chars().count() as u32;
        for cp in 0..=n {
            let u = cp_to_utf16(text, cp);
            assert_eq!(utf16_to_cp(text, u), cp, "roundtrip cp={cp}");
        }
    }
}
