//! The window's root: the editor, or with no file the recent screenshots,
//! which open the editor. It lays the window out under Denial's status
//! bar once, before the first frame, and hands the bar's height down.

use gpui::{AnyElement, Context, Entity, Focusable, FocusHandle, IntoElement, Render, Subscription, Window, div, prelude::*};

use super::output::{Editor, Markup};
use denial_markup_kit::recent;
use denial_markup_kit::ui::grid::{Pick, Shots, Source};

/// Markup's recent files: the screenshots.
const SCREENSHOTS: Source = Source {
    context: "Markup",
    title: "Screenshots",
    one: "1 screenshot",
    many: "screenshots",
    empty: "No screenshots yet. The ones you take appear here.",
    dir: recent::dir,
    wanted: recent::is_image,
    thumbnail: |path, side| Some((image::open(path).ok()?.thumbnail(side, side).to_rgba8(), None)),
};
use denial_markup_kit::ui::Leave;
use crate::cli::Args;

enum Screen {
    Grid(Entity<Shots>),
    Editor(Entity<Editor>),
}

pub struct Root {
    args: Args,
    screen: Option<Screen>,
    status_top: f32,
    full_screen: bool,
    from_grid: bool,
    focus: FocusHandle,
    _screen: Option<Subscription>,
    _insets: Option<Subscription>,
}

impl Root {
    pub fn new(args: Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (status_top, insets) = denial_look_gpui::under_status_bar(window, cx, |this: &mut Self| &mut this.status_top);
        let full_screen = insets.is_some();
        let mut root = Self {
            screen: None,
            status_top,
            full_screen,
            from_grid: args.path.is_none(),
            focus: cx.focus_handle(),
            _screen: None,
            _insets: insets,
            args: args.clone(),
        };
        match args.path.clone() {
            Some(path) => root.open_editor(args, path, window, cx),
            None => root.open_grid(window, cx),
        }
        root
    }

    fn open_editor(&mut self, args: Args, path: std::path::PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let (top, full) = (self.status_top, self.full_screen);
        let editor = cx.new(|cx| Editor::new(Markup, args, path, top, full, window, cx));
        self._screen = Some(cx.subscribe_in(&editor, window, |root, _, leave: &Leave, window, cx| match leave {
            Leave::Back if root.from_grid => root.open_grid(window, cx),
            _ => cx.quit(),
        }));
        window.focus(&editor.focus_handle(cx), cx);
        self.screen = Some(Screen::Editor(editor));
        cx.notify();
    }

    fn open_grid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let top = self.status_top;
        let grid = cx.new(|cx| {
            let mut shots = Shots::new(SCREENSHOTS, cx);
            shots.status_top = top;
            shots
        });
        self._screen = Some(cx.subscribe_in(&grid, window, |root, _, pick: &Pick, window, cx| match pick {
            Pick::Open(path) => {
                let args = Args { path: Some(path.clone()), fresh: false, share: false, from: None, ..root.args.clone() };
                root.open_editor(args, path.clone(), window, cx);
            }
            Pick::Close => cx.quit(),
        }));
        window.focus(&grid.read(cx).focus_handle(), cx);
        self.screen = Some(Screen::Grid(grid));
        cx.notify();
    }
}

impl Focusable for Root {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}


impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.status_top;
        let child: AnyElement = match &self.screen {
            None => div().into_any_element(),
            Some(Screen::Editor(editor)) => {
                if editor.read(cx).status_top != top {
                    editor.update(cx, |editor, cx| {
                        editor.status_top = top;
                        cx.notify();
                    });
                }
                editor.clone().into_any_element()
            }
            Some(Screen::Grid(grid)) => {
                if grid.read(cx).status_top != top {
                    grid.update(cx, |grid, cx| {
                        grid.status_top = top;
                        cx.notify();
                    });
                }
                grid.clone().into_any_element()
            }
        };
        div().size_full().child(child)
    }
}
