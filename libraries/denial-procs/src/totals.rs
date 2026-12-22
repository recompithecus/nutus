use super::{Group, Kind};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub cpu: f32,
    pub mem: u64,
    pub gpu: Option<f32>,
    pub battery_est: Option<f32>,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Totals {
    pub overall: Usage,
    pub by_kind: BTreeMap<Kind, Usage>,
}
impl Usage {
    fn count(&mut self, group: &Group, first: bool) {
        // Battery is already apportioned between the windows of a process.
        if let Some(estimate) = group.battery_est {
            *self.battery_est.get_or_insert(0.) += estimate;
        }
        if first {
            self.cpu += group.cpu;
            self.mem += group.mem;
            if let Some(gpu) = group.gpu {
                *self.gpu.get_or_insert(0.) += gpu;
            }
        }
    }
}
/// Aggregate all or a filtered subset of one sample's rows. Each process is
/// assigned to exactly one bucket before window expansion, so buckets are
/// either identical or disjoint. The leader's full identity keys the bucket,
/// even when the group has no permitted action targets.
pub fn totals(groups: &[Group]) -> Totals {
    let mut seen = HashSet::new();
    let mut section = HashSet::new();
    let mut result = Totals::default();
    for group in groups {
        result.overall.count(group, seen.insert(group.share_key));
        result
            .by_kind
            .entry(group.kind)
            .or_default()
            .count(group, section.insert((group.kind, group.share_key)));
    }
    result
}
