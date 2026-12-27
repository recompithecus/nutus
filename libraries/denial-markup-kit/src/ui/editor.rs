//! The editor's state: the document, the view, the tool and its options,
//! and the layout `plan` gives for the window's size. The canvas, the
//! chrome, text, crop, keys and output have modules of their own.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use denial_look::mobile::{GESTURE_INSET, group_height, touch_size};
use denial_look::{Look, Tween, decelerate, gutter, motion};
use denial_look_gpui::motion::Shake;
use gpui::{AppContext, Context, FocusHandle, ListState, Subscription, Task, Window};
use image::RgbaImage;

use super::host::Host;
use super::sheets::SheetState;
use super::text_edit::TextSession;
use super::tiles::Layer;
use crate::apps::App;
use crate::cli::Args;
use crate::clipboard::ImageClipboard;
use crate::doc::{Doc, Mark, Snapshot};
use crate::font::Font;
use crate::geom::{Pt, Rect};
use crate::plan::{Item, K, Plan};
use crate::raster::Canvas;
use crate::style::{Styles, Tool};
use crate::view::{self, FitOptions, Follow, View};

/// Where the image stands.
pub enum Load {
    Loading,
    Failed(String),
    Ready,
}

/// A popover: what it shows and what opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pop {
    More,
    MoreTools,
    ToolMenu,
    Style,
    Colour,
    Size,
    /// When the selected mark shows (Clip).
    Shows,
}

pub struct PopState {
    pub kind: Pop,
    pub anchor: Item,
    /// Where it opens from when that is not a chrome item, such as the
    /// options group's colour button; window u.
    pub at: Option<Rect>,
    pub tween: Tween,
}

/// A short notice over the canvas.
pub struct Chip {
    pub text: String,
    pub error: bool,
    pub since: Instant,
}

/// Crop's session: the rectangle being set and the crop before it.
pub struct CropSession {
    pub rect: Rect,
    pub before: Option<Rect>,
}

/// Where an input came from: the hit floors differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Touch,
    Pointer,
}

pub struct Editor<H: Host> {
    /// The app the editor works for, and what it keeps beside it.
    pub host: H,
    /// Shared with the hints, which are views of their own.
    pub look: Rc<Look>,
    pub args: Args,
    pub path: PathBuf,
    pub focus: FocusHandle,
    pub k: K,
    pub plan: Plan,
    /// The layout's inputs when last planned: window, top, bottom reserve,
    /// editing text.
    planned_for: (f32, f32, f32, f32, bool),
    pub status_top: f32,
    pub keyboard: f32,
    pub keyboard_motion: Duration,
    pub window_size: (f32, f32),
    /// Screen lp per u.
    pub app_unit: f32,
    pub font: Option<Arc<Font>>,
    pub base: Option<Arc<RgbaImage>>,
    pub layer: Option<Layer>,
    pub doc: Doc,
    pub load: Load,
    pub view: View,
    pub view_from: View,
    pub view_tween: Option<Tween>,
    /// The view rests at the fit: a resize fits again.
    pub fitted: bool,
    /// Fingers on the screen pan or pinch the view: it goes where they put
    /// it, not held inside the canvas, and settles when they lift.
    pub fingers: Option<super::two_fingers::Fingers>,
    pub tool: Tool,
    pub styles: Styles,
    pub sel: Option<u64>,
    pub gesture: Option<super::input::Active>,
    /// A mark being drawn.
    pub live: Option<Mark>,
    /// A mark being moved or resized: the tiles leave it out meanwhile.
    pub lifted: Option<Mark>,
    pub text: Option<TextSession>,
    pub crop: Option<CropSession>,
    pub pop: Option<PopState>,
    pub sheet: Option<SheetState>,
    pub chip: Option<Chip>,
    pub zoom_chip: Option<Chip>,
    pub shake: Shake,
    pub appear: Option<Tween>,
    pub vanish: Option<(Mark, Tween)>,
    pub chrome_in: Option<Tween>,
    pub straighten: Option<Tween>,
    /// The selected-tool pill travelling from the tool chosen before.
    pub pill: Option<(Tool, Tween)>,
    pub hover: Option<u64>,
    pub space: bool,
    pub last_tap: Option<(Instant, Pt)>,
    pub apps: Option<Vec<App>>,
    /// The Share sheet's app rows, a virtual list.
    pub share_list: ListState,
    pub saved_to: Option<PathBuf>,
    /// A save or copy is out: Done waits for it.
    pub busy: bool,
    pub clipboard: Arc<dyn ImageClipboard>,
    pub hold: Option<Task<()>>,
    pub work: Option<Task<()>>,
    /// The thumbnail's rect in u, for the opening motion.
    pub open_from: Option<Rect>,
    /// A text edit ended: once the layout leaves field mode, the view goes
    /// back to the fit (none) or to this.
    pub after_text: Option<Option<View>>,
    /// Left by Done, Back or Discard, which settled the draft themselves.
    pub left: bool,
    /// A redaction's live pixels while it is drawn or moved.
    pub preview: Option<(Rect, Arc<gpui::RenderImage>)>,
    /// Images replaced, for the window to let go of.
    pub retired: Vec<Arc<gpui::RenderImage>>,
    /// The interface's font: the user's, else Denial's fallbacks.
    pub ui_font: gpui::Font,
    /// Auto-redact: a read under way, or its finds under review.
    pub find: Option<crate::find::FindState>,
    /// What the canvas draws for the finds still hidden.
    pub find_previews: Vec<(Rect, Arc<gpui::RenderImage>)>,
    /// Where the find panel goes and what it takes from the canvas.
    pub find_layout: Option<crate::find::PanelLayout>,
    /// The readers, kept between reads so the NPU keeps its models loaded.
    pub reader: Option<super::find::Reader>,
    pub find_task: Option<Task<()>>,
    /// The automatic private-details check: on open, in Share, and a file
    /// hidden earlier.
    pub auto: super::auto::AutoUi,
    _blink: Task<()>,
    _look: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// The constants the layout is planned with. A debug build takes the names'
/// rule from `MARKUP_LABELS` (`always`, `never`, `fit`), so the screenshot
/// harness draws the three candidates from one build.
fn constants() -> K {
    #[allow(unused_mut)]
    let mut k = K {
        gut: gutter(),
        btn: touch_size(),
        bar: group_height(),
        opt_row: group_height(),
        label_inset: gutter(),
        ..K::default()
    };
    #[cfg(debug_assertions)]
    match std::env::var("MARKUP_LABELS").as_deref() {
        Ok("always") => k.labels = crate::plan::Labels::Always,
        Ok("never") => k.labels = crate::plan::Labels::Never,
        Ok("fit") => k.labels = crate::plan::Labels::Fit,
        _ => {}
    }
    k
}

impl<H: Host> Editor<H> {
    /// The editor on `path`, under a status bar `status_top` u tall; the
    /// window covers the screen when `full_screen`.
    pub fn new(host: H, args: Args, path: PathBuf, status_top: f32, window_full_screen: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let look = Look::load();
        let mut subscriptions = Vec::new();
        // Denial stops lifting the window for the keyboard and reports it.
        if window.handle_keyboard_inset() {
            subscriptions.push(cx.observe_keyboard_inset(window, |this, window, cx| this.keyboard_moved(window, cx)));
        }
        // Closed from outside, as by the shell: the marks stay as a draft.
        subscriptions.push(cx.on_app_quit(|this, _| {
            if !this.left && this.ready() {
                this.keep_draft();
            }
            async {}
        }));
        let app_unit = denial_look::app_zoom(denial_look::Surface::Layer);
        let open_from = args
            .from
            .filter(|_| window_full_screen)
            .map(|[x, y, w, h]| Rect::new(x / app_unit, y / app_unit, w / app_unit, h / app_unit));
        let user_font = look.font.clone();
        let ui_font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
        let blink = denial_look_gpui::motion::keep_blinking(cx, |editor: &Editor<H>| editor.text.as_ref().map(|session| session.blink));
        let mut editor = Self {
            plan: host.plan(360.0, 726.0, false, &constants()),
            host,
            look: Rc::new(look),
            path: path.clone(),
            focus: cx.focus_handle(),
            k: constants(),
            planned_for: (0.0, 0.0, 0.0, 0.0, false),
            status_top,
            keyboard: 0.0,
            keyboard_motion: Duration::ZERO,
            window_size: (0.0, 0.0),
            app_unit,
            font: None,
            base: None,
            layer: None,
            doc: Doc::new(1, 1),
            load: Load::Loading,
            view: View::default(),
            view_from: View::default(),
            view_tween: None,
            fitted: true,
            fingers: None,
            tool: Tool::Pen,
            styles: Styles::default(),
            sel: None,
            gesture: None,
            live: None,
            lifted: None,
            text: None,
            crop: None,
            pop: None,
            sheet: None,
            chip: None,
            zoom_chip: None,
            shake: Shake::default(),
            appear: None,
            vanish: None,
            chrome_in: None,
            straighten: None,
            pill: None,
            hover: None,
            space: false,
            last_tap: None,
            apps: None,
            share_list: denial_look_gpui::list_state(0),
            saved_to: None,
            busy: false,
            clipboard: Arc::from(crate::clipboard::system()),
            hold: None,
            work: None,
            open_from,
            after_text: None,
            left: false,
            preview: None,
            retired: Vec::new(),
            ui_font,
            find: None,
            find_previews: Vec::new(),
            find_layout: None,
            reader: None,
            find_task: None,
            auto: Default::default(),
            _blink: blink,
            _look: super::follow::follow_look(cx, Self::take_look),
            args,
            _subscriptions: subscriptions,
        };
        editor.start_loading(path, user_font, cx);
        editor
    }

    /// Denial's settings changed. The marks keep the font they were drawn in.
    fn take_look(&mut self, look: Look, cx: &mut Context<Self>) {
        let font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
        let was = (self.look.as_ref(), &self.ui_font);
        denial_look_gpui::remeasure(was, (&look, &font), [&self.share_list]);
        self.ui_font = font;
        self.look = Rc::new(look);
        // The layout is planned with the theme's lengths.
        self.k = constants();
        self.planned_for = Default::default();
        cx.notify();
    }

    /// Decodes the image and finds the font off the main thread.
    fn start_loading(&mut self, path: PathBuf, user_font: Option<String>, cx: &mut Context<Self>) {
        let font = cx.background_spawn(async move { Font::load(user_font.as_deref()) });
        let decode = cx.background_spawn(async move { H::decode(&path) });
        self.work = Some(cx.spawn(async move |this, cx| {
            let font = font.await;
            let decoded = decode.await;
            let _ = this.update(cx, |editor, cx| {
                editor.font = font;
                editor.loaded(decoded, cx);
            });
        }));
    }

    pub fn loaded(&mut self, decoded: Result<(RgbaImage, H::Opened), String>, cx: &mut Context<Self>) {
        let (base, opened) = match decoded {
            Ok((base, opened)) => (Arc::new(base), opened),
            Err(error) => {
                self.load = Load::Failed(error);
                cx.notify();
                return;
            }
        };
        let (w, h) = base.dimensions();
        self.doc = Doc::new(w, h);
        self.base = Some(base.clone());
        self.load = Load::Ready;
        let fit = view::fit_image(self.canvas_rect(), self.img_size(), &self.fit_options(), &self.k);
        // A tiny capture shown large keeps its pixels square.
        let shown = fit.s * self.px_per_lp() * self.app_unit;
        let factor = if fit.nearest { (shown.ceil() as u32).min(4096 / w.max(h).max(1)).clamp(1, 8) } else { 1 };
        let canvas = Canvas { base, font: self.font.clone(), px_per_lp: self.px_per_lp() };
        self.layer = Some(Layer::new(canvas, factor));
        if let Some(dir) = crate::drafts::dir_for(H::STATE) {
            crate::drafts::prune(&dir, std::time::SystemTime::now());
            if let Some(snapshot) = crate::drafts::take(&dir, &self.path, (w, h), std::time::SystemTime::now()) {
                self.doc.restore(snapshot);
                self.show_chip(H::DRAFT_BACK, false);
            }
        }
        self.view = self.fit();
        self.fitted = true;
        if fit.mode == view::FitMode::Width {
            // A tall capture opens at its top: the zoom and the position
            // bar say where it is.
            self.zoom_chip_at(fit.s);
        }
        if let Some(from) = self.open_from.take() {
            // The hand-off: the image grows from the shell's thumbnail into
            // its place, and the chrome arrives with it.
            let out = self.doc.out_rect();
            let s = from.w / out.w.max(1.0);
            let to = self.view;
            self.view = View { s, x: from.x - out.x * s, y: from.y - out.y * s };
            self.animate_view(to, motion::SLIDE);
            self.chrome_in = Some(self.look.tween(0).segment(140, motion::GROUP_FADE));
        }
        if self.args.share {
            self.open_sheet(super::sheets::Sheet::Share, cx);
        }
        H::opened(self, opened, cx);
        self.auto_on_open(cx);
        #[cfg(debug_assertions)]
        self.debug_find_start(cx);
        self.sync_layer(cx);
        cx.notify();
    }

    pub fn px_per_lp(&self) -> f32 {
        self.args.px_per_lp()
    }

    pub fn img_size(&self) -> (f32, f32) {
        (self.doc.width as f32, self.doc.height as f32)
    }

    pub fn ready(&self) -> bool {
        matches!(self.load, Load::Ready)
    }

    // ---- layout ---------------------------------------------------------

    /// What the bottom of the window keeps clear: the keys and a gap while
    /// the keyboard is up, else the gesture zone where the shell has one.
    pub fn bottom_reserve(&self, window: &Window) -> f32 {
        if self.keyboard > 0.0 {
            self.keyboard + gutter()
        } else if f32::from(window.system_insets().bottom) > 0.0 {
            GESTURE_INSET
        } else {
            0.0
        }
    }

    /// Plans again when the window, its insets or field mode changed.
    pub fn sync_layout(&mut self, window: &Window) {
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let reserve = self.bottom_reserve(window);
        let key = (w, h, self.status_top, reserve, self.text.is_some());
        if key == self.planned_for {
            return;
        }
        // The keyboard moving is `keyboard_moved`'s to follow.
        let keys_moved = key.3 != self.planned_for.3;
        self.planned_for = key;
        self.window_size = (w, h);
        let before = self.canvas_rect();
        self.plan = self.host.plan(w, (h - self.status_top - reserve).max(1.0), self.text.is_some(), &self.k);
        self.find_layout = self.find_layout_now();
        let after = self.canvas_rect();
        if let Some(back) = self.after_text.take().filter(|_| self.text.is_none() && self.ready()) {
            let to = back.map_or_else(|| self.fit(), |v| self.clamp(v));
            let millis = self.keyboard_motion.as_millis().max(200) as u64;
            self.animate_view(to, millis);
            return;
        }
        let moving = self.view_tween.is_some_and(|tween| tween.running(Instant::now()));
        if self.text.is_some() && !keys_moved && !moving && before != after && self.ready() {
            // The window changed under a text edit: its caret stays on the canvas.
            self.caret_view(false);
            return;
        }
        if !self.ready() || self.text.is_some() {
            return;
        }
        // While cropping, the fit is the whole image's.
        let fit_area = if self.crop.is_some() { self.doc.full() } else { self.doc.out_rect() };
        let area = self.view_area();
        let following = view::Following { target: self.view, fitted: self.fitted, moving, before, after, fit_area: &fit_area, area: &area };
        match view::follow_canvas(&following, &self.fit_options(), &self.k) {
            Follow::Stay => {}
            Follow::Jump(to) => self.view = to,
            Follow::Glide(to) => self.animate_view(to, self.keyboard_motion.as_millis().max(200) as u64),
        }
    }

    /// The canvas in window u, less what the find panel takes of it.
    pub fn canvas_rect(&self) -> Rect {
        let c = self.find_layout.map_or(self.plan.canvas, |l| l.canvas(self.plan.canvas));
        Rect::new(c.x, c.y + self.status_top, c.w, c.h)
    }

    /// A chrome item's rect in window u.
    pub fn item_rect(&self, item: Item) -> Option<Rect> {
        self.plan.rect_of(item).map(|r| Rect::new(r.x, r.y + self.status_top, r.w, r.h))
    }

    fn keyboard_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inset = window.keyboard_inset();
        let height = f32::from(inset.height);
        if height == self.keyboard {
            return;
        }
        self.keyboard = height;
        self.keyboard_motion = inset.duration;
        self.sync_layout(window);
        if self.text.is_some() {
            self.caret_view(true);
        }
        cx.notify();
    }

    // ---- the view ---------------------------------------------------------

    pub fn fit_options(&self) -> FitOptions {
        FitOptions { win_w: self.window_size.0, capture_scale: self.px_per_lp(), app_unit: self.app_unit }
    }

    /// The view that fits `rect` (image px) into the canvas.
    pub fn fit_for(&self, rect: &Rect) -> View {
        let canvas = self.canvas_rect();
        view::fit_view(canvas, rect, &self.fit_options(), &self.k)
    }

    /// The resting view: the output fitted.
    pub fn fit(&self) -> View {
        self.fit_for(&self.doc.out_rect())
    }

    pub fn view_at(&self, now: Instant) -> View {
        match self.view_tween {
            Some(tween) if tween.running(now) => self.view_from.lerp(&self.view, decelerate(tween.progress(now))),
            _ => self.view,
        }
    }

    pub fn animate_view(&mut self, to: View, millis: u64) {
        self.view_from = self.view_at(Instant::now());
        self.view = to;
        self.view_tween = Some(self.look.tween(millis));
    }

    fn stop_view_motion(&mut self) {
        self.view = self.view_at(Instant::now());
        self.view_tween = None;
    }

    /// What the view keeps in sight: the whole image while cropping.
    fn view_area(&self) -> Rect {
        if self.crop.is_some() { self.doc.full() } else { self.doc.out_rect() }
    }

    pub fn clamp(&self, v: View) -> View {
        view::clamp_view(v, self.canvas_rect(), &self.view_area())
    }

    pub fn clamp_scale(&self, s: f32) -> f32 {
        let area = self.view_area();
        let fit_s = self.fit_for(&area).s;
        let (min, max) = view::scale_bounds(fit_s, self.canvas_rect(), &area, &self.fit_options());
        s.clamp(min, max.max(min))
    }

    /// A user's pan or zoom, no longer fitted: held inside the canvas, or,
    /// while fingers on the screen move it, where they put it, so the image
    /// point under them stays there even at the fit.
    pub fn set_view(&mut self, v: View, chip: bool) {
        self.stop_view_motion();
        let before = self.view.s;
        self.view = if self.fingers.is_some() { v } else { self.clamp(v) };
        self.fitted = false;
        if chip || (self.fingers.is_none() && (before - self.view.s).abs() > 1e-6) {
            self.zoom_chip();
        }
    }

    /// After a pinch or pan: back to the fit when zoomed out past it, else
    /// back inside the canvas, from where the fingers left it.
    pub fn settle_view(&mut self) {
        let fit = self.fit();
        if self.view.s < fit.s * 1.001 {
            self.animate_view(fit, 240);
            self.fitted = true;
        } else {
            let held = self.clamp(self.view);
            if held != self.view {
                self.animate_view(held, 240);
            }
        }
    }

    /// Double tap: the fit, or 2.5× around `at`.
    pub fn toggle_zoom(&mut self, at: Pt) {
        let fit = self.fit();
        if self.view.s > fit.s * 1.05 {
            self.fitted = true;
            self.animate_view(fit, motion::SLIDE);
        } else {
            let s = self.clamp_scale(2.5 / (self.px_per_lp() * self.app_unit));
            let to = self.clamp(self.view.zoom_about(s, at));
            self.fitted = false;
            self.animate_view(to, motion::SLIDE);
        }
        self.zoom_chip_at(self.view.s);
    }

    /// Zooms to `percent` screen lp per capture lp about the canvas's centre.
    pub fn zoom_to(&mut self, percent: f32) {
        let s = self.clamp_scale(percent / (self.px_per_lp() * self.app_unit));
        let to = self.clamp(self.view.zoom_about(s, self.canvas_rect().centre()));
        self.fitted = false;
        self.animate_view(to, 200);
        self.zoom_chip_at(s);
    }

    pub fn zoom_fit(&mut self) {
        let fit = self.fit();
        self.fitted = true;
        self.animate_view(fit, 200);
        self.zoom_chip_at(fit.s);
    }

    /// The current zoom, screen lp per capture lp.
    pub fn zoom_factor(&self) -> f32 {
        self.view.s * self.px_per_lp() * self.app_unit
    }

    fn zoom_chip(&mut self) {
        self.zoom_chip_at(self.view.s);
    }

    pub fn zoom_chip_at(&mut self, s: f32) {
        let percent = view::zoom_percent(s, self.px_per_lp(), self.app_unit);
        self.zoom_chip = Some(Chip { text: format!("{percent}%"), error: false, since: Instant::now() });
    }

    pub fn show_chip(&mut self, text: impl Into<String>, error: bool) {
        self.chip = Some(Chip { text: text.into(), error, since: Instant::now() });
    }

    // ---- the tiles and what is drawn live ------------------------------

    /// The marks the tiles should show: all but the one moved or edited.
    fn tile_marks(&self) -> Vec<Mark> {
        let hidden = [self.lifted.as_ref().map(|m| m.id), self.text.as_ref().map(|t| t.id)];
        self.doc.marks.iter().filter(|mark| !hidden.contains(&Some(mark.id)) && H::shown(self, mark)).cloned().collect()
    }

    /// Asks the tiles for the document as it is now.
    pub fn sync_layer(&mut self, cx: &mut Context<Self>) {
        let marks = self.tile_marks();
        if let Some(layer) = &mut self.layer {
            layer.show(marks, cx, |editor: &mut Editor<H>| editor.layer.as_mut().expect("the layer that asked"));
        }
    }

    /// What the canvas draws over the tiles: marks the tiles do not show yet,
    /// the mark being drawn, moved or typed.
    pub fn live_marks(&self) -> Vec<Mark> {
        let mut out = self.layer.as_ref().map(Layer::pending).unwrap_or_default();
        out.extend(self.lifted.iter().cloned());
        if let Some(session) = &self.text
            && let Some(mark) = self.doc.find(session.id)
        {
            out.push(mark.clone());
        }
        out.extend(self.live.iter().cloned());
        out
    }

    pub fn selected(&self) -> Option<&Mark> {
        self.sel.and_then(|id| self.doc.find(id))
    }

    /// Keeps the marks as a draft: Back never asks.
    pub fn keep_draft(&self) {
        let Some(dir) = crate::drafts::dir_for(H::STATE) else {
            return;
        };
        if H::dirty(self) && self.saved_to.is_none() {
            let snapshot: Snapshot = self.doc.snapshot();
            if let Err(error) = crate::drafts::keep(&dir, &self.path, (self.doc.width, self.doc.height), &snapshot, std::time::SystemTime::now()) {
                eprintln!("{}: keeping a draft: {error}", H::STATE);
            }
        } else {
            crate::drafts::forget(&dir, &self.path);
        }
    }

    /// Something moves: the next frame is wanted.
    pub fn animating(&self, now: Instant) -> bool {
        let running = |tween: &Option<Tween>| tween.is_some_and(|t| t.running(now));
        let chip_running = |chip: &Option<Chip>| chip.as_ref().is_some_and(|c| super::chips::visible(c, now, &self.look));
        H::animating(self, now)
            || running(&self.view_tween)
            || running(&self.appear)
            || running(&self.chrome_in)
            || running(&self.straighten)
            || self.pill.is_some_and(|(_, t)| t.running(now))
            || self.vanish.as_ref().is_some_and(|(_, t)| t.running(now))
            || self.shake.running(now)
            || self.pop.as_ref().is_some_and(|p| p.tween.running(now))
            || self.sheet.as_ref().is_some_and(|s| s.tween.running(now))
            || chip_running(&self.chip)
            || chip_running(&self.zoom_chip)
    }
}

impl<H: Host> Editor<H> {
    /// A new picture of the same size under the marks, as the frame of a
    /// recording the playhead came to rest on. The tiles are drawn again.
    pub fn set_base(&mut self, image: Arc<RgbaImage>, cx: &mut Context<Self>) {
        if !self.ready() || image.dimensions() != (self.doc.width, self.doc.height) {
            return;
        }
        let canvas = Canvas { base: image.clone(), font: self.font.clone(), px_per_lp: self.px_per_lp() };
        if let Some(old) = self.layer.replace(Layer::new(canvas, 1)) {
            self.retired.extend(old.into_images());
        }
        self.base = Some(image);
        self.sync_layer(cx);
        cx.notify();
    }

    /// Plans the layout again at the next frame: the app's own layout
    /// state changed.
    pub fn replan(&mut self) {
        self.planned_for = (0.0, 0.0, 0.0, 0.0, false);
    }
}
