//! Picture tiles, only where pictures are the content: square cells that
//! touch, the picture drawn the highlight's distance in, so two always
//! leave twice it between them. No text, no frame. A mark over a picture
//! stands on a disc the theme gives (the ground in Denial's own): the
//! check while picked, the play glyph on a video. Until its picture is decoded a tile shows the type's glyph on
//! the first tier. Pictures come from `thumbs`, a few at a time, off the
//! main thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use denial_look_gpui::Icon;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ObjectFit, RenderImage, Stateful, div, img, prelude::*,
    px,
};

use super::FileChooser;
use super::fs::{FileType, Kind};
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::layout;
use super::plan::Plan;
use super::thumbs;

/// How many pictures one background step decodes before the view hears.
const STEP: usize = 4;

/// A picture's thumbnail, as far as it has come.
#[derive(Clone)]
pub enum Picture {
    Loading,
    Ready(Arc<RenderImage>),
    /// There is none to be had: the glyph stays.
    None,
}

#[derive(Default)]
pub struct Pictures {
    pub by_path: HashMap<PathBuf, Picture>,
}

impl FileChooser {
    /// Asks for the thumbnails of the pictures the folder shows, in its
    /// order, that are not known yet. A request before it that had not
    /// finished is dropped, and what it left is asked again here.
    pub(super) fn want_pictures(&mut self, cx: &mut Context<Self>) {
        let Some(cache) = thumbs::cache_home() else {
            return;
        };
        self.pictures
            .by_path
            .retain(|_, picture| !matches!(picture, Picture::Loading));
        let wanted: Vec<(PathBuf, bool)> = self
            .shown
            .iter()
            .filter(|entry| layout::is_picture(entry))
            .filter(|entry| !self.pictures.by_path.contains_key(&entry.path))
            .map(|entry| {
                let decode = entry.kind == Kind::File(FileType::Image);
                (entry.path.clone(), decode)
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        for (path, _) in &wanted {
            self.pictures.by_path.insert(path.clone(), Picture::Loading);
        }
        self.thumbing = Some(cx.spawn(async move |this, cx| {
            for step in wanted.chunks(STEP) {
                let step = step.to_vec();
                let cache = cache.clone();
                let made = cx
                    .background_spawn(async move {
                        step.into_iter()
                            .map(|(path, decode)| {
                                let made = thumbs::thumbnail(&cache, &path, decode);
                                (path, made)
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                let shown = this.update(cx, |this, cx| {
                    for (path, made) in made {
                        let picture = made.map_or(Picture::None, Picture::Ready);
                        this.pictures.by_path.insert(path, picture);
                    }
                    cx.notify();
                });
                if shown.is_err() {
                    break;
                }
            }
        }));
    }

    pub(super) fn picture(&self, path: &PathBuf) -> Option<Arc<RenderImage>> {
        match self.pictures.by_path.get(path) {
            Some(Picture::Ready(image)) => Some(image.clone()),
            _ => None,
        }
    }

    /// A mark on its disc, over a picture.
    fn disc(&self, mark: Mark) -> Div {
        let kit = &self.kit;
        let (side, disc, ink) = kit.picture_mark();
        div()
            .absolute()
            .size(px(side))
            .rounded_full()
            .bg(disc)
            .flex()
            .items_center()
            .justify_center()
            .child(mark.draw(px(kit.glyph() * 0.72), ink))
    }

    fn tile(&self, ix: usize, cell: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let kit = &self.kit;
        let Some(entry) = self.shown.get(ix) else {
            return div().id(("tile", ix));
        };
        let inset = kit.highlight_inset();
        let radius = px(kit.nested_radius());
        let side = (cell - 2.0 * inset).max(0.0);
        let picked = self.picked.contains(&entry.path);
        let video = entry.kind == Kind::File(FileType::Video);
        let picture = match self.picture(&entry.path) {
            // The square middle of the picture: Cover, clipped to the cell.
            Some(image) => div()
                .size(px(side))
                .rounded(radius)
                .overflow_hidden()
                .child(img(image).size_full().object_fit(ObjectFit::Cover))
                .into_any_element(),
            None => div()
                .size(px(side))
                .rounded(radius)
                .bg(kit.tier1())
                .flex()
                .items_center()
                .justify_center()
                .child(super::rows::mark(entry.kind).draw(px(kit.glyph()), kit.ink2()))
                .into_any_element(),
        };
        let (hover, veil) = (kit.hover(), kit.veil());
        let pointer = !kit.touch();
        let at = inset + kit.highlight_inset();
        div()
            .id(("tile", ix))
            .relative()
            .group(ROW)
            .size(px(cell))
            .p(px(inset))
            .cursor_pointer()
            .child(picture)
            .child(
                div()
                    .id("press")
                    .absolute()
                    .top(px(inset))
                    .left(px(inset))
                    .size(px(side))
                    .rounded(radius)
                    .when(pointer, |press| {
                        press.group_hover(ROW, move |s| s.bg(hover))
                    })
                    .group_active(ROW, move |s| s.bg(veil)),
            )
            .when(video, |tile| {
                tile.child(
                    self.disc(Mark::Glyph(Glyph::Play))
                        .left(px(at))
                        .bottom(px(at)),
                )
            })
            .when(picked, |tile| {
                tile.child(self.disc(Mark::Icon(Icon::Read)).top(px(at)).right(px(at)))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.tap(ix, event.click_count() > 1, cx)
            }))
    }

    /// One row of tiles, `plan.tile_columns` cells sharing the width.
    pub(super) fn tile_row(
        &self,
        row: &[usize],
        first: bool,
        plan: &Plan,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cell = plan.tile;
        let tiles: Vec<_> = row.iter().map(|ix| self.tile(*ix, cell, cx)).collect();
        div()
            .when(first, |row| row.pt(px(self.kit.page_top())))
            .px(px(plan.edge))
            .flex()
            .children(tiles)
            .into_any_element()
    }
}
