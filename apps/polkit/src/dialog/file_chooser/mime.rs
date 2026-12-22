//! What a file's name says it is, as the portal's filters ask: shell globs,
//! case-sensitive as the portal has them, and MIME types from the shared
//! MIME database (`mime/globs2` and `mime/subclasses` under the XDG data
//! dirs). Upstream's file chooser's (denial-apps 99c7945, `files.rs`),
//! kept as it was.

use std::collections::HashMap;
use std::path::PathBuf;

/// `name` matches the shell glob `pattern`: `*`, `?` and `[...]` classes,
/// case-sensitive, as the portal's filters are.
pub fn glob(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let (mut p, mut n) = (0, 0);
    // Where the last `*` was, and where in the name it matched up to.
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        let step = match pattern.get(p) {
            Some('*') => {
                star = Some((p, n));
                p += 1;
                continue;
            }
            Some('?') => Some(p + 1),
            Some('[') => match class(&pattern[p..], name[n]) {
                Some((true, length)) => Some(p + length),
                Some((false, _)) => None,
                // Without its `]`, a `[` is itself.
                None => (name[n] == '[').then_some(p + 1),
            },
            Some(c) => (*c == name[n]).then_some(p + 1),
            None => None,
        };
        if let Some(next) = step {
            p = next;
            n += 1;
            continue;
        }
        let Some((star_p, star_n)) = star else {
            return false;
        };
        p = star_p + 1;
        n = star_n + 1;
        star = Some((star_p, star_n + 1));
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// Whether the class at the start of `pattern` (`[...]`, `[!...]` or
/// `[^...]`) holds `c`, and how long the class is; `None` without its `]`.
fn class(pattern: &[char], c: char) -> Option<(bool, usize)> {
    let mut i = 1;
    let negate = matches!(pattern.get(i), Some('!' | '^'));
    if negate {
        i += 1;
    }
    let start = i;
    let mut hit = false;
    while let Some(&first) = pattern.get(i) {
        if first == ']' && i > start {
            return Some((hit != negate, i + 1));
        }
        match (pattern.get(i + 1), pattern.get(i + 2)) {
            (Some('-'), Some(&last)) if last != ']' => {
                hit |= first <= c && c <= last;
                i += 3;
            }
            _ => {
                hit |= first == c;
                i += 1;
            }
        }
    }
    None
}

/// Whether the MIME pattern `pattern` (a type, `major/*`, or `*/*`) covers
/// one of `types`. Every file is `application/octet-stream`.
pub fn mime_matches(pattern: &str, types: &[&str]) -> bool {
    if pattern == "*/*" || pattern == "application/octet-stream" {
        return true;
    }
    match pattern.strip_suffix("/*") {
        Some(major) => types
            .iter()
            .any(|kind| kind.split('/').next() == Some(major)),
        None => types.contains(&pattern),
    }
}

/// The shared MIME database's names and parents: enough to tell a file's
/// types by its name.
#[derive(Default)]
pub struct Mimes {
    /// Lowercase extension, without its dot, to types.
    extensions: HashMap<String, Vec<String>>,
    /// Lowercase whole names to types.
    names: HashMap<String, Vec<String>>,
    /// A type to the types it is a kind of.
    parents: HashMap<String, Vec<String>>,
}

impl Mimes {
    pub fn load() -> Self {
        let mut mimes = Self::default();
        let home = std::env::var_os("XDG_DATA_HOME")
            .filter(|data| !data.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            });
        let system = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|dirs| !dirs.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
        let dirs = home.into_iter().chain(system.split(':').map(PathBuf::from));
        for dir in dirs {
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/globs2")) {
                mimes.read_globs(&text);
            }
            if let Ok(text) = std::fs::read_to_string(dir.join("mime/subclasses")) {
                mimes.read_subclasses(&text);
            }
        }
        mimes
    }

    /// `globs2`: `weight:type:glob[:flags]` lines.
    pub fn read_globs(&mut self, text: &str) {
        const WILD: [char; 3] = ['*', '?', '['];
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let mut parts = line.splitn(4, ':');
            let (Some(_), Some(kind), Some(pattern)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let table = match pattern.strip_prefix("*.") {
                Some(extension) if !extension.contains(WILD) => {
                    (&mut self.extensions, extension.to_lowercase())
                }
                _ if !pattern.contains(WILD) && pattern != "__NOGLOBS__" => {
                    (&mut self.names, pattern.to_lowercase())
                }
                _ => continue,
            };
            let types = table.0.entry(table.1).or_default();
            if !types.iter().any(|known| known == kind) {
                types.push(kind.to_owned());
            }
        }
    }

    /// `subclasses`: `type parent` lines.
    pub fn read_subclasses(&mut self, text: &str) {
        for line in text.lines() {
            let Some((kind, parent)) = line.split_once(' ') else {
                continue;
            };
            let parents = self.parents.entry(kind.to_owned()).or_default();
            if !parents.iter().any(|known| known == parent) {
                parents.push(parent.to_owned());
            }
        }
    }

    /// The types a file named `name` has, and the types those are kinds of.
    pub fn of<'a>(&'a self, name: &str) -> Vec<&'a str> {
        let lower = name.to_lowercase();
        let mut types: Vec<&str> = Vec::new();
        let add = |found: Option<&'a Vec<String>>, types: &mut Vec<&'a str>| {
            for kind in found.into_iter().flatten() {
                if !types.contains(&kind.as_str()) {
                    types.push(kind);
                }
            }
        };
        add(self.names.get(&lower), &mut types);
        for (at, _) in lower.match_indices('.') {
            add(self.extensions.get(&lower[at + 1..]), &mut types);
        }
        let mut next = 0;
        while next < types.len() {
            if types[next].starts_with("text/") && !types.contains(&"text/plain") {
                types.push("text/plain");
            }
            add(self.parents.get(types[next]), &mut types);
            next += 1;
        }
        types
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_as_the_shell_does() {
        assert!(glob("*.png", "a.png"));
        assert!(!glob("*.png", "a.PNG"));
        assert!(glob("*.[pP][nN][gG]", "a.PNG"));
        assert!(glob("file?.txt", "file1.txt"));
        assert!(!glob("file?.txt", "file10.txt"));
        assert!(glob("*", ".hidden"));
        assert!(glob("a*b*c", "a-b-b-c"));
        assert!(!glob("a*b*c", "a-b-b-d"));
        assert!(glob("[!a]x", "bx"));
        assert!(!glob("[!a]x", "ax"));
        assert!(glob("[a-c]", "b"));
        assert!(glob("[", "["));
        assert!(glob("[]]", "]"));
    }

    #[test]
    fn mime_types_come_from_names_and_parents() {
        let mut mimes = Mimes::default();
        mimes.read_globs(
            "# comment\n50:image/png:*.png\n50:application/x-compressed-tar:*.tar.gz\n50:application/gzip:*.gz\n50:text/x-makefile:Makefile\n50:text/x-csrc:*.c\n",
        );
        mimes.read_subclasses("application/x-compressed-tar application/gzip\n");
        assert_eq!(mimes.of("A.PNG"), ["image/png"]);
        assert!(
            mimes
                .of("x.tar.gz")
                .contains(&"application/x-compressed-tar")
        );
        assert!(mimes.of("x.tar.gz").contains(&"application/gzip"));
        assert!(mimes.of("makefile").contains(&"text/plain"));
        assert!(mime_matches("text/plain", &mimes.of("main.c")));
        assert!(mime_matches("image/*", &mimes.of("a.png")));
        assert!(!mime_matches("image/*", &mimes.of("a.c")));
    }
}
