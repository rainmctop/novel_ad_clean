//! wm-cli：命令行宿主（P2 阶段实现 `scan` 子命令，**只检测不删除**）。
//!
//! 边界：**只做 IO 与展示**，判定全部委托 `wm-core`。交互式宿主（进度条 / 分级清单 /
//! dry-run）属 P5，本阶段仅提供 `scan` 的批处理输出。

use std::fmt::Write as _;
use std::process::ExitCode;

use wm_core::arbiter::gate1::ProtectReason;
use wm_core::config::Config;
use wm_core::corpus::shadow::Class;
use wm_core::corpus::Corpus;
use wm_core::engine::score::{ScoreEngine, ScoreOut};
use wm_core::engine::LineCtx;

/// 单行扫描记录（JSON 用）。
struct LineRec {
    no: u32,
    score: f32,
    suspect: bool,
    raw: Vec<(u32, u32, String)>,
    regions: Vec<(u32, u32, String)>,
    candidates: Vec<(u32, u32, String)>,
    final_spans: Vec<(u32, u32, String)>,
    tier_c_count: u32,
    protected: Vec<(u32, u32, String)>,
    gate1: Vec<String>,
    rejects: Vec<String>,
}

/// 汇总统计。
#[derive(Default)]
struct Summary {
    total_lines: u64,
    suspect_lines: u64,
    raw_candidate_count: u64,
    candidate_count: u64,
    final_span_count: u64,
    tier_c_count: u64,
    protected_count: u64,
    reject_count: u64,
    gate1_counts: Vec<(String, u64)>,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("scan") => cmd_scan(&args[1..]),
        Some("-h") | Some("--help") => {
            usage();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("错误：未知命令 `{other}`");
            usage();
            ExitCode::from(2)
        }
        None => {
            usage();
            ExitCode::from(2)
        }
    }
}

fn usage() {
    println!(
        "wm — 小说水印清除工具（P2：只检测不删除）\n\n\
         用法：\n  \
         wm scan <book.txt> [--json out.json] [--profile] [--threshold N]\n\n\
         选项：\n  \
         --json <path>    将逐行结果写入 JSON\n  \
         --profile        打印画像草稿（密度/周期/ASCII/颜文字）\n  \
         --threshold <N>  覆盖嫌疑行分数阈值（默认 {}）",
        wm_core::engine::score::SUSPECT_THRESHOLD
    );
}

fn cmd_scan(args: &[String]) -> ExitCode {
    let mut book: Option<String> = None;
    let mut json_path: Option<String> = None;
    let mut want_profile = false;
    let mut threshold: Option<f32> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                i += 1;
                match args.get(i) {
                    Some(v) => json_path = Some(v.clone()),
                    None => {
                        eprintln!("错误：--json 缺少参数");
                        return ExitCode::from(2);
                    }
                }
            }
            "--profile" => want_profile = true,
            "--threshold" => {
                i += 1;
                match args.get(i).and_then(|s| s.parse::<f32>().ok()) {
                    Some(v) => threshold = Some(v),
                    None => {
                        eprintln!("错误：--threshold 需要一个数字");
                        return ExitCode::from(2);
                    }
                }
            }
            other if !other.starts_with("--") => book = Some(other.to_string()),
            other => {
                eprintln!("错误：未知参数 `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(book) = book else {
        eprintln!("错误：缺少输入文件\n用法：wm scan <book.txt> [--json out.json] [--profile] [--threshold N]");
        return ExitCode::from(2);
    };

    match run_scan(&book, json_path.as_deref(), want_profile, threshold) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("错误：{msg}");
            ExitCode::FAILURE
        }
    }
}

fn run_scan(
    book: &str,
    json_path: Option<&str>,
    want_profile: bool,
    threshold: Option<f32>,
) -> Result<(), String> {
    let t0 = std::time::Instant::now();

    let assets = wm_assets::load_assets().map_err(|e| format!("资产加载失败：{e}"))?;
    let bytes = std::fs::read(book).map_err(|e| format!("读取 `{book}` 失败：{e}"))?;
    let cfg = Config::default();
    let corpus =
        Corpus::prepare(&bytes, &assets, &cfg).map_err(|e| format!("语料预处理失败：{e}"))?;
    let t_prepare = t0.elapsed();
    let mut t_score = std::time::Duration::ZERO;
    let mut t_rec = std::time::Duration::ZERO;

    let mut engine = ScoreEngine::default();
    engine.annotate_cfg = cfg.annotate.clone();
    if let Some(t) = threshold {
        engine.threshold = t;
    }
    engine.whitelist = assets.whitelist.entries.clone();
    let t_profile_start = std::time::Instant::now();
    let profile = wm_core::profile::pass_a::analyze(
        &corpus.text,
        &corpus.shadow,
        &corpus.lines,
        &cfg,
        &engine,
    )
    .map_err(|e| format!("画像分析失败：{e}"))?;
    let t_profile = t_profile_start.elapsed();

    let shadow = &corpus.shadow;
    let lines = &corpus.lines;
    let total_lines = lines.len();

    let mut summary = Summary {
        total_lines: total_lines as u64,
        ..Default::default()
    };

    // 全书 ASCII / 颜文字浓度（一次统计）。
    let mut ascii_cnt: u64 = 0;
    let mut emoticon_cnt: u64 = 0;
    for sch in shadow.chars.iter() {
        if sch.cls.contains(Class::ASCII) {
            ascii_cnt += 1;
        }
        if sch.cls.contains(Class::EMOTICON) {
            emoticon_cnt += 1;
        }
    }
    let total_cp = shadow.chars.len().max(1) as u64;

    let mut recs: Vec<LineRec> = Vec::new();
    let mut suspect_line_nos: Vec<u32> = Vec::new();

    let total_chars = shadow.chars.len();
    for l in 0..total_lines {
        let s = lines.starts[l] as usize;
        let mut ce = lines.starts[l + 1] as usize;
        // 行范围的尾部换行不计入正文。
        if ce > s && shadow.chars[ce - 1].orig == '\n' {
            ce -= 1;
        }
        if ce > s && shadow.chars[ce - 1].orig == '\r' {
            ce -= 1;
        }
        let chars = &shadow.chars[s..ce];
        // 原文按字节切片复用（不再逐行重建 String）。
        let bs = lines.byte_starts[l] as usize;
        let be = if ce < total_chars {
            shadow.chars[ce].byte as usize
        } else {
            corpus.text.len()
        };
        let text: &str = &corpus.text[bs..be];
        let ctx = LineCtx {
            no: l as u32,
            text,
            chars,
            byte_base: lines.byte_starts[l],
            sig: lines.sigs[l],
        };
        let out = {
            let _t = std::time::Instant::now();
            let o = engine.score_line(&ctx, &assets, &profile);
            t_score += _t.elapsed();
            o
        };

        let rec = {
            let _t = std::time::Instant::now();
            let r = build_rec(l as u32, &out, chars);
            t_rec += _t.elapsed();
            r
        };
        if rec.suspect {
            summary.suspect_lines += 1;
            suspect_line_nos.push(l as u32);
        }
        summary.raw_candidate_count += rec.raw.len() as u64;
        summary.candidate_count += rec.candidates.len() as u64;
        summary.final_span_count += rec.final_spans.len() as u64;
        summary.tier_c_count += out.tier_c_count as u64;
        summary.protected_count += rec.protected.len() as u64;
        summary.reject_count += rec.rejects.len() as u64;
        for g in &rec.gate1 {
            if let Some(slot) = summary.gate1_counts.iter_mut().find(|(k, _)| k == g) {
                slot.1 += 1;
            } else {
                summary.gate1_counts.push((g.clone(), 1));
            }
        }

        // stdout：仅打印有信号的行，避免长书刷屏。
        if rec.suspect
            || !rec.candidates.is_empty()
            || !rec.final_spans.is_empty()
            || !rec.protected.is_empty()
        {
            print_line(&rec);
        }
        recs.push(rec);
    }

    let elapsed = t0.elapsed();
    eprintln!(
        "[TIMING] prepare(ms)={:.3} profile(ms)={:.3} score(ms)={:.3} rec(ms)={:.3}",
        t_prepare.as_secs_f64() * 1000.0,
        t_profile.as_secs_f64() * 1000.0,
        t_score.as_secs_f64() * 1000.0,
        t_rec.as_secs_f64() * 1000.0
    );
    let ns_per_char = if total_cp > 0 {
        elapsed.as_nanos() as f64 / total_cp as f64
    } else {
        0.0
    };

    // 汇总
    println!("\n==== 汇总 ====");
    println!("输入文件        : {book}");
    println!("编码            : {:?}", corpus.encoding);
    println!("总行数          : {}", summary.total_lines);
    println!("总码点数        : {}", shadow.chars.len());
    println!("隐形清除        : {}", corpus.invisible_removed);
    println!("嫌疑行数        : {}", summary.suspect_lines);
    println!("raw_candidates  : {}", summary.raw_candidate_count);
    println!("候选数(复核前)  : {}", summary.candidate_count);
    println!("final_spans     : {}", summary.final_span_count);
    println!("Tier::C 数      : {}", summary.tier_c_count);
    println!("Protected 数    : {}", summary.protected_count);
    println!("rejects         : {}", summary.reject_count);
    let mut g1 = summary.gate1_counts.clone();
    g1.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("Gate1 命中分布  :");
    for (k, v) in &g1 {
        println!("    {k:<20} {v}");
    }
    println!("耗时            : {:.3} ms", elapsed.as_secs_f64() * 1000.0);
    println!("ns / char       : {ns_per_char:.2}");

    if want_profile {
        let density = summary.suspect_lines as f64 / summary.total_lines.max(1) as f64;
        let (mode_diff, mode_ratio) = period_mode(&suspect_line_nos);
        println!("\n==== 画像 ====");
        println!("运行模式              : {:?}", profile.mode);
        println!(
            "Pass A 密度/周期       : {:.4} / {:.4}",
            profile.density, profile.period_ratio
        );
        println!(
            "词组表                : 手写={} 自统计凝聚={} 扩展保护新增={}",
            assets.phrases.iter().count(),
            profile.cohesion.cohesive.len(),
            profile.cohesion.common.len()
        );
        println!("注入密度(嫌疑行/总行) : {density:.4}");
        println!("行号差分众数          : {mode_diff} (占比 {mode_ratio:.4})");
        println!(
            "ASCII 浓度            : {:.4}",
            ascii_cnt as f64 / total_cp as f64
        );
        println!(
            "颜文字浓度            : {:.4}",
            emoticon_cnt as f64 / total_cp as f64
        );
    }

    if let Some(path) = json_path {
        let json = to_json(book, &summary, &recs, ns_per_char);
        std::fs::write(path, json).map_err(|e| format!("写入 `{path}` 失败：{e}"))?;
        println!("\nJSON 已写入：{path}");
    }

    Ok(())
}

/// 构造单行记录。
fn build_rec(no: u32, out: &ScoreOut, chars: &[wm_core::corpus::shadow::Sch]) -> LineRec {
    let to_pairs = |spans: &[wm_core::report::Span]| -> Vec<(u32, u32, String)> {
        spans
            .iter()
            .map(|s| (s.start, s.end, s.text.clone()))
            .collect()
    };
    let raw = to_pairs(&out.raw_candidates);
    let regions = to_pairs(&out.regions);
    let candidates = to_pairs(&out.candidates);
    let final_spans = to_pairs(&out.final_spans);
    let protected: Vec<(u32, u32, String)> = out
        .protected
        .iter()
        .map(|p| {
            let s = p.start as usize;
            let e = (p.end as usize).min(chars.len());
            let text: String = chars
                .get(s..e)
                .unwrap_or(&[])
                .iter()
                .map(|c| c.orig)
                .collect();
            (p.start, p.end, text)
        })
        .collect();
    let gate1: Vec<String> = out
        .protected
        .iter()
        .map(|p| reason_name(p.reason).to_string())
        .collect();
    let rejects: Vec<String> = out
        .rejects
        .iter()
        .map(|r| {
            format!(
                "[{}..{}]{} {}",
                r.start,
                r.end,
                reject_reason_name(r.reason),
                r.detail.clone().unwrap_or_default()
            )
        })
        .collect();
    LineRec {
        no,
        score: out.detail.score,
        suspect: out.suspect,
        raw,
        regions,
        candidates,
        final_spans,
        tier_c_count: out.tier_c_count,
        protected,
        gate1,
        rejects,
    }
}

/// 打印单行信号。
fn print_line(rec: &LineRec) {
    let fmt = |v: &[(u32, u32, String)]| -> String {
        if v.is_empty() {
            "-".into()
        } else {
            v.iter()
                .map(|(s, e, t)| format!("[{s}..{e}]{t:?}"))
                .collect::<Vec<_>>()
                .join(" ")
        }
    };
    println!(
        "L{:<6} score={:>6.2} suspect={} raw={} cand={} final={} protected={}",
        rec.no,
        rec.score,
        if rec.suspect { "Y" } else { "n" },
        fmt(&rec.raw),
        fmt(&rec.candidates),
        fmt(&rec.final_spans),
        fmt(&rec.protected),
    );
}

/// 嫌疑行号差分众数及占比。
fn period_mode(nos: &[u32]) -> (i64, f64) {
    if nos.len() < 2 {
        return (0, 0.0);
    }
    use std::collections::HashMap;
    let mut hist: HashMap<i64, u64> = HashMap::new();
    for w in nos.windows(2) {
        let d = w[1] as i64 - w[0] as i64;
        *hist.entry(d).or_insert(0) += 1;
    }
    let total: u64 = hist.values().sum();
    let (&mode, &cnt) = hist
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .unwrap_or((&0, &0));
    (mode, cnt as f64 / total.max(1) as f64)
}

/// `ProtectReason` → 稳定名称（JSON / 汇总键）。
fn reason_name(r: ProtectReason) -> &'static str {
    match r {
        ProtectReason::LineExempt => "LineExempt",
        ProtectReason::VersionNumber => "VersionNumber",
        ProtectReason::Measurement => "Measurement",
        ProtectReason::DatePlaceholder => "DatePlaceholder",
        ProtectReason::ItemCount => "ItemCount",
        ProtectReason::PureAscii => "PureAscii",
        ProtectReason::MathFormula => "MathFormula",
        ProtectReason::Japanese => "Japanese",
        ProtectReason::Honorific => "Honorific",
        ProtectReason::RomanLabel => "RomanLabel",
        ProtectReason::EmoticonParen => "EmoticonParen",
        ProtectReason::EmoticonMirror => "EmoticonMirror",
        ProtectReason::EmoticonGrammar => "EmoticonGrammar",
        ProtectReason::NoCjkHomophone => "NoCjkHomophone",
    }
}

/// `RejectReason` → 稳定名称。
fn reject_reason_name(r: wm_core::trace::RejectReason) -> &'static str {
    use wm_core::trace::RejectReason as RR;
    match r {
        RR::LowStrong => "LowStrong",
        RR::TooShort => "TooShort",
        RR::Vetoed => "Vetoed",
        RR::Protected => "Protected",
        RR::DeadRegion => "DeadRegion",
        RR::NoAnchor => "NoAnchor",
        RR::NonWatermark => "NonWatermark",
        RR::Cohesion => "Cohesion",
        RR::Island => "Island",
        RR::Regrow => "Regrow",
        RR::Limit => "Limit",
    }
}

/// 手写 JSON 序列化（零依赖）。
fn to_json(book: &str, summary: &Summary, recs: &[LineRec], ns_per_char: f64) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "  \"file\": {},", jstr(book));
    let _ = writeln!(out, "  \"total_lines\": {},", summary.total_lines);
    let _ = writeln!(out, "  \"suspect_lines\": {},", summary.suspect_lines);
    let _ = writeln!(
        out,
        "  \"raw_candidate_count\": {},",
        summary.raw_candidate_count
    );
    let _ = writeln!(out, "  \"candidate_count\": {},", summary.candidate_count);
    let _ = writeln!(out, "  \"final_span_count\": {},", summary.final_span_count);
    let _ = writeln!(out, "  \"protected_count\": {},", summary.protected_count);
    let _ = writeln!(out, "  \"reject_count\": {},", summary.reject_count);
    let _ = writeln!(out, "  \"ns_per_char\": {:.4},", ns_per_char);
    let _ = write!(out, "  \"gate1_counts\": {{");
    for (idx, (k, v)) in summary.gate1_counts.iter().enumerate() {
        if idx > 0 {
            let _ = write!(out, ", ");
        }
        let _ = write!(out, "{}: {}", jstr(k), v);
    }
    let _ = writeln!(out, "}},");
    let _ = writeln!(out, "  \"lines\": [");
    for (idx, r) in recs.iter().enumerate() {
        let _ = write!(
            out,
            "    {{\"line\": {}, \"score\": {:.4}, \"suspect\": {}",
            r.no, r.score, r.suspect
        );
        write_spans(&mut out, "raw_candidates", &r.raw);
        write_spans(&mut out, "regions", &r.regions);
        write_spans(&mut out, "candidates", &r.candidates);
        write_spans(&mut out, "final_spans", &r.final_spans);
        let _ = write!(out, ", \"tier_c_count\": {}", r.tier_c_count);
        write_spans(&mut out, "protected", &r.protected);
        let _ = write!(out, ", \"rejects\": [");
        for (j, jr) in r.rejects.iter().enumerate() {
            if j > 0 {
                let _ = write!(out, ", ");
            }
            let _ = write!(out, "{}", jstr(jr));
        }
        let _ = write!(out, "], \"gate1\": [");
        for (j, g) in r.gate1.iter().enumerate() {
            if j > 0 {
                let _ = write!(out, ", ");
            }
            let _ = write!(out, "{}", jstr(g));
        }
        let _ = write!(out, "]}}");
        if idx + 1 < recs.len() {
            let _ = write!(out, ",");
        }
        let _ = writeln!(out);
    }
    let _ = write!(out, "  ]\n}}\n");
    out
}

/// 写一个 span 数组字段 `, "<key>": [ ... ]`。
fn write_spans(out: &mut String, key: &str, v: &[(u32, u32, String)]) {
    let _ = write!(out, ", \"{key}\": [");
    for (j, (s, e, t)) in v.iter().enumerate() {
        if j > 0 {
            let _ = write!(out, ", ");
        }
        let _ = write!(
            out,
            "{{\"start\": {s}, \"end\": {e}, \"text\": {}}}",
            jstr(t)
        );
    }
    let _ = write!(out, "]");
}

/// JSON 字符串字面量转义。
fn jstr(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
