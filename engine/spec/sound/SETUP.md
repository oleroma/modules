# Sound settings as an app hands them over

`play::Player` (and the Android bridge's `GelSound`) takes an app's sound settings as JSON. Swipely writes
them in `gesture/EngineSound.kt` (`SoundJson`). Every key may be left out; then it takes the default below.
Numbers are whole numbers unless said otherwise; out-of-range numbers are clamped as swipely's settings do.

## Global setup (`GelSound.setup`, `play::json::setup`)

| key | meaning | default |
|---|---|---|
| `on` | the sound plays at all | false |
| `volume` | 0..100 % | 70 |
| `pick`, `open`, `run` | the click plays on that menu moment | true |
| `tuning` | the click's sound (below) | the plain click |
| `fx` | its effects (below) | all off |
| `goo` | the goo dot's gel body: `hz`, `settle` (ms), `damp` (mode damping), decimals | none: water and the default gel |
| `voices` | notes at once, 1..16 | 6 |
| `stereo`, `reverb`, `room` | 0..100 % | 0, 0, 50 |
| `capture` | keep the last seconds played as click-capture.wav (`GelSound.captureDir`) | false |
| `bank` | the goo's sounds as swipely saves them: `click` (effects on the click), `sounds`, `off` (parts switched off: `menu`, `body`, `liquid`, `flakes`, `material`) | empty |

`tuning`: `pitchPct`, `pitchNote` (MIDI, 0: from `pitchPct`), `sharpness`, `ring`, `body`, `double`,
`wobbleOvershoot`, `wobbleSquash`, `wobbleHz` (tenths of Hz), `wobbleSettle` (ms), `wobbleDepth` (cents), `octave`,
`instrument` (`ratchet`, `sine`, `triangle`, `square`, `saw`, `noise`, `pluck`, `wood`, `bell`, `glass`, `soft`,
`built`), `tone` (`partials` 1..8, then `tilt`, `hollow`, `stretch`, `damping`, `noise` in whole %), `attack`,
`hold`, `release`, `repeat`, `gap`, `fade`.

`fx`: `scale` (`off`, `smooth`, `major`, … as swipely's `PitchScale` keys), `direction` (`up`, `down`, `swipe`),
`melody` (a tune's id, `off`), `melodyMode` (`place`, `sequence`), `wobbleDepth`, `step` (cents, Smooth), `glide`
(ms), `chord` (`off`, `triad`, `fifth`, `octave`), `character`, `speed`, `variation`, `contrast` (%).

A sound in `bank.sounds`: `trigger` (an event `pick` … `bubble`, a state `shear` … `fast`, or a state's
`<state>_on` / `<state>_off`), `on`, `instrument`, `hz`, `sharp`, `ring`, `body`, `attack`, `release`, `glide`,
`glideMs`, `level`, `reverb`, `vary`, `penta`, `chance`, `gap`, `gate`, `effects`. An effect: `signal` (one of
`play::json::SIGNALS`), `param` (`level`, `pitch`, `brightness`, `decay`, `hold`, `pan`, `reverb`), `amount`
(-100..100), `curve` (`lin`, `late`, `early`, `bell`), `smooth` (0..2), `fade` (ms).

## An item's own settings (`GelSound.look`, `play::json::look`)

Overrides only, over the global setup: `on`, `volume`, `pick`, `open`, `run`, `note` (semitones from the plain
pitch, in place of any scale or tune; never inherited) and a `tuning` with any of the keys above. Its tuning
starts from the plain click with the global sound's pitch, shape, instrument, tone, envelope and repeat; an own
`pitchPct` stands over the global `pitchNote`. The app numbers each look (0..) and hands them again after each
new setup.
