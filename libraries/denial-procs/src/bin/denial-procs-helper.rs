//! Invoked by pkexec, which selects the policy by executable and argv[1].
#[path = "../helper.rs"]
mod helper;
#[path = "../operation.rs"]
mod operation;
fn main() -> std::io::Result<()> {
    helper::run()
}
