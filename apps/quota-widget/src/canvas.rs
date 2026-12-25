//! Drawing in logical pixels on a picture in physical ones: pills, paths and
//! text, and nothing the widget does not use.

use cosmic_text::{
    Attrs, Buffer, Color as TextColour, Family, FeatureTag, FontFeatures, FontSystem, Metrics,
    Shaping, SwashCache, Weight,
};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, PixmapPaint, Point,
    PremultipliedColorU8, Rect, Shader, SpreadMode, Transform,
};

/// The fonts, and the glyphs drawn before. One for the whole program.
pub struct Fonts {
    system: FontSystem,
    glyphs: SwashCache,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            system: FontSystem::new(),
            glyphs: SwashCache::new(),
        }
    }
}

impl Fonts {
    /// The first of `families` that is installed.
    pub fn family<'a>(&self, families: &'a [String]) -> &'a str {
        families
            .iter()
            .find(|family| {
                self.system
                    .db()
                    .faces()
                    .any(|face| face.families.iter().any(|(name, _)| name == *family))
            })
            .map_or("", String::as_str)
    }
}

/// How a text is set. Sizes are logical.
#[derive(Clone, Copy)]
pub struct Font<'a> {
    pub family: &'a str,
    pub size: f32,
    pub weight: u16,
}

/// Which end of a text is at its `x`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

pub struct Canvas<'f> {
    fonts: &'f mut Fonts,
    pixels: Pixmap,
    scale: f32,
}

/// A box in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

fn colour(rgb: u32, alpha: f32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    let mut colour = Color::from_rgba8(r, g, b, 255);
    colour.set_alpha(alpha.clamp(0.0, 1.0));
    colour
}

fn plain(rgb: u32) -> Paint<'static> {
    Paint {
        shader: Shader::SolidColor(colour(rgb, 1.0)),
        ..Paint::default()
    }
}

impl<'f> Canvas<'f> {
    /// An empty picture of `width` by `height` physical pixels.
    pub fn new(fonts: &'f mut Fonts, width: u32, height: u32, scale: f32) -> Option<Self> {
        Some(Self {
            fonts,
            pixels: Pixmap::new(width, height)?,
            scale,
        })
    }

    pub fn into_pixels(self) -> Pixmap {
        self.pixels
    }

    pub fn fill(&mut self, rgb: u32, alpha: f32) {
        self.pixels.fill(colour(rgb, alpha));
    }

    /// What `draw` draws, laid over the rest at `opacity` as one picture.
    pub fn layer(&mut self, opacity: f32, draw: impl FnOnce(&mut Self)) {
        let Some(empty) = Pixmap::new(self.pixels.width(), self.pixels.height()) else {
            return;
        };
        let under = std::mem::replace(&mut self.pixels, empty);
        draw(self);
        let layer = std::mem::replace(&mut self.pixels, under);
        let paint = PixmapPaint {
            opacity,
            ..PixmapPaint::default()
        };
        self.pixels
            .draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
    }

    fn to_pixels(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    /// A box with fully round ends. One with no width draws nothing.
    pub fn pill(&mut self, span: Span, rgb: u32) {
        self.paint_pill(span, &plain(rgb));
    }

    /// A pill of slanted stripes, a third of `period` wide each.
    pub fn hatched_pill(&mut self, span: Span, rgb: u32, period: f32) {
        // 115 degrees, as CSS measures a gradient.
        let (sin, cos) = 115_f32.to_radians().sin_cos();
        let stop = |at, alpha| GradientStop::new(at, colour(rgb, alpha));
        let third = 1.0 / 3.0;
        let stripes = LinearGradient::new(
            Point::from_xy(span.x, span.y),
            Point::from_xy(span.x + sin * period, span.y - cos * period),
            vec![
                stop(0.0, 1.0),
                stop(third, 1.0),
                stop(third, 0.0),
                stop(1.0, 0.0),
            ],
            SpreadMode::Repeat,
            Transform::identity(),
        );
        if let Some(shader) = stripes {
            self.paint_pill(
                span,
                &Paint {
                    shader,
                    ..Paint::default()
                },
            );
        }
    }

    fn paint_pill(&mut self, span: Span, paint: &Paint) {
        let Some(path) = pill_path(span) else {
            return;
        };
        self.pixels
            .fill_path(&path, paint, FillRule::Winding, self.to_pixels(), None);
    }

    /// A ring with its outer edge at `span`.
    pub fn ring(&mut self, span: Span, line: f32, rgb: u32) {
        let inner = Span {
            x: span.x + line,
            y: span.y + line,
            width: span.width - 2.0 * line,
            height: span.height - 2.0 * line,
        };
        let mut path = PathBuilder::new();
        for path_of in [pill_path(span), pill_path(inner)].into_iter().flatten() {
            path.push_path(&path_of);
        }
        if let Some(path) = path.finish() {
            self.pixels.fill_path(
                &path,
                &plain(rgb),
                FillRule::EvenOdd,
                self.to_pixels(),
                None,
            );
        }
    }

    /// SVG path data on a 24-unit grid, `size` wide at `x`, `y`.
    pub fn mark(&mut self, data: &str, x: f32, y: f32, size: f32, rgb: u32) {
        let Some(path) = svg_path(data) else {
            return;
        };
        let place = Transform::from_scale(size / 24.0, size / 24.0)
            .post_translate(x, y)
            .post_scale(self.scale, self.scale);
        self.pixels
            .fill_path(&path, &plain(rgb), FillRule::Winding, place, None);
    }

    fn shape(&mut self, text: &str, font: Font) -> Buffer {
        let size = font.size * self.scale;
        let mut buffer = Buffer::new(&mut self.fonts.system, Metrics::relative(size, 1.0));
        let mut figures = FontFeatures::new();
        // Figures of one width, so a number keeps its place as it changes.
        figures.enable(FeatureTag::new(b"tnum"));
        let attrs = Attrs::new()
            .family(Family::Name(font.family))
            .weight(Weight(font.weight))
            .font_features(figures);
        buffer.set_size(None, None);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts.system, false);
        buffer
    }

    /// How wide `text` is, in logical pixels.
    pub fn text_width(&mut self, text: &str, font: Font) -> f32 {
        width_of(&self.shape(text, font)) / self.scale
    }

    /// One line of text with its middle at `middle`. Gives its width.
    pub fn text(
        &mut self,
        text: &str,
        font: Font,
        (x, middle): (f32, f32),
        align: Align,
        rgb: u32,
    ) -> f32 {
        let buffer = self.shape(text, font);
        let width = width_of(&buffer);
        let left = x * self.scale
            - match align {
                Align::Left => 0.0,
                Align::Centre => width / 2.0,
                Align::Right => width,
            };
        let top = middle * self.scale - buffer.metrics().line_height / 2.0;
        let [_, r, g, b] = rgb.to_be_bytes();
        let ink = TextColour::rgb(r, g, b);
        let (picture_width, picture_height) = (self.pixels.width(), self.pixels.height());
        let pixels = self.pixels.pixels_mut();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let placed = glyph.physical((left, top + run.line_y), 1.0);
                self.fonts.glyphs.with_pixels(
                    &mut self.fonts.system,
                    placed.cache_key,
                    ink,
                    |dx, dy, colour| {
                        let (Ok(x), Ok(y)) =
                            (u32::try_from(placed.x + dx), u32::try_from(placed.y + dy))
                        else {
                            return;
                        };
                        if x < picture_width && y < picture_height {
                            let at = &mut pixels[(y * picture_width + x) as usize];
                            *at = over(colour, *at);
                        }
                    },
                );
            }
        }
        width / self.scale
    }
}

fn width_of(buffer: &Buffer) -> f32 {
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0, f32::max)
}

/// `ink`, whose alpha is how much of the pixel its glyph covers, over `under`.
fn over(ink: TextColour, under: PremultipliedColorU8) -> PremultipliedColorU8 {
    let alpha = u32::from(ink.a());
    let mix = |ink: u8, under: u8| {
        ((u32::from(ink) * alpha + u32::from(under) * (255 - alpha) + 127) / 255) as u8
    };
    let a = mix(255, under.alpha());
    // Rounding never lifts a channel over the alpha: both mix the same way.
    PremultipliedColorU8::from_rgba(
        mix(ink.r(), under.red()).min(a),
        mix(ink.g(), under.green()).min(a),
        mix(ink.b(), under.blue()).min(a),
        a,
    )
    .unwrap_or(under)
}

fn pill_path(span: Span) -> Option<tiny_skia::Path> {
    let Span {
        x,
        y,
        width,
        height,
    } = span;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let radius = width.min(height) / 2.0;
    if (width - height).abs() < f32::EPSILON {
        return PathBuilder::from_circle(x + radius, y + radius, radius);
    }
    let mut path = PathBuilder::new();
    let rect = Rect::from_xywh(x, y, width, height)?;
    // The control points of a quarter circle.
    let arm = radius * 0.552_284_8;
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    path.move_to(l + radius, t);
    path.line_to(r - radius, t);
    path.cubic_to(r - radius + arm, t, r, t + radius - arm, r, t + radius);
    path.line_to(r, b - radius);
    path.cubic_to(r, b - radius + arm, r - radius + arm, b, r - radius, b);
    path.line_to(l + radius, b);
    path.cubic_to(l + radius - arm, b, l, b - radius + arm, l, b - radius);
    path.line_to(l, t + radius);
    path.cubic_to(l, t + radius - arm, l + radius - arm, t, l + radius, t);
    path.close();
    path.finish()
}

fn svg_path(data: &str) -> Option<tiny_skia::Path> {
    use kurbo::PathEl;
    let mut path = PathBuilder::new();
    for element in kurbo::BezPath::from_svg(data).ok()? {
        let p = |point: kurbo::Point| (point.x as f32, point.y as f32);
        match element {
            PathEl::MoveTo(to) => path.move_to(p(to).0, p(to).1),
            PathEl::LineTo(to) => path.line_to(p(to).0, p(to).1),
            PathEl::QuadTo(c, to) => path.quad_to(p(c).0, p(c).1, p(to).0, p(to).1),
            PathEl::CurveTo(a, b, to) => {
                path.cubic_to(p(a).0, p(a).1, p(b).0, p(b).1, p(to).0, p(to).1);
            }
            PathEl::ClosePath => path.close(),
        }
    }
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_is_a_path() {
        for data in crate::marks::ALL {
            let path = svg_path(data).expect("path data");
            let bounds = path.bounds();
            // The bounds hold the control points, a little outside the ink.
            let grid = -0.5..=24.5;
            assert!(grid.contains(&bounds.left()) && grid.contains(&bounds.right()));
        }
    }

    #[test]
    fn a_pill_without_width_is_nothing() {
        let span = |width| Span {
            x: 0.0,
            y: 0.0,
            width,
            height: 12.0,
        };
        assert!(pill_path(span(0.0)).is_none());
        assert!(pill_path(span(-3.0)).is_none());
        assert!(pill_path(span(2.0)).is_some());
        assert!(pill_path(span(12.0)).is_some());
    }

    #[test]
    fn a_glyph_s_edge_keeps_the_ground_s_alpha() {
        let ground = PremultipliedColorU8::from_rgba(0, 0, 0, 196).unwrap();
        let mixed = over(TextColour::rgba(255, 255, 255, 128), ground);
        assert!(mixed.alpha() > 196 && mixed.red() <= mixed.alpha());
        assert_eq!(over(TextColour::rgba(9, 9, 9, 0), ground), ground);
    }
}
