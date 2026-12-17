[Feature Request] Keyboard inset: report the split keyboard's halves, not only its height

## Environment

- Denial 0.7.3 (`main` bff99b71) with the split landscape keyboard from #441 (my fork's `local/split-keyboard`)
- Nubia RedMagic 11 Pro (NX809J), landscape 1344 × 608 lp

## What happens

`denial_keyboard_inset_v1` gives an app one number, the keyboard's height (`docs/MOBILE_APP_INSETS.md`, "Keyboard inset"). With a split keyboard in landscape, the middle between the two halves is free screen, but an app has to treat the whole bottom band as covered.

In a task manager's filter (denialwm/denial-apps#11) that leaves about one row of results above the keys, while the middle strip between the halves stays empty.

## Request

An optional event, next to the height, with the keyboard's rectangles in surface coordinates (one for a full board, two or three for a split board with its centre cluster). Apps that ignore it keep working from the height alone.
