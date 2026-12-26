//! What goes out: a text from the composer, and one that did not go, again.

use denial_look::words::tr;
use gpui::Context;

use super::{Messages, Screen};
use crate::conversations;

impl Messages {
    pub(super) fn send(&mut self, cx: &mut Context<Self>) {
        let Screen::Thread(peer) = self.screen.clone() else {
            return;
        };
        let text = self.composer.read(cx).text().trim().to_owned();
        if text.is_empty()
            || self.cannot_send_to(&peer).is_some()
            || !conversations::replyable(&peer)
        {
            return;
        }
        if self.is_sample(&peer) {
            self.composer.update(cx, |composer, cx| composer.clear(cx));
            self.drafts.set(&peer, "");
            self.thread_list.scroll_to_end();
            return self.add_sample_message(&peer, text);
        }
        let Some(dmail) = self.dmail() else {
            return;
        };
        self.composer.update(cx, |composer, cx| composer.clear(cx));
        self.drafts.set(&peer, "");
        self.thread_list.scroll_to_end();
        cx.spawn(async move |this, cx| {
            let sent = dmail.send(&peer, &text).await;
            let _ = this.update(cx, |view, cx| match sent {
                // MessageChanged settles its state.
                Ok(_) => view.refresh(&peer, cx),
                Err(error) => view.unsent(&peer, text, error, cx),
            });
        })
        .detach();
    }

    /// dmail refused a message: it goes back into the composer, unless
    /// something new was typed there.
    fn unsent(&mut self, peer: &str, text: String, error: zbus::Error, cx: &mut Context<Self>) {
        eprintln!("phone: sending: {error}");
        let open = matches!(&self.screen, Screen::Thread(open) if open == peer);
        if open && self.composer.read(cx).text().is_empty() {
            self.composer
                .update(cx, |composer, cx| composer.set_text(text, cx));
        }
        self.note(tr("Not sent"), cx);
    }

    /// Sends a failed or undelivered message again, as a new one in place of
    /// it.
    pub(super) fn retry(&mut self, id: u64, cx: &mut Context<Self>) {
        let Screen::Thread(peer) = self.screen.clone() else {
            return;
        };
        if let Some((_, reason)) = self.cannot_send_to(&peer) {
            return self.note(reason, cx);
        }
        let Some(text) = self.message_text(id) else {
            return;
        };
        if self.is_sample(&peer) {
            self.forget(id);
            return self.add_sample_message(&peer, text);
        }
        let Some(dmail) = self.dmail() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let sent = match dmail.send(&peer, &text).await {
                Ok(_) => dmail.delete(id).await,
                Err(error) => Err(error),
            };
            let _ = this.update(cx, |view, cx| {
                match sent {
                    Ok(()) => view.forget(id),
                    Err(error) => {
                        eprintln!("phone: sending again: {error}");
                        view.note(tr("Not sent"), cx);
                    }
                }
                view.refresh(&peer, cx);
            });
        })
        .detach();
    }
}
