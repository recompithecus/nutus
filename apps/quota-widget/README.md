# Quota widget

`denial-quota-widget` puts what is left of the AI accounts on Denial's home
screen, 4 by 2 or 2 by 2. It reads CLIProxyAPI's quota router and only
reads: it has no buttons. A tap opens Settings on the Quota plugin's page.

It is a provider for `denial-widget-v1`
([the protocol](https://github.com/denialwm/denial/blob/main/docs/protocol/widget-v1.md)),
drawn on the CPU into shared memory. GPUI cannot draw it, because a widget's
surface has a role of its own.

## What it shows

| Part | Meaning |
|---|---|
| A lane | What is left of one window (5 hours, 7 days, Fable), over the service's accounts |
| The cut in a lane | Where an even spend would be now |
| Amber past the cut | Credit that expires unspent at this pace |
| Red stripes before it | Quota that runs out before the reset |
| The number and the time | Percent left, and the reset the news is about |
| A service's colour | Lavender (the accent): a refill is banked. Amber: one lapses within 3 days |
| `$7` | OpenRouter's credit. Amber from $2, red at $0 |
| Dots after the G | Gemini's accounts. Full answers, a ring refuses, and the time is when it is back |

The rules are Forgerie's account meters, ported: several accounts of one
service read as one, spent one after another, the one that resets first
going first (`src/quota.rs`, `src/board.rs`). With no account in service, the
spent one that is back first is shown.

A reading older than 5 minutes is dimmed and says its age. With no reading at
all the tile says "Can't reach quota".

## When it asks

Every 2 minutes while a tile is live, after 30 seconds when that failed, and
at once when a tile comes back to an older reading. While all are frozen (another page, an
app over them, the screen off) it asks and draws nothing.

## Settings

| Variable | For |
|---|---|
| `DENIAL_QUOTA_URL`, or `--url` | Another router |
| `DENIAL_SETTINGS_BINARY` | Another Settings than `denial-settings`, as for the shell |

A tap runs `denial-settings --page=plugin:denial_quota.settings`. Colours,
sizes and the font are denial-look's, from the theme Denial has.

## Build, test, look

It is a workspace of its own and needs neither gpui nor Phonewave.

    cargo test        # fonts must be installed; the provider runs against a compositor in tests/
    cargo run --example render -- 496x298 2 wide.png
    cargo run --example render -- 237x298 2 small.png tests/fixtures/live.json 2026-12-25T16:25:00Z

## Install

`package.nix` builds the program, its catalog and its user unit. By hand:

| File | Goes to |
|---|---|
| the program | `/usr/lib/denial-apps/denial-quota-widget` |
| `packaging/provider.json`, `manifest.json`, `icons/` | `/usr/share/denial/widget-providers/denial-quota/` |
| `packaging/denial-quota-widget.service` | `/usr/lib/systemd/user/`, then `systemctl --user enable` it |

`provider.json` names the one program that may be this provider, so its path
must be the program's real one. The shell follows no symlinks in a catalog.
On NixOS add the package's own `share` (`passthru.dataDir`) to the session's
`XDG_DATA_DIRS`, because a profile links its files.

`protocol/denial-widget-v1.xml` is Denial's, under MIT. The service marks are
from [Simple Icons](https://simpleicons.org) (CC0); they are their owners'
trademarks, used to name the service.
