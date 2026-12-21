//! The command line, the contract with Denial's shell:
//!
//! `denial-markup [--share] [--fresh] [--scale S] [--from X,Y,W,H] [PATH]`
//!
//! - `--fresh`: the capture is new and may be overwritten.
//! - `--scale S`: the capture's output scale; mark sizes are in capture lp.
//! - `--from X,Y,W,H`: the thumbnail's rectangle in screen lp, for the
//!   opening motion.
//! - `--share`: opens straight into the Share sheet.

use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub share: bool,
    pub fresh: bool,
    pub scale: Option<f32>,
    pub from: Option<[f32; 4]>,
    pub path: Option<PathBuf>,
}

impl Args {
    /// Image pixels per capture lp: `--scale`, else 1.
    pub fn px_per_lp(&self) -> f32 {
        self.scale.unwrap_or(1.0)
    }
}

/// Reads the arguments after the program's name. Unknown flags and bad
/// values are errors, so the shell learns of a broken contract at once.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag.to_owned(), Some(value.to_owned())),
            _ => (arg.clone(), None),
        };
        let mut value = |name: &str| inline.clone().or_else(|| args.next()).ok_or(format!("{name} needs a value"));
        match flag.as_str() {
            "--share" => out.share = true,
            "--fresh" => out.fresh = true,
            "--scale" => {
                let text = value("--scale")?;
                let scale: f32 = text.parse().map_err(|_| format!("--scale {text}: not a number"))?;
                if !(scale.is_finite() && scale > 0.0) {
                    return Err(format!("--scale {text}: must be above 0"));
                }
                out.scale = Some(scale);
            }
            "--from" => {
                let text = value("--from")?;
                let parts: Vec<f32> = text.split(',').map(|part| part.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|_| format!("--from {text}: four numbers X,Y,W,H"))?;
                let [x, y, w, h] = parts[..] else {
                    return Err(format!("--from {text}: four numbers X,Y,W,H"));
                };
                out.from = Some([x, y, w, h]);
            }
            "--" => {
                if let Some(path) = args.next() {
                    out.path = Some(PathBuf::from(path));
                }
            }
            _ if flag.starts_with("--") => return Err(format!("{flag}: unknown option")),
            _ => {
                if out.path.is_some() {
                    return Err(format!("{arg}: one file at a time"));
                }
                out.path = Some(PathBuf::from(arg));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Args, String> {
        parse(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn the_shell_contract_parses() {
        let a = args(&["--share", "--fresh", "--scale", "3", "--from", "16,700,120,260", "/tmp/a b.png"]).unwrap();
        assert!(a.share && a.fresh);
        assert_eq!(a.scale, Some(3.0));
        assert_eq!(a.from, Some([16.0, 700.0, 120.0, 260.0]));
        assert_eq!(a.path, Some(PathBuf::from("/tmp/a b.png")));
        assert_eq!(a.px_per_lp(), 3.0);
    }

    #[test]
    fn values_may_follow_an_equals_sign_and_flags_any_order() {
        let a = args(&["shot.png", "--scale=1.5", "--from=0,0,10,10"]).unwrap();
        assert_eq!(a.scale, Some(1.5));
        assert_eq!(a.path, Some(PathBuf::from("shot.png")));
    }

    #[test]
    fn no_file_opens_the_recent_screenshots() {
        assert_eq!(args(&[]).unwrap(), Args::default());
        assert_eq!(Args::default().px_per_lp(), 1.0);
    }

    #[test]
    fn a_broken_contract_is_an_error() {
        assert!(args(&["--scale"]).is_err());
        assert!(args(&["--scale", "0"]).is_err());
        assert!(args(&["--from", "1,2,3"]).is_err());
        assert!(args(&["--frob"]).is_err());
        assert!(args(&["a.png", "b.png"]).is_err());
        assert_eq!(args(&["--", "--odd.png"]).unwrap().path, Some(PathBuf::from("--odd.png")));
    }
}
