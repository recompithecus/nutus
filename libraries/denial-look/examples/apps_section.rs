//! Writes a theme this build knows as the `apps` section of a theme file:
//! `cargo run -p denial-look --example apps_section -- <id>`.

use denial_look::{theme, theme_file};

fn main() {
    let id = std::env::args().nth(1).unwrap_or("denial".into());
    let Some(theme) = theme::by_id(&id) else {
        eprintln!("no theme {id:?}");
        std::process::exit(1);
    };
    println!("{:#}", theme_file::apps_section(theme));
}
