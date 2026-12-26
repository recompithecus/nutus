//! Following Denial's settings while a window is open, for the editor and
//! the grid of recent files alike.

use denial_look::{Look, SettingsWatch};
use gpui::{AppContext, Context, Task};

/// Gives `take` Denial's look afresh whenever its settings change, for as
/// long as the task and the view are kept.
pub fn follow_look<T: 'static>(cx: &mut Context<T>, take: fn(&mut T, Look, &mut Context<T>)) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut watch = match SettingsWatch::new() {
            Ok(watch) => watch,
            Err(error) => return eprintln!("markup-kit: following Denial's settings: {error}"),
        };
        loop {
            if let Err(error) = watch.changed().await {
                return eprintln!("markup-kit: following Denial's settings: {error}");
            }
            let look = cx.background_spawn(async { Look::load() }).await;
            if this.update(cx, |view, cx| take(view, look, cx)).is_err() {
                return;
            }
        }
    })
}
