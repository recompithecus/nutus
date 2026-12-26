//! A theme as a file: `denial/themes/<id>.json` in a data folder, or
//! `<id>/theme.json` there, a package with room for its fonts. Its
//! `apps` section holds [`Theme`]'s fields under their names in camelCase,
//! with lengths in an app's own units; the shell reads `shell` and nothing
//! here looks at it. A field left out keeps Denial's own value. One that is
//! wrong refuses the section: no theme is applied in part. A length out of
//! what can be used is brought into it ([`crate::bounds`]). No field of a
//! theme is optional, so `null` is always wrong in it. `surfaces` and
//! `suggests`, beside the sections, are the shell's and the apps' alike.
//!
//! [`tokens!`] lists each part's fields once, for reading and for writing.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use crate::palette::Palette;
use crate::spring::SpringParams;
use crate::theme::{
    AccentRule, Case, Components, DENIAL, Elevation, Fill, Glyphs, Ink, Label, LabelPlace, MarkGround, Metric, Parts,
    PictureMark, Radii, Shadow, Sizes, Space, States, Surfaces, Theme, Tier, Timing, TypeScale,
    Weights,
};

type Range = RangeInclusive<f64>;
/// For a field with no number of its own.
const ANY: Range = f64::MIN..=f64::MAX;
// The ranges are the shell's too, both ends included.
const LENGTH: Range = 0.0..=10_000.0;
const TEXT: Range = 1.0..=200.0;
const WEIGHT: Range = 1.0..=1_000.0;
/// An alpha, an opacity, a part of a whole.
const SHARE: Range = 0.0..=1.0;
const MILLIS: Range = 0.0..=60_000.0;
/// Above zero, as an app holds it.
const STIFFNESS: Range = f32::MIN_POSITIVE as f64..=10_000.0;
const DAMPING: Range = f32::MIN_POSITIVE as f64..=1_000.0;
/// The app text ratio.
const RATIO: Range = 0.25..=4.0;
/// WCAG's contrast, from none to black on white.
const CONTRAST: Range = 1.0..=21.0;

/// What a theme file says for the apps and for whoever lists it.
#[derive(Debug)]
pub(crate) struct Parsed {
    /// What a picker shows, when the file has one.
    pub name: Option<String>,
    /// What the theme makes surfaces of, if it says.
    pub surfaces: Option<Surfaces>,
    /// The accent the theme suggests, 0xRRGGBB.
    pub accent: Option<u32>,
    /// None for a file without an `apps` section: a theme for the shell only.
    pub apps: Option<ThemeFile>,
}

/// Why a theme file is refused.
#[derive(Clone, Debug)]
pub(crate) struct Refused {
    /// For the log: what is wrong, and where.
    pub log: String,
    /// For the page that lists themes: one short plain line.
    pub reason: String,
    /// The theme's name, when that much could be read.
    pub name: Option<String>,
}

impl Refused {
    pub fn new(log: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            log: log.into(),
            reason: reason.into(),
            name: None,
        }
    }
}

/// A field's: `apps.space.gutter: not a number from 0.0 to 10000.0`.
impl From<String> for Refused {
    fn from(log: String) -> Self {
        let field = log.split(": ").next().unwrap_or_default();
        let field = field.strip_prefix("apps.").unwrap_or(field);
        let reason = format!("{field} has a value that does not work");
        Self::new(log, reason)
    }
}

/// A theme read from a file, with what it holds of its own.
#[derive(Debug)]
pub(crate) struct ThemeFile {
    id: String,
    /// Every value but the three with an owner here.
    values: Theme,
    accents: Vec<(String, u32)>,
    fonts: Vec<String>,
    /// The fields no theme has, which were ignored.
    pub unknown: Vec<String>,
}

impl ThemeFile {
    /// Reads the file of the theme `id`, or says why it is refused.
    pub fn parse(id: &str, bytes: &[u8]) -> Result<Parsed, Refused> {
        // The sections stay text until asked for: whatever is wrong in the
        // shell's does not matter here.
        let file: Sections =
            serde_json::from_slice(bytes).map_err(|error| match error.is_data() {
                // serde would quote what it found, however long.
                true => Refused::new("not an object", "not a theme file"),
                false => {
                    let reason = format!("not valid JSON, line {}", error.line());
                    Refused::new(error.to_string(), reason)
                }
            })?;
        match part(&file, "format")? {
            Some(format) if format.as_f64() == Some(1.0) => {}
            Some(format) => {
                let format = quoted(&format.to_string());
                let log = format!("format {format}, and this build reads 1");
                return Err(Refused::new(log, "made for another version of Denial"));
            }
            None => return Err(Refused::new("no format", "not a theme file")),
        }
        let named = part(&file, "id")?.unwrap_or_default();
        if named.as_str() != Some(id) {
            let named = quoted(&named.to_string());
            let log = format!("its id is {named}, not its file's name");
            return Err(Refused::new(log, "its id is not its file's name"));
        }
        let name = match part(&file, "name")? {
            Some(Value::String(name)) => Some(name),
            Some(_) => return Err("name: not text".to_owned().into()),
            None => None,
        };
        Self::sections(id, &file, name.clone()).map_err(|refused| Refused { name, ..refused })
    }

    /// What the rest of `file` says, once it is known to be the theme's.
    fn sections(id: &str, file: &Sections, name: Option<String>) -> Result<Parsed, Refused> {
        let surfaces = match part(file, "surfaces")? {
            None | Some(Value::Null) => None,
            Some(Value::String(kind)) if kind == "opaque" => Some(Surfaces::Opaque),
            Some(Value::String(kind)) if kind == "glass" => Some(Surfaces::Glass),
            Some(_) => return Err("surfaces: not opaque or glass".to_owned().into()),
        };
        let mut reader = Reader {
            path: vec!["suggests".into()],
            unknown: Vec::new(),
        };
        let mut accent = None;
        if let Some(suggests) = part(file, "suggests")? {
            let object = reader.object(&suggests, &["accent"])?;
            if object.get("accent").is_some_and(|accent| !accent.is_null()) {
                let mut color = 0;
                reader.field(object, "accent", &mut color, &ANY)?;
                accent = Some(color);
            }
        }
        let Some(apps) = part(file, "apps")? else {
            return Ok(Parsed {
                name,
                surfaces,
                accent,
                apps: None,
            });
        };
        let known = [
            "format", "id", "name", "surfaces", "suggests", "icons", "shell", "apps",
        ];
        let beside = file.keys().filter(|key| !known.contains(&key.as_str()));
        let mut theme = Self {
            id: id.to_owned(),
            values: DENIAL,
            accents: owned(DENIAL.accents),
            fonts: DENIAL.fonts.iter().map(|&font| font.to_owned()).collect(),
            unknown: beside.map(|key| quoted(key)).collect(),
        };
        theme.unknown.extend(reader.unknown);
        // A bad value there leaves only the icons out, which their reader says.
        if let Ok(Some(Value::Object(icons))) = part(file, "icons") {
            let unknown = icons.keys().filter(|key| *key != "stroke");
            let unknown = unknown.map(|key| format!("icons.{}", quoted(key)));
            theme.unknown.extend(unknown);
        }
        theme.read(apps)?;
        Ok(Parsed {
            name,
            surfaces,
            accent,
            apps: Some(theme),
        })
    }

    fn read(&mut self, mut apps: Value) -> Result<(), Refused> {
        let mut reader = Reader {
            path: vec!["apps".into()],
            unknown: Vec::new(),
        };
        // The lists are not a `Theme`'s to hold until it is leaked.
        let mut take = |key| apps.as_object_mut().and_then(|apps| apps.remove(key));
        let (accents, fonts) = (take("accents"), take("fonts"));
        if let Some(accents) = accents {
            self.accents = reader.list("accents", &accents, |reader, item| {
                let object = reader.object(item, &["name", "color"])?;
                let name = object.get("name").and_then(Value::as_str);
                let color = object.get("color").and_then(colour);
                match (name, color) {
                    (Some(name), Some(rgb)) => Ok((name.to_owned(), 0xFF00_0000 | rgb)),
                    _ => reader.refuse("not a name and an opaque color"),
                }
            })?;
        }
        if let Some(fonts) = fonts {
            self.fonts = reader.list("fonts", &fonts, |reader, item| match item.as_str() {
                Some(font) if crate::fonts::is_engine_name(font) => {
                    reader.refuse("a name the shell keeps for itself")
                }
                Some(font) => Ok(font.to_owned()),
                None => reader.refuse("not a font's name"),
            })?;
        }
        for (one, other) in [("dark", "light"), ("light", "dark")] {
            if apps.get(one).is_some() && apps.get(other).is_none() {
                let log = format!("apps: {one} without {other}");
                return Err(Refused::new(log, format!("no {other} colours")));
            }
        }
        self.values.read(&apps, &ANY, &mut reader)?;
        for (name, palette) in [("dark", &self.values.dark), ("light", &self.values.light)] {
            if let Some(problem) = unreadable(palette) {
                let log = format!("apps.{name}: {problem}");
                return Err(Refused::new(log, "text too close to its background"));
            }
        }
        if !settles(self.values.timing.control) {
            let log = "apps.timing.control: a spring too slow to settle";
            return Err(Refused::new(log, "a movement that takes too long to end"));
        }
        self.unknown.extend(reader.unknown);
        self.values = self.values.bounded();
        Ok(())
    }

    /// Whether `theme` holds the same values.
    pub fn is(&self, theme: &Theme) -> bool {
        let values = Theme {
            id: theme.id,
            accents: theme.accents,
            fonts: theme.fonts,
            ..self.values
        };
        self.id == theme.id
            && self.accents == owned(theme.accents)
            && self.fonts == theme.fonts
            && values == *theme
    }

    /// The theme, kept for as long as the process runs.
    pub fn leak(self) -> &'static Theme {
        fn text(text: String) -> &'static str {
            text.leak()
        }
        let accents = self.accents.into_iter();
        Box::leak(Box::new(Theme {
            id: text(self.id),
            accents: accents
                .map(|(name, argb)| (text(name), argb))
                .collect::<Vec<_>>()
                .leak(),
            fonts: self.fonts.into_iter().map(text).collect::<Vec<_>>().leak(),
            ..self.values
        }))
    }
}

/// A file's parts, not looked into yet.
type Sections = BTreeMap<String, Box<RawValue>>;

fn part(file: &Sections, key: &str) -> Result<Option<Value>, Refused> {
    let Some(raw) = file.get(key) else {
        return Ok(None);
    };
    match serde_json::from_str(raw.get()) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            // Its text is JSON, so it is a number or a depth out of bounds.
            let reason = format!("{key} has a value that does not work");
            Err(Refused::new(format!("{key}: {error}"), reason))
        }
    }
}

fn owned(accents: &[(&str, u32)]) -> Vec<(String, u32)> {
    accents
        .iter()
        .map(|&(name, argb)| (name.to_owned(), argb))
        .collect()
}

/// `theme` as the `apps` section of a theme file, every field given: what
/// turns a theme compiled into a build into a file.
pub fn apps_section(theme: &Theme) -> Value {
    let mut section = theme.write();
    let accents = theme.accents.iter();
    section["accents"] = accents
        .map(|(name, argb)| json!({"name": name, "color": (argb & 0xFF_FFFF).write()}))
        .collect();
    section["fonts"] = json!(theme.fonts);
    section
}

/// Where in the section the reading is, and what it met on the way.
struct Reader {
    path: Vec<String>,
    unknown: Vec<String>,
}

impl Reader {
    fn refuse<T>(&self, problem: &str) -> Result<T, String> {
        Err(format!("{}: {problem}", self.path.join(".")))
    }

    /// Reads one step deeper, at `key`.
    fn at<T>(
        &mut self,
        key: &str,
        read: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.path.push(key.to_owned());
        let read = read(self);
        self.path.pop();
        read
    }

    /// `value` as an object, its fields that are not `known` noted.
    fn object<'a>(
        &mut self,
        value: &'a Value,
        known: &[&str],
    ) -> Result<&'a Map<String, Value>, String> {
        let Some(object) = value.as_object() else {
            return self.refuse("not an object");
        };
        for key in object.keys() {
            if !known.iter().any(|name| camel(name) == *key) {
                self.unknown
                    .push(format!("{}.{}", self.path.join("."), quoted(key)));
            }
        }
        Ok(object)
    }

    /// Takes the field `name` over `token`, if `object` has it.
    fn field<T: Token>(
        &mut self,
        object: &Map<String, Value>,
        name: &str,
        token: &mut T,
        range: &Range,
    ) -> Result<(), String> {
        let key = camel(name);
        match object.get(&key) {
            Some(value) => self.at(&key, |reader| token.read(value, range, reader)),
            None => Ok(()),
        }
    }

    fn list<T>(
        &mut self,
        key: &str,
        value: &Value,
        mut item: impl FnMut(&mut Self, &Value) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        self.at(key, |reader| match value.as_array() {
            Some(items) => items
                .iter()
                .enumerate()
                .map(|(ix, value)| reader.at(&ix.to_string(), |reader| item(reader, value)))
                .collect(),
            None => reader.refuse("not a list"),
        })
    }

    fn number(&self, value: &Value, range: &Range) -> Result<f64, String> {
        match value.as_f64().filter(|number| range.contains(number)) {
            Some(number) => Ok(number),
            None => self.refuse(&format!(
                "not a number from {:?} to {:?}",
                range.start(),
                range.end()
            )),
        }
    }

    /// A choice's kind: a plain string, or an object's `kind` with the
    /// choice's data beside it.
    fn choice<'a>(
        &mut self,
        value: &'a Value,
        data: &[&str],
    ) -> Result<(&'a str, Map<String, Value>), String> {
        if let Some(kind) = value.as_str() {
            return Ok((kind, Map::new()));
        }
        let object = self.object(value, &[&["kind"], data].concat())?;
        match object.get("kind").and_then(Value::as_str) {
            Some(kind) => Ok((kind, object.clone())),
            None => self.refuse("no kind"),
        }
    }

    /// A choice's data at `key`. Left out, it is Denial's, `own`, when
    /// Denial makes the same choice there; `blank` is only written over.
    fn data<T: Token>(
        &mut self,
        object: &Map<String, Value>,
        key: &str,
        own: Option<T>,
        blank: T,
        range: &Range,
    ) -> Result<T, String> {
        let mut data = own.unwrap_or(blank);
        if own.is_none() && !object.contains_key(key) {
            return self.refuse(&format!("no {key}"));
        }
        self.field(object, key, &mut data, range)?;
        Ok(data)
    }
}

/// A value of a theme, as a file gives it.
trait Token: Copy {
    /// Takes `value` over Denial's own, which it holds until then. Its
    /// numbers must be in `range`.
    fn read(&mut self, value: &Value, range: &Range, reader: &mut Reader) -> Result<(), String>;
    fn write(&self) -> Value;
}

/// Reads and writes a part of a theme, field by field: a range, then the
/// fields whose numbers must be in it.
macro_rules! tokens {
    ($type:ty { $($range:ident: $($field:ident)+;)+ }) => {
        impl Token for $type {
            fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
                let object = reader.object(value, &[$($(stringify!($field)),+),+])?;
                $($(reader.field(object, stringify!($field), &mut self.$field, &$range)?;)+)+
                Ok(())
            }

            fn write(&self) -> Value {
                Value::from_iter([$($((camel(stringify!($field)), self.$field.write())),+),+])
            }
        }
    };
}

tokens!(Theme {
    ANY: dark light states type_scale weights space sizes radii elevation timing accent
        picture_mark parts components;
    RATIO: app_text_ratio;
});
tokens!(Palette {
    ANY: canvas raised control glass foreground secondary tertiary panel separator error success;
    SHARE: separator_alpha group_floor chip_floor island_floor pane_lift ground_floor shadow_alpha
        edge_alpha island_edge_alpha;
});
tokens!(States {
    ANY: control pressed hover selected picked segment_track quantity veil;
    SHARE: disabled;
});
tokens!(TypeScale { TEXT: display heading title body caption; });
tokens!(Weights { WEIGHT: regular medium strong; });
tokens!(Space {
    LENGTH: gutter edge edge_tight narrow group_gap inset inset_y label_above label_below page_top
        gap_glyph gap_line gap_control panel_pad highlight row_floor;
});
tokens!(Sizes {
    LENGTH: target glyph plate chevron switch_width switch_height knob rail thumb slider_hit segment
        field bar dot option;
});
tokens!(Radii {
    LENGTH: base group_inset min;
    SHARE: group_share nested_share pointer_share;
});
tokens!(Elevation {
    ANY: island_shadow floating row_dividers;
    LENGTH: hairline;
});
tokens!(Parts {
    ANY: roles label place action secondary toggled round_toggled unread own mark;
});
tokens!(Components { ANY: glyphs; });
tokens!(Label {
    ANY: place case ink;
});
tokens!(Shadow {
    LENGTH: offset blur;
    SHARE: alpha;
});
tokens!(Timing {
    MILLIS: launch_delay launch_step launch out arrive arrive_step slide dim fade press_hold quick
        settle;
    LENGTH: launch_rise arrive_rise;
    SHARE: dim_alpha;
    ANY: control;
});
tokens!(PictureMark {
    LENGTH: disc;
    ANY: ground;
});
tokens!(SpringParams {
    STIFFNESS: stiffness;
    DAMPING: damping;
});

impl Token for f32 {
    fn read(&mut self, value: &Value, range: &Range, reader: &mut Reader) -> Result<(), String> {
        *self = reader.number(value, range)? as f32;
        Ok(())
    }

    /// The shortest number that reads back as this one: 0.08, not
    /// 0.07999999821186066.
    fn write(&self) -> Value {
        json!(self.to_string().parse::<f64>().unwrap_or((*self).into()))
    }
}

/// Whole milliseconds.
impl Token for u64 {
    fn read(&mut self, value: &Value, range: &Range, reader: &mut Reader) -> Result<(), String> {
        let millis = reader.number(value, range)?;
        if millis.fract() != 0.0 {
            return reader.refuse("not whole milliseconds");
        }
        *self = millis as u64;
        Ok(())
    }

    fn write(&self) -> Value {
        json!(self)
    }
}

impl Token for bool {
    fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
        match value.as_bool() {
            Some(value) => *self = value,
            None => return reader.refuse("not true or false"),
        }
        Ok(())
    }

    fn write(&self) -> Value {
        json!(self)
    }
}

/// A colour, 0xRRGGBB.
impl Token for u32 {
    fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
        match colour(value) {
            Some(rgb) => *self = rgb,
            None => return reader.refuse("not an opaque colour, #RRGGBB"),
        }
        Ok(())
    }

    fn write(&self) -> Value {
        json!(format!("#{self:06X}"))
    }
}

/// `#RRGGBB`, or `#AARRGGBB` with a full alpha: a theme's alphas are fields
/// of their own, so one given here would be lost.
fn colour(value: &Value) -> Option<u32> {
    let digits = value.as_str()?.strip_prefix('#')?;
    let rgb = match digits.len() {
        6 => digits,
        8 => digits
            .strip_prefix("FF")
            .or_else(|| digits.strip_prefix("ff"))?,
        _ => return None,
    };
    let hex = rgb.bytes().all(|digit| digit.is_ascii_hexdigit());
    hex.then(|| u32::from_str_radix(rgb, 16).ok()).flatten()
}

/// One number for both inputs, or `{"touch": …, "pointer": …}`.
impl Token for Metric {
    fn read(&mut self, value: &Value, range: &Range, reader: &mut Reader) -> Result<(), String> {
        if value.is_number() {
            *self = Metric::same(reader.number(value, range)? as f32);
            return Ok(());
        }
        let object = reader.object(value, &["touch", "pointer"])?;
        reader.field(object, "touch", &mut self.touch, range)?;
        reader.field(object, "pointer", &mut self.pointer, range)
    }

    fn write(&self) -> Value {
        if self.touch == self.pointer {
            return self.touch.write();
        }
        json!({"touch": self.touch.write(), "pointer": self.pointer.write()})
    }
}

/// Reads and writes a choice without data by its names.
macro_rules! names {
    ($type:ty { $($name:literal: $value:path),+ $(,)? }) => {
        impl Token for $type {
            fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
                *self = match value.as_str() {
                    $(Some($name) => $value,)+
                    _ => return reader.refuse(&format!("not one of {}", [$($name),+].join(", "))),
                };
                Ok(())
            }

            fn write(&self) -> Value {
                json!(match self {
                    $($value => $name,)+
                })
            }
        }
    };
}

names!(Tier { "canvas": Tier::Canvas, "raised": Tier::Raised, "control": Tier::Control });
names!(Ink {
    "accent": Ink::Accent,
    "foreground": Ink::Foreground,
    "secondary": Ink::Secondary,
    "tertiary": Ink::Tertiary,
});
names!(Glyphs { "plate": Glyphs::Plate, "bare": Glyphs::Bare });
names!(LabelPlace { "inside": LabelPlace::Inside, "above": LabelPlace::Above });
names!(Case { "upper": Case::Upper, "sentence": Case::Sentence });

impl Token for Fill {
    fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
        let (kind, data) = reader.choice(value, &["alpha", "tier"])?;
        *self = match kind {
            "clear" => Fill::Clear,
            "secondary" => Fill::Secondary,
            "accent" => Fill::Accent,
            "ink" => {
                let own = match *self {
                    Fill::Ink(alpha) => Some(alpha),
                    _ => None,
                };
                Fill::Ink(reader.data(&data, "alpha", own, 0.0, &SHARE)?)
            }
            "tier" => {
                let own = match *self {
                    Fill::Tier(tier) => Some(tier),
                    _ => None,
                };
                Fill::Tier(reader.data(&data, "tier", own, Tier::Canvas, &ANY)?)
            }
            _ => return reader.refuse("not clear, ink, secondary, tier or accent"),
        };
        Ok(())
    }

    fn write(&self) -> Value {
        match self {
            Fill::Clear => json!("clear"),
            Fill::Ink(alpha) => json!({"kind": "ink", "alpha": alpha.write()}),
            Fill::Secondary => json!("secondary"),
            Fill::Tier(tier) => json!({"kind": "tier", "tier": tier.write()}),
            Fill::Accent => json!("accent"),
        }
    }
}

impl Token for AccentRule {
    fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
        let (kind, data) = reader.choice(value, &["ratio"])?;
        *self = match kind {
            "readable" => AccentRule::Readable,
            "floor" => {
                let own = match *self {
                    AccentRule::Floor { ratio } => Some(ratio),
                    AccentRule::Readable => None,
                };
                AccentRule::Floor {
                    ratio: reader.data(&data, "ratio", own, 1.0, &CONTRAST)?,
                }
            }
            _ => return reader.refuse("not readable or floor"),
        };
        Ok(())
    }

    fn write(&self) -> Value {
        match self {
            AccentRule::Readable => json!("readable"),
            AccentRule::Floor { ratio } => json!({"kind": "floor", "ratio": ratio.write()}),
        }
    }
}

impl Token for MarkGround {
    fn read(&mut self, value: &Value, _: &Range, reader: &mut Reader) -> Result<(), String> {
        let (kind, data) = reader.choice(value, &["tier", "alpha"])?;
        *self = match kind {
            "tier" => {
                let own = match *self {
                    MarkGround::Tier(tier) => Some(tier),
                    MarkGround::Dark { .. } => None,
                };
                MarkGround::Tier(reader.data(&data, "tier", own, Tier::Canvas, &ANY)?)
            }
            "dark" => {
                let own = match *self {
                    MarkGround::Dark { tier, alpha } => Some((tier, alpha)),
                    MarkGround::Tier(_) => None,
                };
                let (tier, alpha) = (own.map(|own| own.0), own.map(|own| own.1));
                MarkGround::Dark {
                    tier: reader.data(&data, "tier", tier, Tier::Canvas, &ANY)?,
                    alpha: reader.data(&data, "alpha", alpha, 0.0, &SHARE)?,
                }
            }
            _ => return reader.refuse("not tier or dark"),
        };
        Ok(())
    }

    fn write(&self) -> Value {
        match self {
            MarkGround::Tier(tier) => json!({"kind": "tier", "tier": tier.write()}),
            MarkGround::Dark { tier, alpha } => {
                json!({"kind": "dark", "tier": tier.write(), "alpha": alpha.write()})
            }
        }
    }
}

/// Whether `spring` nears its target at a rate of at least 1 per second: a
/// slower one keeps the screen redrawing. With stiffness k and damping c the
/// slowest rate is c/2 when c² < 4k, else (c - √(c² - 4k))/2. It is at least
/// 1 exactly when c ≥ 2 and k ≥ c - 1, which needs no difference of two
/// large numbers that are nearly the same.
fn settles(spring: SpringParams) -> bool {
    let (stiffness, damping) = (f64::from(spring.stiffness), f64::from(spring.damping));
    damping >= 2.0 && stiffness >= damping - 1.0
}

/// The text of `palette` that does not read on one of the surfaces it is
/// drawn on, if any: the primary needs 4.5:1, the others 3:1. What went wrong
/// is said in the error ink, and what went well in the success ink. The shell checks its own section the same way.
fn unreadable(palette: &Palette) -> Option<String> {
    let surfaces = [
        ("canvas", palette.canvas),
        ("raised", palette.raised),
        ("control", palette.control),
        ("panel", palette.panel),
    ];
    surfaces.into_iter().find_map(|(surface, color)| {
        [
            ("foreground", palette.foreground, 4.5),
            ("secondary", palette.secondary, 3.0),
            ("tertiary", palette.tertiary, 3.0),
            ("error", palette.error, 3.0),
            ("success", palette.success, 3.0),
        ]
        .into_iter()
        .map(|(text, ink, least)| (text, crate::contrast(ink, color), least))
        .find(|(_, ratio, least)| ratio < least)
        .map(|(text, ratio, least)| {
            format!("{text} on {surface} is {ratio:.2}:1, and text needs {least}:1")
        })
    })
}

/// What a file says, as a log line quotes it: on that line, and at most 80
/// characters of it.
fn quoted(text: &str) -> String {
    let line: Vec<char> = text.escape_debug().take(81).collect();
    match line.get(..79) {
        Some(start) if line.len() > 80 => start.iter().collect::<String>() + "…",
        _ => line.iter().collect(),
    }
}

/// A field's name in a file: `group_gap` is `groupGap`.
fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |name, word| {
        let (initial, rest) = word.split_at(1);
        name + &initial.to_ascii_uppercase() + rest
    })
}

#[cfg(test)]
#[path = "theme_file_tests.rs"]
mod tests;
