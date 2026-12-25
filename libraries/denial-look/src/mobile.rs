//! Layout of a phone screen, in the app's own units ([`APP_ZOOM`]). What
//! the shell draws over the window keeps the shell's size on the screen.

use crate::live::gutter;
pub use crate::live::{composer_height, content_edge, group_height, island_gap, touch_size};

/// Denial's status strip, above the window: the app is configured below
/// it, and the strip is painted with the window's pixel at (5, 5).
pub const STATUS_STRIP: f32 = 34.0 / super::APP_ZOOM;
/// The shell's gesture zone at the bottom of the window: its pill and
/// home gesture. No controls there.
pub const GESTURE_INSET: f32 = 37.0 / super::APP_ZOOM;
/// The shell lifts the whole scene by this much at most while the
/// on-screen keyboard is up.
pub const KEYBOARD_LIFT: f32 = 262.0 / super::APP_ZOOM;
/// Space between the on-screen keyboard and what rides on it: the
/// gutter, as between any two islands.
pub const KEYBOARD_GAP: f32 = super::INSET;
/// From a screen's content to the window's left and right edges: more
/// than the gutter between islands, so colored cards and islands don't
/// crowd the edge. The top group and the tab bar keep their own places.
pub const CONTENT_EDGE: f32 = 12.0;
/// Between two islands or cards on a phone screen, and under the top
/// group. A caption chip keeps the gutter to the island it names.
pub const ISLAND_GAP: f32 = 10.0;
/// Smallest tappable control.
pub const TOUCH: f32 = 48.0;
/// Height of the top and of the bottom glass group.
pub const GROUP_HEIGHT: f32 = 56.0;
/// Height of a tab bar's tabs. The bar is anchored: opaque, the
/// window's full width, from the bottom edge up, the gesture zone under
/// its tabs.
pub const TAB_BAR: f32 = 52.0;
/// Height of the composer field and its Send island.
pub const COMPOSER_HEIGHT: f32 = 48.0;
/// Avatar of a person or thing shown on its own, as a search hit.
pub const AVATAR: f32 = 46.0;
/// Avatar in a list row: a conversation, a call, a suggestion.
pub const ROW_AVATAR: f32 = 42.0;
/// Avatar in the top group.
pub const AVATAR_SMALL: f32 = 36.0;
/// Text on a chip.
pub const CHIP_TEXT: f32 = 12.0;
/// A sheet's grab handle: a strip this tall along its top edge, the whole
/// width, with a pill `GRAB_WIDTH` by `GRAB_THICKNESS` in its middle, at the
/// size the keyboard's handle has on the screen (denial
/// `edge_panel_layer.dart`).
pub const GRAB_STRIP: f32 = 24.0 / super::APP_ZOOM;
pub const GRAB_WIDTH: f32 = 44.0 / super::APP_ZOOM;
pub const GRAB_THICKNESS: f32 = 5.0 / super::APP_ZOOM;

/// Where what rides on the on-screen keyboard sits, lp above the
/// window's bottom edge while the keyboard is `keyboard` lp tall, 0 when
/// it is down: on the gesture zone, or a gap above the keys. Only text
/// fields ride on the keys; everything else stays where it is, under the
/// keyboard's glass.
pub fn bottom_inset(keyboard: f32) -> f32 {
    (keyboard + gutter()).max(GESTURE_INSET)
}

/// Padding above the first island of a scroll viewport, which starts at
/// the top group's upper edge: the group and the gap under it.
pub fn content_top() -> f32 {
    group_height() + island_gap()
}

/// Padding under the last island of a scroll viewport, which runs to the
/// window's bottom edge, under the gesture zone and the keyboard: the
/// gutter clear of everything at the bottom. `fixed` lp stay on the
/// gesture zone (a tab bar, a call bar) and are under the keyboard while
/// it is up; `riding` lp ride on the keys (a composer).
pub fn content_bottom(keyboard: f32, fixed: f32, riding: f32) -> f32 {
    let keys = if riding > 0.0 {
        bottom_inset(keyboard) + riding
    } else {
        keyboard
    };
    (GESTURE_INSET + fixed).max(keys) + gutter()
}

/// The top of a scrolling screen that leaves as its content scrolls on
/// and comes back as soon as it scrolls back, wherever it is: how far it
/// is up and away, lp, out of `range`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollAway {
    /// The content's scroll offset when last followed.
    last: f32,
    away: f32,
    /// How far it could go when last followed.
    range: f32,
}

impl ScrollAway {
    /// Starts over shown, the content at `offset`.
    pub fn shown(offset: f32) -> Self {
        Self {
            last: offset,
            away: 0.0,
            range: 0.0,
        }
    }

    /// Follows the content to `offset`, lp scrolled from its start, and
    /// says how far up the top is now. It moves with the content, up to
    /// `range` away, and never further than the content has scrolled, so
    /// at the start it is all there. With another `range`, in a theme whose
    /// top is higher, it stays away by the same share: the rows above have
    /// other heights too, so how far the content moved says nothing.
    pub fn follow(&mut self, offset: f32, range: f32) -> f32 {
        let offset = offset.max(0.0);
        if self.range > 0.0 && self.range != range {
            self.away *= range / self.range;
            self.last = offset;
        }
        self.range = range;
        self.away = (self.away + offset - self.last).clamp(0.0, range.min(offset));
        self.last = offset;
        self.away
    }

    pub fn away(&self) -> f32 {
        self.away
    }
}

/// How far the shell lifts a view `height` tall for the keyboard.
pub fn keyboard_lift(height: f32) -> f32 {
    (0.3 * height).min(KEYBOARD_LIFT)
}
