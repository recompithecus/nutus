# Local photo search

Build from the apps workspace with Phonewave beside it, as for denial-ocr.
Use `cargo build --locked -p denial-photo-search` with pkg-config and SQLite.
Install the two packaging files under `share/systemd/user` and
`share/dbus-1/services`. Enable the user service for the graphical session.
Do not expose this user bus to untrusted clients: results include local paths
and recognised words. The service never opens a network connection.

Watch `~/Pictures` recursively, skipping hidden directories and symlinks.
JPEG, PNG, WebP, BMP and GIF decode locally. Other recognised extensions
stay in total but do not count as done if decoding fails. Edits retry them.
Background OCR requires an online external supply or battery status Charging
or Full. On battery it checks power once a minute. Only pending, powered OCR
samples heat, at most once a second. It pauses at 40°C battery or 42°C skin,
or after five seconds of readings at or above 85°C on the hottest zone.
It resumes after ten seconds at or below 37°C, 39°C and 82°C respectively.
Missing readings do not block OCR. Private checks and CLIP have no heat rule.
Queries and indexing
use separate connections to npud. Foreground OCR and photo queries hold a
shared lease. Background inference yields before the next graph or context
load, not during a request already executing. Sessions close on idle.

The fixed model is `clip-vit-base-patch32`. Use the phone NPU route in
`[capability.photo-search]`. No remote or CPU route can substitute. Store
only the derived index in `~/.local/state/denial-photo-search/clip-v1.db`.
Stop the service and remove this file to reset. Change the database version
if changing models, preprocessing or embedding dimensions.

## Private provisioning proposal

Mirror the OCR model option in the device configuration with a separate
opt-in `npud.photoModels` option. Supply two locally built HTP v81 contexts
as `clip-vit-base-patch32-{vision,text}.bin` in a private persistent npud
model directory, allow-listed with `--models`. Keep them outside the Nix
store, substituters, public repositories and binary caches. A private local
transfer, not a package download, provisions them. The activation check
should fail closed if the files or pinned hashes are absent. Do not ship
weights. Install only the matching tokenizer files `vocab.json` and
`merges.txt` under `/run/current-system/sw/share/denial-photo-search`.
OCR needs the PP-OCRv6 small contexts and dictionary from the OCR option.

The vision graph takes float32 [1,3,224,224] and the text graph int64
[1,77]. Both return float32 [1,512]. Token IDs fit exactly in f32 before
`denial-ocr` converts to the mapped tensor's int64 format. Text uses English
byte-pair encoding. The service reads the current model order per request.
