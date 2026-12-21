//! The words every surface says about finds, written once so the shell's
//! card, Markup's sheet and chip, and Settings say the same.

use crate::settings::{Detail, Settings};

/// "1 private detail", "3 private details".
pub fn title(count: usize) -> String {
    format!("{count} private {}", if count == 1 { "detail" } else { "details" })
}

/// "3 private details found": Markup's chip on open.
pub fn found(count: usize) -> String {
    format!("{} found", title(count))
}

/// "3 details hidden": the chip and the card after Hide.
pub fn hidden(count: usize) -> String {
    format!("{count} {} hidden", if count == 1 { "detail" } else { "details" })
}

/// The kinds found, each once in the order given, as one phrase:
/// "Email", "Email and phone number", "Email, phone number and card number".
pub fn kinds_text(kinds: &[Detail]) -> String {
    let mut seen: Vec<Detail> = Vec::new();
    for k in kinds {
        if !seen.contains(k) {
            seen.push(*k);
        }
    }
    let words: Vec<String> = seen
        .iter()
        .enumerate()
        .map(|(i, k)| if i == 0 || k.label().chars().nth(1).is_some_and(char::is_uppercase) { k.label().to_string() } else { lower_first(k.label()) })
        .collect();
    list(&words)
}

/// What to look for's summary in Privacy: "Emails, phone numbers, cards
/// and 3 more"; every kind's name when three or fewer are on.
pub fn kinds_summary(settings: &Settings) -> String {
    let on: Vec<Detail> = Detail::ALL.into_iter().filter(|k| settings.looks_for(*k)).collect();
    if on.is_empty() {
        return "Nothing".into();
    }
    let short = |i: usize, k: Detail| {
        let w = match k {
            Detail::Card => "Cards",
            Detail::Key => "Keys",
            other => other.plural(),
        };
        if i == 0 || w.chars().nth(1).is_some_and(char::is_uppercase) { w.to_string() } else { lower_first(w) }
    };
    if on.len() <= 3 {
        return list(&on.iter().enumerate().map(|(i, k)| short(i, *k)).collect::<Vec<_>>());
    }
    let first: Vec<String> = on.iter().take(3).enumerate().map(|(i, k)| short(i, *k)).collect();
    format!("{} and {} more", first.join(", "), on.len() - 3)
}

fn lower_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().collect::<String>() + chars.as_str())
}

/// "a", "a and b", "a, b and c".
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_take_their_number() {
        assert_eq!(title(1), "1 private detail");
        assert_eq!(title(3), "3 private details");
        assert_eq!(found(3), "3 private details found");
        assert_eq!(hidden(1), "1 detail hidden");
        assert_eq!(hidden(3), "3 details hidden");
    }

    #[test]
    fn kinds_read_as_one_phrase() {
        use Detail::*;
        assert_eq!(kinds_text(&[Email]), "Email");
        assert_eq!(kinds_text(&[Email, Phone, Email]), "Email and phone number");
        assert_eq!(kinds_text(&[Email, Phone, Card]), "Email, phone number and card number");
        assert_eq!(kinds_text(&[Phone, Iban, Ip]), "Phone number, IBAN and IP address");
        assert_eq!(kinds_text(&[]), "");
    }

    #[test]
    fn the_summary_names_three_then_counts() {
        let s = Settings::default();
        assert_eq!(kinds_summary(&s), "Emails, phone numbers, cards and 3 more");
        let mut few = Settings { kinds: [false; 7], ..s };
        few.kinds[4] = true;
        few.kinds[2] = true;
        assert_eq!(kinds_summary(&few), "Cards and IP addresses");
        assert_eq!(kinds_summary(&Settings { kinds: [false; 7], ..Settings::default() }), "Nothing");
    }
}
