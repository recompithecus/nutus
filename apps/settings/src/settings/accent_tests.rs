use super::*;

const fn offer(presets: Presets, suggested: bool) -> Offer {
    Offer { suggested, presets }
}
const PRESETS: Presets = denial_look::theme::DENIAL.accents;
const DENIAL: Offer = offer(PRESETS, false);
const SUGGESTS: Offer = offer(PRESETS, true);

#[test]
fn the_menu_lists_wallpaper_the_presets_and_custom() {
    let count = PRESETS.len();
    assert_eq!(AccentChoice::Wallpaper.index(DENIAL), 0);
    assert_eq!(AccentChoice::at(1, DENIAL), AccentChoice::Preset(0));
    assert_eq!(
        AccentChoice::at(count, DENIAL),
        AccentChoice::Preset(count - 1)
    );
    assert_eq!(AccentChoice::at(count + 1, DENIAL), AccentChoice::Custom);
    for ix in 0..=count + 1 {
        assert_eq!(AccentChoice::at(ix, DENIAL).index(DENIAL), ix);
    }
}

#[test]
fn the_theme_s_accent_comes_second_when_it_suggests_one() {
    let count = PRESETS.len();
    assert_eq!(AccentChoice::at(0, SUGGESTS), AccentChoice::Wallpaper);
    assert_eq!(AccentChoice::at(1, SUGGESTS), AccentChoice::Theme);
    assert_eq!(AccentChoice::at(2, SUGGESTS), AccentChoice::Preset(0));
    assert_eq!(AccentChoice::at(count + 2, SUGGESTS), AccentChoice::Custom);
    for ix in 0..=count + 2 {
        assert_eq!(AccentChoice::at(ix, SUGGESTS).index(SUGGESTS), ix);
    }
}

#[test]
fn a_theme_that_suggests_none_shows_the_colour_that_applies() {
    let teal = Some(u64::from(PRESETS[2].1));
    let kept = |custom, offer| AccentChoice::from_kept(Some("theme"), custom, offer);
    assert_eq!(kept(teal, SUGGESTS), AccentChoice::Theme);
    assert_eq!(kept(teal, DENIAL), AccentChoice::Preset(2));
    assert_eq!(kept(Some(0xFF12_3456), DENIAL), AccentChoice::Custom);
    assert_eq!(kept(None, DENIAL), AccentChoice::Wallpaper);
}

#[test]
fn a_kept_colour_names_its_preset_or_custom() {
    let teal = u64::from(PRESETS[2].1);
    for offer in [DENIAL, SUGGESTS] {
        let kept = |source, custom| AccentChoice::from_kept(source, custom, offer);
        assert_eq!(kept(Some("custom"), Some(teal)), AccentChoice::Preset(2));
        assert_eq!(
            kept(Some("custom"), Some(0xFF12_3456)),
            AccentChoice::Custom
        );
        assert_eq!(kept(Some("wallpaper"), Some(teal)), AccentChoice::Wallpaper);
        assert_eq!(kept(None, None), AccentChoice::Wallpaper);
    }
}

#[test]
fn the_menu_follows_the_theme_s_presets() {
    const TWO: Offer = offer(&[("One", 0xFF11_1111), ("Two", 0xFF22_2222)], false);
    assert_eq!(AccentChoice::Custom.index(TWO), 3);
    assert_eq!(
        AccentChoice::from_kept(Some("custom"), Some(0xFF22_2222), TWO),
        AccentChoice::Preset(1)
    );
    // A colour another theme offers is a custom one here.
    let teal = u64::from(PRESETS[2].1);
    assert_eq!(
        AccentChoice::from_kept(Some("custom"), Some(teal), TWO),
        AccentChoice::Custom
    );
}

#[test]
fn hex_takes_six_digits() {
    assert_eq!(parse_rgb("#c7b7fa"), Some(0xC7B7FA));
    assert_eq!(parse_rgb("C7B7FA"), Some(0xC7B7FA));
    assert_eq!(parse_rgb("#c7b7f"), None);
}
