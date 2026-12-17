//! Invoked by pkexec, which selects the policy by executable and argv[1].
#[path = "../helper.rs"]
mod helper;
#[path = "../operation.rs"]
mod operation;
/// Errors go to stderr as one sentence, which Tasks shows as it is.
fn main() {
    if let Err(e) = helper::run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
