//! The SIMs Settings has seen in each slot, kept in
//! `$XDG_STATE_HOME/denial/settings/sims.json`. divergence counts each SIM
//! on its own but serves only the one in use; with two known, Data usage
//! can show the other one's cycles, which `ListCycles` reads by its id.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One SIM as Settings saw it: divergence's id and the network it was on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub sim: String,
    #[serde(default)]
    pub operator: String,
}

/// The SIM last seen in slot 1 and in slot 2.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sims {
    #[serde(default)]
    pub slots: [Option<Seen>; 2],
}

fn path() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .map(|dir| dir.join("denial/settings/sims.json"))
}

impl Sims {
    pub fn load() -> Self {
        path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// Notes `sim` on `operator` in `slot` (1 or 2); true when that changed
    /// what is kept. An operator not known yet keeps the one seen before.
    pub fn note(&mut self, slot: u8, sim: &str, operator: &str) -> bool {
        if sim.is_empty() || !(1..=2).contains(&slot) {
            return false;
        }
        let kept = &mut self.slots[usize::from(slot - 1)];
        let operator = match kept {
            Some(seen) if seen.sim == sim && operator.is_empty() => seen.operator.clone(),
            _ => operator.to_owned(),
        };
        let seen = Seen {
            sim: sim.to_owned(),
            operator,
        };
        if kept.as_ref() == Some(&seen) {
            return false;
        }
        *kept = Some(seen);
        true
    }

    /// The SIM seen in `slot`.
    pub fn get(&self, slot: u8) -> Option<&Seen> {
        self.slots.get(usize::from(slot.checked_sub(1)?))?.as_ref()
    }

    /// Two different SIMs are known, one in each slot.
    pub fn two(&self) -> bool {
        match &self.slots {
            [Some(a), Some(b)] => a.sim != b.sim,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_slot_keeps_the_last_sim_seen_in_it() {
        let mut sims = Sims::default();
        assert!(sims.note(1, "msisdn:1", "T-Mobile"));
        assert!(!sims.note(1, "msisdn:1", "T-Mobile"));
        assert!(!sims.two());
        // Searching: no operator yet keeps the one seen.
        assert!(!sims.note(1, "msisdn:1", ""));
        assert_eq!(sims.get(1).unwrap().operator, "T-Mobile");
        assert!(sims.note(2, "msisdn:2", "Mint"));
        assert!(sims.two());
        assert!(!sims.note(3, "x", "y"));
        assert!(!sims.note(1, "", "y"));
        // The same SIM moved to the other slot is still one SIM.
        assert!(sims.note(2, "msisdn:1", "T-Mobile"));
        assert!(!sims.two());
    }
}
