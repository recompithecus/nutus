//! The three commands: each prints its report (JSON or one line) and
//! returns the exit code.

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use denial_ocr::Chain;
use denial_privacy::check::{self, Mode};
use denial_privacy::conditions::Sysfs;
use denial_privacy::files::{self, FileError, HideJob};
use denial_privacy::originals::{self, Store};
use denial_privacy::recent::{Entry, Recent};
use denial_privacy::report::{self, CheckReport, Find, Status};
use denial_privacy::{pixels, settings, words};

use crate::args::Args;
use crate::{EXIT_FILE, EXIT_NO_ORIGINAL, EXIT_READ_FAILED, EXIT_USAGE};

fn print<T: serde::Serialize>(args: &Args, value: &T, line: String) {
    if args.json {
        println!("{}", serde_json::to_string(value).unwrap_or_default());
    } else {
        println!("{line}");
    }
}

fn file_error(e: FileError) -> i32 {
    eprintln!("denial-redact: {e}");
    EXIT_FILE
}

fn abs(path: &Path) -> String {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).display().to_string()
}

/// Reads the file and checks it; the report and the image.
fn read_and_check(args: &Args, mode: Mode) -> Result<CheckReport, FileError> {
    let start = Instant::now();
    files::prune(Store::user().as_ref());
    let bytes = std::fs::read(&args.path).map_err(|e| FileError(format!("cannot read {}: {e}", args.path.display())))?;
    let img = files::decode(&bytes, &args.path)?;
    let user = settings::load();
    let mut chain = Chain::new(check::readers(mode));
    let checked = check::check(&img, args.context, mode, &user, &Sysfs::default(), &mut chain);
    let mut preview = None;
    if checked.status == Status::Found
        && let Some(out) = &args.preview
    {
        let hidden = pixels::hide_boxes(&img, &report::all_boxes(&checked.finds), args.scale);
        let png = files::encode(&hidden, Path::new("preview.png"))?;
        originals::write_private(out, &png).map_err(|e| FileError(format!("cannot write {}: {e}", out.display())))?;
        preview = Some(abs(out));
    }
    let total = start.elapsed().as_millis() as u32;
    Ok(check::report(&abs(&args.path), &img, args.context, checked, total, preview))
}

fn note(r: &CheckReport) {
    if r.status == Status::Off {
        return;
    }
    Recent::note(Entry {
        at_ms: originals::now_ms(),
        context: r.context,
        status: r.status,
        count: r.count,
        read_by: r.read_by.clone(),
        ms: r.timing.read_ms,
        code: r.skip.as_ref().map(|s| s.code.clone()),
        reason: r.skip.as_ref().map(|s| s.reason.clone()),
    });
}

fn check_line(r: &CheckReport) -> String {
    match (&r.title, &r.skip) {
        (Some(title), _) => format!("{title}: {} (read by {}, {} ms)", r.kinds_text.clone().unwrap_or_default(), r.read_by.clone().unwrap_or_default(), r.timing.read_ms.unwrap_or(0)),
        (None, Some(skip)) => format!("not checked: {}", skip.reason),
        (None, None) => format!("nothing found (read by {})", r.read_by.clone().unwrap_or_default()),
    }
}

pub fn check(args: &Args) -> i32 {
    let mode = if args.interactive { Mode::Interactive } else { Mode::Automatic };
    match read_and_check(args, mode) {
        Ok(r) => {
            note(&r);
            print(args, &r, check_line(&r));
            0
        }
        Err(e) => file_error(e),
    }
}

/// The finds `--boxes` names, from a file or stdin.
fn boxes_from(arg: &str) -> Result<Vec<Find>, String> {
    let mut text = String::new();
    if arg == "-" {
        std::io::stdin().read_to_string(&mut text).map_err(|e| format!("--boxes: reading stdin: {e}"))?;
    } else {
        text = std::fs::read_to_string(arg).map_err(|e| format!("--boxes {arg}: {e}"))?;
    }
    report::parse_finds(&text)
}

pub fn hide(args: &Args) -> i32 {
    let (finds, read_by, read_ms) = match &args.boxes {
        Some(arg) => match boxes_from(arg) {
            Ok(f) => (f, None, None),
            Err(e) => {
                eprintln!("denial-redact: {e}");
                return EXIT_USAGE;
            }
        },
        None => match read_and_check(args, Mode::Interactive) {
            Ok(r) if r.status == Status::Failed => {
                let mut out = failed_report(args);
                out.timing.total_ms = r.timing.total_ms;
                out.skip = r.skip.clone();
                print(args, &out, format!("not hidden: {}", r.skip.map(|s| s.reason).unwrap_or_default()));
                return EXIT_READ_FAILED;
            }
            Ok(r) => (r.finds, r.read_by, r.timing.read_ms),
            Err(e) => return file_error(e),
        },
    };
    let store = Store::user();
    let job = HideJob { path: &args.path, finds: &finds, px_per_lp: args.scale, keep_original: args.keep_original, context: args.context, read_by, read_ms };
    match files::hide_file(&job, store.as_ref()) {
        Ok(r) => {
            let line = if r.status == Status::Hidden { words::hidden(r.count) } else { "nothing to hide".into() };
            print(args, &r, line);
            0
        }
        Err(e) => file_error(e),
    }
}

/// Hide's report when the read it ran failed: the file is unchanged.
fn failed_report(args: &Args) -> report::HideReport {
    report::HideReport { v: report::VERSION, command: "hide".into(), status: Status::Failed, path: abs(&args.path), count: 0, sha256: None, original: None, timing: Default::default(), skip: None }
}

pub fn restore(args: &Args) -> i32 {
    match files::restore_file(&args.path, args.context, Store::user().as_ref()) {
        Ok(r) if r.status == Status::NoOriginal => {
            print(args, &r, "no kept original for this file".into());
            EXIT_NO_ORIGINAL
        }
        Ok(r) => {
            print(args, &r, format!("{} shown again", r.count));
            0
        }
        Err(e) => file_error(e),
    }
}
