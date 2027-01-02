//! A look whose theme is a package with a font of its own. Each test file is
//! a process of its own: what GPUI was given stays with a process.

use std::fs;

use denial_look::Look;

/// A TrueType font with a name alone.
fn font(family: &str) -> Vec<u8> {
    let text: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut table: Vec<u8> = Vec::new();
    for field in [0, 1, 18, 3, 1, 0x409, 1, text.len() as u16, 0] {
        table.extend(field.to_be_bytes());
    }
    table.extend(text);
    let mut font = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    font.extend(b"name\0\0\0\0");
    font.extend(28u32.to_be_bytes());
    font.extend((table.len() as u32).to_be_bytes());
    font.extend(table);
    font
}

pub fn look_with_a_package() -> Look {
    let root = std::env::temp_dir().join(format!("denial-faces-{}", std::process::id()));
    let package = root.join("data/denial/themes/dusk");
    fs::create_dir_all(package.join("fonts")).unwrap();
    fs::create_dir_all(root.join("run/denial")).unwrap();
    let theme = r#"{"format": 1, "id": "dusk", "apps": {"fonts": ["Dusk Sans"]}}"#;
    fs::write(package.join("theme.json"), theme).unwrap();
    fs::write(package.join("fonts/dusk.ttf"), font("Dusk Sans")).unwrap();
    let settings = r#"{"appearance": {"theme": "dusk"}}"#;
    fs::write(root.join("run/denial/settings.json"), settings).unwrap();
    // SAFETY: the file's one test calls this before it starts anything.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", root.join("data"));
        std::env::set_var("XDG_DATA_DIRS", "/nowhere");
        std::env::set_var("XDG_RUNTIME_DIR", root.join("run"));
    }
    let look = Look::load();
    fs::remove_dir_all(root).unwrap();
    assert_eq!(look.theme.id, "dusk");
    assert_eq!(look.theme_fonts.len(), 1);
    look
}
