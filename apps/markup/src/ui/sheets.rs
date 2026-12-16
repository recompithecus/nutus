//! The Share and Discard sheets: modal sheets from the window's bottom edge
//! over a 0.6 dim, at most 480 u wide, as Camera's Delete confirmation.

use std::time::Instant;

use denial_look::mobile::bottom_inset;
use denial_look::{INSET, Tween, decelerate, ease_in, motion, on, palette};
use denial_look_gpui::{Icon, modal_layer, modal_sheet, solid};
use gpui::{AppContext, Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::editor::Editor;
use super::icons::{Glyph, glyph};
use crate::apps::App;

/// Dims what is under a sheet to this.
const DIM: f32 = 0.6;
const WIDEST: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Share,
    Discard,
}

pub struct SheetState {
    pub kind: Sheet,
    pub tween: Tween,
    pub leaving: bool,
}

impl Editor {
    pub fn open_sheet(&mut self, kind: Sheet, cx: &mut Context<Self>) {
        self.close_pop();
        if self.text.is_some() {
            self.end_text(cx);
        }
        self.sheet = Some(SheetState { kind, tween: self.look.tween(motion::IN), leaving: false });
        if kind == Sheet::Share && self.apps.is_none() {
            let state = crate::drafts::dir().and_then(|dir| dir.parent().map(|p| p.to_path_buf()));
            let scan = cx.background_spawn(async move {
                let last = state.as_deref().and_then(crate::apps::last_used);
                crate::apps::order(crate::apps::scan(&crate::apps::dirs()), last.as_deref())
            });
            cx.spawn(async move |this, cx| {
                let apps = scan.await;
                let _ = this.update(cx, |editor, cx| {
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

    pub fn sheet_layer(&self, window: &Window, now: Instant, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let sheet = self.sheet.as_ref()?;
        let t = sheet.tween.progress(now);
        let (shown, travel) = if sheet.leaving {
            (1.0 - ease_in(t), motion::BOTTOM_TRAVEL * ease_in(t))
        } else {
            (decelerate(t), motion::BOTTOM_TRAVEL * (1.0 - decelerate(t)))
        };
        let look = &self.look;
        let width = f32::from(window.viewport_size().width).min(WIDEST);
        let body = match sheet.kind {
            Sheet::Share => self.share_body(cx).into_any_element(),
            Sheet::Discard => self.discard_body(cx).into_any_element(),
        };
        let leaving = sheet.leaving;
        let content = modal_sheet(look)
            .id("sheet")
            .w(px(width))
            .mb(px(-travel))
            .opacity((shown * 2.0).min(1.0))
            .px(px(INSET + 20.))
            .pt(px(20.))
            .pb(px(bottom_inset(self.keyboard) + 20.))
            .flex()
            .flex_col()
            .gap(px(6.))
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

    fn sheet_title(&self, text: &'static str) -> impl IntoElement {
        div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).mb(px(4.)).child(text)
    }

    fn sheet_row(&self, id: impl Into<gpui::ElementId>) -> gpui::Stateful<gpui::Div> {
        let pressed = solid(self.look.palette.control);
        div()
            .id(id)
            .h(px(48.))
            .mx(px(-8.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(14.))
            .rounded(px(12.))
            .text_size(px(15.))
            .cursor_pointer()
            .active(move |row| row.bg(pressed))
    }

    fn share_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let secondary = solid(look.palette.secondary);
        let mut rows = div().flex().flex_col().gap(px(6.)).id("share-apps").max_h(px(420.)).overflow_y_scroll();
        match &self.apps {
            Some(apps) if apps.is_empty() => {
                rows = rows.child(div().h(px(48.)).flex().items_center().text_size(px(15.)).text_color(secondary).child("No app here opens images"));
            }
            Some(apps) => {
                for (index, app) in apps.iter().enumerate() {
                    rows = rows.child(self.app_row(index, app.clone(), cx));
                }
            }
            None => {}
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(self.sheet_title("Share"))
            .child(
                self.sheet_row("copy-image")
                    .child(glyph(Glyph::Shared(Icon::Copy), 24.0, secondary))
                    .child("Copy image")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_sheet(cx);
                        this.copy(cx);
                    })),
            )
            .child(rows)
            .child(self.sheet_buttons(false, cx))
    }

    fn app_row(&self, index: usize, app: App, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let letter = app.name.trim().chars().next().map_or("?".to_owned(), |c| c.to_uppercase().collect());
        let name = app.name.clone();
        self.sheet_row(("app", index))
            .child(
                div()
                    .flex_none()
                    .size(px(28.))
                    .mx(px(-2.))
                    .rounded(px(8.))
                    .bg(solid(look.palette.control))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(solid(look.palette.secondary))
                    .child(letter),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
            .on_click(cx.listener(move |this, _, _, cx| this.share_to(app.clone(), cx)))
    }

    fn discard_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(self.sheet_title("Discard your marks?"))
            .child(div().text_size(px(14.)).text_color(solid(self.look.palette.secondary)).child("The screenshot stays as it was."))
            .child(self.sheet_buttons(true, cx))
    }

    /// Cancel, and Discard beside it on the Discard sheet.
    fn sheet_buttons(&self, discard: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_1()
                .h(px(48.))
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
                    .bg(solid(look.palette.control))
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
