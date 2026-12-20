//! S5.2 金标准 fixture 生成器（`#[ignore]`，手动运行）。
//!
//! ```text
//! cargo test -p wm-assets --release --test build_golden -- --ignored --nocapture
//! ```
//!
//! 直接调用 `wm-core` 的真实分类/Gate1/闸门函数——**零口径分叉**。
//!
//! - `golden_wm.jsonl`：从 dense + tech 旧 report 的删除清单自动筛选「无歧义真水印」。
//!   条件（全部满足）：`eff_len≥8` ∧ `cjk_homophone_count≥4` ∧ 含 ≥1 编码数字/罗马字形/
//!   异体字母（或数字流命中白名单）∧ 不命中任何 Gate1 FP 模式 ∧ 首尾字符 ∉ CUTOFF。
//! - `golden_fp.jsonl`：tech report 全量条目中 `cjk_homophone_count==0` 者（断言 0 final_spans）。
//!
//! 旧 report 的 reason 串与边界**不可信**（见裁决 1）；此处只取「删除内容」做弱标注，
//! 并一律以 `wm-core` 的实时分类为准。

use std::collections::HashSet;
use std::fmt::Write as _;

use wm_assets::load_assets;
use wm_core::arbiter::gate1::{self, ProtectReason};
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Sch, Shadow};
use wm_core::engine::score::review;

/// 报告条目。
struct Entry {
    line: usize,
    deleted: String,
    ctx: String,
}

/// 解析旧 report：`[行N] <reason> 解码=...` + `  删除: ` + `  上下文: `。
fn parse_report(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut cur: Option<Entry> = None;
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix("[行") {
            if let Some(e) = cur.take() {
                out.push(e);
            }
            if let Some(rb) = rest.find(']') {
                if let Ok(no) = rest[..rb].trim().parse::<usize>() {
                    cur = Some(Entry {
                        line: no,
                        deleted: String::new(),
                        ctx: String::new(),
                    });
                }
            }
        } else if let Some(e) = cur.as_mut() {
            if let Some(d) = line.strip_prefix("  删除: ") {
                e.deleted = d.to_string();
            } else if let Some(c) = line.strip_prefix("  上下文: ") {
                e.ctx = c.to_string();
            }
        }
    }
    if let Some(e) = cur.take() {
        out.push(e);
    }
    out
}

/// 字节前缀 → 码点数。
#[inline]
fn cp(b: &str) -> usize {
    b.chars().count()
}

/// 在行内定位删除串，返回码点 span `[s, e)`。先精确、再 strip，最后 `⟦…⟧` 上下文兜底。
fn locate(line: &str, deleted: &str, ctx: &str) -> Option<(usize, usize)> {
    for cand in [deleted, deleted.trim()] {
        if cand.is_empty() {
            continue;
        }
        if let Some(b) = line.find(cand) {
            let s = cp(&line[..b]);
            return Some((s, s + cp(cand)));
        }
    }
    // 上下文兜底：`前文⟦…⟧后文`
    if let (Some(a), Some(_)) = (ctx.find('⟦'), ctx.find('⟧')) {
        let pre = &ctx[..a];
        let rest = &ctx[a + 3..]; // 跳过 ⟦ (3 字节)
        let suf = rest.split('⟧').next().unwrap_or("");
        let ps = if pre.is_empty() { Some(0) } else { line.find(pre) };
        if let Some(ps) = ps {
            let start_b = ps + pre.len();
            let s = cp(&line[..start_b]);
            let e = if suf.is_empty() {
                cp(line)
            } else {
                match line[start_b..].find(suf) {
                    Some(k) => cp(&line[..start_b + k]),
                    None => return None,
                }
            };
            if s < e {
                return Some((s, e));
            }
        }
    }
    None
}

/// 该 span 是否命中 Gate1 FP 模式（含行级豁免；`PureAscii` 施加与引擎一致的豁免）。
fn hits_gate1_fp(
    line: &str,
    chars: &[Sch],
    s: usize,
    e: usize,
    homo: usize,
    has_brand: bool,
) -> bool {
    let g1 = gate1::run_gate1(line, chars);
    if g1.line_exempt {
        return true;
    }
    g1.protected.iter().any(|h| {
        let (hs, he) = (h.start as usize, h.end as usize);
        hs < e
            && he > s
            && !(h.reason == ProtectReason::PureAscii && (homo >= 3 || has_brand))
    })
}

/// JSON 字符串字面量转义。
fn jstr(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

struct Stats {
    total: usize,
    located: usize,
    cond1: usize,
    cond5: usize,
    cond4: usize,
    cond2: usize,
    cond3: usize,
    kept: usize,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            total: 0,
            located: 0,
            cond1: 0,
            cond5: 0,
            cond4: 0,
            cond2: 0,
            cond3: 0,
            kept: 0,
        }
    }
}

/// 候选（已定位）用于筛选。
struct Cand {
    line_text: String,
    s: usize,
    e: usize,
    source_book: String,
    source_line: usize,
}

/// 生成 golden_wm 行（返回 JSONL 文本 + 统计）。
fn gen_wm(
    book: &str,
    book_name: &str,
    report: &str,
    tables: &BmpTables,
    whitelist: &HashSet<String>,
) -> (String, Stats) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let mut st = Stats::default();
    st.total = entries.len();
    let mut out = String::new();
    let mut id = 0usize;
    let mut seen: HashSet<(String, usize, usize)> = HashSet::new();

    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1];
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        st.located += 1;
        let chars: Vec<Sch> = Shadow::build(line_text, tables).chars;
        // 条件 1：eff_len ≥ 8
        if e - s < 8 {
            st.cond1 += 1;
            continue;
        }
        // 条件 5：首尾字符 ∉ CUTOFF
        if chars[s].cls.contains(Class::CUTOFF) || chars[e - 1].cls.contains(Class::CUTOFF) {
            st.cond5 += 1;
            continue;
        }
        let homo = gate1::cjk_homophone_count(&chars, s, e);
        let has_brand = chars[s..e].iter().any(|c| c.cls.contains(Class::BRAND));
        // 条件 4：不命中 Gate1 FP 模式
        if hits_gate1_fp(line_text, &chars, s, e, homo, has_brand) {
            st.cond4 += 1;
            continue;
        }
        // 条件 2：cjk_homophone_count ≥ 4
        if homo < 4 {
            st.cond2 += 1;
            continue;
        }
        // 条件 3：含 ≥1 编码数字/罗马字形/异体字母 或 数字流命中白名单
        let sig = review::analyze_span(&chars, s, e);
        let wl_hit = whitelist.iter().any(|w| review::whitelist_match(&sig.digits, w));
        if sig.exotic == 0 && !wl_hit {
            st.cond3 += 1;
            continue;
        }
        let key = (line_text.to_string(), s, e);
        if !seen.insert(key) {
            continue;
        }
        st.kept += 1;
        id += 1;
        let _ = writeln!(
            out,
            "{{\"id\": \"wm{:04}\", \"line_text\": {}, \"span\": [{}, {}], \"source_book\": {}, \"source_line\": {}}}",
            id,
            jstr(line_text),
            s,
            e,
            jstr(book_name),
            ent.line
        );
    }
    (out, st)
}

/// 生成 golden_fp 行：tech report 全量条目中 `cjk_homophone_count == 0` 者。
fn gen_fp(book: &str, book_name: &str, report: &str, tables: &BmpTables) -> (String, usize, usize) {
    let lines: Vec<&str> = book.split('\n').collect();
    let entries = parse_report(report);
    let mut out = String::new();
    let mut id = 0usize;
    let mut located = 0usize;
    let mut seen: HashSet<(String, usize, usize)> = HashSet::new();
    for ent in &entries {
        if ent.line == 0 || ent.line > lines.len() {
            continue;
        }
        let line_text = lines[ent.line - 1];
        let Some((s, e)) = locate(line_text, &ent.deleted, &ent.ctx) else {
            continue;
        };
        located += 1;
        let chars: Vec<Sch> = Shadow::build(line_text, tables).chars;
        if gate1::cjk_homophone_count(&chars, s, e) != 0 {
            continue;
        }
        let key = (line_text.to_string(), s, e);
        if !seen.insert(key) {
            continue;
        }
        id += 1;
        let _ = writeln!(
            out,
            "{{\"id\": \"fp{:04}\", \"line_text\": {}, \"span\": [{}, {}], \"source_book\": {}, \"source_line\": {}}}",
            id,
            jstr(line_text),
            s,
            e,
            jstr(book_name),
            ent.line
        );
    }
    (out, located, id)
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {path} 失败: {e}"))
}

fn out_path(name: &str) -> String {
    format!(
        "{}/../../tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
#[ignore = "金标准生成：手动运行"]
fn gen_golden() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let wl = assets.whitelist.entries.clone();
    // 白名单同时用于 A 分支比对（含品牌锚点无害）。
    let _ = review::gate
        as fn(&[Sch], usize, usize, &HashSet<String>) -> (wm_core::report::Tier, review::SpanSignals);

    let mut wm_json = String::new();
    let mut total = 0usize;
    let mut located = 0usize;
    let mut c1 = 0;
    let mut c5 = 0;
    let mut c4 = 0;
    let mut c2 = 0;
    let mut c3 = 0;
    let mut kept = 0;

    for (book_path, book_name, rep_path) in [
        (
            "/workspace/corpus/dense_xianjian.txt",
            "dense_xianjian",
            "/workspace/data/仙剑少女也能养出个女魔尊完本.clean.report.txt",
        ),
        (
            "/workspace/corpus/tech_fanpai.txt",
            "tech_fanpai",
            "/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt",
        ),
    ] {
        let book = read(book_path);
        let report = read(rep_path);
        let (json, st) = gen_wm(&book, book_name, &report, &tables, &wl);
        wm_json.push_str(&json);
        total += st.total;
        located += st.located;
        c1 += st.cond1;
        c5 += st.cond5;
        c4 += st.cond4;
        c2 += st.cond2;
        c3 += st.cond3;
        kept += st.kept;
        println!(
            "[wm] {book_name:<16} 条目={:<5} 定位={:<5} 入选={} | 淘汰 eff_len<8={} cutoff={} gate1_fp={} homo<4={} 无信号={}",
            st.total, st.located, st.kept, st.cond1, st.cond5, st.cond4, st.cond2, st.cond3
        );
    }
    std::fs::write(out_path("golden_wm.jsonl"), &wm_json).expect("write golden_wm");
    println!(
        "=== golden_wm 汇总：候选 {} → 定位 {} → 入选 {} ===",
        total, located, kept
    );
    println!(
        "    淘汰：eff_len<8={}  cutoff={}  gate1_fp={}  homo<4={}  无编码/罗马/异体信号={}",
        c1, c5, c4, c2, c3
    );
    println!("    写入 {}", out_path("golden_wm.jsonl"));
}

#[test]
#[ignore = "金标准生成：手动运行"]
fn gen_golden_fp() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");

    // tech report 全量条目中 cjk_homophone_count==0 者（残留清扫仅 19 条，不足以达 ≥60）。
    let book = read("/workspace/corpus/tech_fanpai.txt");
    let report = read("/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt");
    let (json, located, kept) = gen_fp(&book, "tech_fanpai", &report, &tables);
    std::fs::write(out_path("golden_fp.jsonl"), &json).expect("write golden_fp");
    println!(
        "=== golden_fp（tech 全量 homo==0）：定位 {} → 入选 {} ===",
        located, kept
    );
    println!("    写入 {}", out_path("golden_fp.jsonl"));
}
