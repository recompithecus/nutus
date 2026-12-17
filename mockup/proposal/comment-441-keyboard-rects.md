A follow-up for apps, once the board is split: the keyboard inset only reports a height.

`denial_keyboard_inset_v1` gives an app one number, the keyboard's height (`docs/MOBILE_APP_INSETS.md`, "Keyboard inset"). With the board split in landscape, the middle between the two halves is free screen, but an app has to treat the whole bottom band as covered.

I ran into this with a task manager (denialwm/denial-apps#11): in landscape (1344 × 608 lp on my phone at scale 2) its filter has room for about one row of results above the keys, while the strip between the halves stays empty.

**Request:** an optional event next to the height, with the keyboard's rectangles in surface coordinates — one for a full board, two or three for a split board with its centre cluster. Apps that ignore it keep working from the height alone.
