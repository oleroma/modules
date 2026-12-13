//! 🟥 Wake: what moves through a liquid sheds eddies behind it. A finger a few millimetres wide
//! moving at a hand's speed through a thin liquid leaves a street of them, one off each flank in
//! turn, each turning the way the liquid shears there (dragged along by the finger on one side
//! of it, still on the other). The push itself (`splat::poke`) is smooth and far wider than a
//! grid cell, so no eddy comes of it alone: this drops them in, a quarter to under a half of the
//! finger's reach wide ([`WIDTH`]), one for every [`SPACING`] of its reach that it travels.

use crate::blocks::grid::Grid;
use crate::blocks::push::splat;
use crate::jm::{self, JRandom};

/// How far the finger travels between two eddies, in its reaches.
pub const SPACING: f32 = 0.09;
/// How far off the finger's path an eddy is shed, in its reaches: at its flank, where the liquid
/// it drags along shears against the liquid at rest.
pub const FLANK: f32 = 1.2;
/// An eddy's width, in the finger's reaches, least and most.
pub const WIDTH: (f32, f32) = (0.22, 0.44);
/// How fast an eddy turns at its fastest, as a share of the finger's speed.
pub const TURN: f32 = 0.25;
/// The fastest the eddies shed in one step turn the liquid, in grid cells a step: faster is more
/// than the grid can carry. (They emptied cells of a stiff layer on the finest grid, and it ran
/// away.)
pub const MOST_CELLS_A_STEP: f32 = 1.0;
/// How much of a finger's push still carries the liquid along with it; the rest of its work
/// goes into the eddies.
pub const CARRIED: f32 = 0.7;
/// A twirl of strength 1 turns this fast at its fastest (`splat::twirl`: 15 r / s e^(−r² / s²),
/// at r = s / √2).
const TWIRL_PEAK: f32 = 6.433;

/// Where the wake is: how far the finger has travelled since its last eddy (radii), and the
/// flank the next one is shed from.
#[derive(Clone, Copy, Debug)]
pub struct Wake {
    run: f32,
    side: f32,
}

impl Default for Wake {
    fn default() -> Self {
        Wake {
            run: 0.0,
            side: 1.0,
        }
    }
}

/// The eddies a finger at (`x`, `y`) moving at (`vx`, `vy`) through the liquid (radii a second,
/// against it) sheds in `dt` seconds, added to `fu`, `fv` (a push a second, as `splat::twirl`'s).
/// `reach`: how far the finger's push reaches, radii.
pub fn shed(
    g: &Grid,
    fu: &mut [f32],
    fv: &mut [f32],
    rnd: &mut JRandom,
    wake: &mut Wake,
    (x, y): (f32, f32),
    (vx, vy): (f32, f32),
    reach: f32,
    dt: f32,
) {
    let speed = jm::hypot(vx, vy);
    if speed <= 0.0 || dt <= 0.0 {
        return;
    }
    let (ax, ay) = (vx / speed, vy / speed);
    let gap = SPACING * reach;
    wake.run += speed * dt;
    while wake.run >= gap {
        wake.run -= gap;
        // Behind the finger by what it has travelled since, off its path to one flank.
        let back = wake.run + reach * rnd.next_float();
        let off = wake.side * FLANK * reach * (0.5 + rnd.next_float());
        let ex = x - ax * back - ay * off;
        let ey = y - ay * back + ax * off;
        let es = (WIDTH.0 + (WIDTH.1 - WIDTH.0) * rnd.next_float()) * reach;
        let ek = wake.side * TURN * speed * (0.5 + rnd.next_float()) / (TWIRL_PEAK * dt);
        splat::twirl(g, fu, fv, ex, ey, es, ek);
        wake.side = -wake.side;
    }
}

/// Adds a step's eddies (`wu`, `wv`, a push a second as [`shed`] left them) to the pushes `fu`,
/// `fv`, speeding no cell up by more than `most` (radii a second) or than [`MOST_CELLS_A_STEP`]
/// in the `dt` seconds of the step.
pub fn join(g: &Grid, fu: &mut [f32], fv: &mut [f32], wu: &[f32], wv: &[f32], most: f32, dt: f32) {
    let most = jm::min(most, MOST_CELLS_A_STEP * g.h / dt) / dt;
    for k in 0..g.w * g.wy {
        let push = jm::hypot(wu[k], wv[k]);
        if push <= 0.0 {
            continue;
        }
        let keep = jm::min(1.0, most / push);
        fu[k] += wu[k] * keep;
        fv[k] += wv[k] * keep;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const REACH: f32 = 0.6;

    fn grid() -> Grid {
        Grid::square(2.0, 64, 66 * 66)
    }

    /// The pushes a finger moving right at `speed` from the middle sheds in `steps` steps.
    fn shed_for(g: &Grid, speed: f32, steps: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut fu, mut fv) = (vec![0.0; g.w * g.wy], vec![0.0; g.w * g.wy]);
        let (mut rnd, mut wake) = (JRandom::new(1), Wake::default());
        for k in 0..steps {
            let x = speed * DT * k as f32;
            shed(
                g,
                &mut fu,
                &mut fv,
                &mut rnd,
                &mut wake,
                (x, 0.0),
                (speed, 0.0),
                REACH,
                DT,
            );
        }
        (fu, fv)
    }

    #[test]
    fn a_still_finger_sheds_nothing_and_a_moving_one_sheds_eddies() {
        let g = grid();
        let (fu, _) = shed_for(&g, 0.0, 10);
        assert!(fu.iter().all(|v| *v == 0.0));
        let (fu, fv) = shed_for(&g, 3.0, 10);
        assert!(fu.iter().chain(&fv).any(|v| *v != 0.0));
    }

    #[test]
    fn eddies_turn_both_ways_and_push_the_liquid_nowhere() {
        // An eddy only turns the liquid: all it adds sums to (almost) no push at all.
        let g = grid();
        let (fu, fv) = shed_for(&g, 3.0, 10);
        let (sum, size) = (
            fu.iter().sum::<f32>().abs() + fv.iter().sum::<f32>().abs(),
            fu.iter().map(|v| v.abs()).sum::<f32>(),
        );
        assert!(sum < 0.05 * size, "net push {sum} of {size}");
        // One off each flank in turn, turning opposite ways: above the path and below it the
        // liquid is turned against each other.
        let mut wake = Wake::default();
        let mut rnd = JRandom::new(1);
        let (mut u, mut v) = (vec![0.0; g.w * g.wy], vec![0.0; g.w * g.wy]);
        let gap = SPACING * REACH;
        shed(
            &g,
            &mut u,
            &mut v,
            &mut rnd,
            &mut wake,
            (0.0, 0.0),
            (gap / DT, 0.0),
            REACH,
            DT,
        );
        assert_eq!(wake.side, -1.0);
        shed(
            &g,
            &mut u,
            &mut v,
            &mut rnd,
            &mut wake,
            (0.0, 0.0),
            (gap / DT, 0.0),
            REACH,
            DT,
        );
        assert_eq!(wake.side, 1.0);
    }

    #[test]
    fn joined_eddies_speed_no_cell_up_by_more_than_the_most() {
        let g = grid();
        let (wu, wv) = shed_for(&g, 6.0, 20);
        let (mut fu, mut fv) = (vec![0.0; g.w * g.wy], vec![0.0; g.w * g.wy]);
        let most = 0.2;
        join(&g, &mut fu, &mut fv, &wu, &wv, most, DT);
        let fastest = fu
            .iter()
            .zip(&fv)
            .map(|(u, v)| jm::hypot(*u, *v) * DT)
            .fold(0.0, f32::max);
        assert!(fastest <= most * 1.001, "{fastest}");
        assert!(
            fastest > most * 0.9,
            "the eddies were strong enough to be held: {fastest}"
        );
        // On a grid too coarse or a step too long for `most`, a cell a step holds them.
        let (mut fu, mut fv) = (vec![0.0; g.w * g.wy], vec![0.0; g.w * g.wy]);
        join(&g, &mut fu, &mut fv, &wu, &wv, f32::INFINITY, DT);
        let fastest = fu
            .iter()
            .zip(&fv)
            .map(|(u, v)| jm::hypot(*u, *v) * DT)
            .fold(0.0, f32::max);
        assert!(fastest <= MOST_CELLS_A_STEP * g.h / DT * 1.001, "{fastest}");
    }
}
