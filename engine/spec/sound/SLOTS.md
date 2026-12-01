# Sound, sound first: sources, envelope and slots (bank v2)

Status: design agreed with Olex on 2026-12-01; built in engine 0.5.0 (`engine/rust/src/bank/`, Android
`oleroma.engine.GelBank`). Rust first: this is built in `engine/rust`,
and swipely's Kotlin mixer stays frozen on bank v1 as a fallback (Diag › Engine › Kotlin). Design doc with
the reasoning: [Sound editor redesign](https://claude.ai/artifact/4i6Dd3GwyyZmVXRu2NpKVL).

## Why

Bank v1 (`SoundBank`: sounds on triggers, effects `signal → param` with curve, smooth and fade, plus the
click's own effects) gives one thing three roles: a card line in the editor is a place a sound plays and also
a driver dragged onto an effect, every event doubles as a fading number, every state shows up three times
(while, starts, stops), and the click is a special "main sound" whose effects live elsewhere. Olex found it a
mess. Bank v2 flips it: **start from the sound, plug sim drivers into its slots.** Drivers are never objects
of their own.

## The model

A **sound** = one **source** + one **envelope** (ADSR) + a fixed set of **slots**. A slot takes a driver
(usually one, at most two, summed). That is the whole model: pick a driver, put it in a slot.

| Slot | Takes | Does |
| --- | --- | --- |
| Strike | events (any number of them) | plays the sound once per event; the event's size scales the hit |
| Hold | one quantity + Starts at % | gate: on while the quantity ≥ Starts at, off below Starts at × 0.7 (hysteresis, as v1 drones) |
| Sustain | quantity | the level a struck note rings on at after its decay, never above the strike's level |
| Level | quantity, amount ±, range | louder / quieter |
| Pitch | same | cents (±600 shifting drivers, ±1200 following ones, as v1 `GooFx`) |
| Brightness | same | sharper / darker |
| Decay | same | rings longer / shorter (read at the strike only) |
| Pan | same | left / right |
| Reverb | same | more / less room (read at the strike only) |

Each driver in a slot has: `amount` (-100..100 %), `from`/`to` range (0..100 %: below `from` nothing,
at `to` the whole amount, linear between). Range replaces v1's curves; a threshold is `from > 0`.
Smoothing is not a setting: each quantity has a fixed lag (the v1 soft lag for fast ones: flow, finger,
eddies, shear, stir; none for body swing and rim, which already move smoothly).

### Envelope

Attack, Decay, Sustain level, Release; the sound decides one-shot vs continuous by its slots:

- Strike only: attack → decay → silence (one-shot).
- Hold only: gate on → attack up to sustain level; stays while the gate is on; gate off → release.
- Strike + Hold: holds while the gate is on, each strike adds an accent on top, which decays back to sustain.
- Strike + Sustain slot: the struck note decays to the Sustain driver's level and rings there while that
  quantity lasts (spring starts it, liquid carries it). Replaces v1's HOLD param ("Ring on").

### Drivers

Events (Strike): pick, open, run, snap, landing, rim, flash, wall, bubble, and each state's start and stop.
Quantities: kick, size, place, viscosity, damping, tension, stir, flow, eddies, shear, swing, rim, finger,
wobble (v1 `GooSignal` minus the `env_*` envelopes). Static ones (viscosity, damping, tension, kick, size,
place) are read at the strike; the rest live every block.

### Sources

| Source | Makes the wave from | Own settings |
| --- | --- | --- |
| Synth | v1 instruments (ratchet, sine…, glass, wood, bell, soft) and their settings | as v1 `GooSound` patch fields |
| Body modes | gel body modes (core swing, rim, rim 3-lobe, 4-lobe, breath): each mode's amplitude drives a resonator at its own Hz × 2^transpose | Transpose (octaves, default 6), Modes on/off, Core vs Rim balance |
| Liquid noise | noise through a band-pass whose centre and width follow eddies / shear; bubbles as short sine chirps at Minnaert-like pitch from bubble size | Grain (dark..fizzy), Bubbles (rate) |
| Particles | each flake event emits one Hann-windowed grain (sine or noise) | Grain ms, Grain pitch, Density cap (grains/s) |

Body modes needs the rim mode amplitudes and Hz each frame as new signals (swipely `FeedbackEngine` RIM3,
RIM4, BREATH; engine `body.rs`).

The click becomes an ordinary sound: source Synth with instrument ratchet whose patch is the click's own
settings (`RatchetSynth.fill`), Strike = pick / open / run as `sound_on_pick|open|run` had it, slots =
v1 click effects.

### As built (engine 0.5.0)

Where the design above left a choice open, the engine does this:

- **Envelope on a Synth source.** `a` is the note's attack, `r` its release. `d` 0 keeps the instrument's own
  decay (its Ring, `source.ring`); `d` > 0 sets the main tone's decay to `d` ms. `s` is the level a held
  (Hold) note rings on, % of its strike. The carry-over sets `d` 0, `s` 100 on a v1 state's sound, else 0, so
  carried sounds are v1's to the sample (`tests/bank_v2.rs`).
- **Envelope on the other sources.** Attack (struck at least 1 ms, a gate at least 5 ms), decay `d` ms (0:
  120 ms) to the sustain level (`s` while held, else the Sustain slot's level, else 0), release `r` ms
  (at least 5 ms).
- **The click** is a Synth sound with `"instrument":"click"`: its notes come from the app's click settings
  (`click.rs`), through `BankMixer::click`, played only on the moments in its Strike, at `level` % (100 is
  the click as set), shaped by its slots. Its envelope is the click's own.
- **A sound's room** is its own `"reverb"` (%, as v1's), which the Reverb slot moves.
- **A state's start or stop** in Strike counts the state as on at `"edgeAt"` % (default 3), as v1's gate.
- **Event size** is the `size` driver; nothing scales a hit unless a slot says so.
- **Drivers per slot**: the editor shows two; the engine takes up to 8 (a v1 bank may carry more).
- **Pan** and **Decay**, **Reverb** are read at the strike. Level, Pitch, Brightness and Sustain follow a live
  quantity every block.
- **Hold** follows stir, flow, eddies, shear (the stir while the shear is 0, as v1), finger or wobble. Its
  drone is as loud as `x·√x` of its quantity (as v1's), and lets go 25 blocks after the gate closes.
- **Body modes** reads `GelBody::modes()` (amplitude and Hz of core, rim, three lobes, four lobes,
  breathing; Android `GelBank.modes(GelBody)`), each a sine at Hz × 2^transpose, faded out where it would
  pass 11 kHz; Brightness adds its second harmonic. `balance` 50 plays core and rim modes at full.
- **Liquid noise**: white noise through a band-pass centred at 220 Hz × 2^(grain·4) × 2^(2·eddies)
  (at most 6 kHz), Q from 6 (still) down to 1 (full shear), then a 7 kHz low-pass; bubbles up to 30 a
  second at full eddies, chirps rising 30 % over 6–28 ms.
- **Particles**: one grain per event while the sound's bucket (filling at `density` a second, holding a
  tenth of a second's worth) has one; 32 grains at most at once.
- **Nothing above the top**: a Synth wave (sine .. saw) is never struck or bent above 11 kHz.

## Bank v2 JSON

```json
{"v":2,"sounds":[{"id":"s1","name":"Plop","on":true,
  "source":{"kind":"synth","instrument":"sine","hz":420,"sharp":50,"ring":14,"body":0,"glide":60,"glideMs":75,"vary":50,"penta":false},
  "env":{"a":2,"d":60,"s":0,"r":60},
  "level":50,"chance":100,"gap":0,
  "strike":["rim"],
  "hold":null,
  "slots":{"level":[{"d":"size","amt":100,"from":0,"to":100}],"pitch":[{"d":"size","amt":-25},{"d":"tension","amt":100}]}}]}
```

`hold` is `{"d":"eddies","at":20}`. `source.kind` is `synth` | `modes` | `liquid` | `particles`.
`slots` keys: sustain, level, pitch, brightness, decay, pan, reverb. Missing = default.

Each source's own fields and their defaults: synth `instrument` (as v1, or `click`), `hz` 1000 (60..8000),
`sharp` 50, `ring` 20, `body` 0, `glide` 100 (25..400), `glideMs` 0, `vary` 50, `penta` false; modes
`transpose` 6 (0..8), `modes` all of `["core","rim","rim3","rim4","breath"]`, `balance` 50; liquid `grain` 50,
`bubbles` 30; particles `grainMs` 30 (2..200), `hz` 2400, `density` 40 (1..200), `wave` `sine` | `noise`. A
sound's `reverb` 0, `edgeAt` 3; `env` a 2, d 0, s 0, r 120. Out-of-range numbers are kept in range, unknown
names dropped. Reference: `v2/presets-v1.json` carries over to `v2/presets-v2.json`.

## Carry-over from bank v1 (one-time, at load)

| v1 | v2 |
| --- | --- |
| sound on an event trigger | that event in Strike |
| sound on a state | Hold = that quantity, at = gate % |
| sound on `<state>_on` / `_off` | Strike = that state's start / stop event |
| effect signal → param | driver in that param's slot, same amount |
| HOLD param effect | Sustain slot |
| curve lin / late / early / bell | range 0–100 / 30–100 / 0–50 / 0–100 |
| smooth, fade | dropped (fixed per driver) |
| `env_*` signals | dropped (no preset uses them) |
| click effects + `sound_on_*` | a "Click" sound, source = click synth |
| attack / release / ring | env a / r / d; s = 0 |

## Never crackle (Olex: no configuration may ever crackle)

- Slot values move only by per-block interpolation; gate opens / closes through attack / release, each ≥ 5 ms.
- Hold has hysteresis; Sustain ≤ strike level; every voice band-limited at 12 kHz (`Voice.TOP_HZ`).
- Particles: windowed grains only, hard cap on grains per second and voices.
- Everything through the 40 Hz DC-block high-pass, the low cut and the limiter, as now.
- Tests: port swipely's `ArtifactTest` fuzz (no clicks, clipping, DC, aliasing) to random v2 banks over every
  source and slot; new scenes in `scenes.txt` for each source and the carry-over of the v1 presets.

## Order

1. Bank v2 model + carry-over + envelope + slots, Synth source only. Same sounds as v1 through the carry-over.
2. Body modes and Liquid noise sources (new body / liquid signals).
3. Particles source; the fuzz tests over all of it.
4. swipely: new editor (sound list → sound screen: source, envelope, slots; driver library strip that lights up
   the slots using a driver), writing bank v2. Done in swipely after an engine release with v2.

Olex chose one build at the end, and new presets rebuilt around Body modes + Liquid noise (2026-12-01).

## Presets (`bank::presets`, `v2/presets.json`)

The default bank, rebuilt around the new sources rather than carried over (a user's own saved v1 bank is
still carried over as it is read):

| Sound | Source | Plays | Drivers |
| --- | --- | --- | --- |
| Click | the click's notes | pick, open, run | as Olex's v1 click: swing, rim, kick, viscosity, damping, eddies, stir |
| Gel ring | Body modes, all, +6 oct | snap | kick → level, brightness; viscosity → shorter; wobble → sustain |
| Wobble hum | Body modes, core + rim, +6 oct | holds while wobble ≥ 8 % | swing → pitch |
| Landing | Body modes, core, +6 oct | landing | size → level |
| Plop | Body modes, rim lobes, +6 oct | rim | size → level; tension → pitch |
| Swirl | Liquid noise, grain 45 | holds while eddies ≥ 10 % | flow → level; shear → brightness |
| Bubbles | Liquid noise, grain 20, bubbles 70 | holds while eddies ≥ 25 % | eddies (25–100) → level; stir → brightness |
| Splash | Liquid noise, grain 80 | shear starts (30 %) | size → level; flow → brightness |
| Sparkle | Particles, sine 2.6 kHz, 40 ms | flash | size → level, pitch; place → pan |
| Wall tap (off) | Particles, noise 3.2 kHz, 12 ms | wall | size → level; viscosity → quieter; place → pan |
