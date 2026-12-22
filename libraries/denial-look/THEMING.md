# How apps take their look

This guide is for anyone who writes a Linux app that should look right on Denial and on other
desktops. It says which kind of app you write, where that app's look comes from, how a GPUI app
reads it through `denial-look`, and what does not work yet.

The code it describes is denial-look's theme layer: branch `local/look-theme-layer` in this fork,
included in `integration`.

## Two kinds of app

| Kind | Example | Takes from the desktop |
|---|---|---|
| Branded | pyxis | Light or dark and, if it wants, the accent. Everything else is its own. |
| Native | Markup | Its whole look: spacing, corners, type and colours of the desktop it runs in |

A branded app has a visual language of its own and keeps it on every desktop. A native app has
none: on Denial it looks like a Denial app, on GNOME like a GNOME app, on Plasma like a Plasma
app. Decide which kind your app is before you draw anything.

## Where a native app's look comes from

A native app asks one small look layer for its look. The layer answers from the best source it
finds, in this order:

| # | Where the app runs | Source | What the app gets |
|---|---|---|---|
| 1 | Denial | The active theme, through `denial-look` (`appearance.theme` in Denial's settings) | Every value: spacing, corners, type, colours, timing |
| 2 | GNOME or Plasma | That desktop's own colours and font (Plasma's `kdeglobals`, GNOME's settings), plus a built-in copy of its sizes (for example libadwaita's spacing) | Colours, font and sizes close to the desktop's own apps |
| 3 | Any desktop | The freedesktop Settings portal, namespace `org.freedesktop.appearance`: `color-scheme`, `accent-color`, `contrast` | Light or dark, accent, high contrast |
| 4 | Nowhere else | The app's own defaults | The app's own look |

A branded app reads only step 3, and only the keys it wants.

On Denial, `denial-portal` answers step 3 from what `deniald` publishes
(recompithecus/denial `compositor/denial-portal/src/main.rs` and
`compositor/src/bin/deniald/portal_ipc.rs`). It publishes `color-scheme` and `accent-color`. It
does not publish `contrast` today.

## Where the line is

Denial draws the line where GNOME draws it. Denial's own toolkits get the whole theme: the
Flutter shell and the GPUI apps. Apps in other toolkits (GTK, Qt, Electron and the rest) get
only what the portal gives: light or dark and the accent. Denial does not generate GTK or Qt
themes from its theme, the way Plasma does.

## Where the parts live

- The machinery lives in the recompithecus forks: the look layer and `denial-look` here in nutus,
  the shell's theme layer and the portal in recompithecus/denial.
- A theme's values live in the theme's own repository. Today the one theme is Acceptance
  (<https://github.com/simonwjackson/acceptance>). Its `rust/contributed.rs` replaces this crate's
  empty `src/contributed.rs` when a build compiles it in. Its id is `design-language`.
- A second theme follows the same rule: its own repository, its own `contributed.rs` entry, its
  own id, and no change to the machinery.

## Use denial-look in a GPUI app

A GPUI app reads its look once at start and again each time Denial's settings change.

1. Before the first window opens, call `denial_look_gpui::zoom_app(Surface::Window)`, or
   `Surface::Layer` for a layer-shell surface. Never call `gpui::set_app_zoom` yourself.
2. Read the look with `Look::load()`. It reads `$XDG_RUNTIME_DIR/denial/settings.json` (the
   running session's settings) or else `~/.config/denial/settings.json`, and the accent Denial
   took from the wallpaper (`~/.local/state/denial/accent-color-v1`). Then it calls
   `Look::from_settings_and_wallpaper`. Tests call `Look::from_settings_and_wallpaper` directly
   with a JSON value.
3. `from_settings_and_wallpaper` picks the theme `appearance.theme` names (`theme::by_id`);
   with no name, or a name no theme has, it takes Denial's own look (`theme::DENIAL`). It picks
   the theme's light or dark palette from `appearance.colorSchemePreference`, the accent from
   `appearance.accentSource` and `customAccentColor`, and the glass, roundness, motion scale and
   font from the rest of `appearance`.
4. Lay out from `look.theme`, never from a literal: `theme.space` (gutter, edges, insets,
   gaps), `theme.sizes` (targets, switches, sliders, fields, bars), `theme.type_scale` and
   `theme.weights`, `theme.radii` through `look.group_radius_for(input)` and
   `look.nested(..)`, and `theme.timing`. A length that differs for finger and pointer is a
   `Metric`; take it with `.at(Input::Touch)` or `.at(Input::Pointer)`.
5. Take colours from `look.palette`, `look.accent`, `look.on_accent` and `look.accent_text`.
   The accent is already moved to read well on the palette (`theme.accent`).
6. Follow changes: make a `SettingsWatch::new()`, await `watch.changed()` in a loop, and load
   the look again on each change. `apps/packages/src/packages.rs` (`follow_settings`) does this.

```rust
denial_look_gpui::zoom_app(denial_look::Surface::Window);
let look = denial_look::Look::load();
let gutter = look.theme.space.gutter;
let title = look.theme.type_scale.title.at(denial_look::Input::Touch);
let corner = look.group_radius_for(denial_look::Input::Touch);
```

A theme's lengths come from Denial's design documents, which give them in the shell's logical
pixels. `theme::shell_length` and `Metric::shell` are the one conversion into an app's own
units. Never divide by `APP_ZOOM` alone.

## What does not work yet

- Theme sizes show 1.25 times too big in apps. It is a bug in the conversion from the theme's
  lengths to an app's own units. A fix is being built.
- Step 2 does not exist yet: there is no GNOME or Plasma adapter.
- `denial-look` does not read the portal (step 3). Off Denial it finds no settings file and
  returns Denial's own look, in dark.
- Markup (recompithecus/fenestra) does not use `denial-look` yet.
