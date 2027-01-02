//! What denial-portal asks (its `request`, schema 1) and what the dialog
//! answers. Pure: no files, no window.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// What the app asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One file, or several with `multiple`, or a folder with `directory`.
    Open,
    /// One file to write, named in the name field.
    Save,
    /// A folder to write the request's `files` into.
    SaveFiles,
}

/// One pattern of a filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Glob(String),
    Mime(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub name: String,
    pub patterns: Vec<Pattern>,
}

/// One of the app's choices, as Access has them too: without options a
/// boolean, "true" or "false". `value` is where it starts; the portal
/// gives every choice one.
pub use super::super::choice::Choice;

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub mode: Mode,
    pub app_id: String,
    pub title: String,
    accept_label: String,
    pub multiple: bool,
    pub directory: bool,
    pub filters: Vec<Filter>,
    /// The filter the app has on, an index into `filters`.
    pub filter: Option<usize>,
    pub choices: Vec<Choice>,
    /// Where the dialog opens; the portal folds a file being saved again
    /// into its folder and `name`.
    pub folder: Option<PathBuf>,
    /// The name the field starts with, to save one file.
    pub name: String,
    /// For [`Mode::SaveFiles`], the names to save.
    pub files: Vec<String>,
}

impl Request {
    /// The request in `message` (denial-portal's `file_chooser.rs`), or
    /// nothing when it is not one.
    pub fn parse(message: &Value) -> Option<Self> {
        if message["type"] != "request" {
            return None;
        }
        let mode = match message["mode"].as_str()? {
            "open" => Mode::Open,
            "save" => Mode::Save,
            "saveFiles" => Mode::SaveFiles,
            _ => return None,
        };
        let text = |key: &str| message[key].as_str().unwrap_or_default().to_owned();
        let flag = |key: &str| message[key].as_bool().unwrap_or(false);
        let list = |key: &str| message[key].as_array().cloned().unwrap_or_default();
        let filters: Vec<Filter> = list("filters").iter().filter_map(filter).collect();
        let filter = message["filter"]
            .as_u64()
            .and_then(|index| usize::try_from(index).ok())
            .filter(|index| *index < filters.len());
        Some(Self {
            mode,
            app_id: text("appId"),
            title: text("title"),
            accept_label: text("acceptLabel"),
            multiple: mode == Mode::Open && flag("multiple"),
            directory: mode == Mode::Open && flag("directory"),
            filters,
            filter,
            choices: Choice::parse(&message["choices"]),
            folder: message["folder"]
                .as_str()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute()),
            name: text("name"),
            // One path per name comes back, so none is dropped: a name that
            // is not one plain file name takes its last part, or "Untitled".
            files: list("files")
                .iter()
                .filter_map(Value::as_str)
                .map(own_name)
                .collect(),
        })
    }

    /// The one button's label: the app's, its mnemonic underscores dropped,
    /// else what the button does.
    pub fn button_label(&self) -> String {
        let label = without_mnemonics(&self.accept_label);
        if !label.trim().is_empty() {
            return label;
        }
        match self.mode {
            Mode::Open if self.directory => "Select folder",
            Mode::Open => "Open",
            Mode::Save => "Save",
            Mode::SaveFiles => "Save here",
        }
        .to_owned()
    }

    /// The request answers with the folder shown, not a file in it.
    pub fn picks_folder(&self) -> bool {
        self.directory || self.mode == Mode::SaveFiles
    }

    /// Files in the list can be picked.
    pub fn picks_files(&self) -> bool {
        self.mode == Mode::Open && !self.directory
    }

    /// Where the dialog opens when the app names no folder: Recent to open
    /// files, Home otherwise.
    pub fn starts_at_recent(&self) -> bool {
        self.folder.is_none() && self.picks_files()
    }
}

fn filter(value: &Value) -> Option<Filter> {
    let strings = |key: &str| {
        value[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let patterns = strings("globs")
        .into_iter()
        .map(Pattern::Glob)
        .chain(strings("mimes").into_iter().map(Pattern::Mime))
        .collect();
    Some(Filter {
        name: value["name"].as_str()?.to_owned(),
        patterns,
    })
}

/// `file`'s own name, as upstream's chooser takes it: its last part when it
/// is a plain name, else "Untitled".
fn own_name(file: &str) -> String {
    Path::new(file)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| plain_name(name))
        .unwrap_or("Untitled")
        .to_owned()
}

/// A name that is one path component.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && name != "." && name != ".." && !name.contains('\0')
}

/// `label` without GTK's mnemonic underscores: "_Save" reads "Save", "__"
/// one underscore.
pub fn without_mnemonics(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c == '_' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The answer: `paths`, each absolute, the app's choices as the user left
/// them, and the filter shown.
pub fn answer(paths: &[PathBuf], choices: &[(String, String)], filter: Option<usize>) -> Value {
    let choices: Map<String, Value> = choices
        .iter()
        .map(|(id, value)| (id.clone(), Value::from(value.clone())))
        .collect();
    json!({
        "type": "answer",
        "grant": true,
        "paths": paths.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>(),
        "choices": choices,
        "filter": filter,
    })
}

/// The name `name` gets in a folder where `taken` says which names are
/// there: itself while free, else "stem (1).ext", then "(2)" and on, the
/// first that is free. A name without an extension takes " (1)" at its
/// end; a leading dot is not an extension.
pub fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    (1..)
        .map(|n| format!("{stem} ({n}){extension}"))
        .find(|candidate| !taken(candidate))
        .expect("an unused number")
}

/// The names `files` take in a folder that holds `there`: each its own
/// while free, else the next " (n)", taken by a file there or by an
/// earlier one of the same call. Never a name that is there.
pub fn unique_names<'a>(files: &[String], there: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut taken: std::collections::HashSet<String> =
        there.into_iter().map(str::to_owned).collect();
    files
        .iter()
        .map(|name| {
            let unique = unique_name(name, |candidate| taken.contains(candidate));
            taken.insert(unique.clone());
            unique
        })
        .collect()
}

/// What a press of Save does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavePress {
    /// The name is free, or Replace was armed: the answer goes.
    Write,
    /// The name is taken: the button arms to Replace, and says so.
    Arm,
}

pub fn save_press(taken: bool, armed: bool) -> SavePress {
    if taken && !armed {
        SavePress::Arm
    } else {
        SavePress::Write
    }
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
