use std::collections::HashSet;

use super::*;

/// A phone set up as asama is: no `user-dirs.dirs`, two bookmarks, and of
/// the XDG folders only Downloads, Pictures and Videos.
fn asama() -> (Sources, HashSet<PathBuf>) {
    let home = PathBuf::from("/home/simon");
    let sources = Sources {
        home: home.clone(),
        config: home.join(".config"),
        user_dirs: None,
        bookmarks: Some(
            "file:///home/simon/Pictures/Camera\nfile:///home/simon/Pictures/Screenshots\n".into(),
        ),
        device: "Phone storage".into(),
        device_free: Some(544_000_000_000),
    };
    let there = [
        "/home/simon",
        "/home/simon/Downloads",
        "/home/simon/Pictures",
        "/home/simon/Pictures/Camera",
        "/home/simon/Pictures/Screenshots",
        "/home/simon/Videos",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    (sources, there)
}

fn names(places: &[Place]) -> Vec<&str> {
    places.iter().map(|place| place.name.as_str()).collect()
}

#[test]
fn places_list_what_exists_in_their_order() {
    let (sources, there) = asama();
    let places = places(&sources, |path| there.contains(path));
    assert_eq!(
        names(&places),
        [
            "Recent",
            "Home",
            "Downloads",
            "Pictures",
            "Videos",
            "Camera",
            "Screenshots",
            "Phone storage"
        ]
    );
    assert_eq!(places[5].group, Group::Bookmarks);
    assert_eq!(places[7].group, Group::Drives);
    assert_eq!(places[7].value, "544 GB free");
}

#[test]
fn user_dirs_name_the_folders_and_can_turn_one_off() {
    let home = Path::new("/home/simon");
    let text = "# comment\nXDG_DOWNLOAD_DIR=\"$HOME/Fetched\"\nXDG_MUSIC_DIR=\"$HOME/\"\nXDG_PICTURES_DIR=\"/media/photos\"\n";
    let folders = xdg_folders(home, Some(text));
    let paths: Vec<_> = folders
        .iter()
        .map(|(path, name, _)| (path.to_str().unwrap(), *name))
        .collect();
    assert_eq!(
        paths,
        [
            ("/home/simon/Documents", "Documents"),
            ("/home/simon/Fetched", "Downloads"),
            ("/media/photos", "Pictures"),
            ("/home/simon/Videos", "Videos"),
        ]
    );
}

#[test]
fn bookmarks_take_their_labels_and_decode_their_paths() {
    let text = "file:///home/simon/My%20Pictures Photos\nfile:///home/simon/Games\nsftp://host/share Server\n\n";
    assert_eq!(
        bookmarks(text),
        [
            (
                PathBuf::from("/home/simon/My Pictures"),
                "Photos".to_owned()
            ),
            (PathBuf::from("/home/simon/Games"), "Games".to_owned()),
        ]
    );
}

#[test]
fn a_bookmark_is_not_a_crumb_root() {
    let (sources, there) = asama();
    let places = places(&sources, |path| there.contains(path));
    let screenshots = Location::Folder("/home/simon/Pictures/Screenshots".into());
    let crumbs = crumbs(&places, &screenshots);
    let shown: Vec<_> = crumbs
        .iter()
        .map(|crumb| (crumb.name.as_str(), crumb.place))
        .collect();
    assert_eq!(shown, [("Pictures", true), ("Screenshots", false)]);
    assert_eq!(
        crumbs[0].location,
        Location::Folder("/home/simon/Pictures".into())
    );
    // Outside every place: from the device's storage.
    let root = crumbs_names(&places, "/root");
    assert_eq!(root, ["Phone storage", "root"]);
    assert_eq!(crumbs_names(&places, "/"), ["Phone storage"]);
    assert_eq!(
        crumbs_names(&places, "/home/simon/spikes/a"),
        ["Home", "spikes", "a"]
    );
    assert_eq!(
        folder_name(&places, &Location::Folder("/home/simon".into())),
        "Home"
    );
    assert_eq!(folder_name(&places, &Location::Recent), "Recent");
}

fn crumbs_names(places: &[Place], path: &str) -> Vec<String> {
    crumbs(places, &Location::Folder(path.into()))
        .into_iter()
        .map(|crumb| crumb.name)
        .collect()
}
