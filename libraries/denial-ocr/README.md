# denial-ocr

Text in images for Denial's apps, and the rules that find private details in
it. Markup's auto-redact is the first user.

## Reading an image

A read goes through a fallback order of entries, as speechd's dictation does
(`phonewave/services/speech/speechd/src/chain.rs`):

| Route | Display | Runs | Fails over when |
|---|---|---|---|
| `phone-npu/ppocrv6-small` | This phone (NPU) | PP-OCRv6 small as QNN context binaries in npud (protocol v3, `CTX_LOAD`/`CTX_RUN`) | npud not answering (Unreachable); npud older than v3 or no binary for this SoC (NoModel); a game holds the NPU or 2 s pass (Timeout) |
| `phone-cpu/ppocrv6-small` | This phone (CPU) | the same models in fp32 on ONNX Runtime, loaded at run time | no `libonnxruntime.so` or no model files (NoModel); a model error |

Both share one pipeline (`pipeline/`): detector fit and normalisation, DB
box finding, upright crops, greedy CTC and word quads in image pixels. They
differ only in where the two networks run.

Each read times every stage on its own (`Page::timing`: pre- and
post-processing, copies into and out of the network's buffers, the network
itself); `DENIAL_OCR_TIMING=1` prints it as JSON. The detector's input is
normalised on all cores, and up to three threads crop and prepare
recogniser batches ahead while the network runs the current one: on the
phone the CPU steps ran up to 3x slower when they waited idle on npud
(inferred: a lower clock). `examples/read.rs` reads images with the built-in
order and prints who served, the timing and the kinds found:
`cargo run --release -p denial-ocr --example read -- --runs 3 shot.png`.

Rules the chain keeps:

- One entry at a time; never two at once.
- Only entries within the request's limit run, and the chain never goes past
  the limit when they all fail (`AllFailed`, code `no-allowed-engine` when
  none was allowed). The limit is the user's per-task setting; Markup's
  auto-redact asks for This phone unless the user widened it.
- `Event::Failover` and `Chain::notice` give the caller one line when it fell
  back ("This phone (NPU) was busy, so This phone (CPU) is reading it").
- The shared registry records route, time and codes for Settings, never text or
  the image.

`Source::entries` resolves the shared OCR order on every read. Markup Find,
Check now and the automatic checks name `markup-redact`. This defaults to
This phone. A missing file keeps NPU then CPU. A malformed policy allows
no read. Automatic checks still have only the one-second NPU entry.
A text-only remote model cannot return word boxes, so no remote transport
is installed. Settings reads shared history instead of `recent-ocr.json`.

Stage Phonewave beside the apps workspace, including
`phonewave/services/ai/denial-ai-providers`. Use a Phonewave integration
tag containing `local/ai-secret-service`.

Small text in photos comes out of the detector faint and in pieces.
`PipelineEngine::with_params` with `DbParams { join: 16, .. }` widens the map
by 16 pixels to both sides and joins them. On 40 invented signs and receipts
the CPU entry read 149 of 151 words with it and 134 without. It is off by
default, because it also joins what stands close together on one row: on 12
invented lists with private details 44 of 60 were found with it and 52
without. Never use it for redaction.

## Files on the phone

| What | Default path |
|---|---|
| npud socket | `/run/npud/socket`, then `@denial-npud` |
| NPU dictionary | `/run/current-system/sw/share/ocr/ppocrv6s/rec.yml` |
| CPU models | `$DENIAL_OCR_CPU_MODELS`, then `~/.local/share/denial-ai/models/ppocrv6-small/` (`det.onnx`, `rec_320.onnx`, `rec_800.onnx`, `rec_1600.onnx`, `rec.yml`), else `/run/current-system/sw/share/ocr/ppocrv6s/` (nixos-nx809j `ocrModels.cpuFallback`) |
| ONNX Runtime | `$ORT_DYLIB_PATH`, `/run/current-system/sw/lib/libonnxruntime.so` |

## Auto-redact

`redact::find(lines)` gives each hit with the quads of the words it covers;
`redact::boxes` pads each by 15% of its height. Found: emails, phone numbers,
card numbers (Luhn), IBANs (mod 97), IP addresses, API keys and tokens
(known prefixes, then long high-entropy runs that are not paths), one-time
codes after "code", "OTP", "PIN" or "verification". Not found: names and
street addresses.

## Tests

`cargo test -p denial-ocr`. Without files the tests use fakes (a scripted
npud on a Unix socket with memfds for dma-bufs) and the fixtures in
`tests/fixtures` (the phase 1 fake-PII screen read on the CPU and the NPU).
With files:

| Variable | Runs |
|---|---|
| `DENIAL_OCR_CPU_MODELS`, `ORT_DYLIB_PATH`, `DENIAL_OCR_IMAGES`, `DENIAL_OCR_EXPECT` | `tests/cpu_e2e.rs`: the CPU entry end to end, word-bag F1 against phase 1 |
| `DENIAL_OCR_REAL_JSON` | no redact hit on real screenshots' OCR (kept out of the repository) |
| `DENIAL_OCR_REC_YML` | the real dictionary has 18,708 entries |
