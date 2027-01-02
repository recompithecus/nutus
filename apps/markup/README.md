<p align="center">
  <img src="assets/masthead.svg" width="100%" alt="Markup. Mark up a screenshot before you share it.">
</p>

<p align="center">A screenshot editor for Denial, on the phone and at a desk.</p>

<p align="center">
  <a href="Cargo.toml"><img src="assets/badge-version.svg" height="22" alt="Version 0.1.0"></a>
  <a href="Cargo.toml"><img src="assets/badge-rust.svg" height="22" alt="Rust 2024 edition"></a>
  <a href="Cargo.toml"><img src="assets/badge-gpui.svg" height="22" alt="GPUI, denialwm's checkout"></a>
  <a href="https://github.com/denialwm/denial"><img src="assets/badge-denial.svg" height="22" alt="Denial, phone and desktop"></a>
</p>

---

Markup opens when you tap the preview card after a screenshot in Denial.
You crop the picture, draw on it or hide parts of it. **Done** saves it,
puts it on the clipboard and closes. Markup opens any PNG or JPEG too.

## Use

Take a screenshot and tap its preview card. To open a file yourself:

```sh
denial-markup ~/Pictures/Screenshots/shot.png
```

With no file, Markup shows your screenshots as a grid by day. To run it
from source, see [build](docs/build.md).

## Features

| | |
| --- | --- |
| ✅ | Crop, pen, marker, arrow, box and text |
| ✅ | Redact by pixelate or blur; the saved file keeps none of the pixels under it |
| ✅ | **Done** saves and copies the picture; Copy and Share also work on their own |
| ✅ | Touch layout on the phone; rails, mouse and keys when the phone is docked at a desk |
| ✅ | Back keeps your marks as a draft for 7 days |
| ✅ | [Find private info](docs/find-private-info.md): reads the text on the phone's NPU and hides what it finds, in one step you can undo |
| 🧪 | [Automatic check](docs/automatic-check.md) on open and before you share: built, not yet on the phone |

## Docs

| | |
| --- | --- |
| [layout](docs/layout.md) | How the bars and rails follow the window's size |
| [marks](docs/marks.md) | How marks are kept, drawn and undone, and how redaction works |
| [saving](docs/saving.md) | Done, Copy, Share, Back, and the clipboard |
| [find private info](docs/find-private-info.md) | What Find reads, where it runs and what it finds |
| [automatic check](docs/automatic-check.md) | The check on open, in Share, and Undo for a picture hidden earlier |
| [keys](docs/keys.md) | Keys, the mouse and touch gestures |
| [shell contract](docs/shell-contract.md) | The command line Denial's shell calls, and what Markup prints |
| [design](docs/design.md) | How Markup follows Denial's look |
| [build](docs/build.md) | Build, test, dependencies and the icon |

## Notes

- Markup builds against the local denialwm/gpui checkout beside denial-apps, as Messages does.
- Copy needs `wl-copy` from wl-clipboard. Without it, Copy says "Copy failed".
- The icon is Yaru's `screenshot-app`, CC BY-SA 4.0.
- The screenshots show made-up messages: Jordan Fake, `example.com` and a test card number.

<p align="center">
  <img src="assets/editor.png" width="100%" alt="The same editor on a phone and at a desk. A chat screenshot carries a yellow marker, a pixelated card number, a blurred key, a red box, a circle, an arrow and the label Booked for two.">
</p>
<p align="center">
  <img src="assets/find-private-info.gif" width="320" alt="Find private info. Find reads the made-up messages, the panel says 7 found, read by This phone (NPU), and Redact 7 pixelates them.">
</p>
