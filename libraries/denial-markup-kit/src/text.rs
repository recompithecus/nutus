//! Text marks: how their text wraps, how big their box is and where the
//! caret sits, in image pixels. The box grows right up to the image's right
//! edge minus 12 px, then wraps; a long word with no breaks wraps by
//! character. Pure: the glyph advances come from a `Glyphs`.

/// Where advances come from: the font, or a stand-in in tests.
pub trait Glyphs {
    /// How far `c` moves the pen at `size` px.
    fn advance(&self, c: char, size: f32) -> f32;
}

/// One line: its text's byte range and its width without trailing spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    pub w: f32,
}

/// Line height and the label's padding for text of `size` px.
pub fn metrics(size: f32, label: bool) -> (f32, f32, f32) {
    let line_height = size * 1.25;
    if label { (line_height, size * 0.35, size * 0.16) } else { (line_height, 0.0, 0.0) }
}

/// Where the baseline sits under a line's top.
pub fn baseline(size: f32) -> f32 {
    size * 0.95
}

/// The space between the image's right edge and the widest a box grows.
const RIGHT_MARGIN: f32 = 12.0;

/// What a text mark is to its layout.
#[derive(Clone, Copy, Debug)]
pub struct Spec<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub label: bool,
    pub fixed_w: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub lines: Vec<Line>,
    pub line_height: f32,
    pub pad_x: f32,
    pub pad_y: f32,
}

/// The widest a line may be.
pub fn max_width(spec: &Spec, img_w: f32) -> f32 {
    let (_, pad_x, _) = metrics(spec.size, spec.label);
    spec.size.max(spec.fixed_w.unwrap_or(img_w - RIGHT_MARGIN - spec.x) - 2.0 * pad_x)
}

/// The lines of `text` wrapped at `max_w`: at the last space that fits, or
/// by character in a word longer than the line.
pub fn layout(text: &str, size: f32, max_w: f32, glyphs: &dyn Glyphs) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0;
    loop {
        let end = text[start..].find('\n').map_or(text.len(), |at| start + at);
        wrap(text, start, end, max_w, &|c| glyphs.advance(c, size), &mut lines);
        if end >= text.len() {
            break;
        }
        start = end + 1;
    }
    lines
}

fn wrap(text: &str, start: usize, end: usize, max_w: f32, advance: &dyn Fn(char) -> f32, lines: &mut Vec<Line>) {
    if start == end {
        lines.push(Line { start, end, w: 0.0 });
        return;
    }
    let chars: Vec<(usize, char)> = text[start..end].char_indices().map(|(at, c)| (start + at, c)).collect();
    let offset = |index: usize| chars.get(index).map_or(end, |(at, _)| *at);
    let mut i = 0;
    while i < chars.len() {
        let (mut width, mut trimmed) = (0.0, 0.0);
        let mut j = i;
        let mut space_break = None;
        let mut break_width = 0.0;
        while j < chars.len() {
            let c = chars[j].1;
            let next = width + advance(c);
            let next_trimmed = if c == ' ' { trimmed } else { next };
            if next_trimmed > max_w {
                break;
            }
            width = next;
            trimmed = next_trimmed;
            j += 1;
            if c == ' ' {
                space_break = Some(j);
                break_width = trimmed;
            }
        }
        if j >= chars.len() {
            lines.push(Line { start: offset(i), end, w: trimmed });
            return;
        }
        let (cut, w) = match space_break {
            Some(at) if at > i => (at, break_width),
            _ if j > i => (j, trimmed),
            // Not even one character fits: it takes a line of its own.
            _ => (i + 1, advance(chars[i].1)),
        };
        lines.push(Line { start: offset(i), end: offset(cut), w });
        i = cut;
    }
}

/// The text mark's box: its lines, padded for a label.
pub fn text_box(spec: &Spec, img_w: f32, glyphs: &dyn Glyphs) -> TextBox {
    let lines = layout(spec.text, spec.size, max_width(spec, img_w), glyphs);
    let (line_height, pad_x, pad_y) = metrics(spec.size, spec.label);
    let widest = lines.iter().map(|line| line.w).fold(spec.size * 0.6, f32::max);
    let w = widest + 2.0 * pad_x;
    let w = spec.fixed_w.map_or(w, |fixed| w.max(fixed));
    let h = lines.len().max(1) as f32 * line_height + 2.0 * pad_y;
    TextBox { x: spec.x, y: spec.y, w, h, lines, line_height, pad_x, pad_y }
}

fn width_of(text: &str, size: f32, glyphs: &dyn Glyphs) -> f32 {
    text.chars().map(|c| glyphs.advance(c, size)).sum()
}

/// The line the caret at byte `caret` is on.
pub fn caret_line(b: &TextBox, caret: usize) -> usize {
    let count = b.lines.len();
    b.lines
        .iter()
        .enumerate()
        .position(|(index, line)| {
            caret >= line.start
                && (caret < line.end
                    || (caret == line.end && (index + 1 == count || b.lines[index + 1].start > caret)))
        })
        .unwrap_or(count.saturating_sub(1))
}

/// The caret's top-left and its line, image px.
pub fn caret_at(b: &TextBox, spec: &Spec, caret: usize, glyphs: &dyn Glyphs) -> ([f32; 2], usize) {
    let index = caret_line(b, caret);
    let Some(line) = b.lines.get(index) else {
        return ([b.x + b.pad_x, b.y + b.pad_y], 0);
    };
    let caret = caret.clamp(line.start, spec.text.len());
    let x = b.x + b.pad_x + width_of(&spec.text[line.start..caret], spec.size, glyphs);
    ([x, b.y + b.pad_y + index as f32 * b.line_height], index)
}

/// The caret position nearest the point `p` (image px).
pub fn caret_from(b: &TextBox, spec: &Spec, p: [f32; 2], glyphs: &dyn Glyphs) -> usize {
    if b.lines.is_empty() {
        return spec.text.len();
    }
    let row = ((p[1] - b.y - b.pad_y) / b.line_height).floor().max(0.0) as usize;
    let line = b.lines[row.min(b.lines.len() - 1)];
    let mut best = line.start;
    let mut best_distance = f32::INFINITY;
    let mut x = b.x + b.pad_x;
    let mut consider = |at: usize, x: f32| {
        let distance = (x - p[0]).abs();
        if distance < best_distance {
            best_distance = distance;
            best = at;
        }
    };
    for (at, c) in spec.text[line.start..line.end].char_indices() {
        consider(line.start + at, x);
        x += glyphs.advance(c, spec.size);
    }
    consider(line.end, x);
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character is half the size wide.
    struct Mono;

    impl Glyphs for Mono {
        fn advance(&self, _: char, size: f32) -> f32 {
            size / 2.0
        }
    }

    fn texts<'a>(text: &'a str, lines: &[Line]) -> Vec<&'a str> {
        lines.iter().map(|line| &text[line.start..line.end]).collect()
    }

    #[test]
    fn wraps_at_the_last_space_that_fits() {
        // 10 px characters, 60 px lines: six characters a line.
        let text = "the gap is wide";
        let lines = layout(text, 20.0, 60.0, &Mono);
        assert_eq!(texts(text, &lines), ["the ", "gap is ", "wide"]);
        assert_eq!(lines[1].w, 60.0);
    }

    #[test]
    fn a_long_word_wraps_by_character() {
        let text = "abcdefghijklmnop";
        let lines = layout(text, 20.0, 60.0, &Mono);
        assert_eq!(texts(text, &lines), ["abcdef", "ghijkl", "mnop"]);
    }

    #[test]
    fn line_breaks_and_empty_lines_stay() {
        let text = "a\n\nb";
        let lines = layout(text, 20.0, 60.0, &Mono);
        assert_eq!(texts(text, &lines), ["a", "", "b"]);
        assert_eq!(layout("", 20.0, 60.0, &Mono).len(), 1);
    }

    #[test]
    fn the_box_grows_to_the_image_edge_then_wraps() {
        let spec = Spec { text: "hello world", x: 100.0, y: 50.0, size: 20.0, label: false, fixed_w: None };
        // 200 px image: lines up to 200 - 12 - 100 = 88 px, eight characters.
        let b = text_box(&spec, 200.0, &Mono);
        assert_eq!(b.lines.len(), 2);
        assert_eq!(b.h, 2.0 * 25.0);
        let wide = text_box(&spec, 1000.0, &Mono);
        assert_eq!((wide.lines.len(), wide.w), (1, 110.0));
        let label = text_box(&Spec { label: true, ..spec }, 1000.0, &Mono);
        assert_eq!(label.w, 110.0 + 2.0 * 7.0);
    }

    #[test]
    fn the_caret_finds_its_line_and_back() {
        let spec = Spec { text: "the gap is wide", x: 0.0, y: 0.0, size: 20.0, label: false, fixed_w: Some(60.0) };
        let b = text_box(&spec, 1000.0, &Mono);
        let (at, line) = caret_at(&b, &spec, 6, &Mono);
        assert_eq!((at, line), ([20.0, 25.0], 1));
        // The end of a wrapped line is the start of the next.
        assert_eq!(caret_line(&b, 4), 1);
        assert_eq!(caret_from(&b, &spec, [24.0, 30.0], &Mono), 6);
        assert_eq!(caret_from(&b, &spec, [999.0, 999.0], &Mono), spec.text.len());
    }
}
