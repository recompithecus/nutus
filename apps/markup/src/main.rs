//! Markup: a screenshot markup editor for Denial.

mod apps;
mod cli;
mod clipboard;
mod crop;
mod doc;
mod drafts;
mod font;
mod geom;
mod marks;
mod plan;
mod raster;
mod redact;
mod save;
mod shots;
mod style;
mod text;
mod view;

fn main() {
    let args = match cli::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("denial-markup: {error}");
            std::process::exit(2);
        }
    };
    let _ = args;
}
