//! What counts as read: a conversation that is open while the user can see
//! it. A window in the background, or behind the lock screen, still hears of
//! new messages; they stay unread in dmail, which other apps share, until the
//! user comes back to the conversation.

use gpui::{Context, Subscription, Window};

use super::{Messages, Screen, motion};

/// Whether the user can see the window.
#[derive(Clone, Copy, Default)]
pub(super) struct Seen {
    /// It has the keyboard: it is the window in front.
    pub(super) active: bool,
    /// The compositor shows it. Denial suspends a minimized window, and every
    /// window while the phone is locked.
    pub(super) visible: bool,
}

impl Seen {
    pub(super) fn of(window: &Window) -> Self {
        Self {
            active: window.is_window_active(),
            visible: window.visibility().is_visible(),
        }
    }

    pub(super) fn now(self) -> bool {
        self.active && self.visible
    }
}

impl Messages {
    /// Follows whether the window can be seen.
    pub(super) fn follow_seen(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 2] {
        [
            cx.observe_window_activation(window, |this, window, cx| {
                this.look_at(Seen::of(window), cx);
            }),
            cx.observe_window_visibility(window, |this, _, window, cx| {
                this.look_at(Seen::of(window), cx);
            }),
        ]
    }

    /// Takes whether the window can be seen; what came meanwhile in the open
    /// conversation is read once it can.
    pub(super) fn look_at(&mut self, seen: Seen, cx: &mut Context<Self>) {
        self.seen = seen;
        self.read_open(cx);
    }

    /// Marks the open conversation read, if it has unread messages and the
    /// user can see it.
    pub(super) fn read_open(&mut self, cx: &mut Context<Self>) {
        let Screen::Thread(peer) = &self.screen else {
            return;
        };
        let peer = peer.clone();
        let Some(index) = self.conversation(&peer) else {
            return;
        };
        let conversation = &mut self.conversations[index];
        if !self.seen.now() || conversation.unread == 0 {
            return;
        }
        let unread = std::mem::take(&mut conversation.unread);
        conversation.read_fade = Some((self.look.tween(motion::READ), unread));
        if !conversation.sample {
            self.mark_read(&peer, cx);
        }
        cx.notify();
    }
}
