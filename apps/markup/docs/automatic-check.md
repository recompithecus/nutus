# The automatic check

With Settings › Privacy › "Private details in images" on (all three by
default), Markup checks a picture for private details by itself, with
`libraries/denial-privacy`, the code `denial-redact` runs for the shell:
This phone (NPU) only, within 1 s, never the CPU; a busy NPU or a battery
under 15 % that is not charging skips it. A hot phone is checked all the
same.

- **On open**: "3 private details found · Review" at the canvas's bottom,
  nothing drawn or changed. Review opens Find's review with those finds (no
  second read). After 6 s the chip folds into a count on the Redact tool.
  Nothing found or skipped: nothing shows.
- **Share**: the sheet shows the picture with what it would hide, the kinds,
  Review in Markup, and **Share hidden** (chosen) / Share as is over Copy
  image and the apps. Share hidden writes the finds hidden; over a fresh
  capture it keeps the original 24 h, as the screenshot card's Hide. When
  it could not check: "Not checked for private details", why, and **Check
  now**, which may use the CPU.
- **A file hidden earlier** (within 24 h, by the card or Share): it opens as
  its kept original with a Redact mark over each hidden box, and "3 details
  hidden · Undo"; Undo puts the original back in the file.

The caution tone (Denial's `performanceWarning` amber, `Look::caution`)
marks only what is exposed now: the check's title, Share hidden, the chip's
shield and Review, all from `ui/caution.rs`. Debug builds take
`MARKUP_AUTO=found|later|review|share|share-failed` for stills.

