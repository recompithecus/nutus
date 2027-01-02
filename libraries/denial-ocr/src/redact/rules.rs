//! The patterns and their checks. Rust's regex has no look-around, so the
//! phone rule's "not after/before a word character or a dot" is checked in
//! code, retrying one character later as a look-behind would.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Email,
    Card,
    Iban,
    Phone,
    Ip,
    Token,
    Secret,
    OneTimeCode,
}

impl Kind {
    /// The word a person reads for it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Email => "Email",
            Self::Card => "Card number",
            Self::Iban => "IBAN",
            Self::Phone => "Phone number",
            Self::Ip => "IP address",
            Self::Token | Self::Secret => "Key",
            Self::OneTimeCode => "Code",
        }
    }
}

struct Rule {
    kind: Kind,
    re: Regex,
}

/// Priority order: on one line, a later rule's match that overlaps an
/// earlier one's is dropped.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let r = |kind, p: &str| Rule {
        kind,
        re: Regex::new(p).expect("redact pattern"),
    };
    vec![
        r(Kind::Email, r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+"),
        r(Kind::Card, r"\b(?:\d[ -]?){13,19}\b"),
        r(
            Kind::Iban,
            r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,4})?\b",
        ),
        r(
            Kind::Token,
            r"\b(?:sk-[\w-]{16,}|gh[pousr]_\w{20,}|xox[abpr]-[\w-]{10,}|AKIA[0-9A-Z]{16}|eyJ[\w-]{10,}\.[\w-]{10,}\.[\w-]+)",
        ),
        r(
            Kind::Phone,
            r"(?:\+\d{1,3}[ .-]?)?(?:\(\d{2,4}\)[ .-]?)?\d{3,4}[ .-]\d{3,4}(?:[ .-]\d{2,4})?",
        ),
        r(Kind::Ip, r"\b(?:\d{1,3}\.){3}\d{1,3}\b"),
        r(Kind::Secret, r"\b[A-Za-z0-9+/_=-]{24,}\b"),
        r(
            Kind::OneTimeCode,
            r"(?i)(?:code|otp|pin|verification)\D{0,12}(\d{4,8})\b",
        ),
    ]
});

static PATH_PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z]{3,}/").unwrap());

/// Every rule's matches on one line, as (kind, byte start, byte end), in
/// rule priority order.
pub fn matches(text: &str) -> Vec<(Kind, usize, usize)> {
    let mut out = Vec::new();
    for rule in RULES.iter() {
        let mut at = 0;
        while at <= text.len() {
            let Some(c) = rule.re.captures_at(text, at) else {
                break;
            };
            let m = c.get(0).unwrap();
            let ok = match rule.kind {
                Kind::Phone => {
                    !word_or_dot(text[..m.start()].chars().next_back())
                        && !word_or_dot(text[m.end()..].chars().next())
                }
                _ => check(rule.kind, m.as_str()),
            };
            if ok {
                let span = if rule.kind == Kind::OneTimeCode {
                    c.get(1).unwrap()
                } else {
                    m
                };
                out.push((rule.kind, span.start(), span.end()));
                at = m.end().max(m.start() + 1);
            } else {
                // As a look-behind would: try again one character later.
                at = m.start() + text[m.start()..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    out
}

fn word_or_dot(c: Option<char>) -> bool {
    c.is_some_and(|c| c == '.' || c == '_' || c.is_alphanumeric())
}

fn check(kind: Kind, s: &str) -> bool {
    match kind {
        Kind::Card => luhn(s),
        Kind::Iban => iban_ok(s),
        Kind::Ip => s
            .split('.')
            .all(|o| o.parse::<u16>().is_ok_and(|v| v <= 255)),
        // The phase 1 file-path fix: a long run with a `word/` part is a path
        // or a URL, not a key.
        Kind::Secret => {
            !PATH_PART.is_match(s)
                && entropy(s) > 4.0
                && s.chars().any(|c| c.is_ascii_digit())
                && s.chars().any(|c| c.is_ascii_alphabetic())
        }
        _ => true,
    }
}

pub fn luhn(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.is_empty() {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                if d > 4 { d * 2 - 9 } else { d * 2 }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// ISO 13616: move the first four to the end, letters to 10..35, mod 97 = 1.
pub fn iban_ok(s: &str) -> bool {
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if c.len() < 15 || c.len() > 34 {
        return false;
    }
    let mut rem = 0u32;
    for ch in c[4..].iter().chain(&c[..4]) {
        let v = match ch.to_digit(36) {
            Some(v) => v,
            None => return false,
        };
        rem = if v >= 10 {
            (rem * 100 + v) % 97
        } else {
            (rem * 10 + v) % 97
        };
    }
    rem == 1
}

/// Shannon entropy in bits per character.
pub fn entropy(s: &str) -> f64 {
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut n = 0usize;
    for c in s.chars() {
        *counts.entry(c).or_default() += 1;
        n += 1;
    }
    counts
        .values()
        .map(|&k| -(k as f64 / n as f64) * (k as f64 / n as f64).log2())
        .sum()
}
