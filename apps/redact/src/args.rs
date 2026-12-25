//! The command line: `denial-redact check|hide|restore <png> [options]`.
//! Unknown flags and bad values are errors (exit 2), so a caller learns
//! of a broken contract at once.

use std::path::PathBuf;

use denial_privacy::settings::Context;

pub const USAGE: &str = "usage: denial-redact check <png> [--json] [--context screenshot|share|markup] [--interactive] [--preview OUT.png] [--scale S]
       denial-redact hide <png> [--json] [--keep-original] [--boxes FILE|-] [--scale S] [--context C]
       denial-redact restore <png> [--json] [--context C]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Check,
    Hide,
    Restore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    pub command: Command,
    pub path: PathBuf,
    pub json: bool,
    pub context: Context,
    pub interactive: bool,
    pub preview: Option<PathBuf>,
    pub scale: f32,
    pub keep_original: bool,
    /// `--boxes`: a file, or `-` for stdin.
    pub boxes: Option<String>,
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = args.into_iter();
    let command = match args.next().as_deref() {
        Some("check") => Command::Check,
        Some("hide") => Command::Hide,
        Some("restore") => Command::Restore,
        Some(other) => return Err(format!("unknown command {other}")),
        None => return Err("no command".into()),
    };
    let mut out = Args { command, path: PathBuf::new(), json: false, context: Context::Screenshot, interactive: false, preview: None, scale: 1.0, keep_original: false, boxes: None };
    let mut path: Option<PathBuf> = None;
    let only = |flag: &str, allowed: &[Command]| if allowed.contains(&command) { Ok(()) } else { Err(format!("{flag} does not go with this command")) };
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_owned(), Some(v.to_owned())),
            _ => (arg.clone(), None),
        };
        let mut value = |name: &str| inline.clone().or_else(|| args.next()).ok_or(format!("{name} needs a value"));
        match flag.as_str() {
            "--json" => out.json = true,
            "--context" => {
                let v = value("--context")?;
                out.context = Context::from_name(&v).ok_or(format!("--context {v}: screenshot, share or markup"))?;
            }
            "--interactive" => {
                only("--interactive", &[Command::Check])?;
                out.interactive = true;
            }
            "--preview" => {
                only("--preview", &[Command::Check])?;
                out.preview = Some(PathBuf::from(value("--preview")?));
            }
            "--scale" => {
                only("--scale", &[Command::Check, Command::Hide])?;
                let v = value("--scale")?;
                let s: f32 = v.parse().map_err(|_| format!("--scale {v}: not a number"))?;
                if !(s.is_finite() && s > 0.0) {
                    return Err(format!("--scale {v}: must be above 0"));
                }
                out.scale = s;
            }
            "--keep-original" => {
                only("--keep-original", &[Command::Hide])?;
                out.keep_original = true;
            }
            "--boxes" => {
                only("--boxes", &[Command::Hide])?;
                out.boxes = Some(value("--boxes")?);
            }
            f if f.starts_with("--") => return Err(format!("unknown flag {f}")),
            _ if path.is_some() => return Err(format!("one path only: {arg}")),
            _ => path = Some(PathBuf::from(arg)),
        }
    }
    out.path = path.ok_or("no path")?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Args, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn the_contracts_forms_parse() {
        let a = p("check /x.png --json --context share --preview=/p.png --scale 2.25").unwrap();
        assert_eq!((a.command, a.json, a.context, a.scale), (Command::Check, true, Context::Share, 2.25));
        assert_eq!(a.preview, Some(PathBuf::from("/p.png")));
        let a = p("hide /x.png --keep-original --boxes - --json").unwrap();
        assert!(a.keep_original);
        assert_eq!(a.boxes.as_deref(), Some("-"));
        assert_eq!(a.context, Context::Screenshot);
        assert_eq!(p("restore x.png").unwrap().command, Command::Restore);
    }

    #[test]
    fn a_broken_contract_is_an_error() {
        for bad in ["", "check", "look x.png", "check x.png y.png", "check x.png --frob", "check x.png --keep-original", "hide x.png --interactive", "check x.png --scale 0", "check x.png --context camera", "restore x.png --boxes -", "hide x.png --scale"] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }
}
