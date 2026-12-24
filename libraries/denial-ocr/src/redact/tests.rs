use std::path::Path;

use serde::Deserialize;

use super::rules::{self, entropy, iban_ok, luhn};
use super::*;
use crate::page::Word;

#[derive(Deserialize)]
struct OcrJson {
    lines: Vec<Line>,
}

fn load(path: &Path) -> Vec<Line> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str::<OcrJson>(&text).unwrap().lines
}

fn fixture(name: &str) -> Vec<Line> {
    load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
}

/// A line whose words are its space-separated parts, 10 px each.
fn line(text: &str) -> Line {
    let mut x = 0.0;
    let words = text
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let q = [[x, 0.0], [x + 10.0, 0.0], [x + 10.0, 20.0], [x, 20.0]];
            x += 12.0;
            Word {
                text: w.into(),
                quad: q,
            }
        })
        .collect();
    Line {
        text: text.into(),
        score: 1.0,
        quad: [[0.0; 2]; 4],
        words,
    }
}

fn kinds(text: &str) -> Vec<(Kind, String)> {
    find(&[line(text)])
        .into_iter()
        .map(|h| (h.kind, h.text))
        .collect()
}

/// The phase 1 fake-PII screen: 7 bubbles with private details and 1
/// without. All 8 must come out right: each detail found once, by the right
/// rule, and nothing else on the screen (names, times, "Season 18").
fn eight_of_eight(lines: &[Line]) {
    let hits = find(lines);
    let got: Vec<(Kind, &str)> = hits.iter().map(|h| (h.kind, h.text.as_str())).collect();
    assert_eq!(
        got,
        [
            (Kind::Email, "jordan.fake@example.com"),
            (Kind::Phone, "+1 555-201-7788"),
            (Kind::Card, "4111 1111 1111 1111"),
            (Kind::Iban, "DE89 3704 0044 0532 0130 00"),
            (Kind::Ip, "203.0.113.239"),
            (Kind::Token, "sk-test-9fQ2kLm81ZxR7vPq0aWb3NcT"),
            (Kind::OneTimeCode, "482913"),
        ]
    );
    // Box counts: phone 2 words, card 4, IBAN 6, the rest 1.
    let counts: Vec<usize> = hits.iter().map(|h| h.words.len()).collect();
    assert_eq!(counts, [1, 2, 4, 6, 1, 1, 1]);
    let lunch = lines
        .iter()
        .find(|l| l.text.starts_with("Lunch"))
        .expect("the lunch line was read");
    assert!(find(std::slice::from_ref(lunch)).is_empty());
}

#[test]
fn fake_pii_sample_read_on_the_cpu_is_eight_of_eight() {
    eight_of_eight(&fixture("pii-sample-cpu.json"));
}

#[test]
fn fake_pii_sample_read_on_the_npu_is_eight_of_eight() {
    eight_of_eight(&fixture("pii-sample-npu.json"));
}

/// Simon's real screenshots read in phase 1 hold real data, so they are not
/// in the repository. `DENIAL_OCR_REAL_JSON=<dir of OCR JSON>` runs them:
/// none may give a hit.
#[test]
fn real_screenshots_give_no_false_hits() {
    let Some(dir) = std::env::var_os("DENIAL_OCR_REAL_JSON") else {
        return;
    };
    let mut files = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") || path.to_string_lossy().contains("pii") {
            continue;
        }
        let hits = find(&load(&path));
        let kinds: Vec<_> = hits.iter().map(|h| h.kind).collect();
        assert!(hits.is_empty(), "{}: {kinds:?}", path.display());
        files += 1;
    }
    assert!(files > 0);
    eprintln!("real screenshots checked: {files}");
}

#[test]
fn paths_and_hashes_are_not_keys_but_keys_are() {
    // The phase 1 false hit: a long file path.
    assert!(kinds("~/.local/share/notebook-rs/workspaces/s1234567890123/recents").is_empty());
    assert!(kinds("open /home/exampleperson/code/github/exampleperson/riverstones now").is_empty());
    assert_eq!(kinds("ghp_ABCDEFGHIJ0123456789abcdef")[0].0, Kind::Token);
    assert_eq!(kinds("AKIAABCDEFGHIJKLMNOP")[0].0, Kind::Token);
    assert_eq!(kinds("token Zq9xV2mK7pL4tR8wB3nF6hJ1")[0].0, Kind::Secret);
    // A key prefix wins over the generic rule: one hit, not two.
    assert_eq!(kinds("sk-test-9fQ2kLm81ZxR7vPq0aWb3NcT").len(), 1);
}

#[test]
fn numbers_in_prose_are_left_alone() {
    for s in [
        "Lunch at 12:30 tomorrow? Season 18 is out",
        "version 1.2.3 of 2026",
        "build 4111 1111 1111 1112 failed",
        "pay 24.80 today",
        "ID 1234-5678",
    ] {
        assert!(kinds(s).iter().all(|(k, _)| *k != Kind::Card), "{s}");
    }
    assert!(kinds("Lunch at 12:30 tomorrow? Season 18 is out").is_empty());
    assert!(kinds("1.2.3.400 released").is_empty(), "octet over 255");
    assert!(
        kinds("call 555.201.7788.5").is_empty(),
        "number glued to a dot"
    );
}

#[test]
fn phones_codes_and_ibans() {
    assert_eq!(
        kinds("ring (020) 7946 0958 later"),
        [(Kind::Phone, "(020) 7946 0958".to_string())]
    );
    assert_eq!(
        kinds("Door code is 4417#"),
        [(Kind::OneTimeCode, "4417".to_string())]
    );
    assert_eq!(
        kinds("Your PIN: 9921"),
        [(Kind::OneTimeCode, "9921".to_string())]
    );
    // A bad check digit is no IBAN (its digits happen to pass Luhn, so the
    // card rule takes them: still hidden).
    assert!(
        kinds("DE89 3704 0044 0532 0130 01")
            .iter()
            .all(|(k, _)| *k != Kind::Iban)
    );
    // Look-behind retry: the "+" glued to a letter does not hide the number.
    assert_eq!(kinds("x+1 555-201-7788")[0].1, "555-201-7788");
}

#[test]
fn checks() {
    assert!(luhn("4111 1111 1111 1111"));
    assert!(!luhn("4111 1111 1111 1112"));
    assert!(iban_ok("DE89 3704 0044 0532 0130 00"));
    assert!(iban_ok("GB82WEST12345698765432"));
    assert!(!iban_ok("GB82WEST12345698765433"));
    assert!(entropy("aaaa") < 0.01);
    assert!((entropy("abcd") - 2.0).abs() < 1e-9);
    assert!(rules::matches("").is_empty());
}

#[test]
fn boxes_are_padded_above_and_below_and_clipped() {
    let hit = Hit {
        kind: Kind::Email,
        text: "a@b.co".into(),
        words: vec![
            [[10.0, 100.0], [110.0, 100.0], [110.0, 140.0], [10.0, 140.0]],
            [[100.0, 0.0], [130.0, 0.0], [130.0, 20.0], [100.0, 20.0]],
        ],
    };
    let b = boxes(&hit, 112, 1000);
    // 15% of 40 above and below; nothing sideways; the second word clipped
    // at the image's right edge and its top.
    assert_eq!(
        b,
        [
            Rect {
                x: 10.0,
                y: 94.0,
                w: 100.0,
                h: 52.0
            },
            Rect {
                x: 100.0,
                y: 0.0,
                w: 12.0,
                h: 23.0
            }
        ]
    );
}
