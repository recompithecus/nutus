use crate::{model::*, plan::*};
use denial_look::{INSET, Look, floating, mobile::*, motion, nested_radius, palette};
use denial_look_gpui::{
    self as ui, Icon, Item, Segment, color, control_fill, control_radius, icon, input::TextInput,
    island, solid,
};
use denial_procs::{Action, Actions, DenialState, Kind, Outcome, Sample, Signal, Source};
use gpui::Focusable;
use gpui::{
    AnyElement, App, Div, Entity, FocusHandle, FontWeight, MouseButton, Stateful, Window, div,
    prelude::*, px, relative,
};
use std::time::{Duration, Instant};
mod charts;
mod layers;
mod live;
mod moves;
mod tune;
use crate::tuning::{Mark, Settings};
use layers::Layer;
use live::{Fills, Live};
use moves::Moves;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use std::{cell::RefCell, rc::Rc};

mod chrome;
mod controls;
mod dialogs;
mod gestures;
mod menus;
mod parts;
mod rows;
mod sheets;
mod shots;
mod table;
mod worker;
use controls::{Menu, Request};
use dialogs::Notice;
use gestures::Drag;
use parts::{CARD_INSET, Fill, ICON, line, on_baseline};
use shots::Preview;

type Cx<'a> = gpui::Context<'a, Tasks>;
type Button = Stateful<Div>;
struct Tasks {
    m: Model,
    look: Look,
    font: gpui::Font,
    /// The fixed-width family for a command line, where one is installed.
    mono: Option<gpui::SharedString>,
    focus: FocusHandle,
    field: Entity<TextInput>,
    search_open: bool,
    list: gpui::ListState,
    detail_list: gpui::ListState,
    detail: Option<Key>,
    command_all: bool,
    process_all: bool,
    menu: Option<Menu>,
    confirm: Option<Request>,
    notice: Option<Notice>,
    send: Option<std::sync::mpsc::SyncSender<Request>>,
    preview: Option<Preview>,
    p: Plan,
    top: f32,
    keyboard: f32,
    hidden: Vec<Col>,
    columns: Columns,
    compositor_scale: f32,
    away: ScrollAway,
    drag: Option<Drag>,
    reveal: Option<Key>,
    sheet: Entity<Layer>,
    page_layer: Entity<Layer>,
    layout_key: Option<(f32, f32, Tune)>,
    interval: Arc<AtomicU32>,
    _subscriptions: Vec<gpui::Subscription>,
    /// What moves (`moves.rs`), and the frame's time for all of it.
    moves: Moves,
    now: Instant,
    /// Whether the page draws the next frame too, by itself.
    page_moving: bool,
    /// Which island each row is in, counted from the top.
    islands: Vec<u16>,
    /// While the rows of the screen a tab change leaves are built.
    drawing_leaving: bool,
    /// The meters' fills, and the layer that pours them (`live.rs`).
    fills: Rc<RefCell<Fills>>,
    live: Entity<Live>,
    /// Denial's "Liquid animations".
    liquid: bool,
    /// The notice's chip fading in and out.
    fade: Option<dialogs::Fade>,
}
pub fn run() {
    let preview = Preview::parse();
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(move |cx: &mut App| {
            ui::zoom_app(denial_look::Surface::Window);
            ui::input::bind_keys(cx);
            let (w, h) = preview.as_ref().map_or((540., 1100.), |p| p.size());
            let bounds = gpui::Bounds::centered(None, gpui::size(px(w), px(h)), cx);
            let win = cx.open_window(
                gpui::WindowOptions {
                    window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                    window_background: gpui::WindowBackgroundAppearance::Transparent,
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("Tasks".into()),
                        ..Default::default()
                    }),
                    app_id: Some("org.denialwm.Tasks".into()),
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| Tasks::new(preview, window, cx)),
            );
            cx.spawn(async move |cx| {
                let window = win.await.unwrap();
                window.update(cx, |v, w, cx| w.focus(&v.focus, cx)).unwrap();
            })
            .detach();
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.activate(true);
        });
}
impl Tasks {
    fn new(preview: Option<Preview>, window: &mut Window, cx: &mut Cx) -> Self {
        let look = Look::load();
        let installed = cx.text_system().all_font_names();
        let font = figures(gpui::font(look.font_family(&installed)));
        let mono = ["DejaVu Sans Mono", "Noto Sans Mono", "Adwaita Mono"]
            .into_iter()
            .find(|family| installed.iter().any(|name| name == family))
            .map(Into::into);
        let field = cx.new(|cx| TextInput::new("Filter apps and processes", &look, 1, cx));
        let (top, status) = ui::under_status_bar(window, cx, |v| &mut v.top);
        let mut subs: Vec<_> = status.into_iter().collect();
        if window.handle_keyboard_inset() {
            subs.push(cx.observe_keyboard_inset(window, |v, w, cx| {
                let height = f32::from(w.keyboard_inset().height);
                if height == 0. && v.keyboard > 0. {
                    w.focus(&v.focus, cx);
                }
                v.keyboard = height;
                cx.notify();
            }));
        }
        subs.push(cx.observe(&field, |v, f, cx| {
            let q = f.read(cx).text();
            if q != v.m.query {
                v.m.query = q.to_owned();
                v.m.scope = None;
                let found = std::mem::take(&mut v.m.targets);
                v.refresh(true, cx);
                // What a key changed fades in; what it left alone stays.
                if found != v.m.targets {
                    v.moves.results = Some(v.look.tween(motion::GROUP_IN));
                }
            }
        }));
        subs.push(
            cx.subscribe_in(&field, window, |v, _, _: &ui::input::Submitted, w, cx| {
                if let Some(k) = v.m.targets.first().cloned() {
                    w.focus(&v.focus, cx);
                    v.open(k, cx);
                }
            }),
        );
        let columns = Columns::new(&[]);
        // A layer supplies both factors; ordinary windows receive the second
        // from the compositor. Cache it rather than reading settings on touch.
        let compositor_scale =
            denial_look::app_zoom(denial_look::Surface::Layer) / denial_look::APP_ZOOM;
        let fills = Rc::new(RefCell::new(Fills::default()));
        let live = cx.new(|_| Live::new(fills.clone()));
        let mut tasks = Self {
            m: Model::new(unsafe { libc::getuid() }),
            moves: Moves::default(),
            now: Instant::now(),
            page_moving: false,
            islands: vec![],
            drawing_leaving: false,
            fills,
            live,
            liquid: moves::liquid_animations(),
            fade: None,
            look,
            font,
            mono,
            focus: cx.focus_handle(),
            field,
            search_open: false,
            list: ui::list_state(6),
            detail_list: ui::list_state(0),
            detail: None,
            command_all: false,
            process_all: false,
            menu: None,
            confirm: None,
            notice: None,
            send: None,
            preview,
            p: plan(540., 1100., Tune::default(), &columns),
            columns,
            compositor_scale,
            top,
            keyboard: 0.,
            hidden: vec![],
            away: ScrollAway::shown(0.),
            drag: None,
            reveal: None,
            page_layer: Layer::new(false, cx),
            sheet: Layer::new(true, cx),
            layout_key: None,
            interval: Arc::new(AtomicU32::new(Settings::default().tick)),
            _subscriptions: subs,
        };
        if tasks.preview.is_some() {
            tasks.fixture(window, cx);
        } else {
            tasks.start(cx)
        }
        tasks
    }
    fn refresh(&mut self, reset: bool, cx: &mut Cx) {
        let old = std::mem::take(&mut self.m.rows);
        self.m.rebuild(true);
        if reset {
            self.list.reset(self.m.rows.len());
            self.away = ScrollAway::shown(0.);
        }
        // Rows a new order moved start from where they were.
        self.rebuilt(old, true);
        cx.notify();
    }
    fn filtering(&self) -> bool {
        !self.m.query.trim().is_empty()
    }
    fn graphs(&self) -> bool {
        self.m.tab == Tab::Graphs && !self.filtering()
    }
    fn layout(&mut self, w: &mut Window, cx: &mut Cx) {
        let size = w.viewport_size();
        let desk = self.preview.as_ref().map_or_else(
            || {
                !w.handle_system_insets()
                    || (self.top == 0.
                        && w.system_insets().bottom == px(0.)
                        && !w.handle_keyboard_inset())
            },
            |p| p.desk,
        );
        let top = if self.preview.is_some() && !desk {
            STATUS_STRIP / PREVIEW_SCALE
        } else {
            self.top
        };
        let tune = Tune {
            desk,
            mouse: self
                .preview
                .as_ref()
                .map_or_else(|| !w.last_input_was_touch(), |p| p.desk),
            top,
            bottom: if desk { 0. } else { GESTURE_INSET },
            // Denial draws the window larger by the apps scale, so the
            // shell's zone is that much less of it than the token says.
            gesture: if desk {
                0.
            } else if self.preview.is_some() {
                GESTURE_INSET / PREVIEW_SCALE
            } else {
                GESTURE_INSET / self.compositor_scale.max(1.)
            },
            keyboard: self.keyboard,
            detail: self.detail.is_some(),
            table_min: self.m.settings.table as f32,
            inline_min: self.m.settings.inline as f32,
            pointer: self.m.settings.pointer as f32,
            touch: self.m.settings.touch as f32,
            contract_gap: self.m.settings.contract,
            footer: if self.notice.is_some() { 52. } else { 0. },
        };
        let key = (f32::from(size.width), f32::from(size.height), tune);
        if self.layout_key == Some(key) {
            return;
        }
        self.layout_key = Some(key);
        // A window takes its size after its first frame: a launch still
        // under way starts over at the size it is seen at.
        self.moves.relaunch(&self.look);
        let p = plan(key.0, key.1, tune, &self.columns);
        self.page_layer.update(cx, |_, cx| cx.notify());
        self.sheet.update(cx, |_, cx| cx.notify());
        if self.p.wide != p.wide {
            self.field.update(cx, |f, cx| {
                f.set_placeholder(
                    if p.wide {
                        "Filter"
                    } else {
                        "Filter apps and processes"
                    },
                    cx,
                )
            });
        }
        self.p = p;
    }
    fn ink(&self) -> gpui::Hsla {
        solid(self.look.palette.foreground)
    }
    fn dim(&self) -> gpui::Hsla {
        solid(self.look.palette.secondary)
    }
    fn accent(&self) -> gpui::Hsla {
        solid(self.look.accent_text)
    }
    /// Text of `size` in its line box, in the secondary colour.
    fn label(&self, text: impl Into<gpui::SharedString>, size: f32) -> Div {
        self.text(text, size).text_color(self.dim())
    }
    /// Something to press: centred contents, the control radius, and a
    /// redraw when what it did shows. Its fills are the caller's.
    fn pressable(
        &self,
        id: impl Into<gpui::ElementId>,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        div()
            .id(id)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .rounded(control_radius(&self.look))
            .on_click(cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                let before = v.visible();
                action(v, w, cx);
                if before != v.visible() {
                    cx.notify();
                }
            }))
    }
    /// A clear button: the hover fill under the pointer, the pressed fill
    /// while it is pressed.
    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        let pressed = color(self.look.palette.foreground, denial_look::PRESSED_FILL);
        let hover = color(self.look.palette.foreground, denial_look::HOVER_FILL);
        self.pressable(id, cx, action)
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
    }
}
/// Figures of one width, so a value that changes does not move its row.
pub(super) fn figures(mut font: gpui::Font) -> gpui::Font {
    font.features = gpui::FontFeatures::new([(gpui::FontFeatureTag::expect_valid(*b"tnum"), 1)]);
    font
}
impl Render for Tasks {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        self.layout(w, cx);
        self.time_notice(cx);
        let now = Instant::now();
        // What floats over the page moves on frames of the layer over it:
        // the page under it keeps its last frame (AGENTS.md, rule 4).
        if self.overlays(now) | self.notice_moving(now) {
            let live = self.live.entity_id();
            w.on_next_frame(move |_, cx| cx.notify(live));
        }
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(ui::backing(&self.look))
            .font(self.font.clone())
            .text_color(self.ink())
            // Packages sets no size: GPUI's 16, as the mock-up's `.app`.
            .text_size(px(16.))
            .line_height(px(line(16.)))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, _, _, _| v.m.touched = Some(Instant::now())),
            );
        root = root
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Layer::cached(&self.page_layer)),
            )
            .child(self.live.clone());
        if self.detail.is_some() {
            root = root.child(div().absolute().inset_0().child(Layer::cached(&self.sheet)));
        }
        if let Some(menu) = &self.menu {
            root = root.child(self.menu_layer(menu, now, cx));
        }
        if let Some(req) = &self.confirm {
            root = root.child(self.confirm_layer(req, now, cx));
        }
        root.children(self.notice_layer(now, cx))
    }
}

impl Tasks {
    /// What the page shows under the bars: the strip of a short window,
    /// the graphs, or the list.
    fn body(&self, small: bool, cx: &mut Cx) -> AnyElement {
        if small && !self.filtering() && !self.graphs() {
            self.small(cx).into_any_element()
        } else if self.graphs() {
            self.graphs_page(false, true).into_any_element()
        } else {
            self.page(false, cx)
        }
    }
    /// The screen a tab change leaves.
    fn leaving_body(&self, cx: &mut Cx) -> Option<AnyElement> {
        let turn = self.moves.turn.as_ref()?;
        Some(if turn.leaving.graphs() {
            self.graphs_page(false, false).into_any_element()
        } else {
            self.page(true, cx)
        })
    }
    fn content(&mut self, cx: &mut Cx) -> Div {
        self.settle();
        let p = self.p.clone();
        let now = self.now;
        let mut root = div().size_full().relative();
        let small = p.shape != Shape::Full;
        let top = if p.wide || small { 0. } else { p.top };
        // Between the bars nothing of the page is over a row: there a
        // moving fill is left to the layer over the page.
        let free = if small {
            (0., 0.)
        } else if p.wide {
            (0., p.h - p.footer)
        } else {
            (p.top + (GROUP_HEIGHT - self.top_away()).max(0.), p.bars)
        };
        self.fills.borrow_mut().begin(free);
        let body = self.body(small, cx);
        let screen = |x: f32, opacity: f32, body: AnyElement| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(x * p.main_w))
                .w(px(p.main_w))
                .opacity(opacity)
                .child(body)
        };
        let page = div()
            .absolute()
            .left(px(p.main_x))
            .w(px(p.main_w))
            .top(px(top))
            .bottom(px(p.footer))
            .overflow_hidden();
        let turn = self
            .moves
            .turn
            .as_ref()
            .map(|turn| (turn.places(now), turn.fading(now)));
        let page = match turn {
            // A phone's screens slide side by side, nothing fading.
            Some((Some((gone, come)), _)) => page
                .children(self.leaving_body(cx).map(|body| screen(gone, 1., body)))
                .child(screen(come, 1., body)),
            // Beside a desk's list the page that leaves fades out first.
            Some((None, Some(left))) => page
                .child(screen(0., 1., body))
                .children(self.leaving_body(cx).map(|body| screen(0., left, body))),
            _ => page.child(screen(0., self.moves.results(now), body)),
        };
        root = root.child(page);
        root = root.child(self.drag_tracker(cx));
        if p.inline && !self.graphs() {
            root = root.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .bottom_0()
                    .w(px(p.main_x))
                    .child(self.graphs_page(true, true)),
            );
        }
        if p.wide {
            root = root.child(self.sidebar(cx))
        } else if !small {
            root = root.child(self.tabs(cx));
        }
        if !small || self.search_open || self.filtering() || self.graphs() {
            root = root.child(self.top_bar(cx));
        }
        root
    }
}
