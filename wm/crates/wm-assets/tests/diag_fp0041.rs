//! fp0041 人工纠错取证：分类、数字值、homo 贡献及旧定位口径。

use std::fmt::Write as _;

use wm_assets::load_assets;
use wm_core::arbiter::gate1;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::{Class, Shadow};
use wm_core::engine::score::{review, ScoreEngine};
use wm_core::engine::LineCtx;

#[test]
#[ignore = "诊断取证：手动运行并写 tools/diag_fp0041.txt"]
fn diag_fp0041() {
    let assets = load_assets().expect("assets");
    let tables =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    let book = std::fs::read_to_string("/workspace/corpus/tech_fanpai.txt").expect("tech book");
    let line = book.lines().nth(7541).expect("tech line 7542");
    let shadow = Shadow::build(line, &tables);
    let chars = &shadow.chars;
    let (s, e) = (1, 13);
    let target: String = chars[s..e].iter().map(|c| c.orig).collect();
    assert_eq!(target, "尹笼伊器丝{$_韭死久扒");

    let mut out = String::new();
    writeln!(
        out,
        "fp0041 source=tech_fanpai:7542 span=[{s},{e}) target={target}"
    )
    .unwrap();
    writeln!(out, "原文: {line}").unwrap();
    writeln!(
        out,
        "idx | orig | codepoint | cls_bits | CORE | SUPP | digit | homo_contribution"
    )
    .unwrap();
    for (i, sch) in chars.iter().enumerate().take(e).skip(s) {
        let contribution = ('\u{4e00}'..='\u{9fff}').contains(&sch.orig)
            && sch.cls.intersects(Class::CORE | Class::SUPP);
        writeln!(
            out,
            "{i} | {:?} | U+{:04X} | 0x{:08X} | {} | {} | {:?} | {}",
            sch.orig,
            sch.orig as u32,
            sch.cls.bits(),
            sch.cls.contains(Class::CORE),
            sch.cls.contains(Class::SUPP),
            sch.digit(),
            contribution
        )
        .unwrap();
    }
    let homo = gate1::cjk_homophone_count(chars, s, e);
    let sig = review::analyze_span(chars, s, e);
    writeln!(out, "engine cjk_homophone_count([1,13)) = {homo}").unwrap();
    writeln!(
        out,
        "signals: homo={} digit_len={} exotic={} digits={} brand={}",
        sig.cjk_homo, sig.digit_len, sig.exotic, sig.digits, sig.brand
    )
    .unwrap();

    // 旧生成器先定位 report 的“删除: {$_”，只有直接查找失败才读上下文。
    let deleted = "{$_";
    let byte = line.find(deleted).expect("legacy deleted span");
    let legacy_s = line[..byte].chars().count();
    let legacy_e = legacy_s + deleted.chars().count();
    let legacy_homo = gate1::cjk_homophone_count(chars, legacy_s, legacy_e);
    writeln!(
        out,
        "legacy generator direct-first span=[{legacy_s},{legacy_e}) text={deleted} homo={legacy_homo}"
    )
    .unwrap();
    let report =
        std::fs::read_to_string("/workspace/data/我反派NO1拯救世界？⊙233w.clean.report.txt")
            .expect("tech report");
    let context = report
        .lines()
        .find(|l| *l == "  上下文: 靈尹笼伊器丝⟦…⟧韭死久扒")
        .expect("fp0041 context");
    writeln!(out, "report context: {context}").unwrap();
    writeln!(
        out,
        "report 删除子串与上下文标记均指向 [{legacy_s},{legacy_e})，人工确真目标则为 [1,13)；二者不是同一 span。"
    )
    .unwrap();
    writeln!(
        out,
        "当前引擎与 Rust 生成器均直接调用 cjk_homophone_count；人工目标 homo={homo}，旧片段 homo={legacy_homo}。历史 fp0041 中间产物不在当前 checkout，不能伪称恢复其当时计算值。"
    )
    .unwrap();

    let engine = ScoreEngine {
        whitelist: assets.whitelist.entries.clone(),
        ..Default::default()
    };
    let scored = engine.score_line(&LineCtx {
        no: 7541,
        text: line,
        chars,
        byte_base: 0,
        sig: Class::NONE,
    });
    writeln!(out, "score final_spans={:?}", scored.final_spans).unwrap();
    writeln!(out, "score protected={:?}", scored.protected).unwrap();

    assert_eq!(homo, 9);
    assert_eq!(legacy_homo, 0);
    let path = format!("{}/../../tools/diag_fp0041.txt", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(&path, &out).expect("write diag_fp0041.txt");
    print!("{out}");
    println!("written: {path}");
}
