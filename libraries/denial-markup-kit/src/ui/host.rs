//! The app an editor works for. The editor is the same for a screenshot
//! and a recording; what differs is the app's: its layout, how its file
//! opens, what Copy, Save, Done and Share write, and for a recording the
//! timeline and what shows when. Every hook but the first few has the
//! screenshot's answer as its default.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use gpui::{AnyElement, Context, Keystroke, RenderImage};
use image::RgbaImage;

use super::editor::Editor;
use super::icons::Glyph;
use crate::apps::App;
use crate::doc::Mark;
use crate::geom::Rect;
use crate::plan::{Item, K, Placed, Plan};

/// When a selected mark shows, as the options say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// The whole clip.
    Whole,
    /// A part of it.
    Part,
}

/// A row of the Shows popover.
pub const SHOWS_ROWS: [(&str, Glyph); 3] = [("Whole clip", Glyph::ShowsWhole), ("From here", Glyph::ShowsFrom), ("Until here", Glyph::ShowsUntil)];

pub trait Host: Sized + 'static {
    /// The app's name: the editor's key context.
    const NAME: &'static str;
    /// The folder under the XDG state home that keeps drafts and the last
    /// app shared to: `denial-markup`.
    const STATE: &'static str;
    /// The app's own `.desktop` ID, left out of its Share list.
    const DESKTOP_ID: &'static str;
    /// The chip when a draft came back.
    const DRAFT_BACK: &'static str = "Your marks are back";
    /// The Discard sheet's title and its line.
    const DISCARD: [&'static str; 2] = ["Discard your marks?", "The screenshot stays as it was."];
    /// What opening the file brings beside its picture.
    type Opened: Send + 'static;

    /// The Redact tool offers "Find private info" (auto-redact): a still
    /// picture's app does; a recording's does not, one frame says little
    /// about the rest.
    const FIND_PRIVATE: bool = false;

    /// The layout for a `w` × `h` u container.
    fn plan(&self, w: f32, h: f32, editing_text: bool, k: &K) -> Plan;

    /// Reads the file's picture, off the main thread.
    fn decode(path: &Path) -> Result<(RgbaImage, Self::Opened), String>;

    /// The picture is in place, and a draft's edits if there were any.
    fn opened(_editor: &mut Editor<Self>, _opened: Self::Opened, _cx: &mut Context<Editor<Self>>) {}

    /// Copy: the edited picture to the clipboard.
    fn copy(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// Ctrl+S: saves and stays open.
    fn save(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// ✓: saves and closes.
    fn done(editor: &mut Editor<Self>, cx: &mut Context<Editor<Self>>);

    /// Share's app row: saves and starts `app` on the file.
    fn share_to(editor: &mut Editor<Self>, app: App, cx: &mut Context<Editor<Self>>);

    /// Anything to save or to keep as a draft.
    fn dirty(editor: &Editor<Self>) -> bool {
        editor.changed_from_file()
    }

    /// The MIME types an app must open to be offered in Share.
    fn share_mimes(_editor: &Editor<Self>) -> &'static [&'static str] {
        &["image/png", "image/*"]
    }

    /// The Share sheet's body, when the app has its own.
    fn share_body(_editor: &Editor<Self>, _cx: &mut Context<Editor<Self>>) -> Option<AnyElement> {
        None
    }

    /// The body of one of the app's own sheets, `Sheet::App(kind)`.
    fn sheet_body(_editor: &Editor<Self>, _kind: u8, _cx: &mut Context<Editor<Self>>) -> Option<AnyElement> {
        None
    }

    /// A sheet that Back and a tap beside it leave open: a save running.
    fn sheet_holds(_editor: &Editor<Self>, _kind: u8) -> bool {
        false
    }

    /// Back with one of the app's sheets up; true when the app took it.
    fn sheet_back(_editor: &mut Editor<Self>, _kind: u8, _cx: &mut Context<Editor<Self>>) -> bool {
        false
    }

    /// A chrome item the app draws itself, in the cell `r` (window u).
    fn item(_editor: &Editor<Self>, _placed: &Placed, _r: Rect, _now: Instant, _cx: &mut Context<Editor<Self>>) -> Option<AnyElement> {
        None
    }

    /// An item's icon, lit state and whether it can be used, where they
    /// are the app's to say.
    fn item_look(_editor: &Editor<Self>, _item: Item) -> Option<(Glyph, bool, bool)> {
        None
    }

    /// An item's name where it is the app's to say.
    fn item_name(_editor: &Editor<Self>, _item: Item) -> Option<(&'static str, Option<&'static str>)> {
        None
    }

    /// A chrome item tapped; true when the app acted on it.
    fn act(_editor: &mut Editor<Self>, _item: Item, _cx: &mut Context<Editor<Self>>) -> bool {
        false
    }

    /// A key pressed; true when it was the app's.
    fn key(_editor: &mut Editor<Self>, _key: &Keystroke, _cx: &mut Context<Editor<Self>>) -> bool {
        false
    }

    /// A press on the canvas; true when the app took it, as a touch on a
    /// playing recording pauses.
    fn press(_editor: &mut Editor<Self>, _cx: &mut Context<Editor<Self>>) -> bool {
        false
    }

    /// Does `mark` show now? A recording's mark may show for a part of it.
    fn shown(_editor: &Editor<Self>, _mark: &Mark) -> bool {
        true
    }

    /// The picture is moving (a recording plays or is scrubbed): the
    /// canvas shows `backdrop` alone, without tiles or marks of its own.
    fn moving(_editor: &Editor<Self>) -> bool {
        false
    }

    /// A picture under the tiles, over the whole image: the last frame
    /// shown, until the tiles of a new one are drawn.
    fn backdrop(_editor: &Editor<Self>) -> Option<Arc<RenderImage>> {
        None
    }

    /// When the selected mark shows, where the app has that.
    fn shows(_editor: &Editor<Self>) -> Option<Shows> {
        None
    }

    /// A row of the Shows popover picked: `SHOWS_ROWS[index]`.
    fn pick_shows(_editor: &mut Editor<Self>, _index: usize, _cx: &mut Context<Editor<Self>>) {}

    /// The document changed by undo or redo, or a mark was added or removed.
    fn changed(_editor: &mut Editor<Self>, _cx: &mut Context<Editor<Self>>) {}

    /// Layers of the app's own over the canvas and the chrome.
    fn overlay(_editor: &Editor<Self>, _now: Instant, _cx: &mut Context<Editor<Self>>) -> Vec<AnyElement> {
        Vec::new()
    }

    /// Something of the app's moves: the next frame is wanted.
    fn animating(_editor: &Editor<Self>, _now: Instant) -> bool {
        false
    }

    /// Before each frame: the app brings its own state up to now.
    fn tick(_editor: &mut Editor<Self>, _now: Instant, _cx: &mut Context<Editor<Self>>) {}
}

/// Reads a screenshot: any PNG or JPEG.
pub fn decode_image(path: &Path) -> Result<RgbaImage, String> {
    image::ImageReader::open(path)
        .map_err(|error| error.to_string())?
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .decode()
        .map(|image| image.to_rgba8())
        .map_err(|error| error.to_string())
}
