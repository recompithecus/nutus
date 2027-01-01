# denial-apps

Native apps for Denial devices, and the libraries they share. Written in Rust
with GPUI.

Device services and per-device configuration are in
[Phonewave](https://github.com/denialwm/phonewave).

## Layout

| Path | Contents |
|---|---|
| `apps/<name>/` | One app per directory, with its own README and device build scripts. |
| `libraries/<name>/` | Our crates shared by the apps. |

Everything but Settings, the quota widget and the Polkit agent is one Cargo workspace. The root `Cargo.toml` carries
the release profile. Settings is a workspace of its own, with its own `Cargo.lock` and
the same profile in `apps/settings/Cargo.toml`, and the Polkit
agent is its second member: Denial builds both for every distribution from
this repository and gpui alone, and Camera and Clock need Phonewave beside them. Keep the two in step when the
profile changes.

## Apps

| Name | Purpose |
|---|---|
| [`vector5`](apps/vector5) | Vector5, a web browser for phones and computers, in beta: our own window over Mozilla's Firefox |
| [`phone`](apps/phone) | Phone: calls, messages and contacts, on Phonewave's dmail, and the notifier for new SMS |
| [`calculator`](apps/calculator) | Calculator with exact real and complex arithmetic, a scientific keypad and history; by coffeecode and Travis Geisinger |
| [`camera`](apps/camera) | Camera app: our own raw pipeline, burst photos, front and back cameras |
| [`clock`](apps/clock) | Desktop and mobile clock app: alarms (with `s2idle` hardware RTC wake), world clock, timers and stopwatch |
| [`clock-service`](apps/clock-service) | `denial-clockd` (session alarm/timer daemon) and `denial-clock-wake` (`CAP_WAKE_ALARM` system wake helper for `s2idle`) |
| [`files`](apps/files) | Denial's file manager for desktop and mobile: Places, Bookmarks, Storage, List and Grid views, thumbnails, previews, search, FreeDesktop Trash |
| [`gallery`](apps/gallery) | Photo and video gallery for desktop and phones: timeline, albums, favorites, basic editor and Denial wallpaper |
| [`markup`](apps/markup) | `denial-markup`: marks up and redacts screenshots, opened by the shell's preview card |
| [`clip`](apps/clip) | `denial-clip`: trims, marks up and redacts screen recordings, opened by the shell's card after a recording |
| [`settings`](apps/settings) | Denial's Settings and Welcome, on the desktop and the phones; Denial builds and packages it |
| [`polkit`](apps/polkit) | Denial's Polkit agent, its password and PIN dialog, and denial-portal's Access dialog; Denial builds and packages it |
| [`packages`](apps/packages) | Denial's package manager: search, install, update and remove the repositories' packages, apps named and drawn from AppStream |
| [`packages-service`](apps/packages-service) | `denial-packages`: pacman's repositories for Packages over D-Bus (search, plans, Polkit-gated changes) and the notifier for Denial's updates |
| [`quota-widget`](apps/quota-widget) | What is left of the AI accounts, on the home screen: a `denial-widget-v1` provider, a workspace of its own |
| [`sensors`](apps/sensors) | What the phone's sensors read, from Phonewave's steinerd: orientation, compass, level, gyroscope, ambient light, proximity |

## Libraries

| Name | Purpose |
|---|---|
| [`denial-clock`](libraries/denial-clock) | Alarm/timer data model, offline `/usr/share/zoneinfo` timezone reader, recurrence math, alarm tones (built in and from files) and D-Bus proxies |
| [`denial-contacts`](libraries/denial-contacts) | The contacts folder of vCard files, number matching as dmail does, inotify following |
| [`denial-look`](libraries/denial-look) | Denial's application look: dark and light palettes, floors, radii, motion timings, curves and springs, mobile layout tokens, live settings, the apps' language and how they write the time |
| [`denial-packages`](libraries/denial-packages) | What `denial-packages` says over D-Bus and its client proxy, for Packages and the notifier |
| [`denial-places`](libraries/denial-places) | Where files are, for Files and the file chooser: the user's folders, the mounted drives and the room on them, and paths as people read and type them |
| [`denial-wallpaper`](libraries/denial-wallpaper) | The wallpapers of the home and lock screens, pictures and videos, as Settings and Gallery set them: what a pick changes, as pure functions, and carrying it out |
| [`denial-look-gpui`](libraries/denial-look-gpui) | The mobile materials as GPUI elements: island, glass group, chip, the text field, shared icons, `motion`, `island_list`, the virtual list every screen scrolls with, and `scroll_bar`, for a list a mouse works |
| [`denial-markup-kit`](libraries/denial-markup-kit) | The editor Markup and Clip share: marks, tools, the layout's parts, drawing, drafts, the Share list, the recent files' grid |
| [`denial-ocr`](libraries/denial-ocr) | Text in images: PP-OCR on the phone's NPU (npud) or CPU behind a fallback order, and the auto-redact rules |

### Theme files

A theme is a file, `denial/themes/<id>.json` in `$XDG_DATA_HOME` or one of
`$XDG_DATA_DIRS`, and `appearance.theme` in Denial's settings names it by its
id, of at most 64 characters. Open apps follow the settings and that file, with
no build and no restart.

```json
{
  "format": 1,
  "id": "dusk",
  "name": "Dusk",
  "surfaces": "opaque",
  "suggests": { "accent": "#C7B7FA" },
  "apps": {
    "dark": { "canvas": "#14171D" },
    "light": { "canvas": "#F5F5F9" },
    "space": { "gutter": 8, "groupGap": { "touch": 20, "pointer": 12 } },
    "states": { "hover": { "kind": "ink", "alpha": 0.1 }, "picked": "accent" }
  }
}
```

`denial/themes/<id>/theme.json`, a package, is the same file with room beside
it: `fonts/` in the package holds up to eight TrueType or OpenType fonts of at
most 8 MiB, which an app loads while the theme is in use. A package's font
files show in the shell, and in apps only where no protected control is drawn:
an app that asks for a secret, or whether to allow, remove or answer something,
never loads them (`denial_look_gpui::Faces::Installed`). That is every app here
but Sensors. They still draw with a family the theme names and the system has. `fonts` in `apps`
names their families. A font whose family the system has is left out for the
system's. An app keeps a font it has loaded until it ends: after the
theme changes the family is not offered, and a font file changed in place shows
its new shape once the app starts again.

`icons/` in the package holds a drawing for each meaning,
`icons/search.svg`, and `icons/favorite.on.svg` beside `icons/favorite.svg`
for the few that can be on: `libraries/denial-look/theme_icons/meanings.json`
lists them, and Denial's shell reads the same files. An app draws an
`Icon` of `denial_look_gpui` from there, and Denial's own where the theme has
none; under four fifths of what the apps draw, the family is left out whole.
`icons.stroke` beside `apps` is the stroke, 0.5 to 4 of the 24. Where a person
unlocks, types a secret, allows, refuses or removes something, an icon never
comes from these files: `Icon::BuiltIn`, or `built_in_icons` round a page.

`denial_look::themes::list` is what a
page that picks a theme shows, the ones that do not work included.

`apps` has the fields of `denial_look::Theme` in camelCase; one left out is
Denial's own. `dark` and `light` go together. The foreground must reach 4.5:1
and the secondary and tertiary text, `error` and `success` 3:1 on the canvas, both tiers
and the panel. The shell checks its own section the same way, with its warning
inks: a theme for both must pass both. `surfaces`,
for the shell and the apps alike, is `opaque` or `glass`, whatever the user's
transparency setting is; without it the setting decides.
`suggests.accent` is the accent only of a user who picks the theme's
(`appearance.accentSource` is `theme`). `cargo run -p denial-look --example apps_section -- <id>` prints a
theme with every field. An invalid file is refused whole, and an open app keeps
the last good one. The format is in `libraries/denial-look/src/theme_file.rs`.

`parts` is how the parts the apps share are drawn
(`denial_look_gpui::parts`). Denial's own values, where a file leaves one out:

| Field | Values | Denial's |
|---|---|---|
| `roles` | `true`: rows, names and text take `space`, `typeScale` and `weights`; `false`: each app keeps the measures it was drawn with | `false` |
| `label.place` | `inside` its group, or `above` it | `inside` |
| `label.case` | `upper` or `sentence` | `upper` |
| `label.ink` | `accent`, `foreground`, `secondary` or `tertiary` | `accent` |
| `place` | a fill: the shown tab or page | `accent` |
| `action` | a fill: the button that starts what a screen is for | `accent` |
| `secondary` | a fill: the button beside it, Cancel; with `clear` its text is the secondary colour | ink at 0.08 |
| `toggled` | a fill: an option that is on where several can be, or none. One that is off has `states.control`; where both are the same, the text of the one that is on takes the accent | `accent` |
| `roundToggled` | a fill: as `toggled`, for an option that is a circle, a weekday or a call's Mute; with `{"kind": "ink", "alpha": 1}` the circle is the text's colour and its letter dark on it, the other way round in a light look | `accent` |
| `unread` | a fill: the dot on something not read | `accent` |
| `own` | a fill: your side of a conversation | `accent` |
| `mark` | an ink, as `label.ink`: what a search matched, a clock's hand, the caret | `accent` |

A fill is `"clear"`, `"secondary"`, `"accent"`, `{"kind": "ink", "alpha": 0.1}`
or `{"kind": "tier", "tier": "control"}` (`canvas`, `raised` or `control`).
`components.glyphs` is `plate`, Denial's disc behind a leading glyph, or `bare`.
Calls, Messages and Clock draw from these; `tests/shared_parts.rs` lists the
apps that still have copies of their own.

### Which apps are moved

Calls, Messages and Clock draw from `denial_look_gpui::parts` and follow a theme
whole. Settings and the Polkit file picker do too, with parts of their own
drawn from the theme; Polkit's prompts keep Denial's shapes in its colours. Camera,
Clip, Files, Gallery, Markup, Packages, Sensors, Tasks and Vector5 take its
lengths but still draw bars, labels and buttons of their own, so under another
theme than Denial's they look half moved: they need porting onto
`denial_look_gpui::parts` before this can be merged as a whole.
`NOT_YET` in `libraries/denial-look/tests/shared_parts.rs` lists what is left.

### Motion

Animations are values a view keeps and draws from with the frame's
`Instant`, never per-frame state elsewhere. `denial-look` has the
timings (`motion::*`), the curves (`decelerate`, `ease_in`,
`ease_out_back`, `cubic_bezier`), the effects as functions (`motion::shake`,
`motion::pulse`) and `Spring`, the shell's damped springs
(`springs::GENTLE`, `SNAPPY`, `SETTLE`, `BOUNCY`, or
`SpringParams::ratio(k, ζ)` from Denial's `docs/LIQUID_MOTION.md`), made
with `Look::spring` so Denial's duration scale applies. A `Tween` or a
`Spring` finishes at once with reduced motion.

`denial_look_gpui::motion` adds what GPUI views share:

| Piece | For |
|---|---|
| `drive(window, running)` | End of `render`: the next frame only while something moves |
| `Presence` | Items of a row that pop in and shrink away at its end: password dots, chips |
| `Shake` | A refusal's sideways shake |
| `Pulse` | A wave along a row while something is awaited |
| `Blink`, `keep_blinking` | A text cursor's blink, two frames a second |

GPUI moves, fades and resizes elements; it scales only images and what a
canvas paints. Grow and shrink by painting; slide and fade elements. The
Polkit dialog's reply field (`apps/polkit/src/dialog/prompt.rs`) uses every
piece.

## Build

From an app's directory, `cargo run --release` on the host. Phones get the
apps as packages from Phonewave's `denial-apps` recipe:
`phonewave/tools/phone-install HOST denial-apps` from the workspace root tries
them on one. Settings and the Polkit agent come with the `denial` package instead; see
their READMEs. Output goes to `target/` here.

## Icons

An app's launcher icon is `apps/<name>/org.denialwm.<Name>.png`, 512 px,
rendered from `apps/<name>/icon.svg`:

```sh
rsvg-convert -w 512 -h 512 apps/files/icon.svg -o apps/files/org.denialwm.Files.png
rsvg-convert -w 512 -h 512 apps/files/icon-dark.svg -o apps/files/org.denialwm.Files-dark.png
```

It is light in every theme, as the icons of most other applications are.
`icon-dark.svg` is the same icon on a dark tile. Its PNG has `-dark` in its name
and is installed beside the other, where Denial's shell finds it when the user
picks the dark icons.

Phone's PNG is `org.denialwm.Calls.png`. The icon on its message notifications
is `apps/phone/packaging/org.denialwm.Messages.png`, from `messages-icon.svg`
beside it.

They are one set, in the language of Vector5's logo and Denial's mark, and a
new app's icon follows it:

- The 1024-unit canvas holds one flat tile, the same in every file.
- The symbol is flat pieces in two colors: lavender `#c7b7fa`, and a strong
  purple `#8b6ad6` on the light tile or white on the dark one. No black, which is
  too heavy on white, and no gradients, outlines or highlights. The shell puts
  shades of the accent in place of the purples, so an icon has no other color.
- The pieces are blades and crescents, thick in the middle and running out to a
  point, or a shape cut in two: Settings' gear along the slant of Vector5's bolt,
  59 degrees, and Clock's dial down the middle. An even gap of about 40 units
  parts them.
- One shadow under all the pieces together, the `under` filter, so faint that
  nobody notices it. It falls on the tile, never on a piece.
- Its outline alone says which app it is at 32 px: every icon has the same
  colors.

| | Tile | Pieces | Shadow |
|---|---|---|---|
| `icon.svg` | `#ffffff` | `#8b6ad6`, `#c7b7fa` | `#8b6ad6`, 22% |
| `icon-dark.svg` | `#1d1b27` | `#ffffff`, `#c7b7fa` | black, 50% |

Markup's and Clip's are not of this set. They are `screenshot-app` and
`mediaplayer-app` of the [Yaru](https://github.com/ubuntu/yaru) icon theme and keep
that theme's license, [CC BY-SA 4.0](LICENSES/CC-BY-SA-4.0.txt); their READMEs say
how they are made.

On the phone, an app's `.desktop` file goes in `~/.local/share/applications`
and its icon in `~/.local/share/icons/hicolor/512x512/apps`; the `Icon=` key
names it.

## License

The original denial-apps source code is licensed under
[GPL-3.0-or-later](LICENSE.md), like Denial. Bundled third-party components
retain their licenses and attribution notices. The shared
text input includes code adapted from Zed's GPUI example under
[Apache 2.0](LICENSES/Apache-2.0.txt), with attribution in
[libraries/denial-look-gpui/src/input.rs](libraries/denial-look-gpui/src/input.rs).

## Trademarks

Denial™ and the Denial logo are trademarks of Doctor Logix. The GPL covers
the source code, not the name, the logo or the wordmark that Settings shows.
The [Denial trademark policy](https://github.com/denialwm/denial/blob/main/TRADEMARKS.md)
explains how to use them; a modified build should carry its own branding.
