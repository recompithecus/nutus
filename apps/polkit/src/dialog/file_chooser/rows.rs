//! A folder's rows: one per entry, all in one group on the panel. A
//! folder's row opens it; a file's row is picked, checked, or names the
//! file to save over. Files the request cannot take show faint.

use denial_look_gpui::{Icon, Segment, icon};
use gpui::{AnyElement, ClickEvent, Context, Div, Stateful, div, prelude::*, px, relative};

use super::FileChooser;
use super::fs::{Entry, FileType, Kind};
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::plan::Plan;

/// The mark a row leads with.
pub fn mark(kind: Kind) -> Mark {
    match kind {
        Kind::Folder => Mark::Glyph(Glyph::Folder),
        Kind::File(FileType::Image) => Mark::Glyph(Glyph::Image),
        Kind::File(FileType::Video) => Mark::Glyph(Glyph::Film),
        Kind::File(FileType::Archive | FileType::Package) => Mark::Icon(Icon::Archive),
        Kind::File(FileType::Script) => Mark::Glyph(Glyph::Terminal),
        Kind::File(FileType::Text) => Mark::Glyph(Glyph::Document),
        Kind::File(FileType::Other) => Mark::Glyph(Glyph::File),
    }
}

impl FileChooser {
    /// Row `ix` of the folder's list, in its share of the group.
    pub(super) fn list_row(&self, ix: usize, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let count = self.shown.len();
        let Some(entry) = self.shown.get(ix) else {
            return div().into_any_element();
        };
        let kit = &self.kit;
        let segment = Segment::at(ix, count);
        let radius = px(kit.radius());
        let group = div()
            .bg(kit.tier1())
            .when(segment.first, |group| group.rounded_t(radius))
            .when(segment.last, |group| group.rounded_b(radius))
            .child(self.row(entry, ix, plan, cx));
        div()
            .px(px(plan.edge))
            .when(segment.first, |item| item.pt(px(kit.page_top())))
            .when(segment.last, |item| item.pb(px(kit.page_top())))
            .child(group)
            .into_any_element()
    }

    /// Files are seen but not picked while the request wants a folder.
    fn faint(&self, entry: &Entry) -> bool {
        !entry.is_folder() && self.request().is_some_and(|request| request.picks_folder())
    }

    fn row(&self, entry: &Entry, ix: usize, plan: &Plan, cx: &mut Context<Self>) -> Stateful<Div> {
        let kit = &self.kit;
        let faint = self.faint(entry);
        let picked = self.picked.contains(&entry.path);
        let picks = self.request().is_some_and(|request| request.picks_files());
        let lead = div()
            .flex_none()
            .w(px(kit.lead()))
            .child(mark(entry.kind).draw(px(kit.glyph()), kit.ink2()));
        let mut words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(kit.gap_line()))
            .child(
                div()
                    .truncate()
                    .text_size(px(kit.title()))
                    .font_weight(kit.medium())
                    .line_height(relative(1.25))
                    .child(entry.name.clone()),
            );
        if !plan.columns && !entry.detail.is_empty() {
            words = words.child(
                div()
                    .truncate()
                    .text_size(px(kit.body()))
                    .line_height(relative(1.3))
                    .text_color(kit.ink3())
                    .child(entry.detail.clone()),
            );
        }
        let value = |text: String| {
            div()
                .flex_none()
                .text_size(px(kit.body()))
                .text_color(kit.ink2())
                .whitespace_nowrap()
                .child(text)
        };
        // A column is three times the large step wide: "Yesterday" and "780 kB" fit.
        let column = 3.0 * kit.m(kit.theme().space.label_above);
        let mut row = div()
            .id(("entry", ix))
            .relative()
            .group(ROW)
            .min_h(px(kit.row()))
            .flex()
            .items_center()
            .gap(px(kit.gap_glyph()))
            .px(px(kit.inset()))
            .py(px(kit.inset_y()))
            .when(!faint, |row| row.child(kit.highlight("highlight", false)))
            .child(lead)
            .child(words);
        if plan.columns {
            let size = if entry.is_folder() {
                String::new()
            } else {
                entry.detail.clone()
            };
            row = row.child(
                value(size)
                    .w(px(column))
                    .text_right()
                    .text_color(kit.ink3()),
            );
            row = row.child(value(entry.when.clone()).w(px(column)).text_right());
        } else {
            row = row.child(value(entry.when.clone()));
        }
        if entry.is_folder() {
            row = row.child(icon(Icon::Chevron, px(kit.chevron()), kit.ink3()));
        } else if picks {
            let check = icon(Icon::Read, px(kit.glyph()), kit.ink());
            row = row.child(if picked { check } else { check.opacity(0.) });
        }
        if faint {
            return row.opacity(kit.faint());
        }
        row.cursor_pointer()
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.tap(ix, event.click_count() > 1, cx)
            }))
    }
}
