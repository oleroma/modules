# Swipely's menu drawn by the engine: what Swipely changes

Engine 0.63.0 (#42). Calls and list: `engine/API.md`, "The menu". Read from swipely a2ba5dd.
The one condition: panels, fans, sweep and swipe line look the same as now. Settings may look different.

## What Swipely does
1. One see-through surface over the menu's window (SurfaceView on top, or a TextureView), handed to
   `GelMenu.of(gelFluid)` with `attach(surface, w, h)`; `detach()` in surfaceDestroyed. All of the menu goes on
   it: Android's canvas can't sit between its layers (that is what stopped ChipDot in December).
2. Pictures once each: icons (IconRenderer's bitmaps), letters and symbols (GlyphInk), labels with their
   plates' text. ARGB_8888, `copyPixelsToBuffer` into a direct buffer, `picture(id, w, h, buffer)`. Letters that
   change colour go as white and are drawn with `stencil`. Whenever `start()` is another number, give them all again.
3. A frame: `begin()`, the same draw calls in the same order as now, `show()`. No call waits.

| Now | GelMenu |
|---|---|
| GooPass.begin..shapes, draw(part), draw(GLOW) | `pass(...)` with GooPass's own prims (20 floats each), then `goo(part, add)` |
| DiscShape, ToggleOutline, plates, inactive discs | `shape` (type, outline width) |
| setShadowLayer under a backplate | `shadow`, x and y moved by the drop |
| SwipeLine's gradient | `line` |
| SoftAccent soft / inner | `glow` / `inner` |
| drawBitmap, GlyphInk, drawText | `picture` / `stencil` |
| saveLayer(Alpha) of dimmed levels, dots fading | `group` ... `end` |
| Dots, and the edge's lines turning into them (drawRoundRect, filled or a ring, halo under it) | `shape` with `BOX`: half across, half along, corner = the smaller; a ring's width as the outline width |
| The number in a ringed dot, with its dark halo stroke | two pictures: the stroked digits and the digits, both `stencil` |
| IconMask's path | `outline(xy)`, when the mask changes |

4. Goes away then: res/raw/goo.agsl, GooPass's shader half, SoftAccent's shaders, EngineLook's uniforms, ChipMaps,
   ChipDot. Gestures, picking, layout, MenuModel and the resting edge dots stay as they are.

## To know
- `GelMenu.of` is null with an engine file older than 0.63.0: the built-in engine has to be 0.63.0 or newer.
- `start()` is 0 until the graphics chip is ready after the service starts: ask for `gelFluid.chip()` at service
  start, not at the first swipe, or the first menu shows late.
- The liquid, its look and its age come from the GelFluid by themselves.
- One difference: a dot with the liquid off takes its surface pattern's clock from the liquid's surface, not
  from Swipely's SurfaceStir.
- One menu per GelFluid: settings previews need a liquid and a menu of their own.

## To check on the phone
Frame time, not measured yet (the cloud has no phone chip): `GelMenu.status()` gives it. Compare with today's
Swipely, with a full panel, a fan open and the liquid moving, before the build is handed over.
