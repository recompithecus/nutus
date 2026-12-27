//! The pictures the widget picker shows, drawn when it asks: an example
//! reading in the look of the moment.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use super::PROVIDER_ID;
use crate::board::Face;
use crate::canvas::Fonts;
use crate::lanes::{self, Tile};
use crate::quota::Reading;
use crate::style::Style;

/// The shell reads no larger picture.
const LARGEST: u32 = 2048;

/// Each kind and its `preview_key`, as `packaging/manifest.json` has them.
/// A new drawing takes new keys.
const KINDS: [(&str, &str); 2] = [
    ("quota.lanes.4x2", "lanes-4x2-1"),
    ("quota.lanes.2x2", "lanes-2x2-1"),
];

fn folder(cache: &Path) -> PathBuf {
    cache.join("denial/widget-previews").join(PROVIDER_ID)
}

/// Draws `kind` at `width` by `height` physical pixels into the cache.
pub fn write(
    cache: &Path,
    kind: &str,
    (width, height): (u32, u32),
    scale: f32,
    fonts: &mut Fonts,
    style: &Style,
) -> io::Result<()> {
    let refused = |why: &str| io::Error::new(io::ErrorKind::InvalidInput, why.to_owned());
    let key = KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .ok_or_else(|| refused("unknown kind"))?
        .1;
    if !(1..=LARGEST).contains(&width) || !(1..=LARGEST).contains(&height) || scale <= 0.0 {
        return Err(refused("no size for a preview"));
    }
    let logical = |physical: u32| ((physical as f32 / scale).round() as u32).max(1);
    let tile = Tile {
        width: logical(width),
        height: logical(height),
        // Drawn to the pixel: the shell looks for the size it asked for.
        scale: width as f32 / logical(width) as f32,
    };
    let picture = lanes::draw_sized(fonts, style, &example(), tile, (width, height))
        .ok_or_else(|| refused("no picture"))?;
    let png = picture.encode_png().map_err(io::Error::other)?;

    let folder = folder(cache);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    let name = format!("{key}-{width}x{height}.png");
    let part = folder.join(format!(".{name}.part"));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&part)?;
    file.write_all(&png)?;
    fs::rename(part, folder.join(name))
}

/// Removes every preview: they are in an older look.
pub fn forget(cache: &Path) {
    match fs::remove_dir_all(folder(cache)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            eprintln!("quota widget: old previews stay: {error}");
        }
        _ => {}
    }
}

fn example() -> Face {
    let (body, now) = crate::EXAMPLE;
    let reading = Reading::parse(body).expect("the example is a reading");
    let now = now.parse().expect("the example's time is one");
    Face::new(Some(&reading), None, now).expect("a reading has a face")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = include_str!("../../packaging/manifest.json");
    const POLICY: &str = include_str!("../../packaging/provider.json");

    #[test]
    fn the_catalog_names_these_kinds_and_keys() {
        let manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(manifest["provider"], PROVIDER_ID);
        let listed: Vec<(&str, &str)> = manifest["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|widget| {
                let text = |key: &str| widget[key].as_str().unwrap();
                (text("kind"), text("preview_key"))
            })
            .collect();
        assert_eq!(listed, KINDS);
        let policy: serde_json::Value = serde_json::from_str(POLICY).unwrap();
        assert_eq!(policy["provider"], PROVIDER_ID);
    }

    #[test]
    fn a_preview_has_the_name_and_size_the_shell_looks_for() {
        let cache = std::env::temp_dir().join(format!("quota-widget-{}", std::process::id()));
        let style = Style::of(&denial_look::Look::from_settings(&serde_json::Value::Null));
        let mut fonts = Fonts::default();
        let mut draw = |kind, size| write(&cache, kind, size, 2.25, &mut fonts, &style);
        draw("quota.lanes.2x2", (533, 671)).unwrap();
        let file = folder(&cache).join("lanes-2x2-1-533x671.png");
        let picture = tiny_skia::Pixmap::load_png(&file).unwrap();
        assert_eq!((picture.width(), picture.height()), (533, 671));
        assert!(draw("quota.other", (533, 671)).is_err());
        assert!(draw("quota.lanes.2x2", (4096, 10)).is_err());
        forget(&cache);
        assert!(!file.exists());
        fs::remove_dir_all(cache).unwrap();
    }
}
