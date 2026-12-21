//! The app an editor works for. The editor is the same for a screenshot
//! and a recording; what differs is the app's: its layout, and what Copy,
//! Save, Done and Share write.

use gpui::Context;

use super::editor::Editor;
use crate::apps::App;
use crate::plan::{K, Plan};

pub trait Host: Sized + 'static {
    /// The app's name: the editor's key context.
    const NAME: &'static str;

    /// The Redact tool offers "Find private info" (auto-redact): a still
    /// picture's app does; a recording's does not, one frame says little
    /// about the rest.
    const FIND_PRIVATE: bool = false;

    /// The layout for a `w` × `h` u container.
    fn plan(w: f32, h: f32, editing_text: bool, k: &K) -> Plan;

    /// Copy: the edited picture to the clipboard.
    fn copy(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// Ctrl+S: saves and stays open.
    fn save(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// ✓: saves and closes.
    fn done(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// Share's app row: saves and starts `app` on the file.
    fn share_to(editor: &mut Editor<Self>, app: App, cx: &mut Context<Editor<Self>>);
}
