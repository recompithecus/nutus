//! Which password the keyring takes: the one rule Settings, Create keyring
//! and the keyring card follow.
//!
//! The PIN opens the keyring where the machine's administrator opted in:
//! the PAM service `denial-pin` exists (Denial then hands every PIN that
//! unlocked the session to it, and its `pam_gnome_keyring` opens the
//! keyring) and the user has a lock PIN. That is the case on a phone whose
//! session starts locked without a password login. Anywhere else the
//! keyring keeps the account password, which a display manager's login
//! opens. The shell's profile plays no part: a docked phone keeps its rule.
//!
//! Which password the keyring has now is recorded, never guessed: Settings
//! writes `$XDG_STATE_HOME/denial/keyring-pin` once the keyring takes the
//! PIN, holding a digest of the lock PIN's record at that moment (the
//! record is itself salted; the digest reveals nothing of the PIN). A PIN
//! changed since then shows as a record that no longer matches.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Where Denial looks for the PAM service, as its `takes_pins` does.
const PAM_DIRS: [&str; 2] = ["/etc/pam.d", "/usr/lib/pam.d"];

/// The password the keyring should take, and the one it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyring {
    /// No PIN rule here: the account password, as always.
    Account,
    /// The rule applies and the keyring takes the current PIN.
    Pin,
    /// The rule applies; the keyring still has the account password (or
    /// does not exist yet): Settings offers the move.
    AccountWantsPin,
    /// The keyring took a PIN that is no longer the lock PIN: changed or
    /// removed elsewhere, or forgotten. It opens with that old PIN only.
    OldPin,
}

impl Keyring {
    /// What a card asks for to unlock it: "PIN", "old PIN" or "account password".
    pub fn unlock_word(self) -> &'static str {
        match self {
            Keyring::Pin => "PIN",
            Keyring::OldPin => "old PIN",
            Keyring::Account | Keyring::AccountWantsPin => "account password",
        }
    }
}

/// The places the rule reads; real ones in `Paths::current`, others in tests.
#[derive(Clone, Debug)]
pub struct Paths {
    pub pam_dirs: Vec<PathBuf>,
    /// `$XDG_STATE_HOME/denial`.
    pub state: PathBuf,
}

impl Paths {
    pub fn current() -> Option<Self> {
        let var = |k| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let state = var("XDG_STATE_HOME")
            .or_else(|| var("HOME").map(|h| h.join(".local/state")))?
            .join("denial");
        Some(Self {
            pam_dirs: PAM_DIRS.iter().map(PathBuf::from).collect(),
            state,
        })
    }

    fn pin_record(&self) -> PathBuf {
        self.state.join("lock-pin")
    }

    fn marker(&self) -> PathBuf {
        self.state.join("keyring-pin")
    }

    /// The administrator's opt-in: `denial-pin` is a PAM service here.
    pub fn pam_service(&self) -> bool {
        self.pam_dirs.iter().any(|d| d.join("denial-pin").exists())
    }

    fn record_digest(&self) -> Option<String> {
        let record = fs::read(self.pin_record()).ok()?;
        (!record.is_empty()).then(|| hex(&Sha256::digest(&record)))
    }

    /// Whether the PIN should open the keyring here: the opt-in and a PIN.
    pub fn applies(&self) -> bool {
        self.pam_service() && self.record_digest().is_some()
    }

    pub fn keyring(&self) -> Keyring {
        let marker = fs::read_to_string(self.marker()).ok();
        let current = self.record_digest();
        match (marker.as_deref().map(str::trim), current) {
            (Some(m), Some(c)) if m == c && self.pam_service() => Keyring::Pin,
            (Some(_), _) => Keyring::OldPin,
            (None, Some(_)) if self.pam_service() => Keyring::AccountWantsPin,
            (None, _) => Keyring::Account,
        }
    }

    /// Records that the keyring now takes the current PIN.
    pub fn took_pin(&self) -> io::Result<()> {
        let digest = self.record_digest().ok_or(io::ErrorKind::NotFound)?;
        crate::files::write_private(&self.marker(), digest.as_bytes())
    }

    /// Records that the keyring is back on the account password.
    pub fn took_account_password(&self) -> io::Result<()> {
        match fs::remove_file(self.marker()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    pub fn state_dir(&self) -> &Path {
        &self.state
    }
}

/// The rule now, for this user. Without a home folder, the account password.
pub fn keyring() -> Keyring {
    Paths::current().map_or(Keyring::Account, |p| p.keyring())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(name: &str) -> (Paths, PathBuf) {
        let root = std::env::temp_dir().join(format!("keyring-rule-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("pam.d")).unwrap();
        fs::create_dir_all(root.join("state")).unwrap();
        (
            Paths {
                pam_dirs: vec![root.join("pam.d")],
                state: root.join("state"),
            },
            root,
        )
    }

    #[test]
    fn the_pin_rule_needs_the_pam_service_and_a_pin() {
        let (p, root) = paths("needs");
        assert_eq!(p.keyring(), Keyring::Account);
        fs::write(p.pin_record(), b"record-1").unwrap();
        assert_eq!(p.keyring(), Keyring::Account, "a PIN alone changes nothing");
        fs::write(
            root.join("pam.d/denial-pin"),
            b"auth optional pam_gnome_keyring.so\n",
        )
        .unwrap();
        assert!(p.applies());
        assert_eq!(p.keyring(), Keyring::AccountWantsPin);
        p.took_pin().unwrap();
        assert_eq!(p.keyring(), Keyring::Pin);
        assert_eq!(p.keyring().unlock_word(), "PIN");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pin_changed_elsewhere_or_removed_leaves_the_old_pin() {
        let (p, root) = paths("old");
        fs::write(root.join("pam.d/denial-pin"), b"").unwrap();
        fs::write(p.pin_record(), b"record-1").unwrap();
        p.took_pin().unwrap();
        fs::write(p.pin_record(), b"record-2").unwrap();
        assert_eq!(p.keyring(), Keyring::OldPin);
        fs::remove_file(p.pin_record()).unwrap();
        assert_eq!(p.keyring(), Keyring::OldPin);
        assert_eq!(p.keyring().unlock_word(), "old PIN");
        p.took_account_password().unwrap();
        assert_eq!(p.keyring(), Keyring::Account);
        fs::remove_dir_all(root).unwrap();
    }
}
