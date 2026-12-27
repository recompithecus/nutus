use super::*;

const fn offer(presets: Presets, suggested: bool) -> Offer {
    Offer { suggested, presets }
}
const PRESETS: Presets = denial_look::theme::DENIAL.accents;
const DENIAL: Offer = offer(PRESETS, false);
const SUGGESTS: Offer = offer(PRESETS, true);

#[test]
fn the_list_has_the_wallpaper_and_the_presets() {
    let count = PRESETS.len();
    assert_eq!(AccentChoice::Wallpaper.index(DENIAL), 0);
    for ix in 0..=count {
        let choice = AccentChoice::at(ix, DENIAL).unwrap();
        assert_eq!(choice.index(DENIAL), ix);
    }
    assert_eq!(AccentChoice::at(count, DENIAL), Some(AccentChoice::Preset(count - 1)));
    assert_eq!(AccentChoice::at(count + 1, DENIAL), None);
}

#[test]
fn the_theme_s_accent_comes_second_when_it_suggests_one() {
    let count = PRESETS.len();
    assert_eq!(AccentChoice::at(0, SUGGESTS), Some(AccentChoice::Wallpaper));
    assert_eq!(AccentChoice::at(1, SUGGESTS), Some(AccentChoice::Theme));
    for ix in 0..=count + 1 {
        let choice = AccentChoice::at(ix, SUGGESTS).unwrap();
        assert_eq!(choice.index(SUGGESTS), ix);
    }
    assert_eq!(AccentChoice::at(count + 2, SUGGESTS), None);
}

#[test]
fn a_theme_that_suggests_none_shows_the_colour_that_applies() {
    let teal = Some(u64::from(PRESETS[2].1));
    let kept = |custom, offer| AccentChoice::from_kept(Some("theme"), custom, offer);
    assert_eq!(kept(teal, SUGGESTS), Some(AccentChoice::Theme));
    assert_eq!(kept(teal, DENIAL), Some(AccentChoice::Preset(2)));
    assert_eq!(kept(Some(0xFF12_3456), DENIAL), None);
    assert_eq!(kept(None, DENIAL), Some(AccentChoice::Wallpaper));
}

#[test]
fn a_kept_colour_names_its_preset_or_none() {
    let teal = u64::from(PRESETS[2].1);
    for offer in [DENIAL, SUGGESTS] {
        let kept = |source, custom| AccentChoice::from_kept(source, custom, offer);
        assert_eq!(kept(Some("custom"), Some(teal)), Some(AccentChoice::Preset(2)));
        assert_eq!(kept(Some("custom"), Some(0xFF12_3456)), None);
        assert_eq!(kept(Some("wallpaper"), Some(teal)), Some(AccentChoice::Wallpaper));
        assert_eq!(kept(None, None), Some(AccentChoice::Wallpaper));
    }
}

#[test]
fn the_list_follows_the_theme_s_presets() {
    const TWO: Offer = offer(&[("One", 0xFF11_1111), ("Two", 0xFF22_2222)], false);
    let kept = |argb| AccentChoice::from_kept(Some("custom"), Some(argb), TWO);
    assert_eq!(kept(0xFF22_2222), Some(AccentChoice::Preset(1)));
    // A colour another theme offers is a custom one here.
    assert_eq!(kept(u64::from(PRESETS[2].1)), None);
}
