# The goo's look

How the goo is lit and coloured, written once (`engine/shader/goo.look`) and drawn the same by every
app: swipely's phone (AGSL), oryx-win's graphics card (HLSL) and processor (Rust).

## What is shared and what isn't

- **Shared, the look:** coverage (`cover`, `over`), the surface patterns (`surfaceAt`), the sparkles
  (`particleGlints`), the dye (`dyeAt`), the gel (`gelLit`), the skin's glow (`shellGlow`), the liquid's
  own light (`liquidLight`), Flow glow and clearness (`flowStirAt`, `flowClearAt`), and `look`, which
  puts them together over one pixel.
- **The liquid's glow** (Goo lab, 0.38.0): only dyes glow. The fluorescent dye's light (on when
  `lqG.x` > 0) follows the liquid's depth by From depth (`glw.x` holds 1 − it: 0, the apps' value
  when they set none, is all of it), times 1 + From stirring (`lqG.w`) × the stir eased + From
  speed (`glw.y`, `flowSpeedAt`, 0 none) × the speed eased, each eased as s / √(1 + s²); and by
  whose dye it is: 1 + `glw.z` (Liquid colour › Glow − 1) where the dye is the liquid's own,
  1 + `glw.w` (Ink › Glow − 1) where it is the inks', blended by the inks' share of what the dye
  swallows. With `wdy` = 1 (the chip liquid) the ink map holds the water's liquids already mixed:
  alpha their dye (0 clear water, 1 full ink), rgb their colours times it (premultiplied, sRGB: a
  straight blend by how much dye each brings), read between cells as the map is (`liquidsAt`), and
  the flow map's blue how much that dye glows (the square root of a quarter of Bucket › Glow, mixed by dye: fine steps where it is faint, so its edge doesn't end a cell at a time), in place of
  `glw.zw`. With 0 the map holds the mix (`dyeAt`, `inkShareAt`).
- **Each app's own, the shapes:** swipely works out its dot, panels, icons, rings and holes from its list
  of shapes; oryx-win reads its frame's distance field. Each hands `look` the shape at the pixel
  (distance, colour, skin glow, middle, radius, coverage) and gives it, by the `@host` lines at the top
  of goo.look, its uniforms and how to read the liquid's maps and grids.

## Steep slopes

The relief tilts a face further than its light can follow, so its shade would go below none. From `SHADE_TOE`
(0.15 of the light on the face) down it fades by an exponential instead, as steep as it comes in, and reaches none only far
out (`shadeLeft`, the skin glow's too). Cut off at none, it ended in a line round each steep swirl's
shadow, and on a coarse grid that line was a stair (`tests/look_golden.rs`, `a_steep_slope_fades_into_its_shadow`).

## Dry spots and the film

The liquid's depth runs from 0 (dry) through 1 (even) to 2. Where it is 0 the liquid covers nothing
gives off no light and has no surface to tilt the light, whatever its dye, a solid one too; its colour is its own however thin it is.
Only Flow clearness (`thk.y`) keeps a least of the dye's thickness there, 0.04 at 100 % and in proportion below, so its calm
water ends in no line; over the app's shallows it goes too, over the last quarter of their depth.
Under it lies the film (`film`: colour, and in alpha how solid; Skin › Film opacity, 0 by default),
over all the goo's own shape: `result = liquid + film × (1 − the liquid's opacity)`, premultiplied,
one body to the antialiased edge. The film's colour is as set, lit by nothing; what the skin mirrors
and every glow lie over it. (`tests/look_shallows.rs`)

## The thin film

A soap bubble's or an oil film's colours on the skin (`iri`, `iriV`; the Thin film settings; `iri.x` 0,
the default: none). A film `d` nm thick of refractive index `n`, air on both sides, mirrors white light
(D65) by its wavelength: light off its front and off its back, `2 n d cos(inside)` further on, cancel or
add up. `filmShine` is the film's whole sum over its inner bounces stopped after two, with each colour's
spectrum written as four fading waves: no table, no texture. It stays within 0.04 of the whole
spectrum's sum, as a share of the brightest the film gets, at any thickness to 1500 nm, face on, for
soap water and for index 2 (`tests/look_shallows.rs`). A face at a grazing edge mirrors 0.35 at most.

- Thickness (`filmThick`): `iri.y` × what the liquid carrying the film has made of it × (1 + Drainage
  (`iriV.z`) × how far below the middle, −1 to 1). The liquid on the chip carries it (`film_on`,
  `FLUID.md`) and hands it over in the height map's alpha, a 127th each, 0 to 254; 255 means none
  carried (the liquid on the processor, or no film): then it is the liquid's depth now, by Follow depth.
  An app must read that map as it is, never premultiplied. Where the liquid is dry there is no film.
- What it mirrors: a room `iri.x` as bright as white, brightest overhead (the mirrored sky's shape), whatever
  the lamp and Room light are, and the lamp's own image, `FILM_LAMP` times the room. What it mirrors is
  taken from the light coming up through it. Past what a screen shows,
  its light levels off all three colours together, so its hue stays. The skin's glow and the liquid's own light are added
  after it, not dimmed.
- Only the liquid's own shapes have it, as the film below them. Its tilt is the skin's, waves and all.

## How it is made

`engine/shader/gen` reads goo.look and writes `engine/rust/src/look/`: `goo.agsl` (the source itself),
`goo.hlsl` (`const` becomes `static const`, `mix` `lerp`, `fract` `frac`, two-value `atan` `atan2`, a
vector from one number a cast) and `goo.rs` (a trait, `Goo`: the app's uniforms and functions are its
required methods, the shader's functions its provided ones). Each app's shader has a line `// @look`
where the look goes in when the shader is compiled (`engine::look::splice`, `oleroma.engine.GooLook`).
An `@host optional uniform float <name>` line (or `float4`) is a uniform an app may leave out: `goo.agsl` declares it
itself (so swipely's shader needn't, and it reads 0 there), an HLSL app defines it as its other
uniforms, and in `goo.rs` its method gives 0 unless the app gives it. Today: `mapSmooth`, which reads
the flow and height maps through a cubic B-spline (`liqSmooth`, `hgtSmooth`: four linear reads each)
instead of straight between cells, so the light on the liquid's slopes has no crease at a cell's edge
and the grid never shows; 0 reads them straight, as the golden pictures do. And `shoal`, Shallows to
the pixel: the liquid's depth (the height map's blue, as `bd`, 1 even) takes away
`shoal · shoalAt(p)` where the liquid is, the app's shapes' cover at the pixel, so the water's edge
over a letter is as sharp as the letter, and is never more there than `2 · (1 − shoal · shoalAt(p))`,
so at Depth 0 it is dry whatever wave stands beside it. 0 leaves the depth as it was. And `film`, the
goo's film (above), and `iri` and `iriV`, the thin film.
An `@host optional <float> <name>(<params>)` line is a function an app may leave out: `goo.agsl`
defines it giving 0 (swipely's shader needn't), an HLSL app defines it as its other functions, and in
`goo.rs` its method gives 0 unless the app gives it. Today: `shoalAt`.
The generator checks every name is known, no local takes a uniform's or function's name, and no name is
one a shader language reserves.

## The golden pictures

`scenes.txt` lists scenes: a round dot, radius `shape.r` px, in the middle of a 96 by 96 picture, the
shape handed to `look` as swipely's main does for a lone accent (its middle the centre, `ow` 1, `hk` 1,
`r` 10, coverage `cover(distance, 0)`), the uniforms as given, and maps made from `maps.seed`:

- the liquid's grid is `cells` across and down, each map `cells + 2` texels a side, over `flowS.z` radii
  each way; the sparkles' map is 128 by 128 over the same reach;
- `hash(k, i, seed)`: `x = (k * 7919 + i + seed * 104729) * 0x9E3779B9 ^ 0x85EBCA6B; x ^= x >> 15;
  x *= 0x2C1B3C6D; x ^= x >> 12` (32-bit wrapping), `i` the texel's index (row by row);
- flow map: rgb the bytes of `hash(1)` (bits 16, 8, 0), alpha 255; dye map (premultiplied): alpha
  `hash(2) >> 24`, rgb the bytes of `hash(3)` times alpha / 255; height map: rg the bytes of `hash(4)`
  (16, 8), blue `64 + (hash(5) & 127)`, alpha 255; sparkles: where `hash(6) % 5 == 0`, rgb the bytes of
  `hash(7)` (blue at least 2), alpha 255, else nothing;
- maps are read between texels, clamped at the edge, texel centres at .5 (as AGSL's `eval`); the
  sparkles' at whole cells.

`<scene>.png` is each picture, straight (not premultiplied) 8-bit RGBA, drawn by the Rust look
(`tests/look_golden.rs`). Any app's shader drawing the same scene matches it as seen (colour times
alpha, 8-bit): at most 3% of its pixels off by more than 2 of 255 in a channel, 0.5% by more than 8,
0.1% by more than 24, and none by more than 64. It can't be exact: each graphics chip works out
sin, pow, exp and a map's blend between texels a little differently, and the shine and ripples
magnify that in a few pixels (measured 2026-12: under 2%, 0.2%, 1 pixel and 39 at worst). The
Rust look itself matches its pictures exactly. A change meant to change the look redraws them
(`LOOK_BLESS=1`), in the same commit.
