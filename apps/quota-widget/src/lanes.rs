//! The widget itself: a row for each service, and what of it a tile of a
//! given size shows. The layout is a function of the tile's width and height
//! alone, whichever kind was placed.

use tiny_skia::Pixmap;

use crate::board::{Board, Credit, Face, Gemini, Lane, Mark, Old, Service, Tone};
use crate::canvas::{Align, Canvas, Font, Fonts, Span};
use crate::quota::Standing;
use crate::style::{Colours, Sizes, Style};

/// What a service without an account to read says in place of its lanes.
const NO_ACCOUNT: &str = "No account";
/// A tile narrower than this many body sizes shows one lane a service.
const WIDE_FROM: f32 = 22.0;

/// A tile's size in the shell's logical pixels, and how many physical ones
/// each has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

impl Tile {
    /// The picture's size in physical pixels, rounded as the fractional
    /// scale protocol says.
    pub fn pixels(self) -> (u32, u32) {
        let physical = |length: u32| (length as f32 * self.scale + 0.5).floor() as u32;
        (physical(self.width), physical(self.height))
    }
}

/// The picture of `face` on `tile`; `None` for a tile with no size.
pub fn draw(fonts: &mut Fonts, style: &Style, face: &Face, tile: Tile) -> Option<Pixmap> {
    draw_sized(fonts, style, face, tile, tile.pixels())
}

/// [`draw`] on a picture of just `width` by `height` physical pixels.
pub fn draw_sized(
    fonts: &mut Fonts,
    style: &Style,
    face: &Face,
    tile: Tile,
    (width, height): (u32, u32),
) -> Option<Pixmap> {
    let family = fonts.family(&style.fonts).to_owned();
    let mut canvas = Canvas::new(fonts, width, height, tile.scale)?;
    let (ground, alpha) = style.colours.ground;
    canvas.fill(ground, alpha);
    let mut page = Page {
        canvas: &mut canvas,
        sizes: style.sizes,
        colours: style.colours,
        strong: style.strong,
        regular: style.regular,
        family: &family,
        width: tile.width as f32,
        height: tile.height as f32,
    };
    match face {
        Face::Trouble(trouble) => page.trouble(trouble.words()),
        Face::Quota { board, old } => page.quota(board, old.as_ref(), style.dimmed),
    }
    Some(canvas.into_pixels())
}

struct Page<'a, 'f> {
    canvas: &'a mut Canvas<'f>,
    sizes: Sizes,
    colours: Colours,
    strong: u16,
    regular: u16,
    family: &'a str,
    width: f32,
    height: f32,
}

/// The stretch of a lane from `from` to `to`, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretch {
    from: f32,
    to: f32,
}

/// What each part of a lane covers. The cut sits at an even spend.
#[derive(Debug, PartialEq)]
struct LaneParts {
    track: Vec<Stretch>,
    /// What is left, up to an even spend.
    fill: Vec<Stretch>,
    /// What is left past it, when credit will expire unspent.
    surplus: Option<Stretch>,
    /// What an even spend would still have.
    missing: Option<Stretch>,
}

/// `cut` is the gap's width in points.
fn lane_parts(lane: &Lane, cut: f32) -> LaneParts {
    let left = f32::from(lane.remaining);
    let stretch = |from: f32, to: f32| Stretch { from, to };
    let mut parts = LaneParts {
        track: vec![stretch(0.0, 100.0)],
        fill: vec![stretch(0.0, left)],
        surplus: None,
        missing: None,
    };
    let Some(pace) = lane.standing.pace().map(|pace| pace as f32) else {
        return parts;
    };
    // At the very end there is no room for a gap.
    if pace >= 99.0 {
        return parts;
    }
    let (before, after) = (pace - cut / 2.0, pace + cut / 2.0);
    parts.track = vec![stretch(0.0, before), stretch(after, 100.0)];
    match lane.standing {
        Standing::Loss { .. } => {
            parts.fill = vec![stretch(0.0, before)];
            parts.surplus = Some(stretch(after, left));
        }
        Standing::Dry { .. } | Standing::Drained { .. } => {
            parts.missing = Some(stretch(left, before));
        }
        Standing::Even { .. } | Standing::Unpaced => {
            parts.fill = vec![stretch(0.0, left.min(before)), stretch(after, left)];
        }
    }
    parts
}

/// The three ways the widget sets a text.
#[derive(Clone, Copy)]
enum Text {
    /// A name, a time or a count.
    Caption,
    /// A number in a row.
    Value,
    /// The one number of a service on a small tile.
    Number,
}

impl<'a> Page<'a, '_> {
    fn font(&self, text: Text) -> Font<'a> {
        let (size, weight) = match text {
            Text::Caption => (self.sizes.caption, self.regular),
            Text::Value => (self.sizes.body, self.strong),
            Text::Number => (self.sizes.number, self.strong),
        };
        Font {
            family: self.family,
            size,
            weight,
        }
    }

    /// `words` with its `align` end at `x` and its middle at `middle`.
    fn text(
        &mut self,
        words: &str,
        text: Text,
        (x, middle): (f32, f32),
        align: Align,
        rgb: u32,
    ) -> f32 {
        let font = self.font(text);
        self.canvas.text(words, font, (x, middle), align, rgb)
    }

    fn mark(&mut self, mark: Mark, x: f32, middle: f32, size: f32, rgb: u32) {
        self.canvas
            .mark(mark.path(), x, middle - size / 2.0, size, rgb);
    }

    fn trouble(&mut self, words: &str) {
        let middle = (self.width / 2.0, self.height / 2.0);
        let quiet = self.colours.quiet;
        self.text(words, Text::Caption, middle, Align::Centre, quiet);
    }

    fn quota(&mut self, board: &Board, old: Option<&Old>, dimmed: f32) {
        let wide = self.width >= WIDE_FROM * self.sizes.body;
        // A tile shorter than the rows need shows them all, smaller.
        let needed = if wide {
            self.wide_height(board)
        } else {
            self.small_height(board)
        };
        self.sizes = self.sizes.scaled((self.height / needed).min(1.0));

        let opacity = if old.is_some() { dimmed } else { 1.0 };
        let (width, height) = (self.width, self.height);
        let (sizes, colours) = (self.sizes, self.colours);
        let (strong, regular, family) = (self.strong, self.regular, self.family);
        let mut foot = 0.0;
        self.canvas.layer(opacity, |canvas| {
            let mut page = Page {
                canvas,
                sizes,
                colours,
                strong,
                regular,
                family,
                width,
                height,
            };
            foot = if wide {
                page.wide(board)
            } else {
                page.small(board, old.is_some())
            };
        });
        if let Some(old) = old {
            self.age(old, foot);
        }
    }

    /// The age of an old reading, at the end of the last line, with the
    /// reason when there is room from `from` on.
    fn age(&mut self, old: &Old, from: f32) {
        let right = self.width - self.sizes.inset;
        let line = self.foot_middle();
        let whole = old
            .trouble
            .map(|trouble| format!("{} · {}", trouble.words(), old.age))
            .filter(|words| {
                let font = self.font(Text::Caption);
                self.canvas.text_width(words, font) <= right - from - self.sizes.gap
            });
        let words = whole.as_deref().unwrap_or(&old.age);
        let ink = self.colours.ink;
        self.text(words, Text::Caption, (right, line), Align::Right, ink);
    }

    fn foot_middle(&self) -> f32 {
        self.height - self.sizes.inset - self.sizes.mark / 2.0
    }

    // The wide tile: every window of every service.

    fn service_height(&self, service: &Service) -> f32 {
        let rows = service.lanes.len().max(1) as f32;
        (rows * self.line() + (rows - 1.0) * self.sizes.row_gap).max(self.sizes.mark)
    }

    /// The height of a line of values.
    fn line(&self) -> f32 {
        self.sizes.body * 1.3
    }

    fn wide_height(&self, board: &Board) -> f32 {
        let rows: f32 = board
            .services
            .iter()
            .map(|service| self.service_height(service) + self.sizes.wide_gap)
            .sum();
        2.0 * self.sizes.inset + rows + self.sizes.mark
    }

    /// Draws the rows, spread over the height. Gives where the last line's
    /// own content ends.
    fn wide(&mut self, board: &Board) -> f32 {
        let free = self.height
            - self.sizes.inset * 2.0
            - self.sizes.mark
            - board
                .services
                .iter()
                .map(|service| self.service_height(service))
                .sum::<f32>();
        let gap = free / board.services.len().max(1) as f32;
        let mut top = self.sizes.inset;
        for service in &board.services {
            self.wide_service(service, top);
            top += self.service_height(service) + gap;
        }
        self.foot(board)
    }

    fn wide_service(&mut self, service: &Service, top: f32) {
        let sizes = self.sizes;
        let height = self.service_height(service);
        let tint = self.colours.tint(service.tint);
        let left = sizes.inset + sizes.mark + sizes.wide_gap;
        let right = self.width - sizes.inset;
        let end = right - sizes.refills - sizes.wide_gap;
        // The mark is beside the first lane of several, as a title is.
        let mut middle = if service.lanes.len() > 1 {
            top + self.line() / 2.0
        } else {
            top + height / 2.0
        };
        self.mark(service.mark, sizes.inset, middle, sizes.mark, tint);
        if service.lanes.is_empty() {
            let quiet = self.colours.quiet;
            self.text(
                NO_ACCOUNT,
                Text::Caption,
                (left, middle),
                Align::Left,
                quiet,
            );
        }
        for lane in &service.lanes {
            self.wide_lane(lane, left, end, middle);
            middle += self.line() + sizes.row_gap;
        }
        if service.refills > 0 {
            let at = (right, top + height / 2.0);
            self.text(
                &refills(service.refills),
                Text::Caption,
                at,
                Align::Right,
                tint,
            );
        }
    }

    /// Name, lane, number, time.
    fn wide_lane(&mut self, lane: &Lane, left: f32, end: f32, middle: f32) {
        let sizes = self.sizes;
        let Colours { ink, quiet, .. } = self.colours;
        self.text(
            &lane.label,
            Text::Caption,
            (left, middle),
            Align::Left,
            quiet,
        );
        let time = self.colours.tone(lane.tone, quiet);
        self.text(
            &lane.clock,
            Text::Caption,
            (end, middle),
            Align::Right,
            time,
        );
        let value = end - sizes.clock - sizes.gap;
        let number = lane.remaining.to_string();
        self.text(&number, Text::Value, (value, middle), Align::Right, ink);
        let from = left + sizes.label + sizes.gap;
        self.lane(lane, from, value - sizes.value - sizes.gap, middle);
    }

    /// OpenRouter's credit and Gemini's accounts. Gives where they end.
    fn foot(&mut self, board: &Board) -> f32 {
        let sizes = self.sizes;
        let middle = self.foot_middle();
        let mut x = sizes.inset;
        if let Some(credit) = &board.credit {
            x = self.credit(credit, Text::Value, sizes.wide_gap, middle) + 4.0 * sizes.gap;
        }
        let Some(gemini) = &board.gemini else {
            return x;
        };
        self.gemini(gemini, x, middle)
    }

    fn credit(&mut self, credit: &Credit, text: Text, gap: f32, middle: f32) -> f32 {
        let sizes = self.sizes;
        let ink = self.colours.ink;
        self.mark(Mark::OpenRouter, sizes.inset, middle, sizes.mark, ink);
        let amount = self.colours.tone(credit.tone, ink);
        let x = sizes.inset + sizes.mark + gap;
        x + self.text(&credit.amount, text, (x, middle), Align::Left, amount)
    }

    /// A dot for each account: full answers, a ring refuses.
    fn gemini(&mut self, gemini: &Gemini, mut x: f32, middle: f32) -> f32 {
        let sizes = self.sizes;
        let ink = self.colours.ink;
        self.mark(Mark::Gemini, x, middle, sizes.small_mark, ink);
        x += sizes.small_mark + sizes.gap;
        let bad = self.colours.tone(Tone::Bad, ink);
        for &answers in &gemini.answering {
            let dot = Span {
                x,
                y: middle - sizes.lane / 2.0,
                width: sizes.lane,
                height: sizes.lane,
            };
            if answers {
                let fill = self.colours.fill;
                self.canvas.pill(dot, fill);
            } else {
                self.canvas.ring(dot, sizes.ring, bad);
            }
            x += sizes.lane + sizes.gap;
        }
        x + self.text(&gemini.back, Text::Caption, (x, middle), Align::Left, bad)
    }

    // The small tile: the week of each service, over the credit.

    /// A service's number over its lane.
    fn small_service_height(&self) -> f32 {
        self.sizes.number * 1.2 + self.sizes.lane * 2.0
    }

    fn small_height(&self, board: &Board) -> f32 {
        let rows = board.services.len() as f32;
        2.0 * self.sizes.inset
            + rows * (self.small_service_height() + self.sizes.wide_gap)
            + self.sizes.mark
    }

    /// `old`: the reading's age takes the place of the refills.
    fn small(&mut self, board: &Board, old: bool) -> f32 {
        let sizes = self.sizes;
        let rows = board.services.len() as f32;
        let free =
            self.height - 2.0 * sizes.inset - sizes.mark - rows * self.small_service_height();
        let mut top = sizes.inset;
        for service in &board.services {
            self.small_service(service, top);
            top += self.small_service_height() + free / rows;
        }
        let middle = self.foot_middle();
        let end = board.credit.as_ref().map_or(sizes.inset, |credit| {
            self.credit(credit, Text::Number, sizes.gap, middle)
        });
        let count = board.refills();
        if count > 0 && !old {
            let at = (self.width - sizes.inset, middle);
            let quiet = self.colours.quiet;
            self.text(&refills(count), Text::Caption, at, Align::Right, quiet);
        }
        end
    }

    fn small_service(&mut self, service: &Service, top: f32) {
        let sizes = self.sizes;
        let Colours { ink, quiet, .. } = self.colours;
        let line = sizes.number * 1.2;
        let middle = top + line / 2.0;
        let tint = self.colours.tint(service.tint);
        self.mark(service.mark, sizes.inset, middle, sizes.mark, tint);
        let left = sizes.inset + sizes.mark + sizes.gap;
        let right = self.width - sizes.inset;
        let Some(lane) = service.main_lane() else {
            self.text(
                NO_ACCOUNT,
                Text::Caption,
                (left, middle),
                Align::Left,
                quiet,
            );
            return;
        };
        let number = format!("{}%", lane.remaining);
        self.text(&number, Text::Number, (left, middle), Align::Left, ink);
        let time = self.colours.tone(lane.tone, quiet);
        self.text(
            &lane.clock,
            Text::Caption,
            (right, middle),
            Align::Right,
            time,
        );
        let bar = top + line + sizes.lane * 1.5;
        self.lane(lane, sizes.inset, right, bar);
    }

    fn lane(&mut self, lane: &Lane, from: f32, to: f32, middle: f32) {
        let height = self.sizes.lane;
        let width = to - from;
        if width <= 0.0 {
            return;
        }
        let parts = lane_parts(lane, self.sizes.cut / width * 100.0);
        let span = |stretch: Stretch| Span {
            x: from + width * stretch.from / 100.0,
            y: middle - height / 2.0,
            width: width * (stretch.to - stretch.from) / 100.0,
            height,
        };
        let fill = self.colours.fill;
        for stretch in parts.track {
            self.canvas.pill(span(stretch), self.colours.track);
        }
        for stretch in parts.fill {
            self.canvas.pill(span(stretch), fill);
        }
        if let Some(stretch) = parts.surplus {
            let heat = self.colours.heat(lane.heat);
            self.canvas.pill(span(stretch), heat);
        }
        if let Some(stretch) = parts.missing {
            let bad = self.colours.tone(Tone::Bad, fill);
            self.canvas.hatched_pill(span(stretch), bad, height / 2.0);
        }
    }
}

fn refills(count: usize) -> String {
    format!("{count} {}", if count == 1 { "refill" } else { "refills" })
}

#[cfg(test)]
#[path = "lanes_tests.rs"]
mod tests;
