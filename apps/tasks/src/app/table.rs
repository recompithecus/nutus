//! What the table adds to the list: the header, the cells, a label with a
//! subtotal under every numeric column, and the Processes view's chips.
use super::*;
/// A header is 24 high; on a touch screen its hit area is a touch high.
const HEADER: f32 = 24.;

impl Tasks {
    /// Processes on a phone: how many, tree or sorted list, and the sort.
    /// Chips: one short line each, the two that act 32 high.
    pub(super) fn chips(&self, cx: &mut Cx) -> Div {
        let n = self.m.targets.len();
        let tap = |chip: Div| chip.relative().h(px(32.));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(32.))
            .child(ui::chip(&self.look).child(format!("{n} processes")))
            .child(div().flex_1())
            .child(
                tap(ui::chip(&self.look))
                    .child(icon(Icon::Tree, px(14.), ui::chip_ground(&self.look).ink()))
                    .child(if self.m.tree { "Tree" } else { "Sorted list" })
                    .child(self.hit("tree", 8., 0., cx, |v, _, cx| v.tree(cx))),
            )
            .when(!self.p.table, |d| {
                d.child(
                    tap(ui::chip(&self.look))
                        .child(format!("Sort by {}", self.m.sort.title()))
                        .child(self.chevron(true, 14., ui::chip_ground(&self.look).ink()))
                        .child(self.hit("sort", 8., 0., cx, |v, _, _| v.menu = Some(Menu::Sort))),
                )
            })
    }
    /// The table's header: 12 text in the secondary colour, the sorted
    /// column bold in the foreground with which way it runs.
    pub(super) fn header(&self, cx: &mut Cx) -> Div {
        let apps = self.m.tab == Tab::Apps;
        let cols = if apps { &self.p.apps } else { &self.p.procs };
        let over = if self.p.mouse {
            0.
        } else {
            (touch_size() - HEADER) / 2.
        };
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .pr(px(PAD))
            .pl(px(if apps { self.name_x() } else { PAD }))
            .h(px(HEADER))
            .text_size(px(12.))
            .line_height(px(line(12.)))
            .text_color(self.dim())
            .child(div().flex_1().min_w_0().child("Name"));
        for (i, &c) in cols.iter().enumerate() {
            let selected = self.m.sort == c;
            header = header.child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(c.width()))
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .justify_end()
                    .when(matches!(c, Col::State | Col::User), |d| d.justify_start())
                    .when(selected, |d| {
                        d.font_weight(FontWeight::BOLD).text_color(self.ink())
                    })
                    .child(div().min_w_0().truncate().child(c.title()))
                    .when(selected, |d| {
                        d.child(self.chevron(!self.m.ascending, 12., self.ink()))
                    })
                    .child(self.hit(("sort-col", i), over, 0., cx, move |v, _, cx| {
                        v.sort(c, true, cx)
                    })),
            );
        }
        header
    }
    /// One cell: its column's width, on the name's baseline. Numbers end on
    /// one edge; State and User start on one.
    pub(super) fn cell(&self, c: Col, text: String, quiet: bool, size: f32, line: f32) -> Div {
        div()
            .w(px(c.width()))
            .flex_none()
            .truncate()
            .text_size(px(size))
            .line_height(px(line))
            .when(quiet, |d| d.text_color(self.dim()))
            .text_right()
            .when(matches!(c, Col::State | Col::User), |d| d.text_left())
            .child(text)
    }
    /// An island's name on the names' edge, and its subtotal under every
    /// numeric column.
    pub(super) fn table_label(&self, label: String, v: &Values) -> Div {
        let size = if self.p.mouse { 13. } else { 15. };
        let mut row = div().h(px(20.)).flex().items_start().gap(px(GAP)).child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(size))
                .line_height(px(20.))
                .font_weight(FontWeight::BOLD)
                .child(label),
        );
        for &c in self.p.apps.iter() {
            row =
                row.child(self.cell(c, v.total(c, false), true, 13., on_baseline(13., size, 20.)));
        }
        div()
            .pl(px(self.name_x()))
            .pr(px(PAD))
            .pt(px(if self.p.mouse { 8. } else { 10. }))
            .pb(px(2.))
            .child(row)
    }
}
