//! Putting the edited image on the clipboard.
//!
//! GPUI cannot do it on Wayland at the revision Denial pins: its client
//! offers only text MIME types (`TEXT_MIME_TYPES` in
//! `gpui_platform_linux/src/linux/wayland/client.rs`) and sends only
//! `contents.text()` (`wayland/clipboard.rs`), so `ClipboardItem::new_image`
//! reaches no other app. And Markup closes on Done, while a Wayland
//! selection lives only as long as the client offering it. So the image
//! goes to `wl-copy --type image/png`, which forks and keeps offering it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Something that can take a PNG as the clipboard's contents.
pub trait ImageClipboard: Send + Sync {
    fn copy_png(&self, png: &[u8]) -> Result<(), String>;
}

/// The clipboard through a program that reads the image on stdin.
pub struct Pipe {
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl Pipe {
    /// `wl-copy --type image/png`, when `wl-copy` is on `PATH`.
    pub fn wl_copy() -> Option<Pipe> {
        let path = std::env::var_os("PATH")?;
        let program = find(&path.to_string_lossy(), "wl-copy", |candidate| candidate.is_file())?;
        Some(Pipe { program, args: vec!["--type".into(), "image/png".into()] })
    }
}

/// `name` in the first folder of `path` (a `PATH` value) where it exists.
pub fn find(path: &str, name: &str, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    path.split(':').filter(|dir| !dir.is_empty()).map(|dir| Path::new(dir).join(name)).find(|candidate| exists(candidate))
}

impl ImageClipboard for Pipe {
    fn copy_png(&self, png: &[u8]) -> Result<(), String> {
        let mut child = Command::new(&self.program)
            .args(&self.args)
            .stdin(Stdio::piped())
            // No pipes but stdin: wl-copy's fork inherits them and lives on,
            // so reading one to its end would wait for the next copy.
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("{}: {error}", self.program.display()))?;
        let written = child.stdin.take().map(|mut stdin| stdin.write_all(png));
        // wl-copy's first process exits once its fork holds the image.
        let status = child.wait().map_err(|error| error.to_string())?;
        if let Some(Err(error)) = written {
            return Err(error.to_string());
        }
        if !status.success() {
            return Err(format!("{} failed ({status})", self.program.display()));
        }
        Ok(())
    }
}

/// No way to copy an image here: every copy fails, and the chip says so.
pub struct Unavailable;

impl ImageClipboard for Unavailable {
    fn copy_png(&self, _: &[u8]) -> Result<(), String> {
        Err("wl-copy is not installed".into())
    }
}

/// The clipboard Markup uses: `wl-copy` when it is there.
pub fn system() -> Box<dyn ImageClipboard> {
    match Pipe::wl_copy() {
        Some(pipe) => Box::new(pipe),
        None => Box::new(Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_program_in_the_first_folder_that_has_it() {
        let has = |path: &Path| path == Path::new("/b/wl-copy") || path == Path::new("/c/wl-copy");
        assert_eq!(find("/a::/b:/c", "wl-copy", has), Some(PathBuf::from("/b/wl-copy")));
        assert_eq!(find("/a", "wl-copy", has), None);
    }

    #[test]
    fn the_png_reaches_the_program_on_stdin() {
        let out = std::env::temp_dir().join(format!("markup-clip-{}", std::process::id()));
        let pipe = Pipe { program: "/bin/sh".into(), args: vec!["-c".into(), format!("cat > '{}'", out.display())] };
        pipe.copy_png(b"\x89PNG bytes").unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"\x89PNG bytes");
        std::fs::remove_file(&out).unwrap();
    }

    #[test]
    fn a_failing_program_is_a_failed_copy() {
        let pipe = Pipe { program: "/bin/sh".into(), args: vec!["-c".into(), "cat >/dev/null; exit 1".into()] };
        assert!(pipe.copy_png(b"x").is_err());
        let missing = Pipe { program: "/no/such/wl-copy".into(), args: Vec::new() };
        assert!(missing.copy_png(b"x").is_err());
        assert!(Unavailable.copy_png(b"x").is_err());
    }
}
