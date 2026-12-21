//! The Privacy page's settings, and its What to look for page: whether the
//! phone checks pictures for private details (after a screenshot, before
//! sharing, when Markup opens one) and which kinds. Kept in Denial's
//! settings document under `privacy.details`, where `denial-redact`, the
//! shell's card and Markup read them (`denial_privacy::settings`).

use super::*;

pub static PRIVACY: &[Section] = &[
    section(
        "Access",
        &[
            item("privacy.camera", "Camera", Kind::Toggle(true)).detail("For all apps").fixed(),
            item("privacy.microphone", "Microphone", Kind::Toggle(true)).detail("For all apps").fixed(),
        ],
    ),
    section("Passwords", &[item("privacy.reveal", "Show letters as you type", Kind::Toggle(true)).fixed()]),
    section(
        "Private details in images",
        &[
            item("privacy.screenshot", "After a screenshot", Kind::Toggle(true))
                .detail("The screenshot card offers to hide them")
                .from(Source::Denial("privacy.details.screenshot")),
            item("privacy.share", "Before you share", Kind::Toggle(true))
                .detail("Share shows them and shares them hidden")
                .from(Source::Denial("privacy.details.share")),
            item("privacy.markup", "When Markup opens an image", Kind::Toggle(true))
                .detail("Ready under Redact; nothing changes until you tap")
                .from(Source::Denial("privacy.details.markup")),
        ],
    ),
    lead(&[
        item("privacy.lookFor", "What to look for", Kind::Opens).from(Source::Own),
        // Opens AI providers once Settings has that page; until then it
        // says where pictures are read.
        item("privacy.readBy", "Read by", Kind::Info("This phone")).detail("Skipped when the NPU is busy or the battery is under 15%").from(Source::Own),
    ]),
];

/// Under the Privacy page's last island.
pub const PRIVACY_NOTE: &str = "Finds emails, phone numbers, card numbers, IBANs, IP addresses, keys and one-time codes. Not names or addresses.";

/// Under What to look for's island.
pub const LOOK_FOR_NOTE: &str = "Names and street addresses are not found. Hide them by hand with Redact.";

/// What to look for: one switch per kind, opened from Privacy.
pub static LOOK_FOR: Page = Page {
    id: "privacy-details",
    title: "What to look for",
    icon: Icon::Shield,
    summary: "The kinds of private details found in images",
    content: Content::Settings(&[lead(&[
        item("privacy-details.email", "Emails", Kind::Toggle(true)).from(Source::Denial("privacy.details.kinds.email")),
        item("privacy-details.phone", "Phone numbers", Kind::Toggle(true)).from(Source::Denial("privacy.details.kinds.phone")),
        item("privacy-details.card", "Card numbers", Kind::Toggle(true))
            .detail("Checked with the Luhn sum")
            .from(Source::Denial("privacy.details.kinds.card")),
        item("privacy-details.iban", "IBANs", Kind::Toggle(true))
            .detail("Checked with the mod-97 sum")
            .from(Source::Denial("privacy.details.kinds.iban")),
        item("privacy-details.ip", "IP addresses", Kind::Toggle(false))
            .detail("Off: screenshots of a terminal are full of them")
            .from(Source::Denial("privacy.details.kinds.ip")),
        item("privacy-details.key", "Keys and tokens", Kind::Toggle(true)).from(Source::Denial("privacy.details.kinds.key")),
        item("privacy-details.code", "One-time codes", Kind::Toggle(true)).from(Source::Denial("privacy.details.kinds.code")),
    ])]),
};

#[cfg(test)]
mod tests {
    use super::*;
    use denial_privacy::settings::{Detail, Settings};

    #[test]
    fn the_switches_are_the_keys_the_check_reads_with_its_defaults() {
        let doc = serde_json::json!({});
        let defaults = Settings::from_document(&doc);
        let Content::Settings(sections) = LOOK_FOR.content else { panic!() };
        let items = sections[0].items;
        assert_eq!(items.len(), Detail::ALL.len());
        for (item, kind) in items.iter().zip(Detail::ALL) {
            let path = format!("privacy.details.kinds.{}", kind.name());
            assert!(matches!(item.source, Source::Denial(p) if p == path), "{}", item.key);
            assert!(matches!(item.kind, Kind::Toggle(on) if on == defaults.looks_for(kind)), "{}", item.key);
            assert_eq!(item.title, kind.plural());
        }
        let wants = [("privacy.details.screenshot", defaults.screenshot), ("privacy.details.share", defaults.share), ("privacy.details.markup", defaults.markup)];
        for (item, (path, start)) in PRIVACY[2].items.iter().zip(wants) {
            assert!(matches!(item.source, Source::Denial(p) if p == path), "{}", item.key);
            assert!(matches!(item.kind, Kind::Toggle(on) if on == start), "{}", item.key);
        }
    }
}
