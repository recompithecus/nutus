//! Menus open at window level, a gutter under the top group at its right
//! (Calls' `menu`). On a phone a menu is a glass group, as Calls' menu and
//! its `action_group` are; under a pointer it is an opaque raised island.
//! Its layer takes the touches around it and does not dim the screen. A
//! menu fades in, as chips do. A long press is Messages': the row lifts
//! where it is, the rest dims, and its actions come up beside it.
use super::*;

/// A menu is at least this wide, and as wide as its longest item.
const MENU_MIN: f32 = 220.;
/// The keys and what each does, a row each.
const KEYS: [(&str, &str); 13] = [
    ("↑ ↓  j k", "Move"),
    ("PgUp PgDn  Home End", "Jump"),
    ("Enter", "Details"),
    ("/  F3  Ctrl+F", "Filter"),
    (">  <  F6", "Sort column"),
    ("t  F5", TREE_KEY),
    ("Tab", "Apps or Processes"),
    ("Delete", "Close"),
    ("Shift+Delete  K  F9", "Force close"),
    ("F7  F8", "Priority up, down"),
    ("Space", "Mark a row"),
    ("H", "Other users' processes"),
    ("Escape", "Back"),
];

const TREE_KEY: &str = "Tree on or off";

/// What an item shows beside its words.
#[derive(Default)]
struct Face {
    glyph: Option<Icon>,
    ticked: bool,
    locked: bool,
}

impl Tasks {
    /// One item: a touch high (36 under a pointer), the control radius, its
    /// glyph in the secondary colour, its words, and a tick or a lock at the
    /// end.
    fn option(
        &self,
        id: usize,
        label: impl Into<gpui::SharedString>,
        face: Face,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        let pointer = self.p.mouse;
        self.button(("option", id), cx, action)
            .justify_start()
            .px(px(PAD))
            .gap(px(GAP))
            .h(px(if pointer { 36. } else { touch_size() }))
            .text_size(px(if pointer { 14. } else { 16. }))
            .whitespace_nowrap()
            .children(face.glyph.map(|glyph| icon(glyph, px(20.), self.dim())))
            .child(div().flex_1().min_w_0().child(label.into()))
            .when(face.locked, |d| {
                d.child(icon(Icon::Lock, px(16.), self.dim()))
            })
            .when(face.ticked, |d| {
                d.child(icon(Icon::Read, px(18.), self.ink()))
            })
    }
    /// What a group of items is, over them: 12, the secondary colour.
    fn heading(&self, text: impl Into<gpui::SharedString>) -> Div {
        self.label(text, 12.)
            .px(px(PAD))
            .pt(px(6.))
            .pb(px(2.))
            .truncate()
    }
    fn more(&self, mut panel: Div, cx: &mut Cx) -> Div {
        // The tree's switch shows where the tree does: on Processes.
        let tree = self.m.tab == Tab::Processes && !self.filtering();
        for (i, cmd) in self.p.more(tree).enumerate() {
            use Command::*;
            let (label, glyph, ticked) = match cmd {
                Apps => ("Apps", Icon::Apps, false),
                Processes => ("Processes", Icon::Tree, false),
                Graphs => ("Graphs", Icon::Graph, false),
                Filter => ("Filter", Icon::Search, false),
                CloseTop => ("Close top app", Icon::Close, false),
                Columns => ("Columns", Icon::Layout, false),
                Sort => ("Sort by", Icon::Network, false),
                Idle => ("Show idle processes", Icon::Hold, self.m.idle),
                Tree => ("Tree", Icon::Tree, self.m.tree),
                Keys => ("Keys", Icon::Keyboard, false),
                Tune => ("Tune", Icon::Settings, false),
            };
            let top = self.m.top_app.clone();
            let face = Face {
                glyph: Some(glyph),
                ticked,
                locked: false,
            };
            let live = cmd != CloseTop || top.is_some();
            panel = panel.child(
                self.option(i, label, face, cx, move |v, w, cx| match cmd {
                    Apps => v.switch(Tab::Apps, w, cx),
                    Processes => v.switch(Tab::Processes, w, cx),
                    Graphs => v.switch(Tab::Graphs, w, cx),
                    Filter => v.search(w, cx),
                    CloseTop => {
                        if let Some(k) = top.clone() {
                            v.ask(k, false)
                        }
                    }
                    Columns => v.menu = Some(Menu::Columns),
                    Sort => v.menu = Some(Menu::Sort),
                    Idle => {
                        v.m.idle = !v.m.idle;
                        v.menu = None;
                        v.refresh(true, cx);
                    }
                    Tree => v.tree(cx),
                    Keys => v.menu = Some(Menu::Keys),
                    Tune => v.menu = Some(Menu::Tune),
                })
                .when(!live, |d| d.opacity(0.45)),
            );
        }
        if self
            .m
            .sample
            .as_ref()
            .is_some_and(|s| s.denial == DenialState::Unavailable)
        {
            panel = panel.child(
                self.label("Window details need a newer Denial", 13.)
                    .px(px(PAD))
                    .py(px(8.)),
            );
        }
        panel
    }
    fn actions(&self, mut panel: Div, k: &Key, cx: &mut Cx) -> Div {
        let Some(l) = self.m.lines.get(k) else {
            return panel;
        };
        // A lifted row is its own name; a menu from a pointer says whose it is.
        if self.moves.lift.is_none() {
            panel = panel.child(self.heading(l.name.clone()));
        }
        let glyph = |glyph| Face {
            glyph: Some(glyph),
            ..Face::default()
        };
        let key = k.clone();
        panel = panel.child(
            self.option(0, "Details", glyph(Icon::Info), cx, move |v, _, cx| {
                v.open(key.clone(), cx)
            }),
        );
        if let Key::Group(id) = k {
            let id = id.clone();
            panel = panel.child(self.option(
                1,
                "Show processes",
                glyph(Icon::Tree),
                cx,
                move |v, w, cx| {
                    v.switch(Tab::Processes, w, cx);
                    v.m.scope = Some(id.clone());
                    v.refresh(true, cx);
                },
            ));
        } else if l.pid > 1
            && let Some(proc) = self.m.proc(l.pid)
        {
            for (i, (sig, name, sign)) in [
                (Signal::Stop, "Pause", Some(Icon::Hold)),
                (Signal::Cont, "Continue", None),
                (Signal::Hup, "Hang up", None),
            ]
            .into_iter()
            .enumerate()
            // Tasks cannot continue itself once paused.
            .filter(|(_, (sig, ..))| !(*sig == Signal::Stop && self.m.is_me(k)))
            {
                let req = Request::new(l, Action::Signal(proc.target(), sig));
                let face = Face {
                    glyph: sign,
                    ..Face::default()
                };
                panel = panel.child(
                    self.option(2 + i, name, face, cx, move |v, _, _| {
                        v.menu = None;
                        v.confirm = Some(req.clone());
                    })
                    // Items without a glyph keep the glyph column.
                    .when(sign.is_none(), |d| d.pl(px(PAD + 20. + GAP))),
                );
            }
            for (i, delta) in [-1, 1].into_iter().enumerate() {
                let key = k.clone();
                panel = panel.child(
                    self.option(
                        6 + i,
                        if i == 0 {
                            "Raise priority"
                        } else {
                            "Lower priority"
                        },
                        Face::default(),
                        cx,
                        move |v, _, _| v.adjust(&key, delta),
                    )
                    .pl(px(PAD + 20. + GAP)),
                );
            }
        }
        for (i, force) in [false, true].into_iter().enumerate() {
            if let Some(req) = self.request(k, force)
                && (!force
                    || matches!(
                        req.action,
                        Action::ForceClose(_) | Action::Signal(_, Signal::Kill)
                    ))
            {
                let face = Face {
                    glyph: Some(if force { Icon::Power } else { Icon::Close }),
                    ticked: false,
                    locked: req.action.needs_auth(self.m.uid),
                };
                panel = panel.child(self.option(8 + i, req.verb, face, cx, move |v, _, _| {
                    v.menu = None;
                    v.confirm = Some(req.clone());
                }));
            }
        }
        panel
    }
    /// The keys, each on a pill beside what it does.
    fn keys(&self, mut panel: Div) -> Div {
        panel = panel.child(self.heading("Keys"));
        let mut list = div().flex().flex_col().gap(px(6.)).px(px(PAD)).py(px(4.));
        // The tree's key works on Processes, and is listed there.
        let tree = self.m.tab == Tab::Processes;
        for (keys, does) in KEYS
            .into_iter()
            .filter(|(_, does)| tree || *does != TREE_KEY)
        {
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        div().flex_none().w(px(176.)).flex().child(
                            self.text(keys, 13.)
                                .line_height(px(20.))
                                .px(px(9.))
                                .rounded_full()
                                .grounded(control(&self.look))
                                .whitespace_nowrap(),
                        ),
                    )
                    .child(self.text(does, 14.).flex_1().min_w_0()),
            );
        }
        panel.child(list)
    }
    pub(super) fn menu_layer(&self, menu: &Menu, now: Instant, cx: &mut Cx) -> Button {
        let mut panel = div().flex().flex_col().gap(px(2.));
        match menu {
            Menu::Tune => return self.tune_panel(now, cx),
            Menu::More => panel = self.more(panel, cx),
            Menu::Actions(k) => panel = self.actions(panel, k, cx),
            Menu::Keys => panel = self.keys(panel),
            Menu::Columns | Menu::Sort => panel = self.columns_menu(panel, menu, cx),
        }
        let p = &self.p;
        let top = if p.shape == Shape::Full {
            p.top + group_height() + gutter()
        } else {
            gutter()
        };
        // Glass on a phone, as Calls' menu; opaque raised under a pointer.
        let ground = if p.mouse {
            ui::modal_island(&self.look)
        } else {
            ui::glass_group(&self.look)
        };
        let keys = matches!(menu, Menu::Keys);
        let lift = self.moves.lift.as_ref();
        let ground = ground
            .cull_offscreen()
            .replay_scroll(|_, _, _| false)
            .id("menu")
            .min_w(px(MENU_MIN.min(p.w - 2. * gutter())))
            .max_w(px(p.w - 2. * gutter()))
            .overflow_y_scroll()
            .p(px(4.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(panel);
        let ground = match lift {
            // Beside the lifted row, on the side with more room, its end on
            // the row's; it comes up once the row is up.
            Some(lift) => {
                let row = lift.bounds;
                let (above, under) = (f32::from(row.top()), f32::from(row.bottom()));
                let ground = ground
                    .absolute()
                    .right(px((p.w - f32::from(row.right())).max(gutter())))
                    .opacity(lift.actions(now));
                if (above + under) / 2. < (p.top + p.bars) / 2. {
                    ground.top(px(under + gutter())).max_h(px((p.h
                        - p.zone
                        - under
                        - 2. * gutter())
                    .max(touch_size())))
                } else {
                    ground
                        .bottom(px(p.h - above + gutter()))
                        .max_h(px((above - p.top - 2. * gutter()).max(touch_size())))
                }
            }
            None => ground
                .when(!keys, |d| {
                    d.absolute().top(px(top)).right(px(if p.wide {
                        p.w - SIDEBAR + gutter()
                    } else {
                        gutter()
                    }))
                })
                .max_h(px(p.h - if keys { 2. * gutter() } else { top + gutter() }))
                .opacity(self.moves.menu(now)),
        };
        ui::modal_layer(lift.map_or(0., |lift| motion::DIM_ALPHA * lift.dim(now)))
            .id("menu-layer")
            .when(keys, |d| d.flex().items_center().justify_center())
            .on_click(cx.listener(|v, _, _, cx| {
                v.menu = None;
                cx.notify();
            }))
            .children(lift.and_then(|lift| self.lifted(lift, now)))
            .child(ground)
    }
    /// The row a long press lifted, where it was: an island of its own
    /// over the dimmed screen, its shadow deepening as it comes up
    /// (Messages' `lifted`; GPUI scales no element, so it does not grow).
    fn lifted(&self, lift: &moves::Lift, now: Instant) -> Option<Div> {
        let row = lift.bounds;
        Some(
            ui::modal_island(&self.look)
                .absolute()
                .left(row.left())
                .top(row.top())
                .w(row.size.width)
                .h(row.size.height)
                .shadow(ui::lifted(lift.up(now)))
                .child(self.lifted_row(&lift.key)?),
        )
    }
    /// What a list is ranked by, or which columns a table shows.
    fn columns_menu(&self, mut panel: Div, menu: &Menu, cx: &mut Cx) -> Div {
        let columns = matches!(menu, Menu::Columns);
        panel = panel.child(self.heading(if columns { "Columns" } else { "Sort by" }));
        // A list ranks by its four measures; a table by any column.
        let measures = !columns && !self.p.table && self.m.tab == Tab::Apps;
        let shown = if measures { 4 } else { 6 };
        for (i, c) in self.columns().into_iter().take(shown).enumerate() {
            let name = if c == Col::Battery && !self.p.table {
                "Battery"
            } else {
                c.title()
            };
            if !columns {
                let face = Face {
                    ticked: c == self.m.sort,
                    ..Face::default()
                };
                panel = panel
                    .child(self.option(i, name, face, cx, move |v, _, cx| v.sort(c, true, cx)));
            } else if c != Col::Cpu {
                let face = Face {
                    ticked: !self.hidden.contains(&c),
                    ..Face::default()
                };
                panel = panel.child(self.option(i, name, face, cx, move |v, _, _| {
                    if v.hidden.contains(&c) {
                        v.hidden.retain(|x| *x != c);
                    } else {
                        v.hidden.push(c);
                    }
                    v.columns = crate::plan::Columns::new(&v.hidden);
                    v.layout_key = None;
                }));
            }
        }
        panel
    }
}
