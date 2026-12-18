//! Plugins on a system that builds them into the shell itself
//! (`crate::plugins::system`). There the plugin manager cannot change the
//! desktop, so this page shows what is built in, without switches, and
//! says where the choice is made. The running plugins' own pages stay.

use denial_look::words::{fill, tr};
use denial_look_gpui::{Icon, island};
use gpui::{Context, Div, SharedString, prelude::*};

use super::plugins::title;
use super::{Layer, Settings};
use crate::plugins::System;

impl Settings {
    pub(super) fn built_plugins_page(
        &self,
        system: &System,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut parts = vec![island(&self.look).child(self.row(
            "plugins-built-in",
            Some(Icon::Info),
            tr("Built into this system"),
            Some(managed_by(&system.by)),
            (true, true),
        ))];
        if let Some(pages) = self.plugin_pages(layer.live(), cx) {
            parts.push(self.chip_row(tr("Plugin settings")));
            parts.push(pages);
        }
        if !system.plugins.is_empty() {
            parts.push(self.chip_row(tr("Your desktop is built from")));
            parts.push(self.rows_island(system.plugins.iter(), 0., |plugin, ends| {
                self.row(
                    SharedString::from(format!("plugin-built:{}", plugin.name)),
                    None,
                    title(&plugin.name),
                    plugin
                        .description
                        .clone()
                        .filter(|said| !said.is_empty())
                        .map(SharedString::from),
                    ends,
                )
            }));
        }
        parts
    }
}

/// Who chooses the plugins, and what changing them takes.
fn managed_by(by: &str) -> SharedString {
    let by = if by.trim().is_empty() {
        tr("The system")
    } else {
        by.trim()
    };
    fill(
        "{by} chooses these plugins. To change them, change the system configuration and update the system.",
        &[("by", by)],
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_names_who_chooses() {
        assert_eq!(
            managed_by("NixOS").as_ref(),
            "NixOS chooses these plugins. To change them, change the system configuration and update the system."
        );
        assert!(managed_by(" ").starts_with("The system chooses"));
    }
}
