//! denial-redact: the automatic private-details check for Denial's shell
//! and apps. `check` reads an image and says what to hide, `hide` hides it
//! in place (and keeps the original 24 h), `restore` puts it back. The
//! contract (arguments, JSON, exit codes) is in this app's README.

mod args;
mod run;

use args::{Args, Command, USAGE};

/// Exit codes of the contract.
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_FILE: i32 = 3;
pub const EXIT_NO_ORIGINAL: i32 = 4;
pub const EXIT_READ_FAILED: i32 = 5;

fn main() {
    let args: Args = match args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("denial-redact: {error}");
            eprintln!("{USAGE}");
            std::process::exit(EXIT_USAGE);
        }
    };
    let code = match args.command {
        Command::Check => run::check(&args),
        Command::Hide => run::hide(&args),
        Command::Restore => run::restore(&args),
    };
    std::process::exit(code);
}
