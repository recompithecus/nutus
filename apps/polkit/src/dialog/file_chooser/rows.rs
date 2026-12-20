//! A folder's rows: one per entry, all in one group on the panel. A
//! folder's row opens it; a file's row is picked, checked, or names the
//! file to save over. Files the request cannot take show faint.

use denial_look_gpui::{Icon, Segment, icon};
use gpui::{
    AnyElement, ClickEvent, Context, Div, ObjectFit, Stateful, Window, div, img, prelude::*, px,
    relative,
};

use super::FileChooser;
use super::fs::{Entry, FileType, Kind};
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::layout::Item;
use super::measure;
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
    /// Entry `ix`'s name, cut in its middle to the room its row gives it,
    /// kept while that room stays.
    fn cut_name(&mut self, ix: usize, plan: &Plan, window: &Window) -> String {
        let Some(entry) = self.shown.get(ix) else {
            return String::new();
        };
        let kit = &self.kit;
        let (title, body, medium) = (kit.title(), kit.body(), kit.medium());
        let shape =
            |weight, size, text: &str| measure::width(window, &self.font, weight, size, text);
        // What stands beside the name: the lead, the time or the columns,
        // the chevron or the check, and the gaps between.
        let gap = kit.gap_glyph();
        let trailing = if plan.columns {
            2.0 * (self.column() + gap)
        } else {
            shape(kit.regular(), body, &entry.when) + gap
        };
        let end = kit.glyph().max(kit.chevron()) + gap;
        let room = plan.content - 2.0 * kit.inset() - kit.lead() - gap - trailing - end;
        let key = room.round() as i32;
        if let Some((at, cut)) = self.cuts.get(&entry.path)
            && *at == key
        {
            return cut.clone();
        }
        let cut = measure::middle(&entry.name, room, |text| shape(medium, title, text));
        let path = entry.path.clone();
        self.cuts.insert(path, (key, cut.clone()));
        cut
    }

    /// A value column's width: three times the large step, so "Yesterday"
    /// and "780 kB" fit.
    fn column(&self) -> f32 {
        3.0 * self.kit.m(self.kit.theme().space.label_above)
    }

    /// Item `at` of the folder's virtual list.
    pub(super) fn list_item(
        &mut self,
        at: usize,
        plan: &Plan,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.items.get(at).cloned() {
            Some(Item::Row { ix, segment }) => self.list_row(ix, segment, plan, window, cx),
            Some(Item::Tiles(row)) => self.tile_row(&row, at == 0, plan, cx),
            Some(Item::Label(name)) => {
                let kit = &self.kit;
                let space = &kit.theme().space;
                div()
                    .px(px(plan.edge + kit.inset()))
                    .pt(px(if at == 0 {
                        kit.page_top()
                    } else {
                        kit.m(space.label_above) - kit.page_top()
                    }))
                    .pb(px(kit.m(space.label_below)))
                    .text_size(px(kit.body()))
                    .text_color(kit.ink3())
                    .child(name)
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    /// Entry `ix` as a row, in its share of its group.
    fn list_row(
        &mut self,
        ix: usize,
        segment: Segment,
        plan: &Plan,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = self.cut_name(ix, plan, window);
        let Some(entry) = self.shown.get(ix) else {
            return div().into_any_element();
        };
        let kit = &self.kit;
        let radius = px(kit.radius());
        let group = div()
            .bg(kit.tier1())
            .when(segment.first, |group| group.rounded_t(radius))
            .when(segment.last, |group| group.rounded_b(radius))
            .child(self.row(entry, name, ix, plan, cx));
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

    fn row(
        &self,
        entry: &Entry,
        name: String,
        ix: usize,
        plan: &Plan,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let kit = &self.kit;
        let faint = self.faint(entry);
        let picked = self.picked.contains(&entry.path);
        let picks = self.request().is_some_and(|request| request.picks_files());
        // A picture shows itself in the lead square, cornered as a swatch.
        let lead = match self.picture(&entry.path) {
            Some(image) => div()
                .flex_none()
                .size(px(kit.lead()))
                .rounded(px(kit.radius() * kit.lead() / kit.row().max(kit.lead())))
                .overflow_hidden()
                .child(img(image).size_full().object_fit(ObjectFit::Cover)),
            None => div()
                .flex_none()
                .w(px(kit.lead()))
                .child(mark(entry.kind).draw(px(kit.glyph()), kit.ink2())),
        };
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
                    .child(name),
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
        let column = self.column();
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
