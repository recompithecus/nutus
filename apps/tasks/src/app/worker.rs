use super::*;
impl Tasks {
    pub(super) fn start(&mut self, cx: &mut Cx) {
        self.monitor(cx);
        cx.spawn(async move |this, cx| {
            let Ok(mut watch) = denial_look::SettingsWatch::new() else {
                return;
            };
            while watch.changed().await.is_ok() {
                let look = Look::load();
                if this
                    .update(cx, |v, cx| {
                        let font = super::figures(ui::ui_font(&look, ui::Faces::Installed, cx));
                        let lists = [&v.list, &v.detail_list];
                        ui::remeasure((&v.look, &v.font), (&look, &font), lists);
                        v.font = font;
                        v.field.update(cx, |f, cx| f.restyle(&look, cx));
                        v.look = look;
                        // Read here, off the frame: the settings changed.
                        v.liquid = moves::liquid_animations();
                        v.compositor_scale = denial_look::app_zoom(denial_look::Surface::Layer)
                            / denial_look::APP_ZOOM;
                        v.layout_key = None;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn monitor(&mut self, cx: &mut Cx) {
        let (send, commands) = std::sync::mpsc::sync_channel::<Request>(1);
        self.send = Some(send);
        let (tx, rx) = async_channel::bounded(2);
        // Run and retry against the same identity cache. Never run pkexec on GPUI's thread.
        let interval = self.interval.clone();
        std::thread::spawn(move || {
            let mut source = denial_procs::ProcSource::new();
            loop {
                let deadline =
                    Instant::now() + Duration::from_millis(interval.load(Ordering::Relaxed).into());
                let sample = source.sample();

                if tx.send_blocking(Event::Read(sample)).is_err() {
                    break;
                }
                loop {
                    match commands.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    {
                        Ok(req) => {
                            // Both attempts carry the frozen target list from the dialog.
                            let result = match source.run(req.action.clone()) {
                                Ok(Outcome::NeedsAuth) => source.run_authorized(req.action.clone()),
                                other => other,
                            };
                            if tx.send_blocking(Event::Reply(req, result)).is_err() {
                                return;
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                        Err(_) => return,
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |v, cx| {
                        let before = v.notice.clone();
                        let changed = match event {
                            Event::Read(Ok(s)) => v.receive(s),
                            Event::Read(Err(e)) => {
                                v.notice = Some(Notice::error(e.to_string()));
                                false
                            }
                            Event::Reply(_, Err(e)) => {
                                v.notice = Some(Notice::error(e.to_string()));
                                false
                            }
                            Event::Reply(_, Ok(Outcome::NeedsAuth)) => {
                                v.notice = Some(Notice::error("Authorization required"));
                                false
                            }
                            Event::Reply(req, Ok(Outcome::Done)) => {
                                v.notice = None;
                                let closing = matches!(
                                    req.action,
                                    Action::Close(_) | Action::Signal(_, Signal::Term)
                                );
                                if closing {
                                    v.m.closing.insert(req.key, Instant::now());
                                }
                                closing
                            }
                        };
                        if changed || before != v.notice {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    /// Takes a sample into the model, and says what moves with it: the row
    /// of an app that has gone fades and closes up, and rows a new order
    /// moved start from where they were.
    pub(super) fn take(&mut self, s: Sample) {
        let ghosts = self.leavers(&s);
        let old = std::mem::take(&mut self.m.rows);
        self.m.update(s);
        self.moves.ghosts.extend(ghosts);
        self.prune_leaving();
        self.fills.borrow_mut().prune();
        self.rebuilt(old, true);
    }
    fn receive(&mut self, s: Sample) -> bool {
        // Ignore the timestamp itself. Even a constant value extends a spark
        // until the full history has settled.
        let length = self.m.settings.history();
        let history_changed = |h: &std::collections::VecDeque<f32>| {
            h.len() != length || h.iter().any(|x| Some(x) != h.back())
        };
        let changed = self.m.sample.as_ref().is_none_or(|old| {
            old.system != s.system
                || old.groups != s.groups
                || ((self.filtering() || self.detail.is_some() || self.m.tab == Tab::Processes)
                    && old.procs != s.procs)
                || old.procs.len() != s.procs.len()
                || old.denial != s.denial
        }) || self.m.closing.keys().any(|key| {
            self.m.force_due(key, s.at) != self.m.force_due(key, self.m.sample.as_ref().unwrap().at)
        }) || ((self.graphs()
            || self.p.inline
            || (self.p.meters && self.m.tab == Tab::Apps && !self.filtering()))
            && (history_changed(&self.m.cpu)
                || history_changed(&self.m.mem)
                || history_changed(&self.m.gpu)))
            || self
                .detail
                .as_ref()
                .and_then(|k| self.m.history.get(k))
                .is_some_and(history_changed);
        let previous = (!changed).then(|| self.m.targets.clone());
        self.take(s);
        if self
            .detail
            .as_ref()
            .is_some_and(|k| !self.m.lines.contains_key(k))
        {
            self.detail = None;
            self.menu = None;
        }
        if self
            .confirm
            .as_ref()
            .is_some_and(|r| !self.m.lines.contains_key(&r.key))
        {
            self.confirm = None;
        }
        changed || previous.as_ref() != Some(&self.m.targets)
    }
}
enum Event {
    Read(Result<Sample, denial_procs::SourceError>),
    Reply(Request, Result<Outcome, denial_procs::ActionError>),
}
