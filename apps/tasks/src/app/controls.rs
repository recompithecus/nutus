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
        // A detail that opens comes in; one that replaces another is there.
        let fresh = self.detail.is_none();
        self.detail = Some(k);
        self.menu = None;
        self.command_all = false;
        self.process_all = false;
        let (look, still) = (&self.look, self.still());
        self.sheet.update(cx, |layer, _| {
            if fresh || layer.motion.leaving() {
                layer.motion.open(look, still);
            }
        });
        self.detail_list.reset(0);
        cx.notify();
    }
    /// Sends the detail away: it slides out, then it is closed.
    pub(super) fn close_detail(&mut self, cx: &mut Cx) {
        if self.detail.is_none() {
            return;
        }
        if self.look.reduced_motion() || self.still() {
            self.detail = None;
            return cx.notify();
        }
        let look = &self.look;
        self.sheet.update(cx, |layer, cx| {
            layer.motion.close(look, Instant::now());
            cx.notify();
        });
    }
    /// A window for a capture that holds still: every move is at its end.
    pub(super) fn still(&self) -> bool {
        self.preview.as_ref().is_some_and(|p| !p.plays())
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
        // What shows now leaves as the other screen comes. A strip or a
        // tiny window has no screens to move.
        let moves = self.m.tab != tab
            && self.p.shape == Shape::Full
            && self.m.sample.is_some()
            && !self.look.reduced_motion()
            && !self.still();
        let leaving = moves.then(|| self.screen());
        self.m.scope = None;
        self.menu = None;
        self.detail = None;
        self.m.tab = tab;
        if !self.columns().contains(&self.m.sort) {
            self.m.sort = Col::Cpu;
        }
        self.clear(w, cx);
        if let Some(leaving) = leaving {
            self.moves.turn = Some(moves::Turn::new(&self.look, tab, self.p.wide, leaving));
        }
    }
    pub(super) fn columns(&self) -> [Col; 6] {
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
            // A playing scene shows what a close looks like; a still says
            // that it does nothing.
            if self.still() {
                self.notice = Some(Notice::info("Preview only"));
            } else {
                self.m.closing.insert(r.key, Instant::now());
            }
            return;
        };
        if !self
            .m
            .lines
            .get(&r.key)
            .is_some_and(|l| l.pid == r.pid && l.name == r.name && l.user == r.user)
        {
            self.notice = Some(Notice::error("The process changed. Check it again."));
            return;
        }
        if tx.try_send(r).is_err() {
            self.notice = Some(Notice::info("Another action is still running"));
        }
    }
    pub(super) fn adjust(&mut self, k: &Key, delta: i32) {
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
        {
            return;
        }
        if self.detail.is_some() {
            return self.close_detail(cx);
        }
        if self.notice.take().is_some() {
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
            .position(|r| matches!(r, Row::Task(k, ..) if k == target))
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
            // The tree is the Processes view's: its key does nothing elsewhere.
            "t" | "f5" if self.m.tab == Tab::Processes && !self.filtering() => self.tree(cx),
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
}

// Cheap input comparison, not a clone of the sample or rows. Data changes
// notify through the worker; sorting, switching and searching via refresh().
#[derive(PartialEq)]
struct Visible {
    menu: Option<Menu>,
    detail: Option<Key>,
    confirm: Option<Request>,
    reveal: Option<Key>,
    notice: Option<Notice>,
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
