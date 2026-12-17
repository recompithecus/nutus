use super::*;
#[derive(Clone, PartialEq)]
pub(super) enum Menu {
    More,
    Sort,
    Columns,
    Actions(Key),
    Keys,
    Tune,
}
#[derive(Clone, PartialEq)]
pub(super) struct Request {
    pub key: Key,
    pub action: Action,
    pub name: String,
    pub verb: &'static str,
    pub consequence: &'static str,
    pub pid: u32,
    pub user: String,
}
impl Request {
    pub fn new(l: &Line, action: Action) -> Self {
        let (verb, consequence) = match action {
            Action::Close(_) | Action::Signal(_, Signal::Term) => (
                "Close",
                "The app will be asked to exit. Unsaved changes may be lost.",
            ),
            Action::ForceClose(_) | Action::Signal(_, Signal::Kill) => (
                "Force close",
                "All work stops immediately. Unsaved changes will be lost.",
            ),
            Action::EndGame(_) => (
                "End session",
                "Korri stops the game, Steam and the game’s audio. Progress since the last save is lost.",
            ),
            Action::StopUnit(_) => (
                "Stop service",
                "Apps that depend on this service may stop working.",
            ),
            Action::Nice(_, _) => (
                "Change priority",
                "This changes how much CPU time this process can get.",
            ),
            Action::Signal(_, Signal::Stop) => {
                ("Pause", "The process will not run until continued.")
            }
            Action::Signal(_, Signal::Cont) => ("Continue", "The process will run again."),
            Action::Signal(_, Signal::Hup) => {
                ("Hang up", "The process may reload its settings or exit.")
            }
        };
        Self {
            key: l.key.clone(),
            name: l.name.clone(),
            pid: l.pid,
            user: l.user.clone(),
            action,
            verb,
            consequence,
        }
    }
}
impl Tasks {
    pub(super) fn open(&mut self, k: Key, cx: &mut Cx) {
        if !self.m.lines.contains_key(&k) {
            return;
        }
        self.detail = Some(k);
        self.menu = None;
        self.command_all = false;
        self.process_all = false;
        self.sheet.update(cx, |sheet, _| sheet.y = 0.);
        self.detail_list.reset(0);
        cx.notify();
    }
    pub(super) fn search(&mut self, w: &mut Window, cx: &mut Cx) {
        self.menu = None;
        self.detail = None;
        if self.p.shape != Shape::Full {
            self.search_open = true;
        }
        w.focus(&self.field.focus_handle(cx), cx);
        w.request_virtual_keyboard();
        cx.notify();
    }
    pub(super) fn clear(&mut self, w: &mut Window, cx: &mut Cx) {
        w.focus(&self.focus, cx);
        w.dismiss_virtual_keyboard();
        self.search_open = false;
        self.m.query.clear();
        self.field.update(cx, |f, cx| f.clear(cx));
        self.refresh(true, cx);
    }
    pub(super) fn switch(&mut self, tab: Tab, w: &mut Window, cx: &mut Cx) {
        self.m.scope = None;
        self.menu = None;
        self.detail = None;
        self.m.tab = tab;
        if !self.columns().contains(&self.m.sort) {
            self.m.sort = Col::Cpu;
        }
        self.arrival = self.look.tween(motion::IN);
        self.clear(w, cx);
    }
    fn columns(&self) -> [Col; 6] {
        if self.m.tab == Tab::Processes {
            PROCS
        } else {
            APPS
        }
    }
    pub(super) fn sort(&mut self, c: Col, toggle: bool, cx: &mut Cx) {
        self.m.ascending = toggle && self.m.sort == c && !self.m.ascending;
        self.m.sort = c;
        if self.m.tab == Tab::Processes {
            self.m.tree = false;
        }
        self.menu = None;
        self.refresh(true, cx);
    }
    pub(super) fn tree(&mut self, cx: &mut Cx) {
        self.m.tree = !self.m.tree;
        self.menu = None;
        if self.m.tree {
            self.m.sort = Col::Cpu;
            self.m.ascending = false;
        }
        self.refresh(true, cx);
    }
    pub(super) fn request(&self, k: &Key, force: bool) -> Option<Request> {
        let l = self.m.lines.get(k)?;
        let a = self.m.action(k, force)?;
        Some(Request::new(l, a))
    }
    pub(super) fn ask(&mut self, k: Key, force: bool) {
        self.menu = None;
        self.reveal = None;
        self.confirm = self.request(&k, force || self.m.force_due(&k, Instant::now()));
    }
    pub(super) fn dispatch(&mut self, r: Request) {
        self.confirm = None;
        self.reveal = None;
        self.menu = None;
        let Some(tx) = self.send.as_ref() else {
            self.notice = Some("Preview only".into());
            return;
        };
        if !self
            .m
            .lines
            .get(&r.key)
            .is_some_and(|l| l.pid == r.pid && l.name == r.name && l.user == r.user)
        {
            self.notice = Some("Target changed. Check the process again.".into());
            return;
        }
        if tx.try_send(r).is_err() {
            self.notice = Some("An action is already in progress".into());
        }
    }
    fn adjust(&mut self, k: &Key, delta: i32) {
        if let Some(l) = self.m.lines.get(k)
            && l.pid > 1
            && let Some(p) = self.m.proc(l.pid)
        {
            self.confirm = Some(Request::new(
                l,
                Action::Nice(p.target(), (p.nice + delta).clamp(-20, 19)),
            ));
        }
        self.menu = None;
    }
    fn back(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.confirm.take().is_some()
            || self.menu.take().is_some()
            || self.reveal.take().is_some()
            || self.detail.take().is_some()
            || self.notice.take().is_some()
        {
            return;
        }
        if self.keyboard > 0. {
            w.dismiss_virtual_keyboard();
            w.focus(&self.focus, cx);
        } else if self.filtering() || self.field.focus_handle(cx).is_focused(w) {
            self.clear(w, cx);
        } else if self.m.tab != Tab::Apps {
            self.switch(Tab::Apps, w, cx);
        } else {
            w.remove_window();
        }
    }
    fn navigate(&mut self, key: &str) {
        let n = self.m.targets.len();
        if n == 0 {
            return;
        }
        let at = self
            .m
            .targets
            .iter()
            .position(|k| Some(k) == self.m.selected.as_ref())
            .unwrap_or(0);
        let page = ((self.p.bars - self.p.content_top) / self.p.row).max(1.) as usize;
        let i = match key {
            "home" => 0,
            "end" => n - 1,
            "pageup" => at.saturating_sub(page),
            "pagedown" => at + page,
            "up" | "k" => at.saturating_sub(1),
            _ => at + 1,
        }
        .min(n - 1);
        let target = &self.m.targets[i];
        self.m.selected = Some(target.clone());
        self.m.touched = Some(Instant::now());
        if let Some(i) = self
            .m
            .rows
            .iter()
            .position(|r| matches!(r,Row::Task(k,_)if k==target))
        {
            self.list.scroll_to_reveal_item(i);
        }
    }
    pub(super) fn key(&mut self, event: &gpui::KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        let stroke = &event.keystroke;
        let key = stroke.key.as_str();
        let shift = stroke.modifiers.shift;
        if matches!(key, "escape" | "back") {
            self.back(w, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if self.field.focus_handle(cx).is_focused(w)
            || self.menu.is_some()
            || self.confirm.is_some()
        {
            return;
        }
        if self.graphs() && !matches!(key, "tab" | "?" | "/" | "f3" | "f" | "f4") {
            return;
        }
        let before = self.visible();
        let selected = self.detail.clone().or_else(|| self.m.selected.clone());
        match key {
            "up" | "down" | "j" | "pageup" | "pagedown" | "home" | "end" => self.navigate(key),
            "k" if !shift => self.navigate(key),
            "/" if !shift => self.search(w, cx),
            "f3" | "f4" => self.search(w, cx),
            "f" if stroke.modifiers.control => self.search(w, cx),
            "?" | "/" => self.menu = Some(Menu::Keys),
            "tab" => self.switch(
                if self.m.tab == Tab::Apps {
                    Tab::Processes
                } else {
                    Tab::Apps
                },
                w,
                cx,
            ),
            "f6" => self.menu = Some(Menu::Sort),
            "t" | "f5" => self.tree(cx),
            "h" => {
                self.m.others = !self.m.others;
                self.refresh(true, cx);
            }
            ">" | "<" | "." | "," => {
                let cols = self.columns();
                let i = cols.iter().position(|c| *c == self.m.sort).unwrap_or(0);
                self.sort(
                    cols[(i + if matches!(key, "<" | ",") {
                        cols.len() - 1
                    } else {
                        1
                    }) % cols.len()],
                    false,
                    cx,
                );
            }
            _ => {
                let Some(k) = selected else { return };
                match key {
                    "enter" => self.open(k, cx),
                    "delete" | "K" | "k" | "f9" => self.ask(k, shift || key != "delete"),
                    "f7" => self.adjust(&k, -1),
                    "f8" => self.adjust(&k, 1),
                    "space" => {
                        if !self.m.marked.remove(&k) {
                            self.m.marked.insert(k);
                        }
                    }
                    _ => return,
                }
            }
        }
        cx.stop_propagation();
        if before != self.visible() {
            cx.notify();
        }
    }
    fn option(
        &self,
        id: usize,
        label: impl Into<gpui::SharedString>,
        cx: &mut Cx,
        action: impl Fn(&mut Self, &mut Window, &mut Cx) + 'static,
    ) -> Button {
        self.button(("option", id), cx, action)
            .justify_start()
            .px(px(14.))
            .h(px(if self.p.mouse { 36. } else { TOUCH }))
            .child(label.into())
    }
    fn more(&self, mut panel: Div, cx: &mut Cx) -> Div {
        for (i, cmd) in self.p.more().enumerate() {
            use Command::*;
            let label = match cmd {
                Apps => "Apps".into(),
                Processes => "Processes".into(),
                Graphs => "Graphs".into(),
                Filter => "Filter".into(),
                CloseTop => "Close top app".into(),
                Columns => "Columns".into(),
                Sort => "Sort by".into(),
                Idle => checked("Show idle processes", self.m.idle),
                Tree => checked("Tree", self.m.tree),
                Keys => "Keys".into(),
                Tune => "Tune".into(),
            };
            let top = self.m.top_app.clone();
            if cmd == CloseTop && top.is_none() {
                panel = panel.child(self.label(label, 15.).p(px(14.)).opacity(0.55));
                continue;
            }
            panel = panel.child(self.option(i, label, cx, move |v, w, cx| match cmd {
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
            }));
        }
        if self
            .m
            .sample
            .as_ref()
            .is_some_and(|s| s.denial == DenialState::Unavailable)
        {
            panel = panel.child(
                self.label("Window details need a newer Denial", 13.)
                    .p(px(12.)),
            );
        }
        panel
    }
    fn actions(&self, mut panel: Div, k: &Key, cx: &mut Cx) -> Div {
        let Some(l) = self.m.lines.get(k) else {
            return panel;
        };
        panel = panel.child(self.label(l.name.clone(), 14.).p(px(10.)).truncate());
        let key = k.clone();
        panel = panel.child(self.option(0, "Details", cx, move |v, _, cx| v.open(key.clone(), cx)));
        if let Key::Group(id) = k {
            let id = id.clone();
            panel = panel.child(self.option(1, "Show processes", cx, move |v, w, cx| {
                v.switch(Tab::Processes, w, cx);
                v.m.scope = Some(id.clone());
                v.refresh(true, cx);
            }));
        } else if l.pid > 1
            && let Some(proc) = self.m.proc(l.pid)
        {
            for (i, (sig, name)) in [
                (Signal::Stop, "Pause · STOP"),
                (Signal::Cont, "Continue · CONT"),
                (Signal::Hup, "Hang up · HUP"),
            ]
            .into_iter()
            .enumerate()
            {
                let req = Request::new(l, Action::Signal(proc.target(), sig));
                panel = panel.child(self.option(2 + i, name, cx, move |v, _, _| {
                    v.menu = None;
                    v.confirm = Some(req.clone());
                }));
            }
            for (i, delta) in [-1, 1].into_iter().enumerate() {
                let key = k.clone();
                panel = panel.child(self.option(
                    6 + i,
                    if i == 0 {
                        "Raise priority"
                    } else {
                        "Lower priority"
                    },
                    cx,
                    move |v, _, _| v.adjust(&key, delta),
                ));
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
                panel = panel.child(self.option(8 + i, req.verb, cx, move |v, _, _| {
                    v.menu = None;
                    v.confirm = Some(req.clone());
                }));
            }
        }
        panel
    }
    pub(super) fn menu_layer(&self, menu: &Menu, cx: &mut Cx) -> Button {
        let mut panel = div().flex().flex_col();
        match menu {
            Menu::Tune => return self.tune_panel(cx),
            Menu::More => panel = self.more(panel, cx),
            Menu::Actions(k) => panel = self.actions(panel, k, cx),
            Menu::Keys => panel = panel.child(div().p(px(14.)).child(KEYS)),
            Menu::Columns | Menu::Sort => {
                for (i, c) in self.columns().into_iter().enumerate() {
                    if matches!(menu, Menu::Columns) {
                        if c != Col::Cpu {
                            panel = panel.child(self.option(
                                i,
                                checked(c.title(), !self.hidden.contains(&c)),
                                cx,
                                move |v, _, _| {
                                    if v.hidden.contains(&c) {
                                        v.hidden.retain(|x| *x != c);
                                    } else {
                                        v.hidden.push(c);
                                    }
                                    v.columns = crate::plan::Columns::new(&v.hidden);
                                    v.layout_key = None;
                                },
                            ));
                        }
                    } else {
                        panel = panel.child(self.option(
                            i,
                            checked(c.title(), c == self.m.sort),
                            cx,
                            move |v, _, cx| v.sort(c, true, cx),
                        ));
                    }
                }
            }
        }
        let top = if self.p.shape == Shape::Full {
            self.p.top + GROUP_HEIGHT + INSET
        } else {
            INSET
        };
        let bg = ui::modal_island(&self.look)
            .cull_offscreen()
            .replay_scroll(|_, _, _| false);
        ui::modal_layer(motion::DIM_ALPHA)
            .id("menu-layer")
            .on_click(cx.listener(|v, _, _, cx| {
                v.menu = None;
                cx.notify();
            }))
            .child(
                bg.id("menu")
                    .absolute()
                    .top(px(top))
                    .right(px(if self.p.wide {
                        self.p.w - SIDEBAR + INSET
                    } else {
                        INSET
                    }))
                    .w(px((self.p.w - 2. * INSET).min(300.)))
                    .max_h(px(self.p.h - top - INSET))
                    .overflow_y_scroll()
                    .p(px(4.))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(panel),
            )
    }
}
fn checked(s: &str, on: bool) -> String {
    if on { format!("{s}   ✓") } else { s.into() }
}

const KEYS: &str = "↑ ↓ j k · Move
PgUp PgDn Home End · Jump
Enter · Details
/ F3 Ctrl+F · Filter
< > F6 · Sort
t F5 · Tree
Tab · Apps / Processes
Delete · Close
Shift+Delete K F9 · Force close
F7 F8 · Priority
Space · Mark
H · Other users
Escape · Back";

// Cheap input comparison, not a clone of the sample or rows. Data changes
// notify through the worker; sorting, switching and searching via refresh().
#[derive(PartialEq)]
struct Visible {
    menu: Option<Menu>,
    detail: Option<Key>,
    confirm: Option<Request>,
    reveal: Option<Key>,
    notice: Option<String>,
    selected: Option<Key>,
    marks: usize,
    command_all: bool,
    process_all: bool,
    layout_dirty: bool,
    search_open: bool,
    settings: Settings,
}
impl Tasks {
    pub(super) fn visible(&self) -> impl PartialEq + use<> {
        Visible {
            menu: self.menu.clone(),
            detail: self.detail.clone(),
            confirm: self.confirm.clone(),
            reveal: self.reveal.clone(),
            notice: self.notice.clone(),
            selected: self.m.selected.clone(),
            marks: self.m.marked.len(),
            command_all: self.command_all,
            process_all: self.process_all,
            layout_dirty: self.layout_key.is_none(),
            search_open: self.search_open,
            settings: self.m.settings,
        }
    }
}
