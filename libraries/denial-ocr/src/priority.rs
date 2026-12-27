//! Foreground readers hold a shared lease for the read, including CPU stages.
//! Background workers only probe; they never hold up a foreground reader.
use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

fn open(dir: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("denial-npu-foreground"))
}
fn runtime() -> io::Result<File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    open(Path::new(&dir))
}
pub fn foreground() -> io::Result<File> {
    let f = runtime()?;
    f.lock_shared()?;
    Ok(f)
}
pub fn available() -> bool {
    runtime().is_ok_and(|f| f.try_lock().is_ok())
}

#[test]
fn a_probe_never_blocks_a_second_reader() {
    let dir = std::env::temp_dir().join(format!("priority-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let a = open(&dir).unwrap();
    let b = open(&dir).unwrap();
    let probe = open(&dir).unwrap();
    a.lock_shared().unwrap();
    b.try_lock_shared().unwrap();
    assert!(probe.try_lock().is_err());
    drop(a);
    assert!(probe.try_lock().is_err());
    drop(b);
    probe.try_lock().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
