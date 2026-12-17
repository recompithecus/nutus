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
                        v.font = gpui::font(look.font_family(&cx.text_system().all_font_names()));
                        v.field.update(cx, |f, cx| f.restyle(&look, cx));
                        v.look = look;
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
        let (send, commands) = std::sync::mpsc::sync_channel::<(Instant, Request)>(1);
        self.send = Some(send);
        let (tx, rx) = async_channel::bounded(2);
        // Run and retry against the same identity cache. Never run pkexec on GPUI's thread.
        std::thread::spawn(move || {
            let mut source = denial_procs::ProcSource::new();
            loop {
                let deadline = Instant::now() + Duration::from_secs(1);
                let sample = source.sample();
                let at = sample.as_ref().ok().map(|s| s.at);
                if tx.send_blocking(Event::Read(sample)).is_err() {
                    break;
                }
                loop {
                    match commands.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    {
                        Ok((shown, req)) => {
                            // A request crossing a sample boundary cannot use a newer PID cache.
                            let result = if at != Some(shown) {
                                Err(denial_procs::ActionError::Gone)
                            } else {
                                match source.run(req.action.clone()) {
                                    Ok(Outcome::NeedsAuth) => {
                                        source.run_authorized(req.action.clone())
                                    }
                                    r => r,
                                }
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
                        match event {
                            Event::Read(Ok(s)) => v.receive(s),
                            Event::Read(Err(e)) => v.notice = Some(e.to_string()),
                            Event::Reply(_, Err(e)) => v.notice = Some(e.to_string()),
                            Event::Reply(_, Ok(Outcome::NeedsAuth)) => {
                                v.notice = Some("Authorization required".into())
                            }
                            Event::Reply(req, Ok(Outcome::Done)) => {
                                v.notice = None;
                                if matches!(
                                    req.action,
                                    Action::Close(_) | Action::Signal(_, Signal::Term)
                                ) {
                                    v.m.closing.insert(req.key, Instant::now());
                                }
                            }
                        }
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
    fn receive(&mut self, s: Sample) {
        self.m.update(s);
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
    }
}
enum Event {
    Read(Result<Sample, denial_procs::SourceError>),
    Reply(Request, Result<Outcome, denial_procs::ActionError>),
}
