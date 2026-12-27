//! GPUI registers every action linked into the program in one table when
//! it starts, and panics on a name it already holds ("Action with name
//! `x::Up` already registered"): then no dialog of this program opens, the
//! password prompt included. The test binary links the same modules as the
//! program, so this reads the very list GPUI loads.

use std::collections::HashSet;

#[test]
fn every_action_name_is_registered_once() {
    let mut seen = HashSet::new();
    let mut twice = Vec::new();
    for action in gpui::generate_list_of_all_registered_actions() {
        for name in std::iter::once(action.name).chain(action.deprecated_aliases.iter().copied()) {
            if !seen.insert(name) {
                twice.push(name);
            }
        }
    }
    assert!(twice.is_empty(), "registered more than once: {twice:?}");
    // The dialogs' own actions are in the list.
    assert!(seen.contains("polkit_dialog::Cancel"));
    assert!(seen.contains("file_chooser::Up"));
    assert!(seen.contains("denial_files::Up"));
}
