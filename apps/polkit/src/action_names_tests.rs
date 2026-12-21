//! GPUI registers every action of the program in one table when it starts,
//! and panics on a name it already holds ("Action with name `x::Up` already
//! registered"): then no dialog of this program opens. Each `actions!`
//! namespace here is therefore declared once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir)
        .expect("read the source folder")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_action_namespace_is_declared_once() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("read a source file");
        for line in text.lines().map(str::trim) {
            let Some(rest) = line
                .strip_prefix("gpui::actions!(")
                .or_else(|| line.strip_prefix("actions!("))
            else {
                continue;
            };
            let namespace = rest.split(',').next().unwrap_or_default().trim().to_owned();
            if let Some(first) = seen.insert(namespace.clone(), file.clone()) {
                panic!(
                    "the actions namespace `{namespace}` is declared in {} and {}",
                    first.display(),
                    file.display()
                );
            }
        }
    }
    assert!(seen.contains_key("polkit_dialog"));
}
