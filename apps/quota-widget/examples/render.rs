//! Draws a tile to a PNG, without a compositor.
//!
//!     cargo run --example render -- WIDTHxHEIGHT SCALE OUT.png [READING.json NOW [offline]]
//!
//! In the look of the session or of `$XDG_CONFIG_HOME/denial/settings.json`.
//! Without a reading it draws the example; `-` for one draws none.

use quota_widget::board::{Face, Trouble};
use quota_widget::lanes::{self, Tile};
use quota_widget::quota::Reading;
use quota_widget::style::Style;
use quota_widget::{EXAMPLE, Fonts};

fn main() {
    quota_widget::log::to_stderr();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [size, scale, out, rest @ ..] = &arguments[..] else {
        panic!("WIDTHxHEIGHT SCALE OUT.png [READING.json NOW [offline]]");
    };
    let (width, height) = size.split_once('x').expect("WIDTHxHEIGHT");
    let tile = Tile {
        width: width.parse().expect("a width"),
        height: height.parse().expect("a height"),
        scale: scale.parse().expect("a scale"),
    };
    let (body, now) = match rest {
        [] => (Some(EXAMPLE.0.to_owned()), EXAMPLE.1),
        [file, now, ..] if file == "-" => (None, now.as_str()),
        [file, now, ..] => (
            Some(std::fs::read_to_string(file).expect(file)),
            now.as_str(),
        ),
        [_] => panic!("a reading needs a time"),
    };
    let reading = body.map(|body| Reading::parse(&body).expect("a reading"));
    let trouble = rest.get(2).map(|_| Trouble::Unreachable);
    let face = Face::new(reading.as_ref(), trouble, now.parse().expect("a time"))
        .expect("a reading, or offline");
    let style = Style::of(&denial_look::Look::load());
    let started = std::time::Instant::now();
    let mut fonts = Fonts::default();
    let ready = started.elapsed();
    let picture = lanes::draw(&mut fonts, &style, &face, tile).expect("a size");
    println!("fonts {ready:?}, picture {:?}", started.elapsed() - ready);
    picture.save_png(out).expect(out);
}
