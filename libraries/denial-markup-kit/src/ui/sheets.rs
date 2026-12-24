//! The Share and Discard sheets: modal sheets from the window's bottom edge
//! over a 0.6 dim, at most 480 u wide, as Camera's Delete confirmation.

use std::time::Instant;

use denial_look::mobile::{bottom_inset, touch_size};
use denial_look::{Tween, decelerate, ease_in, gutter, motion, nested_radius, on, palette};
use denial_look_gpui::{Icon, control_fill, modal_layer, modal_sheet, pressed_fill, solid, trusted};
use gpui::{AnyElement, AppContext, Context, FontWeight, IntoElement, Window, div, list, prelude::*, px};

use super::host::Host;
use super::editor::Editor;
use super::icons::{Glyph, glyph};

/// Dims what is under a sheet to this.
const DIM: f32 = 0.6;
const WIDEST: f32 = 480.0;
/// From the sheet's sides to what it shows, as Camera's confirmation.
fn side() -> f32 {
    gutter() + 20.0
}
/// A row's icon and the space to the row's text.
const ROW_ICON: f32 = 24.0;
const ROW_GAP: f32 = 14.0;
/// An app's letter tile: it reaches this far out of the icon's column.
const TILE_OUT: f32 = 2.0;
/// Between two rows, and between the sheet's parts: the gutter.
fn row_space() -> f32 {
    gutter()
}
/// The app rows the sheet shows before its list scrolls: the last one cut
/// in half, so more plainly follows.
const ROWS_SHOWN: f32 = 7.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Share,
    Discard,
    /// One of the app's own, as a save that takes time.
    App(u8),
}

pub struct SheetState {
    pub kind: Sheet,
    pub tween: Tween,
    pub leaving: bool,
}

impl<H: Host> Editor<H> {
    pub fn open_sheet(&mut self, kind: Sheet, cx: &mut Context<Self>) {
        self.close_pop();
        if self.text.is_some() {
            self.end_text(cx);
        }
        self.sheet = Some(SheetState { kind, tween: self.look.tween(motion::IN), leaving: false });
        if kind == Sheet::Share && self.apps.is_none() {
            self.scan_apps(cx);
        }
        if kind == Sheet::Share {
            self.auto_on_share(cx);
        }
        cx.notify();
    }

    /// Finds the apps Share offers now, off the main thread.
    pub fn scan_apps(&mut self, cx: &mut Context<Self>) {
        {
            let state = crate::drafts::dir_for(H::STATE).and_then(|dir| dir.parent().map(|p| p.to_path_buf()));
            let mimes = H::share_mimes(self);
            let scan = cx.background_spawn(async move {
                let last = state.as_deref().and_then(crate::apps::last_used);
                crate::apps::order(crate::apps::scan_for(&crate::apps::dirs(), mimes, H::DESKTOP_ID), last.as_deref())
            });
            cx.spawn(async move |this, cx| {
                let apps = scan.await;
                let _ = this.update(cx, |editor, cx| {
                    editor.share_list.reset(apps.len());
                    editor.apps = Some(apps);
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub fn close_sheet(&mut self, cx: &mut Context<Self>) {
        if let Some(sheet) = &mut self.sheet
            && !sheet.leaving
        {
            sheet.leaving = true;
            sheet.tween = self.look.tween(motion::OUT);
            if sheet.kind == Sheet::Share {
                // Scanned again next time: an app may have come or gone.
                self.apps = None;
            }
        }
        cx.notify();
    }

    /// Drops a sheet that has finished leaving.
    pub fn settle_sheet(&mut self, now: Instant) {
        if self.sheet.as_ref().is_some_and(|sheet| sheet.leaving && !sheet.tween.running(now)) {
            self.sheet = None;
        }
    }

    pub fn sheet_layer(&self, window: &Window, now: Instant, cx: &mut Context<Self>) -> Option<impl IntoElement + use<H>> {
        let sheet = self.sheet.as_ref()?;
        let t = sheet.tween.progress(now);
        let (shown, travel) = if sheet.leaving {
            (1.0 - ease_in(t), motion::BOTTOM_TRAVEL * ease_in(t))
        } else {
            (decelerate(t), motion::BOTTOM_TRAVEL * (1.0 - decelerate(t)))
        };
        let look = &self.look;
        let viewport = f32::from(window.viewport_size().width);
        let width = match (sheet.kind, self.share_plan()) {
            (Sheet::Share, Some(plan)) => plan.sheet_w.min(viewport),
            _ => viewport.min(WIDEST),
        };
        let body = match sheet.kind {
            Sheet::Share => H::share_body(self, cx).unwrap_or_else(|| self.share_body(cx).into_any_element()),
            Sheet::Discard => self.discard_body(cx).into_any_element(),
            Sheet::App(kind) => H::sheet_body(self, kind, cx).unwrap_or_else(|| div().into_any_element()),
        };
        let leaving = sheet.leaving || matches!(sheet.kind, Sheet::App(kind) if H::sheet_holds(self, kind));
        let content = trusted(look, cx, modal_sheet(look))
            .id("sheet")
            .w(px(width))
            .mb(px(-travel))
            .opacity((shown * 2.0).min(1.0))
            .px(px(side()))
            .pt(px(20.))
            .pb(px(bottom_inset(self.keyboard) + 20.))
            .flex()
            .flex_col()
            .gap(px(row_space()))
            .text_color(solid(look.palette.foreground))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(body);
        Some(
            modal_layer(DIM * shown)
                .id("dim")
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .when(!leaving, |layer| layer.on_click(cx.listener(|this, _, _, cx| this.close_sheet(cx))))
                .child(content),
        )
    }

    pub fn sheet_title(&self, text: &'static str) -> impl IntoElement {
        div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).mb(px(4.)).child(text)
    }

    /// A row of the sheet, as a row of an island: its press runs from one
    /// side of the sheet to the other, and its text keeps the sheet's side.
    pub fn sheet_row(&self, id: impl Into<gpui::ElementId>) -> gpui::Stateful<gpui::Div> {
        let pressed = pressed_fill(&self.look);
        div()
            .id(id)
            .h(px(touch_size()))
            .px(px(side()))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .text_size(px(15.))
            .cursor_pointer()
            .active(move |row| row.bg(pressed))
    }

    fn share_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let secondary = solid(look.palette.secondary);
        // The apps are a virtual list (denial-apps AGENTS.md): a phone can
        // have any number that open images.
        let rows: Option<AnyElement> = match &self.apps {
            Some(apps) if apps.is_empty() => Some(
                div().h(px(touch_size())).px(px(side())).mx(px(-side())).flex().items_center().text_size(px(15.)).text_color(secondary).child("No app here opens images").into_any_element(),
            ),
            Some(apps) => {
                let height = (apps.len() as f32).min(self.share_rows_shown(ROWS_SHOWN)) * (touch_size() + row_space());
                Some(
                    list(self.share_list.clone(), cx.processor(|this, ix: usize, _, cx| this.app_row(ix, cx)))
                        .mx(px(-side()))
                        .h(px(height))
                        .into_any_element(),
                )
            }
            None => None,
        };
        let check = self.share_check(cx);
        let beside = self.share_plan().is_some_and(|plan| plan.side);
        let list = div()
            .flex()
            .flex_col()
            .gap(px(row_space()))
            .when(beside, |d| d.flex_1().min_w_0())
            .child(
                self.sheet_row("copy-image")
                    .mx(px(-side()))
                    .child(glyph(Glyph::Shared(Icon::Copy), ROW_ICON, secondary))
                    .child("Copy image")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.auto.state.egress = this.share_hides();
                        this.close_sheet(cx);
                        this.copy(cx);
                    })),
            )
            .children(rows)
            .child(self.sheet_buttons(false, cx));
        let head = div().flex().flex_col().gap(px(row_space())).when(beside, |d| d.flex_1().min_w_0()).child(self.sheet_title("Share")).children(check);
        // Wide and short: the check beside the list, not above it.
        div().flex().gap(px(row_space())).when(beside, |d| d.gap(px(2.0 * side()))).when(!beside, |d| d.flex_col()).child(head).child(list)
    }

    /// App row `index`, the gutter under it.
    pub fn app_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(app) = self.apps.as_ref().and_then(|apps| apps.get(index)).cloned() else {
            return div().into_any_element();
        };
        let look = &self.look;
        let letter = app.name.trim().chars().next().map_or("?".to_owned(), |c| c.to_uppercase().collect());
        let name = app.name.clone();
        let row = self
            .sheet_row(("app", index))
            .child(
                div()
                    .flex_none()
                    .size(px(ROW_ICON + 2.0 * TILE_OUT))
                    .mx(px(-TILE_OUT))
                    // A tile in a row in the sheet: the island's corner, nested twice.
                    .rounded(px(nested_radius(nested_radius(look.group_radius(), gutter()), gutter())))
                    .bg(control_fill(look))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(solid(look.palette.secondary))
                    .child(letter),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.auto.state.egress = this.share_hides();
                this.share_to(app.clone(), cx);
            }));
        div().pb(px(row_space())).child(row).into_any_element()
    }

    fn discard_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(row_space()))
            .child(self.sheet_title(H::DISCARD[0]))
            .child(div().text_size(px(14.)).text_color(solid(self.look.palette.secondary)).child(H::DISCARD[1]))
            .child(self.sheet_buttons(true, cx))
    }

    /// Cancel, and Discard beside it on the Discard sheet.
    pub fn sheet_buttons(&self, discard: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_1()
                .h(px(touch_size()))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(label)
        };
        let destructive = palette::DESTRUCTIVE;
        div()
            .mt(px(14.))
            .flex()
            .gap(px(8.))
            .child(
                button("cancel", "Cancel")
                    .bg(control_fill(look))
                    .text_color(solid(look.palette.foreground))
                    .on_click(cx.listener(|this, _, _, cx| this.close_sheet(cx))),
            )
            .when(discard, |row| {
                row.child(
                    button("discard", "Discard")
                        .bg(solid(destructive))
                        .text_color(solid(on(destructive)))
                        .on_click(cx.listener(|this, _, _, cx| this.discard(cx))),
                )
            })
    }
}
