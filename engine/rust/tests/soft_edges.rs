//! Edge softness (`look.soft_edges`, spec/fluid/DOMAIN.md): what the maps hold eases into its
//! limits instead of being cut off there, so fast swirls keep their shape; at 0 nothing changes.

use engine::fluid::{Domain, FluidCore, FluidInput, FluidOutput};
use engine::jm::soft_limit;
use std::sync::Arc;

#[test]
fn soft_limit_is_untouched_below_its_knee_bends_smoothly_and_never_passes_the_limit() {
    for soft in [0.25f32, 0.5, 1.0] {
        let knee = 127.0 * (1.0 - soft / 2.0);
        for x in [0.0f32, 1.0, knee * 0.5, knee - 0.01] {
            assert_eq!(soft_limit(x, 127.0, soft), x);
            assert_eq!(soft_limit(-x, 127.0, soft), -x);
        }
        let mut last = 0.0;
        let mut x = 0.0f32;
        while x < 2000.0 {
            let y = soft_limit(x, 127.0, soft);
            assert!(y >= last && y <= 127.0, "{soft} {x} {y}");
            // No corner: it never climbs faster than x does.
            assert!(y - last <= 0.5 + 1e-3, "{soft} {x}");
            last = y;
            x += 0.5;
        }
        assert!(soft_limit(5000.0, 127.0, soft) > 126.0);
    }
    // 0: a plain clamp.
    assert_eq!(soft_limit(300.0, 127.0, 0.0), 127.0);
    assert_eq!(soft_limit(-300.0, 127.0, 0.0), -127.0);
    assert_eq!(soft_limit(12.5, 127.0, 0.0), 12.5);
}

fn frame() -> Arc<Domain> {
    let p = [(-10.0, -1.0), (10.0, -1.0), (10.0, 1.0), (-10.0, 1.0)];
    Arc::new(Domain::polygon(&p, 0.05))
}

/// Shakes a frame hard and counts the flow map's cells at its top speed, and the height map's at
/// either end of its depth.
fn pinned(soft: f32) -> (usize, usize, usize) {
    let d = frame();
    let mut i = FluidInput {
        domain: Some(d),
        r: 20.0,
        dt: 1.0 / 60.0,
        fresh: true,
        ..FluidInput::default()
    };
    i.look.ink = 0.9;
    i.look.compress = 1.0;
    i.look.see_through = 1.0;
    i.look.surface_from_liquid = 1.0;
    i.look.motion.slosh = 1.0;
    i.look.motion.turbulence = 2.0;
    i.look.soft_edges = soft;
    i.base_color = 0xFF3050A0u32 as i32;
    let mut core = FluidCore::new();
    let mut o = FluidOutput::default();
    let (mut flow, mut deep, mut thin) = (0, 0, 0);
    for s in 0..240 {
        i.tick_n = 1;
        i.tick_ax[0] = if s % 12 < 6 { 40000.0 } else { -40000.0 };
        i.tick_ay[0] = 0.0;
        core.step(&i, &mut o);
        i.fresh = false;
        let n = ((o.cells_x + 2) * (o.cells_y + 2)) as usize;
        for k in 0..n {
            let l = o.liquid[k] as u32;
            let (r, g) = ((l >> 16) & 0xFF, (l >> 8) & 0xFF);
            if r <= 1 || r >= 255 || g <= 1 || g >= 255 {
                flow += 1;
            }
            let b = o.height[k] as u32 & 0xFF;
            if b >= 255 {
                deep += 1;
            }
            if b == 64 {
                thin += 1;
            }
        }
    }
    (flow, deep, thin)
}

#[test]
fn soft_edges_keep_a_hard_shake_off_the_maps_limits() {
    let hard = pinned(0.0);
    let soft = pinned(1.0);
    assert!(hard.0 + hard.1 + hard.2 > 1000, "{hard:?}");
    // Only the few fastest cells come near the top any more, and the depth never pins.
    assert!(soft.0 * 20 < hard.0, "{soft:?} {hard:?}");
    assert!(
        soft.1 * 20 <= hard.1 && soft.2 * 20 <= hard.2,
        "{soft:?} {hard:?}"
    );
}
