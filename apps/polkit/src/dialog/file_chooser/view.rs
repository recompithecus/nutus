//! The picker's surface: its window, and the head, the strip, the folder
//! and the foot stacked in it as [`plan`] says.

use std::time::Instant;

use denial_look::theme::Metric;
use denial_look_gpui::say;
use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    AnyElement, Context, Div, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, div, list, point, prelude::*, px, size,
};

use super::fs::Listing;
use super::plan::{Head, Need, Plan, plan};
use super::request::Mode;
use super::{FileChooser, Phase, places};
use crate::dialog::{Cancel, Confirm};

/// The window's name, as Denial knows its own dialogs.
const NAMESPACE: &str = "dev.denial.FileChooser";
/// The desk window's size when it opens, and the least it can be made.
const DESK_WIDTH: Metric = Metric::shell(880.0, 880.0);
const DESK_HEIGHT: Metric = Metric::shell(600.0, 600.0);
const DESK_LEAST_WIDTH: Metric = Metric::shell(320.0, 320.0);
const DESK_LEAST_HEIGHT: Metric = Metric::shell(300.0, 300.0);
/// The phone's sheet before it knows the screen's height.
const SHEET_FIRST: Metric = Metric::shell(560.0, 560.0);

// Its own namespace: GPUI registers every action of the program once, and
// upstream's files.rs already names `file_chooser::Up`.
gpui::actions!(denial_files, [Up]);

/// The window: on the phone the screen above the keyboard, the drawer in it
/// (`drawer`); a window on the desk, which Denial pins over the app and
/// centres.
pub fn window_options(phone: bool) -> WindowOptions {
    let (bounds, kind, resizable) = if phone {
        (
            size(px(0.), px(SHEET_FIRST.touch)),
            WindowKind::LayerShell(LayerShellOptions {
                namespace: super::drawer::LAYER_NAMESPACE.to_owned(),
                layer: Layer::Overlay,
                anchor: Anchor::LEFT | Anchor::RIGHT,
                exclusive_zone: None,
                exclusive_edge: None,
                margin: None,
                keyboard_interactivity: KeyboardInteractivity::OnDemand,
            }),
            false,
        )
    } else {
        (
            size(px(DESK_WIDTH.pointer), px(DESK_HEIGHT.pointer)),
            WindowKind::Normal,
            true,
        )
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(gpui::Bounds {
            origin: point(px(0.), px(0.)),
            size: bounds,
        })),
        window_background: WindowBackgroundAppearance::Transparent,
        titlebar: Some(TitlebarOptions {
            title: Some(say("Choose files")),
            ..Default::default()
        }),
        app_id: Some(NAMESPACE.to_owned()),
        kind,
        focus: false,
        show: true,
        is_movable: true,
        is_resizable: resizable,
        is_minimizable: false,
        window_min_size: (!phone)
            .then(|| size(px(DESK_LEAST_WIDTH.pointer), px(DESK_LEAST_HEIGHT.pointer))),
        ..Default::default()
    }
}

/// Binds the picker's own keys.
pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        gpui::KeyBinding::new("backspace", Up, Some("FileChooser")),
        gpui::KeyBinding::new("alt-up", Up, Some("FileChooser")),
    ]);
}

impl FileChooser {
    /// What the request needs room for.
    fn need(&self) -> Need {
        let Some(request) = self.request() else {
            return Need::default();
        };
        Need {
            choice_rows: super::choices::rows(request, self.filter, &self.values).len(),
            save: request.mode == Mode::Save,
            act: !self.tap_answers(),
        }
    }

    /// On the phone, one file, nothing to confirm: a tap answers, and there
    /// is no button.
    pub(super) fn tap_answers(&self) -> bool {
        self.request()
            .is_some_and(|request| self.kit.touch() && request.picks_files() && !request.multiple)
    }

    /// The title the app passed and the app's name: in two lines in a tall
    /// touch bar, else on one. On the phone a finger on it drags the sheet,
    /// as on the grab handle above it.
    fn title(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let Some(request) = self.request() else {
            return div();
        };
        let app = crate::apps::find(&request.app_id)
            .map(|app| app.name)
            .filter(|name| !name.is_empty())
            .unwrap_or_default();
        let two = plan.head == Head::Bar && kit.touch();
        let title_size = if plan.head == Head::Bar {
            kit.heading()
        } else {
            kit.title()
        };
        let title = div()
            .min_w_0()
            .truncate()
            .text_size(px(title_size))
            .font_weight(kit.medium())
            .child(say(request.title.clone()));
        let app = (!app.is_empty()).then(|| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(kit.body()))
                .text_color(kit.ink3())
                .child(app)
        });
        let column = div()
            .relative()
            .min_w_0()
            .flex_1()
            .flex()
            .overflow_hidden()
            .pl(px(kit.half()))
            .when(self.phone, |column| column.child(self.grip(cx)));
        if two {
            column
                .flex_col()
                .gap(px(kit.gap_line()))
                .child(title)
                .children(app)
        } else {
            column
                .items_baseline()
                .gap(px(kit.gap_glyph()))
                .child(title)
                .children(app)
        }
    }

    /// The head: a bar when the surface is tall, else the start of the
    /// strip that also holds the crumbs. Its title starts where the crumbs'
    /// names do. No close glyph: the phone's sheet is dragged or tapped
    /// away, the desk's window closes from its frame or with Esc.
    fn head(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let row = div()
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .px(px((plan.edge - kit.half()).max(0.0)));
        match plan.head {
            Head::Bar => row
                .h(px(kit.m(kit.theme().sizes.bar)))
                .child(self.title(plan, cx)),
            Head::Strip => row
                .h(px(kit.target()))
                .child(
                    self.title(plan, cx)
                        .flex_none()
                        .max_w(gpui::relative(0.3))
                        .pr(px(kit.half())),
                )
                .child(self.where_now(plan, cx))
                .child(self.tools(plan, self.crumbs.word, cx)),
        }
    }

    /// Where the picker is: the crumbs, or on one pane the search field
    /// while search is up.
    fn where_now(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        if self.searching && !plan.two_panes {
            return div()
                .flex_1()
                .min_w_0()
                .px(px(self.kit.half()))
                .child(self.search_field(cx));
        }
        self.crumbs(plan, cx)
    }

    /// The strip under a bar: the crumbs and the tools.
    fn strip(&self, plan: &Plan, cx: &mut Context<Self>) -> Option<Div> {
        (plan.head == Head::Bar).then(|| {
            div()
                .flex_none()
                .h(px(self.kit.target()))
                .flex()
                .items_center()
                .px(px((plan.edge - self.kit.half()).max(0.0)))
                .child(self.where_now(plan, cx))
                .child(self.tools(plan, self.crumbs.word, cx))
        })
    }

    /// One sentence in the middle of the folder's region.
    fn sentence(&self, text: String) -> AnyElement {
        let kit = &self.kit;
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px(px(kit.inset()))
            .child(
                div()
                    .text_size(px(kit.body()))
                    .text_color(kit.ink3())
                    .text_center()
                    .child(text),
            )
            .into_any_element()
    }

    /// The folder: its rows, or the sentence that says why there are none.
    fn folder(&self, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let name = places::folder_name(&self.places, &self.at);
        let saving = self
            .request()
            .is_some_and(|request| request.mode != Mode::Open);
        if let Some(found) = &self.found
            && found.is_empty()
        {
            let query = self.query.read(cx).text().trim().to_owned();
            let scope = places::folder_name(&self.places, &self.search_scope());
            return self.sentence(format!(
                "Nothing in {scope} matches \u{201c}{query}\u{201d}."
            ));
        }
        match &self.listing {
            _ if self.found.is_some() => self.rows(plan, cx),
            Listing::Loading => div().into_any_element(),
            Listing::Gone => self.sentence(format!("{name} is not here any more.")),
            Listing::NoAccess => self.sentence(format!(
                "You can\u{2019}t open {name}. Only the system can read it."
            )),
            Listing::Ready(_) if self.shown.is_empty() => self.sentence(if saving {
                format!("{name} is empty. Save here, or pick another folder.")
            } else {
                format!("{name} is empty.")
            }),
            Listing::Ready(_) => self.rows(plan, cx),
        }
    }

    /// The folder's rows, a virtual list.
    fn rows(&self, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let plan = *plan;
        list(
            self.list.clone(),
            cx.processor(move |this, ix: usize, window, cx| this.list_item(ix, &plan, window, cx)),
        )
        .size_full()
        .into_any_element()
    }
}

impl Render for FileChooser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        // The sheet rises from its first frame with the request, not from
        // when the request came, so no part of the slide is missed.
        if self.phone && matches!(self.phase, Phase::Asking(_)) {
            self.slide.rise(&self.kit.look);
        }
        let now = Instant::now();
        // The phone lays the sheet out, the desk the whole window.
        let sheet = self
            .phone
            .then(|| self.sheet_height(window, cx))
            .flatten()
            .unwrap_or(f32::from(viewport.height));
        let kit = &self.kit;
        let plan = plan(
            f32::from(viewport.width),
            sheet,
            kit.input,
            self.need(),
            kit.theme(),
        );
        let surface = div()
            .id("file-chooser")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .font(self.font.clone())
            .text_color(kit.ink())
            .when(!self.phone, |surface| surface.bg(kit.panel()))
            .track_focus(&self.focus)
            .key_context("Dialog FileChooser")
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.back(cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| this.accept(cx)))
            .on_action(cx.listener(|this, _: &Up, _, cx| this.up(cx)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                this.type_to_search(event, window, cx)
            }));
        denial_look_gpui::motion::drive(window, self.slide.running(now));
        let fit = if self.phone {
            self.fit_surface(window, cx)
        } else {
            None
        };
        if matches!(self.phase, Phase::Waiting) {
            return surface.children(fit);
        }
        self.fold_crumbs(&plan, window);
        self.refresh_items(&plan, cx);
        let head = self.head(&plan, cx);
        let body = self.body(&plan, window, cx);
        let panel = self.panel_layer(window, cx);
        let surface = if self.phone {
            surface
                .child(self.outside(cx))
                .child(self.sheet(sheet, now, cx).child(head).child(body))
        } else {
            surface.child(head).child(body)
        };
        surface.children(panel).children(fit)
    }
}

impl FileChooser {
    /// Under the head: the places beside the folder's pane, which holds its
    /// strip, its rows and the action row under them.
    fn body(&self, plan: &Plan, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let side = plan.two_panes.then(|| self.side(plan, cx));
        let strip = self.strip(plan, cx);
        let folder = self.folder(plan, cx);
        let foot = self.foot(plan, window, cx);
        // A drive that left, or would not open: one line, until the next move.
        let notice = self.notice.clone().map(|notice| {
            div()
                .flex_none()
                .px(px(plan.edge + self.kit.inset()))
                .pb(px(self.kit.page_top()))
                .text_size(px(self.kit.body()))
                .text_color(self.kit.ink3())
                .child(notice)
        });
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(strip)
            .children(notice)
            .child(div().flex_1().min_h_0().child(folder))
            .children(foot);
        div().flex_1().min_h_0().flex().children(side).child(main)
    }
}
