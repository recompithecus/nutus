# The shell's contract

```
denial-markup [--share] [--fresh] [--scale S] [--from X,Y,W,H] [PATH]
```

| Option | Meaning |
|---|---|
| `--fresh` | The capture is new and may be overwritten. |
| `--scale S` | The capture's output scale: image pixels per lp. Mark sizes are in capture lp. |
| `--from X,Y,W,H` | The thumbnail's rectangle in screen lp: the image grows from it into place. Used only where the window covers the screen (a phone); elsewhere a window cannot know where it is, so it is ignored. |
| `--share` | Opens straight into the Share sheet. |

On Done with a saved result Markup prints `saved <absolute path>` on stdout,
then `redacted` on a second line if the result holds a redaction, and exits
with 0. Closed without saving, it prints nothing and exits with 0.

