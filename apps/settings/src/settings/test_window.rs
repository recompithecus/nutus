//! The Settings test window, owned by each test.

use gpui::{Entity, TestAppContext, TestBackgroundExecutorExt, VisualTestContext};

use super::Settings;

pub(super) fn open(cx: &mut TestAppContext) -> (Entity<Settings>, VisualTestContext) {
    // The followers still do real I/O, which wakes the test scheduler from
    // other threads (zbus connects on `blocking`'s pool).
    cx.executor().allow_parking();
    cx.add_window_view(|window, cx| Settings::new(None, false, None, window, cx))
}

/// Draining tasks alone leaves the scheduled display tick pending in GPUI.
pub(super) fn frame(cx: &VisualTestContext) {
    cx.run_until_parked_with_frame();
}
