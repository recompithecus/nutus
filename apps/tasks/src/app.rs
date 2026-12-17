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
mod chrome;
mod controls;
mod gestures;
mod rows;
mod sheets;
mod shots;
mod worker;
use controls::{Menu, Request};
use gestures::Drag;
use shots::Preview;

type Cx<'a> = gpui::Context<'a, Tasks>;
type Button = Stateful<Div>;
struct Tasks {
    m: Model,
    look: Look,
    font: gpui::Font,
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
    notice: Option<String>,
    send: Option<std::sync::mpsc::SyncSender<(Instant, Request)>>,
    preview: Option<Preview>,
    p: Plan,
    top: f32,
    keyboard: f32,
    hidden: Vec<Col>,
    away: ScrollAway,
    drag: Option<Drag>,
    reveal: Option<Key>,
    sheet_y: f32,
    _subscriptions: Vec<gpui::Subscription>,
    arrival: denial_look::Tween,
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
        let font = gpui::font(look.font_family(&cx.text_system().all_font_names()));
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
                v.refresh(true, cx);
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
        let mut tasks = Self {
            m: Model::new(unsafe { libc::getuid() }),
            arrival: look.tween(motion::IN),
            look,
            font,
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
            p: plan(540., 1100., Tune::default()),
            top,
            keyboard: 0.,
            hidden: vec![],
            away: ScrollAway::shown(0.),
            drag: None,
            reveal: None,
            sheet_y: 0.,
            _subscriptions: subs,
        };
        if tasks.preview.is_some() {
            tasks.fixture(cx);
        } else {
            tasks.start(cx)
        }
        tasks
    }
    fn refresh(&mut self, reset: bool, cx: &mut Cx) {
        self.m.rebuild(true);
        if reset {
            self.list.reset(self.m.rows.len());
            self.away = ScrollAway::shown(0.);
        }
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
            34. / 1.125
        } else {
            self.top
        };
        let tune = Tune {
            desk,
            mouse: desk,
            top,
            bottom: if desk { 0. } else { GESTURE_INSET },
            keyboard: self.keyboard,
            detail: self.detail.is_some(),
            hidden: &self.hidden,
            footer: if self.notice.is_some() { 52. } else { 0. },
            ..Tune::default()
        };
        let p = plan(size.width.into(), size.height.into(), tune);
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
    fn label(&self, text: impl Into<gpui::SharedString>, size: f32) -> Div {
        div()
            .text_size(px(size))
            .line_height(relative(1.3))
            .text_color(self.dim())
            .child(text.into())
    }
    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        let pressed = color(self.look.palette.foreground, denial_look::PRESSED_FILL);
        let hover = control_fill(&self.look);
        div()
            .id(id)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .rounded(control_radius(&self.look))
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .on_click(cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                action(v, w, cx);
                cx.notify();
            }))
    }
}
impl Render for Tasks {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        self.layout(w, cx);
        let p = self.p.clone();
        let now = Instant::now();
        let progress = denial_look::decelerate(self.arrival.progress(now));
        ui::motion::drive(w, self.arrival.running(now));
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(ui::backing(&self.look))
            .font(self.font.clone())
            .text_color(self.ink())
            .text_size(px(15.))
            .line_height(relative(1.3))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, _, _, _| v.m.touched = Some(Instant::now())),
            );
        let small = p.shape != Shape::Full;
        let body = if small && !self.filtering() && !self.graphs() {
            self.small(cx).into_any_element()
        } else if self.graphs() {
            self.graphs_page(false).into_any_element()
        } else {
            self.page(cx)
        };
        let top = if p.wide || small { 0. } else { p.top };
        let page = div()
            .absolute()
            .left(px(p.main_x))
            .w(px(p.main_w))
            .top(px(top + motion::IN_RISE * (1. - progress)))
            .bottom(px(p.footer))
            .overflow_hidden()
            .opacity(progress)
            .child(body);
        root = root.child(page);
        if !p.mouse {
            root = root.child(self.drag_tracker(cx));
        }
        if p.inline && !self.graphs() {
            root = root.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .bottom_0()
                    .w(px(p.main_x))
                    .child(self.graphs_page(true)),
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
        if let Some(note) = &self.notice {
            root = root.child(
                self.button("notice", cx, |v, _, _| v.notice = None)
                    .absolute()
                    .left(px(CONTENT_EDGE))
                    .right(px(CONTENT_EDGE))
                    .bottom(px(if p.footer > 0. {
                        INSET
                    } else {
                        p.h - p.bars + INSET
                    }))
                    .h(px(40.))
                    .bg(ui::bar_fill(&self.look))
                    .child(note.clone())
                    .child(icon(Icon::Close, px(18.), self.ink())),
            );
        }
        if let Some(k) = &self.detail {
            root = root.children(self.sheet(k, cx));
        }
        if let Some(menu) = &self.menu {
            root = root.child(self.menu_layer(menu, cx));
        }
        if let Some(req) = &self.confirm {
            root = root.child(self.confirm_layer(req, cx));
        }
        root
    }
}
