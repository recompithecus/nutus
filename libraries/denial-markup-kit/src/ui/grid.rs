//! An editor opened with no file: its recent files, a grid by day as
//! Camera's All photos, newest first, with an empty state. A tap opens one.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use denial_look::mobile::{GESTURE_INSET, content_edge, group_height};
use denial_look::{Look, MIN_RADIUS, gutter};
use denial_look_gpui::{
    Icon, backing, glass_group, icon, island, keep_count, list_state, pressed_fill, solid,
};
use gpui::{
    AnyElement, AppContext, Context, EventEmitter, FontWeight, IntoElement, ListState, ObjectFit, Render, RenderImage, Window, div, img, list,
    prelude::*, px, relative,
};
use image::Frame;

use super::keys::Back;
use crate::recent::{self as shots, Row};

const TILE_GAP: f32 = 1.5;
const TILES_A_ROW: usize = 3;
/// Thumbnails are decoded about twice the size they are drawn.
const THUMBNAIL: u32 = 256;

/// A tile's picture and the word on it.
pub type Thumbnail = (image::RgbaImage, Option<String>);

/// What a grid shows: whose files, and the words for them.
#[derive(Clone, Copy)]
pub struct Source {
    /// The app's key context.
    pub context: &'static str,
    pub title: &'static str,
    /// "1 screenshot", and the noun for more.
    pub one: &'static str,
    pub many: &'static str,
    pub empty: &'static str,
    pub dir: fn() -> Option<PathBuf>,
    pub wanted: fn(&std::path::Path) -> bool,
    /// A file's picture, about `side` px on its longer side, straight
    /// RGBA, and a word to show on it, as a recording's length.
    pub thumbnail: fn(&std::path::Path, u32) -> Option<Thumbnail>,
}

/// What the grid asks of the app.
pub enum Pick {
    Open(PathBuf),
    Close,
}

impl EventEmitter<Pick> for Shots {}

pub struct Shots {
    source: Source,
    look: Look,
    font: gpui::Font,
    focus: gpui::FocusHandle,
    pub status_top: f32,
    shots: Vec<PathBuf>,
    rows: Vec<Row>,
    loaded: bool,
    list: ListState,
    thumbnails: HashMap<PathBuf, (Arc<RenderImage>, Option<String>)>,
    asked: HashSet<PathBuf>,
    _look: gpui::Task<()>,
}

impl Shots {
    pub fn new(source: Source, cx: &mut Context<Self>) -> Self {
        let look = Look::load();
        let font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
        let scan = cx.background_spawn(async move {
            let found = (source.dir)().map(|dir| shots::scan_for(&dir, source.wanted)).unwrap_or_default();
            let now = SystemTime::now();
            let (today, yesterday) = (shots::local_date(now), shots::local_date(now - Duration::from_secs(86_400)));
            let labels: Vec<String> = found.iter().map(|(_, at)| shots::day_label(shots::local_date(*at), today, yesterday)).collect();
            (found.into_iter().map(|(path, _)| path).collect::<Vec<_>>(), shots::rows(&labels, TILES_A_ROW))
        });
        cx.spawn(async move |this, cx| {
            let (found, rows) = scan.await;
            let _ = this.update(cx, |grid, cx| {
                grid.shots = found;
                grid.rows = rows;
                grid.loaded = true;
                keep_count(&grid.list, grid.rows.len());
                cx.notify();
            });
        })
        .detach();
        Self {
            source,
            look,
            font,
            focus: cx.focus_handle(),
            status_top: 0.0,
            shots: Vec::new(),
            rows: Vec::new(),
            loaded: false,
            list: list_state(0),
            thumbnails: HashMap::new(),
            asked: HashSet::new(),
            _look: super::follow::follow_look(cx, Self::take_look),
        }
    }

    fn take_look(&mut self, look: Look, cx: &mut Context<Self>) {
        let font = denial_look_gpui::ui_font(&look, denial_look_gpui::Faces::Installed, cx);
        denial_look_gpui::remeasure((&self.look, &self.font), (&look, &font), [&self.list]);
        self.font = font;
        self.look = look;
        cx.notify();
    }

    pub fn focus_handle(&self) -> gpui::FocusHandle {
        self.focus.clone()
    }

    fn ask_thumbnail(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.asked.insert(path.clone()) {
            return;
        }
        let file = path.clone();
        let thumbnail = self.source.thumbnail;
        let decode = cx.background_spawn(async move {
            let (image, word) = thumbnail(&file, THUMBNAIL)?;
            let bgra = image::RgbaImage::from_fn(image.width(), image.height(), |x, y| {
                let [r, g, b, a] = image.get_pixel(x, y).0;
                image::Rgba([b, g, r, a])
            });
            Some((Arc::new(RenderImage::new([Frame::new(bgra)])), word))
        });
        cx.spawn(async move |this, cx| {
            if let Some(thumbnail) = decode.await {
                let _ = this.update(cx, |grid, cx| {
                    grid.thumbnails.insert(path, thumbnail);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Row `ix`, its thumbnails asked for as it comes near the screen.
    fn row(&mut self, ix: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(ix).cloned() else {
            return div().into_any_element();
        };
        let last = ix + 1 == self.rows.len();
        let top = if ix == 0 { self.status_top + gutter() + group_height() } else { 0.0 };
        let item = div().px(px(content_edge())).pt(px(top)).when(last, |item| item.pb(px(GESTURE_INSET + gutter())));
        let tiles = match row {
            Row::Day(label) => {
                return item
                    .pt(px(top + 16.))
                    .pb(px(8. + TILE_GAP))
                    .child(div().px(px(4.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(label))
                    .into_any_element();
            }
            Row::Tiles(tiles) => tiles,
        };
        for index in tiles.clone() {
            self.ask_thumbnail(self.shots[index].clone(), cx);
        }
        let width = f32::from(window.viewport_size().width) - 2.0 * content_edge();
        let tile = (width - TILE_GAP * (TILES_A_ROW - 1) as f32) / TILES_A_ROW as f32;
        let radius = px(MIN_RADIUS);
        let raised = solid(self.look.palette.raised);
        let next_is_tiles = matches!(self.rows.get(ix + 1), Some(Row::Tiles(_)));
        item.when(next_is_tiles, |item| item.pb(px(TILE_GAP)))
            .child(div().flex().gap(px(TILE_GAP)).children(tiles.map(|index| {
                let path = self.shots[index].clone();
                div()
                    .id(("shot", index))
                    .flex_none()
                    .size(px(tile))
                    .rounded(radius)
                    .overflow_hidden()
                    .bg(raised)
                    .cursor_pointer()
                    .active(|tile| tile.opacity(0.7))
                    .relative()
                    .children(self.thumbnails.get(&path).map(|(t, _)| img(t.clone()).size_full().rounded(radius).object_fit(ObjectFit::Cover)))
                    .children(self.thumbnails.get(&path).and_then(|(_, word)| word.clone()).map(|word| {
                        div().absolute().left(px(6.)).bottom(px(6.)).child(denial_look_gpui::chip(&self.look).child(word))
                    }))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Pick::Open(path.clone()))))
            })))
            .into_any_element()
    }

    fn top_group(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        // With none, the empty state says so; the count would say it twice.
        let count = match self.shots.len() {
            0 => None,
            1 => Some(self.source.one.to_owned()),
            n => Some(format!("{n} {}", self.source.many)),
        };
        let pressed = pressed_fill(look);
        glass_group(look)
            .absolute()
            .top(px(self.status_top + gutter()))
            .left(px(gutter()))
            .right(px(gutter()))
            .h(px(group_height()))
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .id("close")
                    .flex_none()
                    .size(px(48.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .active(move |b| b.bg(pressed))
                    .child(icon(Icon::Close, px(24.), solid(look.palette.foreground)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Pick::Close))),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(self.source.title))
                    .children(count.filter(|_| self.loaded).map(|count| div().text_size(px(13.)).text_color(solid(look.palette.secondary)).child(count))),
            )
    }
}

impl Render for Shots {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let content = if self.loaded && self.shots.is_empty() {
            div()
                .absolute()
                .inset_0()
                .px(px(content_edge()))
                .pt(px(self.status_top + gutter() + group_height() + 16.))
                .child(island(look).p(px(16.)).text_size(px(15.)).child(self.source.empty))
                .into_any_element()
        } else {
            list(self.list.clone(), cx.processor(|this, ix: usize, window, cx| this.row(ix, window, cx))).absolute().inset_0().into_any_element()
        };
        div()
            .id("shots")
            .key_context(self.source.context)
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(backing(look))
            .font(self.font.clone())
            .text_color(solid(look.palette.foreground))
            .line_height(relative(1.3))
            .on_action(cx.listener(|_, _: &Back, _, cx| cx.emit(Pick::Close)))
            .child(content)
            .child(self.top_group(cx))
    }
}
