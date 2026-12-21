# denial-redact

The automatic private-details check for Denial's shell and apps, over
`libraries/denial-privacy` and `libraries/denial-ocr`. The shell's
post-capture card runs it after a screenshot; Markup runs the same code
in-process. `check` reads an image and says what to hide, `hide` hides it in
the file itself (and keeps the original 24 h for Undo), `restore` puts it
back. It hides with Markup's own redaction code (`denial_privacy::pixels`),
so a preview is the file `hide` writes, byte for byte.

Tests: `cargo test -p redact -p denial-privacy`.

## 1. Commands

```
denial-redact check   <png> [--json] [--context screenshot|share|markup] [--interactive] [--preview OUT.png] [--scale S]
denial-redact hide    <png> [--json] [--keep-original] [--boxes FILE|-] [--scale S] [--context C]
denial-redact restore <png> [--json] [--context C]
```

- `<png>`: an absolute or relative path to a PNG or JPEG. Output paths are
  always absolute.
- `--json`: one JSON object on stdout, one line, then exit. Without it, one
  human line on stdout. Diagnostics go to stderr only, never with text from
  the image.
- `--context` (default `screenshot`): which switch in Settings › Privacy ›
  "Private details in images" applies (`screenshot` = After a screenshot,
  `share` = Before you share, `markup` = When Markup opens an image). It also
  names the entry in the Recent list.
- Unknown flags, a missing path, or two paths: exit 2, usage on stderr.

### check

Reads the image and reports what to hide. Never changes a file.

Automatic (the default, used by the shell card and by Markup on open):
- The context's switch is off: no read, `status: "off"`.
- Skip rules, tested in this order before any read: battery under 15 % and
  not charging (`battery-low`); the phone hot (`hot`: a thermal zone whose
  type holds `skin` or `bat` at or above 45 °C, or a `cpufreq-*` cooling
  device above state 0, a throttled CPU). A skip: no read,
  `status: "skipped"`.
- Reads with **This phone (NPU) only**, deadline **1 s**, never the CPU.
  npud busy (a game holds the NPU, `EBUSY`) or the deadline passed:
  `skipped`, `npu-busy`. npud not answering or no model: `skipped`,
  `npu-unavailable`.

`--interactive` ("Check now" in Share; the user asked): no switch, no skip
rule; the normal order This phone (NPU) 2 s, then This phone (CPU) 20 s.
All readers failed: `status: "failed"`.

Kinds that are off in Settings › What to look for are dropped from the
result (IP addresses are off by default).

`--preview OUT.png` (optional): for `status: "found"`, writes the whole
image with every box pixelated, **the same pixels `hide` writes** with the
same `--scale S` (default 1), through `OUT.png.partial` and a rename, mode
0600. No outlines: the caller draws those. Any other status writes nothing
and `preview` is null.

### hide

Pixelates every box with Markup's own redaction code (`denial_privacy::pixels`,
the module Markup's canvas and saved file use; strength Medium, cell
`10 lp × S`, at least three cells across the box's short side), writes
`<png>.partial` and renames it over `<png>`: **the file is replaced in place**.

- `--boxes FILE|-`: the boxes to hide, from a file or stdin: either a whole
  `check --json` object or its `finds` array. Without `--boxes`, `hide` runs
  an interactive read (the user asked to hide) and hides what it finds.
- `--scale S` (default 1): image pixels per lp, as Markup's `--scale`. Pass
  the capture's output scale, so the pixels match Markup's preview.
- `--keep-original`: keeps the unhidden file for 24 h (section 4). Without
  it, nothing of the original is kept.
- Nothing to hide (no finds): `status: "nothing"`, file untouched, exit 0.

### restore

Puts the kept original back over `<png>` (`.partial` + rename) and deletes
the kept copy. The kept copy is found by the SHA-256 of the file as it is
now, so a file changed after `hide` (edited in Markup) has no original:
`status: "no-original"`, exit 4.

Every command first deletes kept originals older than 24 h, and those whose
file is gone (the screenshot was deleted).

## 2. JSON

All objects carry `"v": 1`. Boxes are in **image pixels** of the file as it
is on disk, origin top left, floats. No recognised text ever appears.

### check

```json
{"v":1,"command":"check","status":"found","context":"screenshot",
 "path":"/home/simon/Pictures/Screenshots/Screenshot-1797.png",
 "width":1224,"height":2720,
 "count":3,
 "title":"3 private details",
 "kinds_text":"Email, phone number and card number",
 "finds":[
   {"kind":"email","label":"Email","boxes":[{"x":181.2,"y":820.4,"w":402.0,"h":41.5}]},
   {"kind":"phone","label":"Phone number","boxes":[{"x":700.0,"y":820.4,"w":120.0,"h":41.5},{"x":181.2,"y":862.0,"w":110.0,"h":41.5}]},
   {"kind":"card","label":"Card number","boxes":[{"x":812.0,"y":950.0,"w":250.0,"h":41.5}]}],
 "route":"phone-npu/ppocrv6-small","read_by":"This phone (NPU)",
 "timing":{"total_ms":231,"read_ms":182},
 "preview":"/run/user/1000/card-preview.png",
 "skip":null}
```

| `status` | Meaning | `finds` | `skip` |
|---|---|---|---|
| `found` | Read; `count` ≥ 1 | the finds | null |
| `nothing` | Read; nothing to hide | `[]` | null |
| `skipped` | Not read, or the NPU did not answer in time | `[]` | `{"code","reason"}` |
| `off` | The context's switch is off | `[]` | `{"code":"off","reason":…}` |
| `failed` | `--interactive` only: every reader failed | `[]` | `{"code":<engine code>,"reason":…}` |

`kind` is one of `email`, `phone`, `card`, `iban`, `ip`, `key`, `code` (the
seven switches of What to look for). One find may have several boxes (one
per word it covers). `title` and `kinds_text` are the words the card and the
share sheet show ("1 private detail", "Email"; "Email and phone number";
"Email, phone number and card number"); both are null unless `found`.

Skip codes and their `reason` (the words Recent and Share show):

| `code` | `reason` |
|---|---|
| `off` | `The switch is off` |
| `npu-busy` | `This phone (NPU) was busy: a game was using it` (EBUSY) or `This phone (NPU) was busy` (deadline) |
| `npu-unavailable` | `This phone (NPU) is not available` |
| `battery-low` | `Battery at 12%, not charging` |
| `hot` | `The phone was hot` |

Share's line is "Not checked for private details" with the reason's first
clause: "This phone (NPU) was busy."

`preview`: the absolute path written, or null (no `--preview`, or not
`found`).

`route`, `read_by`: null when nothing read. `timing.read_ms`: null when
nothing read.

### hide

```json
{"v":1,"command":"hide","status":"hidden","path":"/abs/Screenshot-1797.png",
 "count":3,"sha256":"<hex of the new file>",
 "original":{"path":"/home/simon/.local/state/denial-privacy/originals/<sha256>.png","expires_ms":1797871234000},
 "timing":{"total_ms":95,"read_ms":null}}
```

`status`: `hidden` or `nothing` (nothing written) or `failed` (no `--boxes`
and every reader failed; `skip` holds the reason as in check). `original` is
null without `--keep-original`. `count` is the number of finds hidden.

### restore

```json
{"v":1,"command":"restore","status":"restored","path":"/abs/Screenshot-1797.png","count":3,"sha256":"<hex of the restored file>"}
```

`status`: `restored` or `no-original`.

## 3. Exit codes

| Code | Meaning |
|---|---|
| 0 | The command ran. Read `status` (a skip, `off` and `nothing` are 0) |
| 2 | Usage: unknown flag, no path, bad `--boxes` JSON, bad `--scale` |
| 3 | File: cannot read or decode the image, or cannot write it (the file is unchanged) |
| 4 | `restore`: no kept original for this file (`no-original`) |
| 5 | `hide` without `--boxes`: every reader failed (`failed`); file unchanged |

## 4. Files

| What | Path | Notes |
|---|---|---|
| Settings | `$XDG_CONFIG_HOME/denial/settings.json` (Denial's settings document), keys under `privacy.details` | Written by Settings › Privacy, read by the CLI and Markup. Missing keys or a broken file: the defaults (all on, IP off). One loader, `denial_privacy::settings::load()`, to move to the AI providers crate later |
| Kept originals | `$XDG_STATE_HOME/denial-privacy/originals/<sha256-of-hidden-file>.png` and `.json` | Folder 0700, files 0600. JSON: `{v, path, boxes, kinds, at_ms, expires_ms, original_sha256}`. 24 h |
| Recent | `$XDG_RUNTIME_DIR/denial-privacy/recent.json` | Last 20 checks, hides and restores: time, context, status, count, route, ms, skip code and reason. Never text or pixels. Gone after a reboot. Settings › Privacy › Recent reads it |

The keys in Denial's document (nested objects; only these are read):

```json
{"privacy":{"details":{"screenshot":true,"share":true,"markup":true,
 "kinds":{"email":true,"phone":true,"card":true,"iban":true,"ip":false,"key":true,"code":true}}}}
```

Missing keys take their default.

## 5. For the shell card

1. On `ScreenshotSaved`: `denial-redact check PATH --json --context screenshot`.
   Grow the card only for `status: "found"`; every other status is silent
   (concept 4a, 4b).
2. Hide: `denial-redact hide PATH --json --keep-original --scale S --boxes -`
   with the check's object on stdin (no second read). Then replace the
   clipboard item with the new file.
3. Undo: `denial-redact restore PATH --json`, then put the original back on
   the clipboard.
