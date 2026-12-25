//! The colours of a mark over a picture, a picked file's check or a
//! video's play glyph, from the theme's [`PictureMark`]: its disc and the
//! mark's ink on it.
//!
//! [`PictureMark`]: crate::theme::PictureMark

use crate::Look;
use crate::color::lerp_rgb;
use crate::theme::MarkGround;

/// A mark's disc and the colours drawn on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkColours {
    /// The disc: a colour and its alpha over the picture.
    pub disc: (u32, f32),
    /// The mark: the check, the play glyph.
    pub ink: u32,
}

impl MarkColours {
    /// The disc as it shows over a picture of colour `picture`.
    pub fn over(&self, picture: u32) -> u32 {
        let (disc, alpha) = self.disc;
        lerp_rgb(picture, disc, alpha.clamp(0.0, 1.0))
    }
}

impl Look {
    /// The disc under a mark over a picture, and the mark's colours.
    pub fn picture_mark(&self) -> MarkColours {
        match self.theme.picture_mark.ground {
            MarkGround::Tier(tier) => MarkColours {
                disc: (tier.of(&self.palette), 1.0),
                ink: self.palette.foreground,
            },
            MarkGround::Dark { tier, alpha } => {
                let dark = &self.theme.dark;
                MarkColours {
                    disc: (tier.of(dark), alpha),
                    ink: dark.foreground,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Look, contrast, theme};

    fn look(id: &str, scheme: &str) -> Look {
        Look::from_settings(&serde_json::json!({
            "appearance": {"theme": id, "colorSchemePreference": scheme}
        }))
    }

    /// Every theme the build has, in both appearances: the check keeps
    /// 4.5:1 on its disc over a white picture and over a black one, and
    /// so over every grey between, as the disc over a picture only grows
    /// lighter with the picture. The play glyph is drawn in the same ink.
    #[test]
    fn a_mark_reads_on_a_white_picture_and_on_a_black_one() {
        for theme in theme::themes() {
            for scheme in ["preferDark", "preferLight"] {
                let mark = look(theme.id, scheme).picture_mark();
                for (picture, name) in [(0xFFFFFF, "white"), (0x000000, "black")] {
                    let disc = mark.over(picture);
                    let ratio = contrast(mark.ink, disc);
                    assert!(
                        ratio >= 4.5,
                        "{} {scheme}: the check on a {name} picture reaches {ratio:.2}:1",
                        theme.id
                    );
                }
            }
        }
    }

    #[test]
    fn denial_s_own_disc_is_its_ground_opaque() {
        for (scheme, palette) in [
            ("preferDark", theme::DENIAL.dark),
            ("preferLight", theme::DENIAL.light),
        ] {
            let mark = look("denial", scheme).picture_mark();
            assert_eq!(mark.disc, (palette.canvas, 1.0));
            assert_eq!(mark.ink, palette.foreground);
        }
        // As wide as its switch is high, as the picker drew it before.
        assert_eq!(
            theme::DENIAL.picture_mark.disc,
            theme::DENIAL.sizes.switch_height
        );
    }
}
