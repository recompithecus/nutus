//! The keyring's backup while it moves to the PIN: a copy of the keyring
//! file as it was under the account password, owner only, in
//! `$XDG_STATE_HOME/denial/keyring-backup/`, with the boot it was made in.
//! It is kept until the keyring has opened with the PIN in a later boot
//! (proof the PIN opens it after a restart), then deleted: a keyring under
//! an old password does not lie around for good.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::files::write_private;

#[derive(Clone, Debug)]
pub struct Backup {
    dir: PathBuf,
}

/// This boot's id; none where the kernel does not say.
pub fn boot_id() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|s| s.trim().to_owned())
}

impl Backup {
    /// In the denial state folder `state` (`rule::Paths::state_dir`).
    pub fn in_state(state: &Path) -> Self {
        Self {
            dir: state.join("keyring-backup"),
        }
    }

    pub fn file(&self) -> PathBuf {
        self.dir.join("keyring")
    }

    pub fn exists(&self) -> bool {
        self.file().exists()
    }

    /// Copies the keyring file `keyring` here, recording boot `boot`.
    pub fn keep(&self, keyring: &Path, boot: &str) -> io::Result<()> {
        let bytes = fs::read(keyring)?;
        write_private(&self.file(), &bytes)?;
        write_private(&self.dir.join("boot"), boot.as_bytes())
    }

    /// Also keeps `keyring` (the file of an empty `login` the move replaces),
    /// under its own name; it goes with the backup.
    pub fn keep_also(&self, keyring: &Path) -> io::Result<()> {
        let bytes = fs::read(keyring)?;
        let name = keyring.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        write_private(&self.dir.join("also").join(name), &bytes)
    }

    /// Deletes the backup once the keyring opened with the PIN in a boot
    /// after the one the backup was made in. Whether it was deleted.
    pub fn prune(&self, boot_now: &str, opened_with_pin: bool) -> io::Result<bool> {
        if !self.exists() || !opened_with_pin {
            return Ok(false);
        }
        let made_in = fs::read_to_string(self.dir.join("boot")).unwrap_or_default();
        if made_in.trim() == boot_now {
            return Ok(false);
        }
        self.discard()?;
        Ok(true)
    }

    /// Deletes the backup now.
    pub fn discard(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn kept_owner_only_and_pruned_only_in_a_later_boot() {
        let root = std::env::temp_dir().join(format!("keyring-backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("Login.keyring");
        fs::write(&source, b"keyring bytes").unwrap();
        let backup = Backup::in_state(&root);
        backup.keep(&source, "boot-a").unwrap();
        assert_eq!(fs::read(backup.file()).unwrap(), b"keyring bytes");
        assert_eq!(
            fs::metadata(backup.file()).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(root.join("keyring-backup"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert!(!backup.prune("boot-a", true).unwrap(), "same boot: kept");
        assert!(
            !backup.prune("boot-b", false).unwrap(),
            "not opened with the PIN: kept"
        );
        assert!(backup.prune("boot-b", true).unwrap());
        assert!(!backup.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
