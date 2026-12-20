use std::collections::HashSet;

use super::*;

/// The request denial-portal sends for Markup's "Save a copy".
fn save() -> Value {
    json!({
        "type": "request", "schema": 1, "mode": "save",
        "appId": "org.denialwm.Markup", "title": "Save a copy", "acceptLabel": "_Save",
        "modal": true, "multiple": false, "directory": false,
        "filters": [
            {"name": "PNG image", "patterns": [{"kind": "glob", "value": "*.png"}, {"kind": "mime", "value": "image/png"}]},
            {"name": "JPEG image", "patterns": [{"kind": "glob", "value": "*.jpg"}, {"kind": "other", "value": "x"}]}
        ],
        "currentFilter": 0,
        "choices": [
            {"id": "scale", "label": "Size", "options": [{"id": "1", "label": "Full size"}, {"id": "0.5", "label": "Half size"}], "initial": "1"},
            {"id": "flatten", "label": "Flatten layers", "options": [], "initial": "true"}
        ],
        "currentFolder": "/home/simon/Pictures/Screenshots",
        "currentName": "Screenshot-1797720850-373-marked.png",
        "currentFile": null,
        "files": []
    })
}

#[test]
fn a_save_request_decodes() {
    let request = Request::parse(&save()).unwrap();
    assert_eq!(request.mode, Mode::Save);
    assert_eq!(request.app_id, "org.denialwm.Markup");
    assert_eq!(request.title, "Save a copy");
    assert_eq!(request.button_label(), "Save");
    assert_eq!(request.filters.len(), 2);
    assert_eq!(
        request.filters[0].patterns,
        [
            Pattern::Glob("*.png".into()),
            Pattern::Mime("image/png".into())
        ]
    );
    // A pattern of a kind it does not know is left out.
    assert_eq!(request.filters[1].patterns, [Pattern::Glob("*.jpg".into())]);
    assert_eq!(request.current_filter, Some(0));
    assert_eq!(request.choices.len(), 2);
    assert!(!request.choices[0].options.is_empty());
    assert!(request.choices[1].options.is_empty());
    assert_eq!(
        request.start_folder(),
        Some(PathBuf::from("/home/simon/Pictures/Screenshots"))
    );
    assert_eq!(request.start_name(), "Screenshot-1797720850-373-marked.png");
    assert!(!request.starts_at_recent());
    assert!(!request.picks_files());
}

#[test]
fn open_requests_take_their_defaults() {
    let request = Request::parse(&json!({"type": "request", "mode": "open"})).unwrap();
    assert_eq!(request.button_label(), "Open");
    assert!(request.starts_at_recent());
    assert!(request.picks_files());
    assert!(!request.picks_folder());
    let folder =
        Request::parse(&json!({"type": "request", "mode": "open", "directory": true})).unwrap();
    assert_eq!(folder.button_label(), "Select folder");
    assert!(folder.picks_folder());
    assert!(!folder.starts_at_recent());
    let many = Request::parse(
        &json!({"type": "request", "mode": "saveFiles", "files": ["a.jpg", "../b", ""]}),
    )
    .unwrap();
    assert_eq!(many.files, ["a.jpg"]);
    assert_eq!(many.button_label(), "Save here");
    assert!(many.picks_folder());
    // Not a request, or a mode it does not know.
    assert!(Request::parse(&json!({"type": "choices"})).is_none());
    assert!(Request::parse(&json!({"type": "request", "mode": "print"})).is_none());
}

#[test]
fn a_relative_folder_or_a_filter_past_the_list_is_dropped() {
    let request = Request::parse(&json!({
        "type": "request", "mode": "open", "currentFolder": "Pictures", "currentFilter": 3,
        "filters": [{"name": "All", "patterns": []}]
    }))
    .unwrap();
    assert_eq!(request.current_folder, None);
    assert_eq!(request.current_filter, None);
}

#[test]
fn saving_an_existing_file_starts_in_its_folder_with_its_name() {
    let request = Request::parse(&json!({
        "type": "request", "mode": "save", "currentFile": "/home/simon/Documents/notes.txt"
    }))
    .unwrap();
    assert_eq!(
        request.start_folder(),
        Some(PathBuf::from("/home/simon/Documents"))
    );
    assert_eq!(request.start_name(), "notes.txt");
}

#[test]
fn mnemonics_are_dropped() {
    assert_eq!(without_mnemonics("_Open"), "Open");
    assert_eq!(without_mnemonics("_Use this folder"), "Use this folder");
    assert_eq!(without_mnemonics("Save__as"), "Save_as");
    assert_eq!(without_mnemonics("Plain"), "Plain");
}

#[test]
fn the_answer_names_paths_choices_and_the_filter() {
    let message = answer(
        &[PathBuf::from("/home/simon/a b.png")],
        &[("flatten".into(), "false".into())],
        Some(1),
    );
    assert_eq!(message["type"], "answer");
    assert_eq!(message["grant"], true);
    assert_eq!(message["paths"], json!(["/home/simon/a b.png"]));
    assert_eq!(message["choices"], json!({"flatten": "false"}));
    assert_eq!(message["filter"], 1);
    assert_eq!(answer(&[], &[], None)["filter"], Value::Null);
}

#[test]
fn a_taken_name_gets_the_next_number() {
    let taken: HashSet<&str> =
        ["IMG_1.jpg", "IMG_1 (1).jpg", "notes", ".bashrc", "a.tar.gz"].into();
    let is_taken = |name: &str| taken.contains(name);
    assert_eq!(unique_name("IMG_2.jpg", is_taken), "IMG_2.jpg");
    assert_eq!(unique_name("IMG_1.jpg", is_taken), "IMG_1 (2).jpg");
    assert_eq!(unique_name("notes", is_taken), "notes (1)");
    assert_eq!(unique_name(".bashrc", is_taken), ".bashrc (1)");
    assert_eq!(unique_name("a.tar.gz", is_taken), "a.tar (1).gz");
}

#[test]
fn saving_many_never_writes_over_a_name() {
    let files: Vec<String> = ["IMG_1.jpg", "IMG_2.jpg", "IMG_1.jpg", "notes"]
        .map(str::to_owned)
        .into();
    let names = unique_names(&files, ["IMG_1.jpg", "notes", "notes (1)"]);
    assert_eq!(
        names,
        ["IMG_1 (1).jpg", "IMG_2.jpg", "IMG_1 (2).jpg", "notes (2)"]
    );
    // Each one new: none is in the folder, none twice.
    let there = ["IMG_1.jpg", "notes", "notes (1)"];
    assert!(names.iter().all(|name| !there.contains(&name.as_str())));
    let unique: HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
}

#[test]
fn replace_needs_two_presses() {
    assert_eq!(save_press(false, false), SavePress::Write);
    assert_eq!(save_press(true, false), SavePress::Arm);
    assert_eq!(save_press(true, true), SavePress::Write);
}
