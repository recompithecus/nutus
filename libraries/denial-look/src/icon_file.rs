//! One icon of a theme: the shapes of an SVG file in the subset a theme may
//! use, read to numbers. The apps draw an SVG written anew from them, so
//! nothing of the file itself reaches the SVG renderer: no style, no link,
//! no script, no reference.
//!
//! The subset: a root `svg` with `viewBox="0 0 24 24"`, whose other
//! attributes are ignored, and in it only `path`, `circle`, `ellipse`,
//! `rect`, `line`, `polyline` and `polygon`, with their geometry and `fill`,
//! `stroke` and `opacity`. The colour and the stroke's width and ends are
//! the apps'. The shell reads the same subset; `theme_icons/good` and
//! `theme_icons/bad` hold both to it.

use std::fmt::Write;

use crate::icon_ink::is_seen;

pub(crate) const LARGEST: usize = 64 * 1024;
const MOST_SHAPES: usize = 32;
/// Lines, curves, moves and closes, not letters: one letter can stand for
/// many.
const MOST_PIECES: usize = 1024;
const FURTHEST: f64 = 100.;

/// A path command and its numbers.
pub(crate) type Command = (char, Vec<f64>);

pub(crate) struct Drawing {
    shapes: Vec<Shape>,
}

pub(crate) struct Shape {
    pub(crate) commands: Vec<Command>,
    pub(crate) stroked: bool,
    pub(crate) filled: bool,
    pub(crate) opacity: f64,
}

impl Drawing {
    /// Reads a file's bytes, or says why it is refused.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > LARGEST {
            return Err("larger than 64 KiB".into());
        }
        if bytes.starts_with(b"\xef\xbb\xbf") {
            return Err("starts with a byte order mark".into());
        }
        Self::parse(std::str::from_utf8(bytes).map_err(|_| "not UTF-8")?)
    }

    fn parse(mut rest: &str) -> Result<Self, String> {
        let (mut open, mut closed, mut inside) = (false, false, None);
        let (mut shapes, mut pieces) = (Vec::new(), 0);
        loop {
            rest = rest.trim_start();
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.split_once("-->").ok_or("a comment does not end")?.1;
                continue;
            }
            if let Some(declaration) = rest.strip_prefix("<?xml") {
                rest = declaration.split_once("?>").ok_or("<?xml does not end")?.1;
                continue;
            }
            if rest.is_empty() {
                break;
            }
            if closed {
                return Err("something after the svg".into());
            }
            let tag = Tag::take(&mut rest)?;
            if !open {
                if tag.name != "svg" || tag.end || tag.empty {
                    return Err("the root is not an svg with shapes".into());
                }
                let view = Numbers(tag.get("viewBox").unwrap_or_default()).all()?;
                if view != [0., 0., 24., 24.] {
                    return Err("the viewBox is not 0 0 24 24".into());
                }
                open = true;
            } else if tag.end {
                if inside == Some(tag.name) {
                    inside = None;
                } else if tag.name == "svg" && inside.is_none() {
                    closed = true;
                } else {
                    return Err(format!("</{}> closes nothing", tag.name));
                }
            } else {
                if inside.is_some() {
                    return Err(format!("{} inside a shape", tag.name));
                }
                if shapes.len() == MOST_SHAPES {
                    return Err("more than 32 shapes".into());
                }
                let shape = tag.shape()?;
                pieces += shape.pieces();
                if pieces > MOST_PIECES {
                    return Err("more than 1024 lines and curves".into());
                }
                shapes.push(shape);
                inside = (!tag.empty).then_some(tag.name);
            }
        }
        if !closed {
            return Err("the svg does not end".into());
        }
        if shapes.is_empty() {
            return Err("no shapes".into());
        }
        Ok(Self { shapes })
    }

    /// Whether a part of it, strong enough alone, shows with a stroke `width`
    /// wide.
    pub(crate) fn is_seen(&self, width: f64) -> bool {
        self.shapes.iter().any(|shape| is_seen(shape, width))
    }

    /// The drawing as an SVG for the apps' renderer, `stroke` wide in units
    /// of the 24 grid. It draws only its alpha, in the colour an app gives.
    pub(crate) fn svg(&self, stroke: f64) -> String {
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">"#
        );
        for shape in &self.shapes {
            let ink = |on| if on { "black" } else { "none" };
            let _ = write!(
                out,
                r#"<path fill="{}" stroke="{}" opacity="{}" d="{}"/>"#,
                ink(shape.filled),
                ink(shape.stroked),
                shape.opacity,
                shape.path(|number| number.to_string())
            );
        }
        out.push_str("</svg>");
        out
    }

    /// What was read, a line a shape, as `theme_icons/good` writes it.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<String> {
        let plain = |number: f64| {
            let text = format!("{number:.4}");
            match text.trim_end_matches('0').trim_end_matches('.') {
                "-0" => "0".to_owned(),
                text => text.to_owned(),
            }
        };
        let line = |shape: &Shape| {
            let ink = match (shape.stroked, shape.filled) {
                (true, true) => "sf",
                (true, false) => "s",
                (false, true) => "f",
                (false, false) => "-",
            };
            format!("{ink} {} {}", plain(shape.opacity), shape.path(plain))
        };
        self.shapes.iter().map(line).collect()
    }
}

/// How many numbers a piece of the path command `letter` takes.
pub(crate) fn takes(letter: char) -> usize {
    match letter.to_ascii_uppercase() {
        'H' | 'V' => 1,
        'M' | 'L' | 'T' => 2,
        'S' | 'Q' => 4,
        'C' => 6,
        'A' => 7,
        _ => 0,
    }
}

impl Shape {
    fn pieces(&self) -> usize {
        let commands = self.commands.iter();
        commands
            .map(|(letter, numbers)| numbers.len().checked_div(takes(*letter)).unwrap_or(1))
            .sum()
    }

    fn path(&self, number: impl Fn(f64) -> String) -> String {
        let words = self.commands.iter().flat_map(|(letter, numbers)| {
            std::iter::once(letter.to_string()).chain(numbers.iter().map(|n| number(*n)))
        });
        words.collect::<Vec<_>>().join(" ")
    }
}

struct Tag<'a> {
    name: &'a str,
    end: bool,
    empty: bool,
    attributes: Vec<(&'a str, &'a str)>,
}

impl<'a> Tag<'a> {
    fn take(rest: &mut &'a str) -> Result<Self, String> {
        let plain = || "not a plain shape".to_owned();
        let text = rest.strip_prefix('<').ok_or_else(plain)?;
        let (end, text) = match text.strip_prefix('/') {
            Some(text) => (true, text),
            None => (false, text),
        };
        let (name, mut text) = word(text, |c| c.is_ascii_alphabetic()).ok_or_else(plain)?;
        let mut attributes: Vec<(&str, &str)> = Vec::new();
        let empty = loop {
            let spaced = text.trim_start();
            if let Some(after) = spaced.strip_prefix("/>") {
                text = after;
                break true;
            }
            if let Some(after) = spaced.strip_prefix('>') {
                text = after;
                break false;
            }
            if spaced.len() == text.len() || !spaced.starts_with(|c: char| c.is_ascii_alphabetic())
            {
                return Err(plain());
            }
            let key = |c: char| c.is_ascii_alphanumeric() || "_:.-".contains(c);
            let (key, after) = word(spaced, key).ok_or_else(plain)?;
            let after = after.trim_start().strip_prefix('=').ok_or_else(plain)?;
            let after = after.trim_start();
            let quote = ['"', '\''].into_iter().find(|q| after.starts_with(*q));
            let quote = quote.ok_or_else(plain)?;
            let (value, after) = after[1..].split_once(quote).ok_or_else(plain)?;
            if value.contains(['<', '&']) {
                return Err(plain());
            }
            if attributes.iter().any(|(name, _)| *name == key) {
                return Err(format!("\"{key}\" twice on <{name}>"));
            }
            attributes.push((key, value));
            text = after;
        };
        *rest = text;
        Ok(Self {
            name,
            end,
            empty,
            attributes,
        })
    }

    fn get(&self, key: &str) -> Option<&'a str> {
        let mut found = self.attributes.iter();
        found
            .find(|(name, _)| *name == key)
            .map(|(_, value)| *value)
    }

    fn number(&self, key: &str) -> Result<f64, String> {
        self.get(key).map_or(Ok(0.), |text| Numbers(text).only())
    }

    fn length(&self, key: &str) -> Result<f64, String> {
        match self.number(key)? {
            length if length < 0. => Err(format!("{key} is negative")),
            length => Ok(length),
        }
    }

    fn ink(&self, key: &str, otherwise: bool) -> Result<bool, String> {
        match self.get(key) {
            None => Ok(otherwise),
            Some("none") => Ok(false),
            Some("currentColor") => Ok(true),
            Some(_) => Err(format!("{key} is none or currentColor")),
        }
    }

    fn shape(&self) -> Result<Shape, String> {
        let geometry: &[&str] = match self.name {
            "path" => &["d"],
            "circle" => &["cx", "cy", "r"],
            "ellipse" => &["cx", "cy", "rx", "ry"],
            "rect" => &["x", "y", "width", "height", "rx", "ry"],
            "line" => &["x1", "y1", "x2", "y2"],
            "polyline" | "polygon" => &["points"],
            other => return Err(format!("<{other}> is not allowed")),
        };
        for (key, _) in &self.attributes {
            if !geometry.contains(key) && !["fill", "stroke", "opacity"].contains(key) {
                return Err(format!("\"{key}\" on <{}> is not allowed", self.name));
            }
        }
        let opacity = match self.get("opacity") {
            None => 1.,
            Some(text) => Numbers(text).only()?,
        };
        if !(0. ..=1.).contains(&opacity) {
            return Err("opacity is not from 0 to 1".into());
        }
        let commands = match self.name {
            "path" => Numbers(self.get("d").unwrap_or_default()).commands()?,
            "circle" => {
                let radius = self.length("r")?;
                oval(self.number("cx")?, self.number("cy")?, radius, radius)
            }
            "ellipse" => {
                let (rx, ry) = (self.length("rx")?, self.length("ry")?);
                oval(self.number("cx")?, self.number("cy")?, rx, ry)
            }
            "rect" => self.rect()?,
            "line" => {
                let numbers = geometry.iter().map(|key| self.number(key));
                vec![('M', numbers.collect::<Result<_, _>>()?)]
            }
            _ => {
                let points = Numbers(self.get("points").unwrap_or_default()).all()?;
                if points.len() < 4 || points.len() % 2 != 0 {
                    return Err("points are not pairs".into());
                }
                let mut commands = vec![('M', points)];
                if self.name == "polygon" {
                    commands.push(('Z', Vec::new()));
                }
                commands
            }
        };
        Ok(Shape {
            commands,
            stroked: self.ink("stroke", true)?,
            filled: self.ink("fill", false)?,
            opacity,
        })
    }

    fn rect(&self) -> Result<Vec<Command>, String> {
        let (x, y) = (self.number("x")?, self.number("y")?);
        let (width, height) = (self.length("width")?, self.length("height")?);
        let or = |key, other| self.length(if self.get(key).is_some() { key } else { other });
        let (rx, ry) = (or("rx", "ry")?, or("ry", "rx")?);
        let (rx, ry) = (rx.min(width / 2.), ry.min(height / 2.));
        let (right, bottom) = (x + width, y + height);
        let end = ('Z', Vec::new());
        if rx == 0. || ry == 0. {
            let corners = vec![x, y, right, y, right, bottom, x, bottom];
            return Ok(vec![('M', corners), end]);
        }
        let corner = |x, y| ('A', vec![rx, ry, 0., 0., 1., x, y]);
        Ok(vec![
            ('M', vec![x + rx, y]),
            ('H', vec![right - rx]),
            corner(right, y + ry),
            ('V', vec![bottom - ry]),
            corner(right - rx, bottom),
            ('H', vec![x + rx]),
            corner(x, bottom - ry),
            ('V', vec![y + ry]),
            corner(x + rx, y),
            end,
        ])
    }
}

fn oval(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<Command> {
    let half = |x| [rx, ry, 0., 1., 1., x, cy];
    vec![
        ('M', vec![cx - rx, cy]),
        ('A', [half(cx + rx), half(cx - rx)].concat()),
        ('Z', Vec::new()),
    ]
}

fn word(text: &str, of: impl Fn(char) -> bool) -> Option<(&str, &str)> {
    let end = text.find(|c| !of(c)).unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

/// SVG's packed numbers: `1.5.5-2` is three, and an arc's two flags are one
/// digit each.
struct Numbers<'a>(&'a str);

impl Numbers<'_> {
    fn skip(&mut self) {
        self.0 = self
            .0
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    /// The next number, or None when what follows is not one.
    fn next(&mut self) -> Result<Option<f64>, String> {
        let bytes = self.0.as_bytes();
        let digits = |from: usize| {
            let after = bytes.get(from..).unwrap_or_default();
            after.iter().take_while(|b| b.is_ascii_digit()).count()
        };
        let signed = |at: usize| usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        let whole = digits(signed(0));
        let mut end = signed(0) + whole;
        let part = match bytes.get(end) {
            Some(b'.') => digits(end + 1),
            _ => 0,
        };
        if whole + part == 0 {
            return Ok(None);
        }
        if bytes.get(end) == Some(&b'.') {
            end += 1 + part;
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let sign = signed(end + 1);
            let power = digits(end + 1 + sign);
            if power > 0 {
                end += 1 + sign + power;
            }
        }
        let (number, rest) = self.0.split_at(end);
        self.0 = rest;
        let number: f64 = number.parse().map_err(|_| "not a number")?;
        if !number.is_finite() || number.abs() > FURTHEST {
            return Err("a number is out of range".into());
        }
        Ok(Some(number))
    }

    fn all(mut self) -> Result<Vec<f64>, String> {
        let mut numbers = Vec::new();
        self.skip();
        while !self.0.is_empty() {
            numbers.push(self.next()?.ok_or("not a number")?);
            self.skip();
        }
        Ok(numbers)
    }

    fn only(self) -> Result<f64, String> {
        match self.all()?.as_slice() {
            [number] => Ok(*number),
            _ => Err("not one number".into()),
        }
    }

    fn commands(mut self) -> Result<Vec<Command>, String> {
        let mut commands: Vec<Command> = Vec::new();
        self.skip();
        while let Some(letter) = self.0.chars().next() {
            let takes = takes(letter);
            if takes == 0 && !letter.eq_ignore_ascii_case(&'z') {
                return Err(format!("no path command \"{letter}\""));
            }
            if commands.is_empty() && !letter.eq_ignore_ascii_case(&'m') {
                return Err("a path starts with a move".into());
            }
            self.0 = &self.0[1..];
            let mut numbers = Vec::new();
            loop {
                self.skip();
                let Some(first) = self.0.as_bytes().first() else {
                    break;
                };
                if takes == 7 && matches!(numbers.len() % 7, 3 | 4) {
                    numbers.push(match first {
                        b'0' => 0.,
                        b'1' => 1.,
                        _ => return Err("an arc flag is 0 or 1".into()),
                    });
                    self.0 = &self.0[1..];
                } else if let Some(number) = self.next()? {
                    numbers.push(number);
                } else {
                    break;
                }
            }
            let whole = match takes {
                0 => numbers.is_empty(),
                _ => !numbers.is_empty() && numbers.len() % takes == 0,
            };
            if !whole {
                return Err(format!("\"{letter}\" has {} numbers", numbers.len()));
            }
            commands.push((letter, numbers));
        }
        if commands.is_empty() {
            return Err("an empty path".into());
        }
        Ok(commands)
    }
}
