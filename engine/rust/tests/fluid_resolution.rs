//! How much a shape's liquid depends on its grid: the same scene (a wide frame shaken once) at
//! coarse, the dot's own and fine cells (a shape's cells are as fine as `cells` makes the dot's).
//! A coarse grid can't hold eddies smaller than its cells, so only the big picture is held to the
//! dot's grid: how much it moves and how fast it calms. `print_curves` prints them all
//! (`--ignored --nocapture`).

use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use std::sync::Arc;

fn rounded(hx: f32, hy: f32, round: f32) -> Vec<(f32, f32)> {
    let mut p = Vec::new();
    for (cx, cy, a0) in [
        (hx - round, hy - round, 0.0f32),
        (-hx + round, hy - round, 90.0),
        (-hx + round, -hy + round, 180.0),
        (hx - round, -hy + round, 270.0),
    ] {
        for k in 0..=8 {
            let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
            p.push((cx + round * a.cos(), cy + round * a.sin()));
        }
    }
    p
}

/// (kinetic, curl, shear) each 0.25 s over 3 s after a sideways shake.
pub fn run(cells: i32) -> Vec<(f32, f32, f32)> {
    let d = Arc::new(Domain::polygon(&rounded(10.0, 1.0, 0.9), 0.05));
    let mut core = FluidCore::new();
    let mut i = FluidInput {
        domain: Some(d),
        r: 20.0,
        dt: 1.0 / 60.0,
        cells,
        most_cells: 1_000_000,
        ..FluidInput::default()
    };
    i.look.motion.slosh = 1.0;
    i.look.compress = 1.0;
    i.look.surface_from_liquid = 1.0;
    i.fresh = true;
    let mut o = FluidOutput::default();
    let mut out = vec![];
    for s in 0..180 {
        i.tick_n = 0;
        if s < 6 {
            i.tick_ax[0] = if s < 3 { 9000.0 } else { -9000.0 };
            i.tick_ay[0] = 0.0;
            i.tick_n = 1;
        }
        core.step(&i, &mut o);
        i.fresh = false;
        if s % 15 == 14 {
            out.push((o.kinetic, o.curl, o.shear));
        }
    }
    out
}

#[test]
fn it_moves_and_calms_alike_on_the_governors_grids() {
    let base = run(40);
    for cells in [32, 56, 64, 80] {
        let c = run(cells);
        // From a second on (the shake's own burst aside), the energy stays within 35 % of the
        // dot's grid's: a speed within about 20 %.
        for k in 3..c.len() {
            let r = c[k].0 / base[k].0;
            assert!(
                (0.65..1.5).contains(&r),
                "{cells} cells at {}s: {r}",
                (k + 1) as f32 * 0.25
            );
        }
    }
}

#[test]
#[ignore]
fn print_curves() {
    for cells in [24, 40, 64] {
        let c = run(cells);
        println!("cells {cells}");
        for (k, (kin, curl, shear)) in c.iter().enumerate() {
            println!(
                "  {:.2}s kin {kin:.4} curl {curl:.3} shear {shear:.3}",
                (k + 1) as f32 * 0.25
            );
        }
    }
}
