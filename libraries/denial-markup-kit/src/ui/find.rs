//! Auto-redact in the editor: Find in the Redact options reads the picture
//! on the readers the user allows (This phone unless widened), off the main
//! thread; the finds show on the image as the redactions they will be; a tap
//! keeps one visible; Redact N adds them as one undo step. The panel takes
//! the bottom groups' place (or the tool rails'), the rest of the chrome is
//! inactive meanwhile, and Back or Cancel leaves it. The model is
//! `crate::find`.

use std::sync::{Arc, Mutex};

use denial_look_gpui::{Icon, glass_group, solid};
use denial_ocr::chain::Event;
use denial_ocr::recent::{Recent, Use};
use denial_ocr::{Chain, Request, Source as Readers};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, div, prelude::*, px};

use super::editor::{Editor, Source};
use super::host::Host;
use super::icons::{Glyph, glyph};
use super::options::Opt;
use super::render::redaction_image;
use crate::find::{self, FindState, Outcome, PanelLayout, PanelShape, Phase};
use crate::geom::{Pt, Rect};
use crate::plan::GroupId;

/// The readers in their order, kept between reads.
pub struct Reader {
    chain: Arc<Mutex<Chain>>,
    /// (route, display name) of each entry.
    names: Vec<(String, String)>,
}

/// The service name in the record of recent reads.
const SERVICE: &str = "markup-redact";
/// A find's hit floor, u: small boxes still take a finger.
const HIT: f32 = 44.0;
/// The panel's buttons: Denial's touch target, a pill.
const BUTTON_MIN_W: f32 = 96.0;

impl<H: Host> Editor<H> {
    pub fn find_panel_up(&self) -> bool {
        self.find.as_ref().is_some_and(FindState::panel_up)
    }

    /// The options group shows Find (else More does).
    pub fn find_inline(&self) -> bool {
        self.plan
            .group(GroupId::Options)
            .is_some_and(|group| self.options_fit(group).0.iter().any(|item| item.opt == Opt::Find))
    }

    /// The finds' boxes while they are reviewed, with whether each stays hidden.
    pub fn find_boxes(&self) -> Vec<(Rect, bool)> {
        match &self.find {
            Some(state) if state.phase == Phase::Review => state.finds.iter().flat_map(|f| f.rects.iter().map(move |r| (*r, f.on))).collect(),
            _ => Vec::new(),
        }
    }

    /// The panel's layout for the words it says now, or none without a panel.
    pub fn find_layout_now(&self) -> Option<PanelLayout> {
        let state = self.find.as_ref().filter(|s| s.panel_up())?;
        find::panel_layout(&self.plan, &state.words().1, self.k.btn)
    }

    /// The readers in their order, NPU then CPU, made once and kept (the
    /// NPU keeps its models loaded). Find and "Check now" share them.
    pub fn find_chain(&mut self) -> Arc<Mutex<Chain>> {
        let reader = self.reader.get_or_insert_with(|| {
            let chain = Chain::new(Readers::default().entries(Request::redact(None).limit));
            let names = chain.entries().iter().map(|e| (e.route.clone(), e.display.clone())).collect();
            Reader { chain: Arc::new(Mutex::new(chain)), names }
        });
        reader.chain.clone()
    }

    /// Opens the review on finds already in hand.
    pub fn open_review(&mut self, state: FindState, cx: &mut Context<Self>) {
        if !H::FIND_PRIVATE || !self.ready() {
            return;
        }
        self.close_pop();
        self.select(None);
        self.find_task = None;
        self.set_find(Some(state), cx);
    }

    /// Find: reads the picture off the main thread.
    pub fn start_find(&mut self, cx: &mut Context<Self>) {
        if !H::FIND_PRIVATE || self.find.is_some() || !self.ready() {
            return;
        }
        let Some(base) = self.base.clone() else {
            return;
        };
        self.close_pop();
        self.select(None);
        let request = Request::redact(None);
        let chain = self.find_chain();
        let names = self.reader.as_ref().map(|r| r.names.clone()).unwrap_or_default();
        let first = names.first().map_or_else(String::new, |(_, d)| d.clone());
        self.show_chip(format!("Reading text with {first}"), false);
        self.set_find(Some(FindState::reading(&first)), cx);
        let read = cx.background_spawn(async move {
            let mut chain = chain.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut events: Vec<Event> = Vec::new();
            let result = chain.run(&base, &request, &mut |e| events.push(e.clone()));
            if let Some(path) = Recent::default_path()
                && let Err(error) = Recent::append(&path, Use::from_run(SERVICE, &events, result.as_ref().err()))
            {
                eprintln!("denial-markup: recording the read: {error}");
            }
            Outcome { result, events, names }
        });
        self.find_task = Some(cx.spawn(async move |this, cx| {
            let outcome = read.await;
            let _ = this.update(cx, |editor, cx| editor.found(outcome, cx));
        }));
    }

    fn found(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        if self.find.as_ref().is_none_or(|s| s.panel_up()) {
            return; // cancelled meanwhile
        }
        self.chip = None;
        let state = FindState::from_outcome(&outcome, self.doc.width, self.doc.height);
        self.set_find(Some(state), cx);
        #[cfg(debug_assertions)]
        self.debug_find_next(cx);
    }

    /// Takes a new state: its previews, the panel's growth, the view refitted
    /// to the canvas that is left.
    fn set_find(&mut self, state: Option<FindState>, cx: &mut Context<Self>) {
        self.find = state;
        self.rebuild_find_previews();
        let layout = self.find_layout_now();
        if layout.map(|l| l.cut) != self.find_layout.map(|l| l.cut) {
            self.find_layout = layout;
            if self.fitted {
                let fit = self.fit();
                self.animate_view(fit, denial_look::motion::SLIDE);
            } else {
                self.view = self.clamp(self.view);
            }
        }
        self.find_layout = layout;
        cx.notify();
    }

    fn rebuild_find_previews(&mut self) {
        let old = std::mem::take(&mut self.find_previews);
        self.retired.extend(old.into_iter().map(|(_, image)| image));
        let (Some(base), Some(state)) = (&self.base, &self.find) else {
            return;
        };
        if state.phase != Phase::Review {
            return;
        }
        let (mode, strength) = self.styles.redact;
        for f in state.finds.iter().filter(|f| f.on) {
            for r in &f.rects {
                if let Some(image) = redaction_image(base, *r, mode, strength, self.px_per_lp()) {
                    self.find_previews.push((*r, image));
                }
            }
        }
    }

    /// A tap in review: keeps or hides the find under it.
    pub fn toggle_find_at(&mut self, p: Pt, source: Source, cx: &mut Context<Self>) {
        let view = self.view_at(std::time::Instant::now());
        let floor = if source == Source::Touch { HIT } else { 0.0 };
        let changed = self.find.as_mut().is_some_and(|s| s.phase == Phase::Review && s.toggle_at(view.to_img(p), floor / view.s));
        if changed {
            self.rebuild_find_previews();
            cx.notify();
        }
    }

    /// Redact N: the hidden finds become Redact marks, one undo step.
    pub fn apply_find(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.find.take() else {
            return;
        };
        if state.phase == Phase::Review {
            let (mode, strength) = self.styles.redact;
            let n = state.apply(&mut self.doc, mode, strength);
            if n > 0 {
                self.auto.state.clear_finds();
                self.show_chip(format!("Redacted {n}"), false);
                self.sync_layer(cx);
            }
        }
        self.set_find(None, cx);
    }

    /// Cancel, OK and Back: the panel goes, nothing changes.
    pub fn cancel_find(&mut self, cx: &mut Context<Self>) {
        self.find_task = None;
        if matches!(self.find.as_ref().map(|s| &s.phase), Some(Phase::Reading { .. })) {
            self.chip = None;
        }
        self.set_find(None, cx);
    }

    /// The panel, over the space of the groups it replaces.
    pub fn find_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.find.as_ref().filter(|s| s.panel_up())?;
        let layout = self.find_layout?;
        let shape = layout.shape;
        let r = Rect::new(layout.rect.x, layout.rect.y + self.status_top, layout.rect.w, layout.rect.h);
        let (title, body) = state.words();
        let look = &self.look;
        let failed = state.phase == Phase::Failed;
        let mut heading = div().flex().gap(px(6.)).text_size(px(find::TITLE_TEXT)).font_weight(FontWeight::SEMIBOLD).line_height(px(find::TITLE_LINE));
        heading = match shape {
            PanelShape::Rail => heading.flex_col().items_start(),
            _ => heading.items_center(),
        };
        if failed {
            heading = heading.child(glyph(Glyph::Shared(Icon::Alert), 20.0, solid(look.palette.error)));
        }
        let strip = shape == PanelShape::Strip;
        let one_line = |d: Div| if strip { d.min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis() } else { d };
        heading = heading.child(one_line(div()).child(title.clone()));
        let words = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .min_w_0()
            .when(strip, |d| d.flex_1())
            .child(heading)
            .child(one_line(div()).text_size(px(find::BODY_TEXT)).line_height(px(find::BODY_LINE)).text_color(solid(look.palette.secondary)).child(body));
        let mut panel = glass_group(look)
            .id("find-panel")
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.w))
            .h(px(r.h))
            .flex()
            .gap(px(find::GAP))
            .on_click(|_, _, cx| cx.stop_propagation());
        panel = match shape {
            PanelShape::Strip => panel.flex_row().items_center().pl(px(14.)).pr(px(6.)).py(px(4.)),
            _ => panel.flex_col().justify_between().px(px(find::PAD_X)).py(px(find::PAD_Y)),
        };
        Some(panel.child(words).child(self.find_buttons(state, shape, cx)).into_any_element())
    }

    fn find_buttons(&self, state: &FindState, shape: PanelShape, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let btn = self.k.btn;
        let rail = shape == PanelShape::Rail;
        let button = |id: &'static str, word: String| {
            div()
                .id(id)
                .h(px(btn))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .when(rail, |b| b.w_full().px(px(8.)))
                .when(!rail, |b| b.min_w(px(BUTTON_MIN_W)).px(px(20.)))
                .child(word)
        };
        let quiet = |id: &'static str, word: &str| {
            button(id, word.into())
                .bg(solid(look.palette.control))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.cancel_find(cx);
                }))
        };
        let mut row = div().flex().gap(px(find::GAP)).flex_none();
        row = if rail { row.flex_col_reverse().w_full() } else { row.justify_end() };
        if state.phase != Phase::Review {
            return row.child(quiet("find-ok", "OK"));
        }
        let n = state.hidden();
        let apply = button("find-apply", if n > 0 { format!("Redact {n}") } else { "Redact".into() })
            .bg(solid(look.accent))
            .text_color(solid(look.on_accent))
            .when(n == 0, |b| b.opacity(0.4))
            .when(n > 0, |b| {
                b.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.apply_find(cx);
                }))
            });
        row.child(quiet("find-cancel", "Cancel")).child(apply)
    }

    /// Debug builds: `MARKUP_FIND` drives Find for stills, once the image
    /// is in: `tool` only picks Redact, `more` opens More, `read` starts Find, `keep` also keeps
    /// the IP address, `apply` then applies, `undo` then undoes.
    #[cfg(debug_assertions)]
    pub fn debug_find_start(&mut self, cx: &mut Context<Self>) {
        let step = std::env::var("MARKUP_FIND").unwrap_or_default();
        if step.is_empty() {
            return;
        }
        self.set_tool(crate::style::Tool::Redact, cx);
        match step.as_str() {
            "tool" => {}
            "more" => self.open_pop(super::editor::Pop::More, crate::plan::Item::More, cx),
            _ => self.start_find(cx),
        }
    }

    #[cfg(debug_assertions)]
    fn debug_find_next(&mut self, cx: &mut Context<Self>) {
        let step = std::env::var("MARKUP_FIND").unwrap_or_default();
        if !matches!(step.as_str(), "keep" | "apply" | "undo") {
            return;
        }
        if let Some(state) = &mut self.find
            && let Some(ip) = state.finds.iter_mut().find(|f| f.kind == denial_ocr::redact::Kind::Ip)
        {
            ip.on = false;
        }
        self.rebuild_find_previews();
        if step == "apply" || step == "undo" {
            self.apply_find(cx);
        }
        if step == "undo" {
            self.chip = None;
            self.undo(cx);
        }
    }
}
