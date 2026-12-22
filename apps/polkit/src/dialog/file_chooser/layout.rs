//! What the folder's virtual list holds, item by item: in List, every
//! entry a row of one group; in Grid, the folders' rows, then the pictures
//! as rows of tiles, then the other files' rows, each kind named only when
//! two or more show. Worked out when what the folder shows or the columns
//! change, never in render.

use denial_look_gpui::Segment;

use super::fs::{Entry, FileType, Kind};
use super::store::View;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    /// A kind's name over its group.
    Label(&'static str),
    /// Entry `ix` of what the folder shows, in its share of a group.
    Row { ix: usize, segment: Segment },
    /// One row of tiles: these entries, left to right.
    Tiles(Vec<usize>),
}

/// A picture or a video: what a tile shows.
pub fn is_picture(entry: &Entry) -> bool {
    matches!(
        entry.kind,
        Kind::File(FileType::Image) | Kind::File(FileType::Video)
    )
}

/// The view a folder takes before the user chooses one: Grid where most
/// of its files are pictures (four or more, and 60 % or more), else List;
/// always List while saving, where the name field is the point.
pub fn default_view(shown: &[Entry], saving: bool) -> View {
    if saving {
        return View::List;
    }
    let files = shown.iter().filter(|entry| !entry.is_folder()).count();
    let pictures = shown.iter().filter(|entry| is_picture(entry)).count();
    if pictures >= 4 && pictures * 10 >= files * 6 {
        View::Grid
    } else {
        View::List
    }
}

fn group(indices: &[usize]) -> impl Iterator<Item = Item> + '_ {
    indices.iter().enumerate().map(|(at, ix)| Item::Row {
        ix: *ix,
        segment: Segment::at(at, indices.len()),
    })
}

/// The list's items for `shown` in `view`, `columns` tiles to a row.
pub fn items(shown: &[Entry], view: View, columns: usize) -> Vec<Item> {
    let all: Vec<usize> = (0..shown.len()).collect();
    if view == View::List {
        return group(&all).collect();
    }
    let (folders, rest): (Vec<usize>, Vec<usize>) =
        all.into_iter().partition(|ix| shown[*ix].is_folder());
    let (pictures, others): (Vec<usize>, Vec<usize>) =
        rest.into_iter().partition(|ix| is_picture(&shown[*ix]));
    let kinds = [
        !folders.is_empty(),
        !pictures.is_empty(),
        !others.is_empty(),
    ]
    .iter()
    .filter(|shows| **shows)
    .count();
    let named = kinds >= 2;
    let mut items = Vec::new();
    if !folders.is_empty() {
        if named {
            items.push(Item::Label("Folders"));
        }
        items.extend(group(&folders));
    }
    if !pictures.is_empty() {
        if named {
            items.push(Item::Label("Pictures"));
        }
        items.extend(
            pictures
                .chunks(columns.max(1))
                .map(|row| Item::Tiles(row.to_vec())),
        );
    }
    if !others.is_empty() {
        if named {
            items.push(Item::Label("Other files"));
        }
        items.extend(group(&others));
    }
    items
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::dialog::file_chooser::fs::file_type;

    fn entry(name: &str, folder: bool) -> Entry {
        Entry {
            path: PathBuf::from("/d").join(name),
            name: name.to_owned(),
            kind: if folder {
                Kind::Folder
            } else {
                Kind::File(file_type(name))
            },
            size: 0,
            modified: 0,
            detail: String::new(),
            when: String::new(),
        }
    }

    #[test]
    fn the_grid_is_for_folders_of_pictures() {
        let shots: Vec<Entry> = (0..4).map(|n| entry(&format!("{n}.png"), false)).collect();
        assert_eq!(default_view(&shots, false), View::Grid);
        assert_eq!(default_view(&shots, true), View::List);
        assert_eq!(default_view(&shots[..3], false), View::List);
        let mut mixed = shots.clone();
        mixed.extend((0..3).map(|n| entry(&format!("{n}.txt"), false)));
        // 4 of 7 is under 60 %.
        assert_eq!(default_view(&mixed, false), View::List);
        mixed.push(entry("Camera", true));
        assert_eq!(default_view(&mixed[..6], false), View::Grid);
    }

    #[test]
    fn kinds_are_named_only_when_two_show() {
        let mut shown = vec![entry("Camera", true)];
        shown.extend((0..5).map(|n| entry(&format!("{n}.jpg"), false)));
        shown.push(entry("notes.txt", false));
        let items = items(&shown, View::Grid, 2);
        assert_eq!(
            items,
            [
                Item::Label("Folders"),
                Item::Row {
                    ix: 0,
                    segment: Segment::ALONE
                },
                Item::Label("Pictures"),
                Item::Tiles(vec![1, 2]),
                Item::Tiles(vec![3, 4]),
                Item::Tiles(vec![5]),
                Item::Label("Other files"),
                Item::Row {
                    ix: 6,
                    segment: Segment::ALONE
                },
            ]
        );
        let only: Vec<Entry> = (0..3).map(|n| entry(&format!("{n}.jpg"), false)).collect();
        assert_eq!(
            super::items(&only, View::Grid, 4),
            [Item::Tiles(vec![0, 1, 2])]
        );
        assert_eq!(super::items(&only, View::List, 4).len(), 3);
    }
}
