//! How the old keyring's items join a `login` keyring that already holds
//! some (the PIN hand-off makes `login` at the first PIN unlock, and an
//! app may have saved there): nothing is dropped. An item of the old
//! keyring that `login` lacks is added. Where both hold an item with the
//! same attributes and different contents, the newer one keeps the
//! attributes apps look it up by, and the other stays beside it as an
//! older copy: its attributes gain `MARK`, its label says so.
//!
//! The plan is worked out from what both keyrings hold, so a second run
//! after an interruption plans only what the first did not do.

use std::collections::BTreeMap;

/// The attribute an older copy carries, so lookups by the item's own
/// attributes find the newer one.
pub const MARK: (&str, &str) = ("denial-keyring-move", "older copy");

/// One item: what is kept of it, and when it last changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry<P> {
    pub label: String,
    pub attributes: BTreeMap<String, String>,
    pub content_type: String,
    pub secret: Vec<u8>,
    /// The Secret Service's `Modified`, seconds.
    pub modified: u64,
    /// Where the item is (a D-Bus path); `None` in a plan for new ones.
    pub at: Option<P>,
}

/// One change to `login`.
#[derive(Debug, PartialEq)]
pub enum Act<P> {
    /// Add this item, as it is.
    Add(Entry<P>),
    /// The item at this path becomes an older copy.
    Demote(P),
}

/// `entry` as an older copy.
pub fn marked<P: Clone>(entry: &Entry<P>) -> Entry<P> {
    let mut older = entry.clone();
    older.attributes.insert(MARK.0.into(), MARK.1.into());
    older.label = format!("{} (older copy)", entry.label);
    older
}

fn same<P>(a: &Entry<P>, b: &Entry<P>) -> bool {
    a.attributes == b.attributes && a.secret == b.secret && a.label == b.label
}

/// What makes `into` hold every item of `from` and keep its own.
pub fn plan<P: Clone + PartialEq>(from: &[Entry<P>], into: &[Entry<P>]) -> Vec<Act<P>> {
    let mut now: Vec<Entry<P>> = into.to_vec();
    let mut acts = Vec::new();
    for item in from {
        let older = marked(item);
        if now.iter().any(|t| same(t, item) || same(t, &older)) {
            continue;
        }
        let rival = now
            .iter()
            .position(|t| t.attributes == item.attributes && t.at.is_some());
        match rival {
            Some(i) if item.modified > now[i].modified => {
                let at = now[i].at.clone().expect("a rival has a path");
                acts.push(Act::Demote(at));
                now[i] = Entry { at: None, ..marked(&now[i]) };
                acts.push(Act::Add(item.clone()));
                now.push(item.clone());
            }
            Some(_) => {
                acts.push(Act::Add(older.clone()));
                now.push(older);
            }
            None => {
                acts.push(Act::Add(item.clone()));
                now.push(item.clone());
            }
        }
    }
    acts
}

/// Whether `after` holds every item of `from` (itself or as an older copy)
/// and every item `into` held before (itself or as an older copy).
pub fn complete<P>(from: &[Entry<P>], into: &[Entry<P>], after: &[Entry<P>]) -> bool
where
    P: Clone,
{
    let held = |e: &Entry<P>| {
        let older = marked(e);
        after.iter().any(|a| same(a, e) || same(a, &older))
    };
    from.iter().all(held) && into.iter().all(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, account: &str, secret: &str, modified: u64, at: Option<u8>) -> Entry<u8> {
        Entry {
            label: label.into(),
            attributes: BTreeMap::from([("account".into(), account.into())]),
            content_type: "text/plain".into(),
            secret: secret.as_bytes().to_vec(),
            modified,
            at,
        }
    }

    #[test]
    fn into_an_empty_login_everything_is_added() {
        let from = [entry("aka", "aka", "k1", 5, Some(1)), entry("o", "o", "k2", 5, Some(2))];
        let acts = plan(&from, &[]);
        assert_eq!(acts.len(), 2);
        assert!(acts.iter().all(|a| matches!(a, Act::Add(_))));
    }

    #[test]
    fn an_item_login_has_is_not_added_again() {
        let from = [entry("aka", "aka", "k1", 5, Some(1))];
        let into = [entry("aka", "aka", "k1", 9, Some(7))];
        assert!(plan(&from, &into).is_empty());
    }

    #[test]
    fn the_newer_keeps_the_attributes_and_the_other_stays_as_an_older_copy() {
        // Login's is newer: login's own becomes the older copy.
        let from = [entry("aka", "aka", "new", 9, Some(1))];
        let into = [entry("aka", "aka", "old", 5, Some(7))];
        let acts = plan(&from, &into);
        assert_eq!(acts, [Act::Demote(7), Act::Add(from[0].clone())]);
        // login's is newer: Login's joins as the older copy.
        let from = [entry("aka", "aka", "old", 5, Some(1))];
        let into = [entry("aka", "aka", "new", 9, Some(7))];
        let acts = plan(&from, &into);
        assert_eq!(acts, [Act::Add(marked(&from[0]))]);
    }

    #[test]
    fn a_second_run_plans_nothing_more() {
        let from = [entry("aka", "aka", "new", 9, Some(1)), entry("o", "o", "k", 5, Some(2))];
        let into = [entry("aka", "aka", "old", 5, Some(7)), entry("app", "app", "a", 3, Some(8))];
        // After the first run: login's aka demoted, Login's two added.
        let after = [
            Entry { at: Some(7), ..marked(&into[0]) },
            entry("app", "app", "a", 3, Some(8)),
            Entry { at: Some(9), ..from[0].clone() },
            Entry { at: Some(10), ..from[1].clone() },
        ];
        assert!(plan(&from, &after).is_empty());
        assert!(complete(&from, &into, &after));
        // Without the app's item, the check fails: nothing may go.
        assert!(!complete(&from, &into, &after[..1]));
    }
}
