# governor: the frame-time governor (spec)

Keeps the frame rate up on what the device manages right now. It changes the frame rate only: the
liquid steps at its own fixed rate, so it looks and moves the same at any frame rate. Its one
change to fidelity is an emergency brake. New in the engine (not a swipely port). The same code
runs on the PC and the phone.

The grid a device runs at is picked once, at launch (`pick_cells`): the finest level (80, 56, 40,
28) at or under the user's Liquid detail whose liquid work a frame fits 35 % of the kept frame
period (`LIQUID_SHARE`), from a few timed steps of the app's own liquid.

## Modes

| Mode | Aims at | Kept before fidelity drops |
|---|---|---|
| battery (swipely "Battery") | 30 fps | 30 |
| normal (swipely "Balanced") | the screen's rate (60 up to unlimited) | 60 |
| performance (swipely "Smooth") | 120 fps (the screen's, when lower) | 120 |
| custom | its frame cap | its frame cap |

Never below 24 fps (`FLOOR_FPS`).

## The ladder

Rung 0 is the user's settings (the base: `AnimQuality`, with the grid picked at launch). Each rung
below changes one thing:

1. the frame rate, from the top down to 24, through 240, 165, 144, 120, 90, 72, 60, 45, 40, 30, 24
   (the mode's kept rate on the way: what it holds when the device is busy but not overloaded);
2. last, the brake: the liquid grid one level coarser, at 24 fps.

The liquid's rate, sparkles and rim lobes stay at the base.

The brake sticks. Once on, the ladder is made again from the coarser grid with no brake left, at
the same frame rate, so the frame rate climbs back as before but the grid stays coarser for as long
as the governor lives. The look changes at most once a session.

## Each frame

The app passes the frame's work (ms) and the time since the frame before (ms).

- A gap over 250 ms is a pause: ignored, and the averages start again.
- The frame is over budget when its work takes more than 85 % of the frame period, or it came over
  1.6 periods after the last one (a missed vsync).
- Down fast: 3 frames over budget in a row step down a rung; 2 rungs when the fast average (weight
  1/4) is over 1.6 budgets. The next 4 frames are ignored while the new rung takes hold.
- Up slowly: the next rung up is expected to cost the slow average (weight 1/32) times its ratio to
  this rung. That ratio is learned 8 frames after each one-rung step (half old, half new, kept
  within 1 to 8); before that it is 1 for a frame-rate rung and 1.5 for a fidelity rung. The
  expected cost must stay under 90 % of that rung's budget, and the fast average times the ratio
  under its whole budget, for the hold time: 1 s at first. A step down within 3 s of a step up
  doubles the hold (up to 16 s); 20 s with no step down halves it again.
- A fixed governor (bit-exact runs, the debug switch) stays at rung 0.

## Cases

`scenes.txt` describes made-up devices; `expected.csv` is the plan after each segment and every 120
frames. Every implementation must give the same rows. The cases also check: never below 24 fps, and
an idle device stays at rung 0.
