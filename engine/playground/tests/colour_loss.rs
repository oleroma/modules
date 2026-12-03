//! The colour loss (Oryx and Goo lab): the liquid's colour drained away while it still moved,
//! and Reset brought it back. Random actions on the lab's liquid, its colour checked against
//! the same liquid started afresh. Cause: a refit carried the depth but not the depth the ink
//! was last measured against, so with text's shallows each refit scaled the colour.
//! `cargo test --release --test colour_loss -- --ignored --nocapture` runs the long hunt;
//! TRACE=1 prints each action and the colour.

use playground::goo::{Goo, Stream};
use playground::settings::{S, SETTINGS};

/// The ink map's cover, summed.
fn ink(g: &Goo) -> u64 {
    g.maps[1].rgba.chunks(4).map(|p| p[3] as u64).sum()
}

/// The colour now over the colour of the same liquid (settings, size, text) started afresh.
fn kept(g: &Goo) -> f64 {
    let mut f = Goo::default();
    f.vals = g.vals.clone();
    f.size = g.size;
    f.dpr = g.dpr;
    let m = &g.maps[4];
    if m.w * m.h > 1 {
        let c: Vec<u8> = m.rgba.chunks(4).map(|p| p[0]).collect();
        f.set_text(m.w, m.h, &c);
    }
    for _ in 0..30 {
        f.advance(1.0 / 60.0);
    }
    ink(g) as f64 / ink(&f).max(1) as f64
}

/// Olex's settings when the colour went in Goo lab (2026-12-02).
fn olex(g: &mut Goo) {
    let saved = [
        ("density", 1.37),
        ("eddies", 2.0),
        ("flow", 2.0),
        ("temperature", 100.0),
        ("viscosity", -35.0),
        ("clear_thin", 3.0),
        ("flow_clear", -1.0),
        ("flow_glow", 3.0),
        ("edge_focus", 3.37),
        ("full_detail", 140.0),
        ("liquid_glow", 1.29),
        ("pool", 0.35),
        ("shape", 1.0),
        ("sparkle_count", 2950.0),
        ("sparkle_size", 2.68),
        ("zoom", 2.0),
    ];
    for (n, v) in saved {
        // Settings since folded into others (Edge focus) are held at these values already.
        if let Some(i) = SETTINGS.iter().position(|d| d.name == n) {
            g.vals[i] = v;
        }
    }
}

/// Random actions from `seed` for `steps`; the least colour kept, checked every 50 steps.
fn hunt(seed: u32, steps: usize) -> f64 {
    let trace = std::env::var("TRACE").is_ok();
    let mut r = seed.wrapping_mul(2654435761);
    let mut roll = move || {
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        (r >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut g = Goo::default();
    g.dpr = 1.5;
    g.size = (650.0, 330.0);
    olex(&mut g);
    g.pour(300.0, 160.0);
    let mut least = f64::MAX;
    for k in 0..steps {
        let e = roll();
        let what = if e < 0.01 {
            let z: f32 = [1.0, 2.0, 3.0, 4.0][(roll() * 4.0) as usize];
            g.size = ((1300.0 / z).round(), (660.0 / z).round());
            g.vals[S::ZOOM as usize] = z;
            format!("zoom {z}")
        } else if e < 0.02 {
            let v = (roll() * 4.0).floor();
            g.vals[S::SHAPE as usize] = v;
            format!("shape {v}")
        } else if e < 0.03 {
            let (w, h) = (20 + (roll() * 300.0) as u32, 20 + (roll() * 80.0) as u32);
            g.set_text(w, h, &vec![200u8; (w * h) as usize]);
            format!("text {w}x{h}")
        } else if e < 0.04 {
            g.size = (300.0 + roll() * 1200.0, 200.0 + roll() * 700.0);
            format!("size {:?}", g.size)
        } else if e < 0.05 {
            let i = (roll() * SETTINGS.len() as f32) as usize;
            let d = &SETTINGS[i];
            if d.name == "rate" || d.name == "zoom" || d.name == "detail" {
                continue;
            }
            g.vals[i] = d.min + roll() * (d.max - d.min);
            format!("{} {}", d.name, g.vals[i])
        } else if e < 0.06 {
            g.shake();
            "shake".into()
        } else if e < 0.08 {
            if g.held {
                g.release();
            } else {
                g.grab();
            }
            "grab or let go".into()
        } else {
            if g.held {
                g.drag((roll() - 0.5) * 80.0, (roll() - 0.5) * 40.0);
            }
            if roll() < 0.3 {
                let (x, y) = (roll() * g.size.0, roll() * g.size.1);
                g.stream_at(Some(Stream {
                    x,
                    y,
                    vx: (roll() - 0.5) * 3000.0,
                    vy: (roll() - 0.5) * 3000.0,
                }));
            } else if roll() < 0.1 {
                g.stream_at(None);
            }
            String::new()
        };
        g.advance(1.0 / 60.0);
        if trace && !what.is_empty() {
            eprintln!("  {k}: {what}");
        }
        if k % 50 == 49 {
            let c = kept(&g);
            least = least.min(c);
            if trace {
                eprintln!("seed {seed} step {k}: colour {c:.2} of fresh");
            }
        }
    }
    least
}

/// The run that drained the colour to 2 % of fresh by step 1350 before the fix.
#[test]
fn colour_stays_through_refits_with_text() {
    let least = hunt(3, 1400);
    assert!(least > 0.5, "the colour drained to {least:.2} of fresh");
}

#[test]
#[ignore]
fn colour_stays_long() {
    for seed in 1..=6 {
        let least = hunt(seed, 6000);
        eprintln!("seed {seed}: least {least:.2} of fresh");
        assert!(
            least > 0.5,
            "seed {seed}: the colour drained to {least:.2} of fresh"
        );
    }
}
