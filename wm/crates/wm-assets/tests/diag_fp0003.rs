//! S1 只读证据包：fp0003 在 base / digit_supp 两种解码下的逐字符与闸门对照。
//!
//! `cargo test -p wm-assets --test diag_fp0003 -- --ignored --nocapture`

use std::collections::HashMap;

use wm_assets::load_assets;
use wm_core::corpus::bmp::BmpTables;
use wm_core::corpus::shadow::Shadow;
use wm_core::engine::score::review;

fn load_supp() -> HashMap<char, u8> {
    let s = std::fs::read_to_string(format!(
        "{}/data/digit_supp.tsv",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("digit_supp.tsv");
    let mut m = HashMap::new();
    for line in s.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() == 3 {
            if let (Some(c), Ok(v)) = (p[0].chars().next(), p[1].parse::<u8>()) {
                m.insert(c, v);
            }
        }
    }
    m
}

#[test]
#[ignore]
#[allow(clippy::needless_range_loop)] // 诊断逐位打印，索引 i 同时用于 chars 与位号
fn fp0003_evidence() {
    let assets = load_assets().expect("assets");
    let t = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("t");
    let supp = load_supp();
    let raw = std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/golden_fp.jsonl",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fp jsonl");
    let line = raw
        .lines()
        .find(|l| l.contains("\"fp0003\""))
        .expect("fp0003");
    println!("{line}");

    // 取 fixture 行文本与 span。
    let key = "\"line_text\": \"";
    let a = line.find(key).unwrap() + key.len();
    let mut text = String::new();
    let mut it = line[a..].chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => {
                if let Some(n) = it.next() {
                    text.push(match n {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
            }
            '"' => break,
            other => text.push(other),
        }
    }
    let sp = "\"span\": [";
    let b = line.find(sp).unwrap() + sp.len();
    let nums: Vec<u32> = line[b..]
        .chars()
        .take_while(|&c| c != ']')
        .collect::<String>()
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    let (s, e) = (nums[0] as usize, nums[1] as usize);
    let chars = Shadow::build(&text, &t).chars;
    println!("原文: {text}");
    println!(
        "target=[{s},{e}) = {:?}",
        text.chars().skip(s).take(e - s).collect::<String>()
    );

    println!("\nidx\torig\tcls_bits\tdigit_base\tdigit_supp\thomo\texotic");
    let mut base_stream = String::new();
    let mut supp_stream = String::new();
    let mut supp_only = 0u32;
    for i in s..e {
        let c = chars[i];
        let d = t.digit(c.orig).map(|x| x.v);
        let sd = if d.is_none() {
            supp.get(&c.orig).copied()
        } else {
            None
        };
        if let Some(v) = d {
            base_stream.push(char::from(b'0' + v));
            supp_stream.push(char::from(b'0' + v));
        } else if let Some(v) = sd {
            supp_stream.push(char::from(b'0' + v));
            supp_only += 1;
        }
        let homo = u32::from(
            ('\u{4E00}'..='\u{9FFF}').contains(&c.orig)
                && (c.cls.contains(wm_core::corpus::shadow::Class::CORE)
                    || c.cls.contains(wm_core::corpus::shadow::Class::SUPP)),
        );
        println!(
            "{i}\t{}\t{:08b}\t{:?}\t{:?}\t{homo}\t{}",
            c.orig, c.cls.0, d, sd, 0
        );
    }
    let sig = review::analyze_span(&chars, s, e);
    println!(
        "\nbase stream = {base_stream}  (len {})",
        base_stream.chars().count()
    );
    println!(
        "supp stream = {supp_stream}  (len {})",
        supp_stream.chars().count()
    );
    println!(
        "base digit_len={} supp digit_len={}（+{supp_only}）",
        sig.digit_len,
        sig.digit_len + supp_only
    );
    for w in &assets.whitelist.entries {
        let b = review::whitelist_match(&base_stream, w);
        let p = review::whitelist_match(&supp_stream, w);
        if b || p {
            println!("whitelist {w}: base={b} supp={p}");
        }
    }
    let wl_set: std::collections::HashSet<String> = assets.whitelist.entries.clone();
    let sp_ = review::analyze_span(&chars, s, e);
    println!("\n条件\tbase\tsupp");
    println!("homo\t{}\t{}", sp_.cjk_homo, sp_.cjk_homo);
    println!(
        "digit_len\t{}\t{}",
        sp_.digit_len,
        sp_.digit_len + supp_only
    );
    println!("exotic\t{}\t{}", sp_.exotic, sp_.exotic);
    println!("brand\t{}\t{}", sp_.brand, sp_.brand);
    println!("eff_len\t{}\t{}", sp_.eff_len, sp_.eff_len);
    println!(
        "strong_ratio\t{:.3}\t{:.3}",
        sp_.strong_ratio, sp_.strong_ratio
    );
    println!(
        "tier\t{:?}\t{:?}",
        review::tier_for(&sp_, &wl_set),
        review::tier_for(&sp_, &wl_set)
    );
}

/// S1.3 七条 exotic 断言（P5.5）。
#[test]
#[ignore]
fn exotic_cases() {
    let assets = load_assets().expect("assets");
    let t = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("t");
    let cases = [
        ("qi林 wu似 六? aqi起", 0),
        ("⒊飼ling起②贰司爸思", 2),
        ("=珊事另$起侕⑵咝拔泗qun", 1),
        ("靈夢VI溜陾⑵删私⒏紦死", 3),
        ("亿 奇VI #1衤三倭児j=iu贰", 1),
        ("侕淋叁鸸\"龄泣/（四）#岜", 0),
        ("捌彡O⒐澪祁鸠鷗捌", 1),
    ];
    for (text, want) in cases {
        let sh = Shadow::build(text, &t);
        let sig = review::analyze_span(&sh.chars, 0, sh.chars.len());
        println!(
            "exotic={} want={want} stream={} digit_len={} text={text}",
            sig.exotic, sig.digits, sig.digit_len
        );
        assert_eq!(sig.exotic, want, "exotic 断言失败: {text}");
        assert_eq!(
            sig.digit_len as usize,
            sig.digits.chars().count(),
            "digit_len 必须等于流长: {text}"
        );
    }
}

/// P5.7 S2：wm0987 / wm0993 的 homo 逐字符取证。
#[test]
#[ignore]
fn homo_evidence() {
    use wm_core::corpus::shadow::Class;
    let assets = load_assets().expect("assets");
    let t = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp).expect("t");
    for text in ["霖覇?物ling揪san瘤裙〆", "liu芭镹邬VIII另私"] {
        let sh = Shadow::build(text, &t);
        println!("== {text}");
        for (i, c) in sh.chars.iter().enumerate() {
            let is_cjk = matches!(c.orig as u32, 0x4E00..=0x9FFF);
            println!(
                "{i}\t{}\tU+{:04X}\t{:08b}\tcore={}\tsupp={}\tcjk={is_cjk}\tdigit={:?}",
                c.orig,
                c.orig as u32,
                c.cls.0,
                c.cls.contains(Class::CORE),
                c.cls.contains(Class::SUPP),
                c.digit().map(|d| d.v)
            );
        }
        let n = sh.chars.len();
        println!(
            "homo={}",
            wm_core::arbiter::gate1::cjk_homophone_count(&sh.chars, 0, n)
        );
        let sig = review::analyze_span(&sh.chars, 0, n);
        println!(
            "sig homo={} eff_len={} ratio={:.3} digit_len={} exotic={} stream={}",
            sig.cjk_homo, sig.eff_len, sig.strong_ratio, sig.digit_len, sig.exotic, sig.digits
        );
    }
}
