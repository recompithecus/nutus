//! Clip as the editor's app: what it keeps beside the editor (the
//! recording, the playhead, playback, a save under way) and the editor's
//! hooks, each handed to the module that owns its area.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use denial_markup_kit::apps::App;
use denial_markup_kit::doc::Mark;
use denial_markup_kit::geom::Rect;
use denial_markup_kit::plan::{Item, K, Placed, Plan};
use denial_markup_kit::ui::Host;
use denial_markup_kit::ui::host::Shows;
use denial_markup_kit::ui::icons::Glyph;
use gpui::{AnyElement, Context, Keystroke, RenderImage, Task};
use image::RgbaImage;

use super::output::{Saving, ShareKind};
use super::playback::Playing;
use super::track::Drag;
use crate::media::probe::Info;
use crate::model::{Extra, shows_at};
use crate::plan::State;

pub type Editor = denial_markup_kit::ui::Editor<Clip>;

/// Clip's side of the editor.
#[derive(Default)]
pub struct Clip {
    pub info: Option<Arc<Info>>,
    /// Seconds from the recording's start.
    pub playhead: f64,
    /// The one bar shows Play and the track.
    pub timeline_open: bool,
    pub playing: Option<Playing>,
    /// A press on the track that is still down.
    pub drag: Option<Drag>,
    /// The picture last shown while playing or scrubbing: it stands in
    /// until the tiles of the frame the playhead rests on are drawn.
    pub backdrop: Option<Arc<RenderImage>>,
    /// The canvas shows the backdrop alone: the rest frame is on its way.
    pub hold: bool,
    /// The frame the tiles show.
    pub rested: usize,
    /// Counts rest requests: only the latest one's frame is taken.
    pub rest_turn: u64,
    pub rest: Option<Task<()>>,
    /// A scrub's picture is being made; the frame wanted after it.
    pub preview_busy: bool,
    pub preview_next: Option<usize>,
    pub share_kind: ShareKind,
    pub saving: Option<Saving>,
}

impl Clip {
    /// The recording, once it is open.
    pub fn info(&self) -> Option<&Arc<Info>> {
        self.info.as_ref()
    }
}

/// What the edit holds beside the marks.
pub fn extra(editor: &Editor) -> Extra {
    Extra::of(&editor.doc)
}

/// The kept span of the recording.
pub fn kept(editor: &Editor) -> [f64; 2] {
    let length = editor.host.info().map_or(0.0, |info| info.length);
    extra(editor).kept(length)
}

/// Without `--scale`, the recording's pixels per lp are a guess from its
/// size: a phone's or a desk's HiDPI output is 1000 px or more on its
/// shorter side at scale 2.
pub fn guessed_scale(width: u32, height: u32) -> f32 {
    if width.min(height) >= 1000 { 2.0 } else { 1.0 }
}

impl Host for Clip {
    const NAME: &'static str = "Clip";
    const STATE: &'static str = "denial-clip";
    const DESKTOP_ID: &'static str = "org.denialwm.Clip.desktop";
    const DRAFT_BACK: &'static str = "Your edits are back";
    const DISCARD: [&'static str; 2] = ["Discard your edits?", "The recording stays as it was."];
    type Opened = Info;

    fn plan(&self, w: f32, h: f32, editing_text: bool, k: &K) -> Plan {
        crate::plan::plan(w, h, State { editing_text, timeline_open: self.timeline_open }, k).plan
    }

    fn decode(path: &Path) -> Result<(RgbaImage, Info), String> {
        let info = crate::media::probe::probe(path)?;
        let first = crate::media::decode::frame(path, &info, 0, (info.width, info.height))?;
        Ok((first, info))
    }

    fn opened(editor: &mut Editor, info: Info, cx: &mut Context<Editor>) {
        if editor.args.scale.is_none() {
            editor.args.scale = Some(guessed_scale(info.width, info.height));
            if let Some(base) = editor.base.clone() {
                editor.set_base(base, cx);
            }
        }
        editor.host.info = Some(Arc::new(info));
        // A draft may bring a trim: the editor opens at its first frame.
        editor.host.playhead = kept(editor)[0];
        super::playback::rest(editor, cx);
        #[cfg(debug_assertions)]
        super::scenes::apply(editor, cx);
    }

    fn copy(editor: &mut Editor, cx: &mut Context<Editor>) {
        super::output::copy(editor, cx);
    }

    fn save(editor: &mut Editor, cx: &mut Context<Editor>) {
        super::output::save(editor, cx);
    }

    fn done(editor: &mut Editor, cx: &mut Context<Editor>) {
        super::output::done(editor, cx);
    }

    fn share_to(editor: &mut Editor, app: App, cx: &mut Context<Editor>) {
        super::output::share_to(editor, app, cx);
    }

    fn dirty(editor: &Editor) -> bool {
        editor.doc.dirty() || extra(editor).dirty()
    }

    fn share_mimes(editor: &Editor) -> &'static [&'static str] {
        editor.host.share_kind.mimes()
    }

    fn share_body(editor: &Editor, cx: &mut Context<Editor>) -> Option<AnyElement> {
        Some(super::sheets::share_body(editor, cx))
    }

    fn sheet_body(editor: &Editor, _: u8, cx: &mut Context<Editor>) -> Option<AnyElement> {
        Some(super::sheets::saving_body(editor, cx))
    }

    fn sheet_holds(editor: &Editor, _: u8) -> bool {
        editor.host.saving.is_some()
    }

    fn sheet_back(editor: &mut Editor, _: u8, _: &mut Context<Editor>) -> bool {
        super::output::cancel(editor);
        true
    }

    fn item(editor: &Editor, placed: &Placed, r: Rect, _: Instant, cx: &mut Context<Editor>) -> Option<AnyElement> {
        match placed.item {
            Item::Track => Some(super::track::element(editor, r, cx)),
            Item::Time => Some(super::track::readout(editor, r)),
            _ => None,
        }
    }

    fn item_look(editor: &Editor, item: Item) -> Option<(Glyph, bool, bool)> {
        let host = &editor.host;
        match item {
            Item::Sound => {
                let has = host.info().is_some_and(|info| info.sound);
                Some((if extra(editor).sound || !has { Glyph::Sound } else { Glyph::SoundOff }, false, has))
            }
            Item::Play => Some((if host.playing.is_some() { Glyph::Pause } else { Glyph::Play }, false, true)),
            Item::TimeToggle => Some((Glyph::Timeline, host.timeline_open, true)),
            _ => None,
        }
    }

    fn item_name(editor: &Editor, item: Item) -> Option<(&'static str, Option<&'static str>)> {
        match item {
            Item::Sound => Some((if extra(editor).sound { "Sound on" } else { "Sound off" }, Some("S"))),
            Item::Play => Some((if editor.host.playing.is_some() { "Pause" } else { "Play" }, Some("Space"))),
            Item::TimeToggle => Some(("Timeline", None)),
            _ => None,
        }
    }

    fn act(editor: &mut Editor, item: Item, cx: &mut Context<Editor>) -> bool {
        match item {
            Item::Sound => super::playback::toggle_sound(editor, cx),
            Item::Play => super::playback::toggle(editor, cx),
            Item::TimeToggle | Item::Timeline => {
                editor.host.timeline_open = !editor.host.timeline_open;
                editor.replan();
            }
            Item::Track | Item::Time => {}
            // Any other control: the picture stops first, as a mark is
            // drawn on one frame.
            _ => {
                super::playback::pause(editor, cx);
                return false;
            }
        }
        true
    }

    fn key(editor: &mut Editor, key: &Keystroke, cx: &mut Context<Editor>) -> bool {
        super::playback::key(editor, key, cx)
    }

    fn press(editor: &mut Editor, cx: &mut Context<Editor>) -> bool {
        // A touch on the playing picture pauses.
        if editor.host.playing.is_some() {
            super::playback::pause(editor, cx);
            return true;
        }
        false
    }

    fn shown(editor: &Editor, mark: &Mark) -> bool {
        shows_at(extra(editor).span(mark.id), editor.host.playhead)
    }

    fn moving(editor: &Editor) -> bool {
        let host = &editor.host;
        host.playing.is_some() || host.hold || host.drag.as_ref().is_some_and(Drag::moves_picture)
    }

    fn backdrop(editor: &Editor) -> Option<Arc<RenderImage>> {
        editor.host.backdrop.clone()
    }

    fn shows(editor: &Editor) -> Option<Shows> {
        let id = editor.sel?;
        Some(if extra(editor).span(id).is_some() { Shows::Part } else { Shows::Whole })
    }

    fn pick_shows(editor: &mut Editor, index: usize, cx: &mut Context<Editor>) {
        super::track::pick_shows(editor, index, cx);
    }

    fn changed(editor: &mut Editor, cx: &mut Context<Editor>) {
        // Undo may bring back another trim: the playhead stays inside it.
        let [a, b] = kept(editor);
        let playhead = editor.host.playhead.clamp(a, b);
        if playhead != editor.host.playhead {
            editor.host.playhead = playhead;
            super::playback::rest(editor, cx);
        }
    }

    fn overlay(editor: &Editor, _: Instant, _: &mut Context<Editor>) -> Vec<AnyElement> {
        super::track::chip(editor).into_iter().collect()
    }

    fn animating(editor: &Editor, _: Instant) -> bool {
        editor.host.playing.is_some() || editor.host.saving.is_some()
    }

    fn tick(editor: &mut Editor, now: Instant, cx: &mut Context<Editor>) {
        super::playback::tick(editor, now, cx);
        super::output::tick(editor, now, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_with_no_scale_given_is_taken_as_hidpi_from_1000_px() {
        assert_eq!(guessed_scale(1216, 2688), 2.0);
        assert_eq!(guessed_scale(1080, 2388), 2.0);
        assert_eq!(guessed_scale(1920, 1200), 2.0);
        assert_eq!(guessed_scale(608, 1344), 1.0);
        assert_eq!(guessed_scale(1280, 720), 1.0);
    }
}
