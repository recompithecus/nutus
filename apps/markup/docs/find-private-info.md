# Find private info

Find reads the text in the picture on the phone and covers what looks
private: emails, phone numbers, cards, IBANs, IP addresses, keys and
one-time codes. You check its finds, and **Redact N** adds them as Redact
marks in one step that Undo takes back.

<p align="center">
  <img src="../assets/find-private-info.gif" width="320" alt="Find on made-up messages. The Redact tool's Find reads the screenshot, the panel says 7 found, read by This phone (NPU), and Redact 7 pixelates the email, phone number, card, IBAN, IP address, key and code.">
</p>

## Use

1. Select **Redact**, then **Find** at the far end of its options. Where
   the row has no room, Find is in More as "Find private info".
2. Each find shows as the redaction it will be, with a white edge. Tap a
   find to keep it visible; it gets a dashed edge.
3. Select **Redact N**. Cancel, Back or Esc leave the picture as it was.

Undo removes all the marks that Redact N added, in one step.

## Where it reads

Find reads with `libraries/denial-ocr`, PP-OCRv6 small, on the readers the
user allows. The default is This phone, in this order, one at a time:

| Reader | Runs on | Falls back when |
| --- | --- | --- |
| This phone (NPU) | the Hexagon NPU, through npud, as prebuilt QNN context binaries | npud does not answer, has no binary for this SoC, or the NPU is busy |
| This phone (CPU) | ONNX Runtime with the same models | no ONNX Runtime or no model files |

The NPU reader needs npud to load and run prebuilt context binaries for
other clients: [denialwm/phonewave#96](https://github.com/denialwm/phonewave/issues/96).
The panel says which reader served and why it fell back, for example
"Read by This phone (CPU): the NPU was busy." Find never goes past the
readers the user allows. The record of a read keeps the reader, the time
and the codes, never the text or the picture.

## What it finds

| Found | Not found |
| --- | --- |
| Emails, phone numbers, card numbers (Luhn), IBANs (mod 97), IP addresses | Names |
| API keys and tokens, one-time codes after "code", "OTP", "PIN" or "verification" | Street addresses |

"Nothing found" says that names and addresses are not checked. When no
reader worked, the panel says "Couldn't read the text" and names the
readers it tried.

## Details

The Redact tool's options end with **Find** (in More as "Find private info"
where the row has no room). It reads the picture with `libraries/denial-ocr`
on the readers the user allows, This phone unless widened: the NPU through
npud, then the CPU through ONNX Runtime, one at a time, never past the
limit. Each email, phone number, card, IBAN, IP address, key or one-time code
found shows on the image as the redaction it will be, with a white edge; a
tap keeps one visible (dashed edge). The panel takes the bottom groups' place
(the tool rails' in landscape) and says who read it, and why when it fell
back: "Read by This phone (CPU): the NPU was busy." **Redact N** adds the
hidden ones as Redact marks in one undo step; Cancel, Back or Esc leave
nothing. When no reader worked: "Couldn't read the text", with the readers
tried. Names and street addresses are not found. When the panel's words need
more room, it grows over the canvas and the image refits above it. Debug
builds take `MARKUP_FIND=tool|more|read|keep|apply|undo` for stills.

Only apps that set `Host::FIND_PRIVATE` offer Find: Markup does, Clip does
not. The reading and its rules are in
[denial-ocr's README](../../../libraries/denial-ocr/README.md).
