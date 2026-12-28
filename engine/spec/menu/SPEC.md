# The menu's golden pictures

What `engine::menu` draws, checked against Swipely's own drawing from before the engine drew its menu:
`scenes.txt` holds menus as an app hands them over, and each `<scene>.png` what Swipely drew of it.
The pictures were made in Skia, the library Android draws with, from Swipely's unchanged shaders
(`goo.agsl` with the engine's look in it, and the two in `SoftAccent.kt`) and the canvas calls its menu
made: filled and outlined shapes, a blurred shadow under a backplate, the swipe line, icons and letters
as pictures, and dimmed levels as a layer with an opacity and a tint.

- Every picture is 360 by 360 px, premultiplied, over nothing.
- The goo's liquid is made from `spec/look`'s maps (seed 1, 40 cells) over 2.6 radii. `dip` gives the
  icons' dip: its first spot's corner, and one over its spots' spacing.
- Picture 1 is `picture-icon.png`, 2 is `picture-letter.png`; a scene also asks for one that isn't there.
- The icon mask is |x|^5 + |y|^5 = 1.
- Plain shapes and lines were drawn four times as big and averaged, for their exact coverage: the
  graphics chip works it out from the distance, as Android's does on the phone.

A picture passes with at most 3 % of its pixels more than 2 of 255 off in any channel, 0.5 % more than
8, 0.1 % more than 24, and none more than 64.

`cargo test --features gpu-test --test menu` draws them all. After a change that is meant to change
the look, `MENU_BLESS=1` before it writes the engine's own pictures in their place.
