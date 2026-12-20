//! Clip: an editor for screen recordings on Denial.

mod compose;
mod files;
mod media;
mod model;
mod plan;
mod timeline;
mod ui;

use denial_markup_kit::cli;

use gpui::{App, Bounds, KeyBinding, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

const APP_ID: &str = "org.denialwm.Clip";

fn main() {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("denial-clip: {error}");
            eprintln!("usage: denial-clip [--share] [--fresh] [--scale S] [--from X,Y,W,H] [PATH]");
            std::process::exit(2);
        }
    };
    application().with_assets(ui::MarkupAssets).run(move |cx: &mut App| {
        denial_look_gpui::zoom_app(denial_look::Surface::Window);
        // Denial's Back gesture arrives as KEY_BACK, which GPUI names `back`.
        cx.bind_keys([KeyBinding::new("back", ui::Back, None), KeyBinding::new("escape", ui::Back, None)]);
        let bounds = Bounds::centered(None, size(px(1000.), px(700.)), cx);
        let open = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: Some(TitlebarOptions { title: Some("Clip".into()), ..Default::default() }),
                app_id: Some(APP_ID.into()),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| ui::Root::new(args, window, cx)),
        );
        cx.spawn(async move |_| {
            if let Err(error) = open.await {
                eprintln!("denial-clip: opening the window: {error}");
                std::process::exit(1);
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
