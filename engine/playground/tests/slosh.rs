//! Shaking the shape sloshes its liquid as swipely's dot does: the shape's speed in surface sizes
//! a second (one surface is one ripple, swipely's dot radius) and the grid's flow in ripples a
//! second. Before, both were divided by 2 ripples' px, so the slosh hardly woke (energy 0.03).
//! `-- --nocapture` prints the run.

use playground::goo::Goo;

#[test]
fn shaking_sloshes() {
    let mut g = Goo::default();
    g.size = (650.0, 330.0);
    for _ in 0..60 {
        g.advance(1.0 / 60.0);
    }
    g.grab();
    let mut peak = 0f32;
    let mut flow = 0f32;
    let mut drift = 0f32;
    for k in 0..240 {
        if k < 60 {
            g.drag(if k % 20 < 10 { 12.0 } else { -12.0 }, 0.0);
        }
        if k == 60 {
            g.release();
        }
        g.advance(1.0 / 60.0);
        let s = g.slosh();
        peak = peak.max(s.energy);
        flow = flow.max(s.flow_x.hypot(s.flow_y));
        drift = drift.max(s.drift_x.hypot(s.drift_y));
        if k % 30 == 29 {
            eprintln!(
                "t {:.1}s energy {:.4} flow {:.4} drift {:.4}",
                (k + 1) as f32 / 60.0,
                s.energy,
                s.flow_x.hypot(s.flow_y),
                s.drift_x.hypot(s.drift_y)
            );
        }
    }
    eprintln!("peak energy {peak:.4} flow {flow:.4} drift {drift:.4}");
    assert!(peak > 0.5, "the slosh hardly woke: energy {peak:.3}");
}
