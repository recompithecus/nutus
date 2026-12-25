//! Durations in milliseconds, on Denial's duration scale through
//! `Look::tween`, and the distances that go with them. MOBILE_APP_MATERIALS.md
//! has the table they come from.

/// Launch: islands rise and fade in one after another, with ease-out
/// cubic.
pub const LAUNCH_DELAY: u64 = 120;
pub const LAUNCH_STEP: u64 = 45;
pub const LAUNCH: u64 = 380;
pub const LAUNCH_RISE: f32 = 18.0;
/// Glass groups fade in at launch.
pub const GROUP_FADE: u64 = 160;
/// Between screens: what leaves fades out, then what arrives rises in,
/// nearest first, on the decelerate curve.
pub const OUT: u64 = 160;
pub const IN: u64 = 240;
pub const IN_STEP: u64 = 18;
pub const IN_RISE: f32 = 17.0;
/// A bottom group drops away by this much, and composer islands rise by
/// it; they arrive `BOTTOM_DELAY` into the switch.
pub const BOTTOM_TRAVEL: f32 = 28.0;
pub const BOTTOM_DELAY: u64 = 120;
/// Between tabs the screens slide side by side, the way the tabs are
/// ordered, on the decelerate curve; nothing fades.
pub const SLIDE: u64 = 300;
/// A sheet from the window's bottom edge (`modal_sheet`) rises over `SLIDE`
/// on the decelerate curve and leaves over `IN` on ease-in, as Packages'
/// sheet does. Dragged by its grab handle it follows the finger; let go
/// faster than `SHEET_FLICK` logical pixels a second, it goes the way it
/// was flung, slower, it stays while more than `SHEET_KEEP` of it shows:
/// the rule of the shell's app drawer (denial `home_surface.dart`).
pub const SHEET_FLICK: f32 = 600.0;
pub const SHEET_KEEP: f32 = 0.4;
/// A finger still this long before it lifts flings nothing.
pub const SHEET_STILL: u64 = 60;
/// A finger's speed takes this share of each new sample, the rest from
/// before (LIQUID_MOTION.md: 0.6 old, 0.4 new).
pub const FINGER_BLEND: f32 = 0.4;
/// Glass group contents cross-fade: out over `GROUP_OUT`, in over
/// `GROUP_IN` from `GROUP_IN_DELAY`.
pub const GROUP_OUT: u64 = 100;
pub const GROUP_IN_DELAY: u64 = 140;
pub const GROUP_IN: u64 = 140;
/// A new message rises and fades in, ease-out cubic.
pub const NEW_MESSAGE: u64 = 300;
pub const NEW_MESSAGE_RISE: f32 = 16.0;
/// Long press: the island lifts over `LIFT`, its shadow deepening to
/// `floating::LIFT_SHADOW_*`; the rest dims to `DIM_ALPHA` over `DIM`,
/// and its actions fade in meanwhile.
pub const LIFT: u64 = 120;
pub const DIM: u64 = 160;
pub const DIM_ALPHA: f32 = 0.28;
/// Chips only fade, in this long.
pub const CHIP_FADE: u64 = 160;
/// An unread count fades out after its conversation opens.
pub const READ: u64 = 420;
/// A short notice stays this long. Not scaled: it is read, not watched.
pub const NOTICE: u64 = 1800;

/// Something small that appears, such as a password dot: it grows from
/// `APPEAR_FROM` of its size on `ease_out_back`.
pub const APPEAR: u64 = 240;
pub const APPEAR_FROM: f32 = 0.35;
/// It shrinks away on `ease_in`. Several leaving at once go last first,
/// `VANISH_STEP` apart, all gone within `VANISH_STAGGER` more.
pub const VANISH: u64 = 150;
pub const VANISH_STEP: u64 = 14;
pub const VANISH_STAGGER: u64 = 120;
/// A refusal, such as a wrong password: the card shakes sideways by up
/// to `SHAKE_DISTANCE`.
pub const SHAKE: u64 = 480;
pub const SHAKE_DISTANCE: f32 = 10.0;
/// A text cursor blinks this often. Not scaled: it is not motion.
pub const BLINK: u64 = 530;
/// Waiting, such as a password being checked: a wave runs along a row
/// of items, `PULSE_FLOOR` to full size, `PULSE_RATE` half-turns a
/// second, `PULSE_LAG` radians behind from item to item.
pub const PULSE_FLOOR: f32 = 0.62;
pub const PULSE_RATE: f32 = 1.7;
pub const PULSE_LAG: f32 = 0.55;

/// Whether a sheet let go with `shown` of it showing (0 to 1), moving down
/// at `down_velocity` logical pixels a second (up is negative), stays.
pub fn sheet_stays(shown: f32, down_velocity: f32) -> bool {
    if down_velocity > SHEET_FLICK {
        false
    } else if down_velocity < -SHEET_FLICK {
        true
    } else {
        shown > SHEET_KEEP
    }
}

/// Where a shake is at progress `t`, from -1 to 1: three swings that
/// die away.
pub fn shake(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * std::f32::consts::PI * 6.0).sin() * (1.0 - t)
}

/// The size of item `index` of a waiting wave `seconds` after it began,
/// from `PULSE_FLOOR` to 1.
pub fn pulse(seconds: f32, index: usize) -> f32 {
    let wave =
        0.5 + 0.5 * (seconds * std::f32::consts::PI * PULSE_RATE - index as f32 * PULSE_LAG).sin();
    PULSE_FLOOR + (1.0 - PULSE_FLOOR) * wave
}
