use std::process::ExitCode;

use quota_widget::provider::{self, End, Options};

const USAGE: &str = "usage: denial-quota-widget [--url URL]";

/// The compositor will not have this provider, now or on a restart. The unit
/// does not start it again after this (`RestartPreventExitStatus`).
const NOT_WANTED: u8 = 3;

fn main() -> ExitCode {
    quota_widget::log::to_stderr();
    let mut options = Options::from_env();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match (argument.as_str(), arguments.next()) {
            ("--url", Some(url)) => options.url = url,
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    match provider::run(options) {
        Ok(End::NotWanted(why)) => {
            eprintln!("denial-quota-widget: {why}");
            ExitCode::from(NOT_WANTED)
        }
        Err(error) => {
            eprintln!("denial-quota-widget: {error}");
            ExitCode::FAILURE
        }
    }
}
