//! The canvas's picture: the document drawn by `raster` at the image's own
//! size, in tiles GPUI can hold, redrawn off the main thread where marks
//! changed. While a redraw is out, the editor draws the marks it does not
//! show yet live, so nothing waits on it.

use std::sync::Arc;

use gpui::{AppContext, Context, RenderImage, Task};
use image::Frame;

use crate::doc::Mark;
use crate::geom::Rect;
use crate::raster::{self, Canvas};

/// A tile's side, image px. GPUI keeps each in one texture.
pub const TILE: u32 = 1024;
/// Each tile also at a half, a quarter and an eighth of its size.
const LEVELS: usize = 4;

pub struct Layer {
    canvas: Canvas,
    cols: u32,
    /// Each tile drawn this many times larger with nearest sampling.
    factor: u32,
    /// Each tile's image, then its mipmaps; empty until drawn.
    images: Vec<Vec<Arc<RenderImage>>>,
    /// The marks the tiles show.
    shown: Vec<Mark>,
    /// The marks the tiles should show.
    wanted: Vec<Mark>,
    drawn_once: bool,
    /// The tiles show what is wanted and nothing is being drawn.
    settled: bool,
    job: Option<Task<()>>,
    /// Images replaced, for the window to let go of.
    pub retired: Vec<Arc<RenderImage>>,
}

pub struct Tile {
    pub rect: Rect,
    pub image: Arc<RenderImage>,
}

impl Layer {
    pub fn new(canvas: Canvas, factor: u32) -> Self {
        let (w, h) = canvas.base.dimensions();
        let (cols, rows) = (w.div_ceil(TILE), h.div_ceil(TILE));
        Self {
            canvas,
            cols,
            factor: factor.max(1),
            images: vec![Vec::new(); (cols * rows) as usize],
            shown: Vec::new(),
            wanted: Vec::new(),
            drawn_once: false,
            settled: false,
            job: None,
            retired: Vec::new(),
        }
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// The tiles drawn so far, with where each sits in image px, at the
    /// mipmap for `device_px_per_image_px`: never shrunk by more than half.
    pub fn tiles(&self, device_px_per_image_px: f32) -> impl Iterator<Item = Tile> + '_ {
        let shrink = (1.0 / device_px_per_image_px.max(1e-3)).log2().floor().max(0.0) as usize;
        self.images.iter().enumerate().filter_map(move |(index, levels)| {
            let image = levels.get(shrink).or(levels.last())?.clone();
            Some(Tile { rect: self.tile_rect(index as u32), image })
        })
    }

    /// The marks wanted that the tiles do not show yet, for the editor to
    /// draw live; none once the tiles have caught up.
    pub fn pending(&self) -> Vec<Mark> {
        if self.settled {
            return Vec::new();
        }
        self.wanted.iter().filter(|mark| !self.shown.contains(mark)).cloned().collect()
    }

    fn tile_rect(&self, index: u32) -> Rect {
        let (w, h) = self.canvas.base.dimensions();
        let (col, row) = (index % self.cols, index / self.cols);
        let (x, y) = (col * TILE, row * TILE);
        Rect::new(x as f32, y as f32, (w - x).min(TILE) as f32, (h - y).min(TILE) as f32)
    }

    /// Asks for the tiles to show `marks`.
    pub fn show<V: 'static>(&mut self, marks: Vec<Mark>, cx: &mut Context<V>, done: fn(&mut V) -> &mut Layer) {
        if marks != self.wanted {
            self.wanted = marks;
            self.settled = false;
        }
        self.start(cx, done);
    }

    fn start<V: 'static>(&mut self, cx: &mut Context<V>, done: fn(&mut V) -> &mut Layer) {
        if self.job.is_some() {
            return;
        }
        if self.drawn_once && self.wanted == self.shown {
            self.settled = true;
            return;
        }
        let dirty = self.dirty();
        let marks = self.wanted.clone();
        let canvas = self.canvas.clone();
        let factor = self.factor;
        let rects: Vec<(usize, Rect)> = dirty.iter().map(|&index| (index, self.tile_rect(index as u32))).collect();
        let drawing = cx.background_spawn(async move {
            rects
                .into_iter()
                .map(|(index, rect)| {
                    let region = (rect.x as u32, rect.y as u32, rect.w as u32, rect.h as u32);
                    let pixmap = raster::render_tile(&canvas, &marks, region);
                    let mut levels = vec![raster::to_bgra(&pixmap, factor)];
                    while factor == 1 && levels.len() < LEVELS && levels.last().is_some_and(|l| l.width().min(l.height()) >= 32) {
                        let smaller = raster::half(levels.last().expect("a level"));
                        levels.push(smaller);
                    }
                    let images: Vec<Arc<RenderImage>> = levels.into_iter().map(|level| Arc::new(RenderImage::new([Frame::new(level)]))).collect();
                    (index, images)
                })
                .collect::<Vec<_>>()
        });
        let marks = self.wanted.clone();
        self.job = Some(cx.spawn(async move |this, cx| {
            let drawn = drawing.await;
            let _ = this.update(cx, |view, cx| {
                let layer = done(view);
                layer.job = None;
                for (index, images) in drawn {
                    let old = std::mem::replace(&mut layer.images[index], images);
                    layer.retired.extend(old);
                }
                layer.shown = marks;
                layer.drawn_once = true;
                layer.start(cx, done);
                cx.notify();
            });
        }));
    }

    /// The tiles whose pixels differ between what they show and what is
    /// wanted: under every mark added, removed or changed.
    fn dirty(&self) -> Vec<usize> {
        let all = || (0..self.images.len()).collect();
        if !self.drawn_once {
            return all();
        }
        let glyphs = self.canvas.glyphs();
        let img_w = self.canvas.img_w();
        let changed = self
            .shown
            .iter()
            .filter(|mark| !self.wanted.contains(mark))
            .chain(self.wanted.iter().filter(|mark| !self.shown.contains(mark)));
        let mut areas: Vec<Rect> = changed.map(|mark| crate::marks::reach(mark, img_w, glyphs, self.canvas.px_per_lp)).collect();
        // Past a few dozen changes (an undo of many), every tile is quicker.
        if areas.len() > 64 {
            return all();
        }
        areas.iter_mut().for_each(|area| *area = area.outset(2.0));
        (0..self.images.len())
            .filter(|&index| {
                let tile = self.tile_rect(index as u32);
                areas.iter().any(|area| area.overlaps(&tile))
            })
            .collect()
    }
}

impl Layer {
    /// Every image the layer holds or has replaced, for the window to let
    /// go of when the layer is dropped.
    pub fn into_images(self) -> Vec<Arc<RenderImage>> {
        self.images.into_iter().flatten().chain(self.retired).collect()
    }
}
