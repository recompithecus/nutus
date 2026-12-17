//! The font text marks are drawn in: the user's font, else Denial's
//! fallbacks, at semibold. The same outlines draw a text on the canvas and
//! into the saved image, so both wrap and look alike.

use std::sync::Arc;

use crate::text::Glyphs;

/// Denial's fallback families, after the user's own (`Look::font_family`).
const FALLBACKS: [&str; 5] = ["Noto Sans", "Adwaita Sans", "Inter", "Cantarell", "DejaVu Sans"];

/// Something that takes a glyph's outline, in image px.
pub trait Outline {
    fn move_to(&mut self, x: f32, y: f32);
    fn line_to(&mut self, x: f32, y: f32);
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32);
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32);
    fn close(&mut self);
}

pub struct Font {
    face: ttf_parser::Face<'static>,
    units: f32,
}

impl Font {
    /// The first of `user` and Denial's fallbacks that is installed, else
    /// any sans-serif face. Slow (it reads the system's fonts): call it off
    /// the main thread.
    pub fn load(user: Option<&str>) -> Option<Arc<Font>> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let names: Vec<&str> = user.into_iter().chain(FALLBACKS).collect();
        let mut families: Vec<fontdb::Family> = names.iter().map(|name| fontdb::Family::Name(name)).collect();
        families.push(fontdb::Family::SansSerif);
        let id = db.query(&fontdb::Query {
            families: &families,
            weight: fontdb::Weight::SEMIBOLD,
            ..Default::default()
        })?;
        let (data, index) = db.with_face_data(id, |data, index| (data.to_vec(), index))?;
        Self::from_bytes(data, index)
    }

    /// The face in `data`. The bytes live as long as the process: one font
    /// is loaded once.
    pub fn from_bytes(data: Vec<u8>, index: u32) -> Option<Arc<Font>> {
        let data: &'static [u8] = Box::leak(data.into_boxed_slice());
        let face = ttf_parser::Face::parse(data, index).ok()?;
        let units = face.units_per_em() as f32;
        Some(Arc::new(Font { face, units }))
    }

    fn glyph(&self, c: char) -> Option<ttf_parser::GlyphId> {
        self.face.glyph_index(c).or_else(|| self.face.glyph_index('?'))
    }

    /// Draws `c` with its pen at `origin` on the baseline, `size` px tall,
    /// into `sink`; returns how far the pen moves.
    pub fn outline(&self, c: char, size: f32, origin: [f32; 2], sink: &mut dyn Outline) -> f32 {
        let Some(glyph) = self.glyph(c) else {
            return size * 0.5;
        };
        let scale = size / self.units;
        let mut builder = Builder { sink, scale, origin };
        self.face.outline_glyph(glyph, &mut builder);
        self.face.glyph_hor_advance(glyph).map_or(size * 0.5, |advance| advance as f32 * scale)
    }
}

impl Glyphs for Font {
    fn advance(&self, c: char, size: f32) -> f32 {
        if c == '\n' {
            return 0.0;
        }
        self.glyph(c)
            .and_then(|glyph| self.face.glyph_hor_advance(glyph))
            .map_or(size * 0.5, |advance| advance as f32 * size / self.units)
    }
}

struct Builder<'a> {
    sink: &'a mut dyn Outline,
    scale: f32,
    origin: [f32; 2],
}

impl Builder<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.origin[0] + x * self.scale, self.origin[1] - y * self.scale)
    }
}

impl ttf_parser::OutlineBuilder for Builder<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.sink.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.sink.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x, y) = self.at(x, y);
        self.sink.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.at(x1, y1);
        let (x2, y2) = self.at(x2, y2);
        let (x, y) = self.at(x, y);
        self.sink.curve_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.sink.close();
    }
}
