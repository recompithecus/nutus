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

/// One of the app's choices. Without options it is a boolean, "true" or
/// "false".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub options: Vec<(String, String)>,
    pub initial: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub mode: Mode,
    pub app_id: String,
    pub title: String,
    accept_label: String,
    pub multiple: bool,
    pub directory: bool,
    pub filters: Vec<Filter>,
    pub current_filter: Option<usize>,
    pub choices: Vec<Choice>,
    pub current_folder: Option<PathBuf>,
    pub current_name: String,
    pub current_file: Option<PathBuf>,
    /// For [`Mode::SaveFiles`], the names to save.
    pub files: Vec<String>,
}

impl Request {
    /// The request in `message`, or nothing when it is not one.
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
        let path = |key: &str| {
            message[key]
                .as_str()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let list = |key: &str| message[key].as_array().cloned().unwrap_or_default();
        let filters: Vec<Filter> = list("filters").iter().filter_map(filter).collect();
        let current_filter = message["currentFilter"]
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
            current_filter,
            choices: list("choices").iter().filter_map(choice).collect(),
            current_folder: path("currentFolder"),
            current_name: text("currentName"),
            current_file: path("currentFile"),
            files: list("files")
                .iter()
                .filter_map(Value::as_str)
                .filter(|name| plain_name(name))
                .map(str::to_owned)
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
        self.current_folder.is_none() && self.picks_files()
    }

    /// The folder an existing file is in, when saving it again.
    pub fn start_folder(&self) -> Option<PathBuf> {
        self.current_folder.clone().or_else(|| {
            self.current_file
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
    }

    /// The name the field starts with: the app's, else the current file's.
    pub fn start_name(&self) -> String {
        if !self.current_name.is_empty() {
            return self.current_name.clone();
        }
        self.current_file
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

fn filter(value: &Value) -> Option<Filter> {
    let patterns = value["patterns"]
        .as_array()?
        .iter()
        .filter_map(|pattern| {
            let text = pattern["value"].as_str()?.to_owned();
            match pattern["kind"].as_str()? {
                "glob" => Some(Pattern::Glob(text)),
                "mime" => Some(Pattern::Mime(text)),
                _ => None,
            }
        })
        .collect();
    Some(Filter {
        name: value["name"].as_str()?.to_owned(),
        patterns,
    })
}

fn choice(value: &Value) -> Option<Choice> {
    let options = value["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|option| {
            Some((
                option["id"].as_str()?.to_owned(),
                option["label"].as_str()?.to_owned(),
            ))
        })
        .collect();
    Some(Choice {
        id: value["id"].as_str()?.to_owned(),
        label: value["label"].as_str().unwrap_or_default().to_owned(),
        options,
        initial: value["initial"].as_str().unwrap_or_default().to_owned(),
    })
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
