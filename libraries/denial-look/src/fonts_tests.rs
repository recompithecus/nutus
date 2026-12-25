use std::fs;
use std::path::PathBuf;

use super::*;

struct Package(PathBuf);

impl Package {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("look-fonts-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        Self(root)
    }

    fn put(&self, name: &str, data: &[u8]) {
        fs::write(self.0.join(FOLDER).join(name), data).unwrap();
    }

    fn read(&self, read: &mut Read) -> Vec<String> {
        let fonts = read.take(versions(Some(&self.0)));
        let name = |font: &ThemeFont| font.version.path.file_name()?.to_str().map(str::to_owned);
        fonts.iter().filter_map(name).collect()
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const NONE: Read = Read {
    fonts: Vec::new(),
    refused: BTreeSet::new(),
    past: BTreeSet::new(),
};

/// A header with one table, and that table's `length` bytes.
fn font(kind: &[u8; 4], length: u32) -> Vec<u8> {
    let mut data = kind.to_vec();
    data.extend([0, 1, 0, 0, 0, 0, 0, 0]);
    data.extend(b"name\0\0\0\0");
    data.extend(28u32.to_be_bytes());
    data.extend(length.to_be_bytes());
    data.resize(28 + length as usize, 0);
    data
}

#[test]
fn a_package_s_fonts_are_its_ttf_and_otf_files() {
    let package = Package::new("kinds");
    package.put("b.otf", &font(b"OTTO", 8));
    package.put("a.TTF", &font(&[0, 1, 0, 0], 8));
    package.put("c.woff2", &font(b"wOF2", 8));
    package.put("licence.txt", b"OFL");
    assert_eq!(package.read(&mut { NONE }), ["a.TTF", "b.otf"]);
    assert!(of(None).is_empty());
    assert!(of(Some(&package.0.join("none"))).is_empty());
}

#[test]
fn a_bad_font_is_left_out_and_the_others_stay() {
    let package = Package::new("bad");
    package.put("empty.ttf", b"");
    package.put("text.ttf", b"this is not a font at all");
    package.put("good.ttf", &font(&[0, 1, 0, 0], 8));
    let whole = font(&[0, 1, 0, 0], 800);
    package.put("cut.ttf", &whole[..400]);
    fs::create_dir(package.0.join("fonts/folder.ttf")).unwrap();
    let mut read = NONE;
    assert_eq!(package.read(&mut read), ["good.ttf"]);
    assert_eq!(read.refused.len(), 3);
    // Mended, it is another version.
    package.put("cut.ttf", &whole);
    assert_eq!(package.read(&mut read), ["cut.ttf", "good.ttf"]);
}

#[test]
fn a_package_has_at_most_eight_fonts_of_eight_mebibytes() {
    let package = Package::new("most");
    for ix in 0..10 {
        package.put(&format!("{ix}.ttf"), &font(b"true", 8));
    }
    assert_eq!(package.read(&mut { NONE }).len(), 8);
    let large = Package::new("large");
    let most = LARGEST as u32 - 28;
    large.put("a.ttf", &font(b"OTTO", most));
    large.put("b.ttf", &font(b"OTTO", most + 1));
    assert_eq!(large.read(&mut { NONE }), ["a.ttf"]);
}

#[test]
fn the_ninth_font_counts_once_one_before_it_goes() {
    let package = Package::new("ninth");
    for ix in 0..9 {
        package.put(&format!("{ix}.ttf"), &font(b"true", 8));
    }
    let mut read = NONE;
    assert_eq!(package.read(&mut read).last().unwrap(), "7.ttf");
    fs::remove_file(package.0.join(FOLDER).join("0.ttf")).unwrap();
    let names = package.read(&mut read);
    assert_eq!((names.len(), names.last().unwrap().as_str()), (8, "8.ttf"));
}

#[test]
fn a_file_is_read_again_only_when_it_is_another() {
    let package = Package::new("again");
    package.put("a.ttf", &font(b"OTTO", 8));
    let mut read = NONE;
    let first = read.take(versions(Some(&package.0)));
    let again = read.take(versions(Some(&package.0)));
    assert!(Arc::ptr_eq(&first[0].data, &again[0].data));
    assert_eq!(first, again);
    package.put("a.ttf", &font(b"OTTO", 9));
    assert_ne!(read.take(versions(Some(&package.0))), first);
}

/// A font with a `name` table alone: each name's platform, id and text.
fn named(names: &[(u16, u16, &str)]) -> Vec<u8> {
    let (mut records, mut texts) = (Vec::new(), Vec::new());
    for &(platform, id, text) in names {
        let text: Vec<u8> = match platform {
            1 => text.bytes().collect(),
            _ => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        };
        for field in [platform, 1, 0, id, text.len() as u16, texts.len() as u16] {
            records.extend(field.to_be_bytes());
        }
        texts.extend(text);
    }
    let mut table = Vec::new();
    for field in [0, names.len() as u16, 6 + records.len() as u16] {
        table.extend(field.to_be_bytes());
    }
    table.extend(records);
    table.extend(texts);
    let mut font = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    font.extend(b"name");
    for field in [0, 28, table.len() as u32] {
        font.extend(u32::to_be_bytes(field));
    }
    font.extend(table);
    font
}

#[test]
fn a_font_says_every_name_of_its_family() {
    let font = named(&[
        (3, 1, "Dusk Sans"),
        (3, 2, "Bold"),
        (1, 1, "Dusk Sans"),
        (3, 16, "Noto Sans"),
    ]);
    assert!(is_sfnt(&font));
    assert_eq!(families(&font).unwrap(), ["Dusk Sans", "Noto Sans"]);
    // A name that runs out of the font: none of them can be trusted.
    assert_eq!(families(&font[..font.len() - 4]), None);
}
