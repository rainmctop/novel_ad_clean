//! S1 断言：digit 表覆盖、Repair 四分支、ASCII O 映射（只读）。
//!
//! `cargo test -p wm-assets --test diag_digit -- --ignored --nocapture`

use wm_assets::load_assets;
use wm_core::corpus::bmp::BmpTables;
use wm_core::engine::score::review::whitelist_match;

#[test]
#[ignore]
fn h1_h3_assertions() {
    let assets = load_assets().expect("assets");
    let t =
        BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("tables");
    println!("--- H1 SUPP 数字值 ---");
    for c in [
        '叁', '泣', '溜', '舞', '爸', '另', '陵', '叄', '弎', '气', '崎', '锍',
    ] {
        println!(
            "digit('{c}') = {:?}  cls={:?}",
            t.digit(c).map(|d| (d.v, d.st)),
            t.cls(c)
        );
    }
    println!("--- H3 ASCII/全角 O ---");
    for c in ['O', 'o', 'Ｏ', 'ｏ', '0', '〇'] {
        println!(
            "digit('{c}') = {:?}  cls={:?}",
            t.digit(c).map(|d| (d.v, d.st)),
            t.cls(c)
        );
    }
    println!("--- H2 Repair 四分支 ---");
    let cases = [
        ("Exact", "602234884", "602234884"),
        ("Subseq", "602234884", "62234884"),
        ("Repair-等长", "602234884", "602234885"),
        ("Repair-缺位", "62234884", "602234884"),
    ];
    for (name, stream, pat) in cases {
        println!(
            "{name:<12} stream={stream} pat={pat} -> {}",
            whitelist_match(stream, pat)
        );
    }
    println!("--- 苏州码 ---");
    for c in ['〡', '〢', '〣', '〤', '〥', '〦', '〧', '〨', '〩', '〸'] {
        println!("digit('{c}') = {:?}", t.digit(c).map(|d| (d.v, d.st)));
    }
}
