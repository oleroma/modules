//! A sound built from the ground up (`Instrument::Built`, swipely's sound builder, 2026-12-05):
//! each slider of its `Tone` does what it says, and the voice adds no overtone it wasn't given.

use engine::sound::{offline, Instrument, Output, Patch, Tone, Voice, MAX_BLOCK, SR};

const HZ: f32 = 400.0;

fn built(tone: Tone) -> Patch {
    Patch {
        instrument: Instrument::Built,
        hz: HZ,
        ring: 50,
        sharp: 0.5,
        body: 0.0,
        tone,
        ..Patch::default()
    }
}

/// How strong `x` is at `hz`: a Hann-windowed DFT over its first `ms`.
fn at(x: &[f32], hz: f32, from_ms: f32, ms: f32) -> f32 {
    let a = (from_ms / 1000.0 * SR as f32) as usize;
    let n = (ms / 1000.0 * SR as f32) as usize;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for i in 0..n {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
        let ph = 2.0 * std::f64::consts::PI * hz as f64 * (a + i) as f64 / SR as f64;
        re += w * x[a + i] as f64 * ph.cos();
        im += w * x[a + i] as f64 * ph.sin();
    }
    ((re * re + im * im).sqrt() / n as f64) as f32
}

#[test]
fn one_partial_is_a_pure_tone() {
    let x = offline::render(&built(Tone::default()), 200.0);
    let main = at(&x, HZ, 5.0, 60.0);
    for h in 2..6 {
        assert!(
            at(&x, HZ * h as f32, 5.0, 60.0) < main * 0.01,
            "harmonic {h}"
        );
    }
}

#[test]
fn tilt_brings_up_the_overtones() {
    let soft = offline::render(
        &built(Tone {
            partials: 6,
            tilt: 0.0,
            ..Tone::default()
        }),
        200.0,
    );
    let rich = offline::render(
        &built(Tone {
            partials: 6,
            tilt: 1.0,
            ..Tone::default()
        }),
        200.0,
    );
    let share = |x: &[f32]| at(x, HZ * 3.0, 5.0, 60.0) / at(x, HZ, 5.0, 60.0);
    assert!(
        share(&rich) > 5.0 * share(&soft),
        "{} vs {}",
        share(&rich),
        share(&soft)
    );
}

#[test]
fn hollow_leaves_odd_harmonics_only() {
    let x = offline::render(
        &built(Tone {
            partials: 6,
            tilt: 0.7,
            hollow: 1.0,
            ..Tone::default()
        }),
        200.0,
    );
    let third = at(&x, HZ * 3.0, 5.0, 60.0);
    assert!(third > at(&x, HZ, 5.0, 60.0) * 0.05);
    assert!(at(&x, HZ * 2.0, 5.0, 60.0) < third * 0.02);
    assert!(at(&x, HZ * 4.0, 5.0, 60.0) < third * 0.02);
}

#[test]
fn stretch_moves_the_overtones_off_the_harmonics() {
    let x = offline::render(
        &built(Tone {
            partials: 2,
            tilt: 1.0,
            stretch: 1.0,
            ..Tone::default()
        }),
        200.0,
    );
    // Harmonic 2 at 2·√(1 + 0.3·3) = 2.76 times the note: a free bar's or glass's.
    let up = HZ * 2.0 * (1.9f32).sqrt();
    assert!(at(&x, up, 5.0, 60.0) > 10.0 * at(&x, HZ * 2.0, 5.0, 60.0));
}

#[test]
fn damping_lets_the_high_partials_die_first() {
    let tone = |damping| {
        built(Tone {
            partials: 4,
            tilt: 1.0,
            damping,
            ..Tone::default()
        })
    };
    let late = |p: &Patch| {
        let x = offline::render(p, 400.0);
        at(&x, HZ * 4.0, 150.0, 60.0) / at(&x, HZ, 150.0, 60.0)
    };
    assert!(late(&tone(1.0)) < 0.2 * late(&tone(0.0)));
}

#[test]
fn noise_is_the_strike() {
    let quiet = offline::render(&built(Tone::default()), 5.0);
    let struck = offline::render(
        &built(Tone {
            noise: 1.0,
            ..Tone::default()
        }),
        5.0,
    );
    let hi = |x: &[f32]| at(x, 7_000.0, 0.0, 4.0);
    assert!(hi(&struck) > 10.0 * hi(&quiet));
}

/// On the phone's speaker a low built note keeps the tone it was given: the speaker's overtones
/// are for the old instruments, whose low notes were near-pure.
#[test]
fn the_speaker_adds_no_overtones_to_a_built_sound() {
    let mut p = built(Tone::default());
    p.hz = 200.0;
    let mut v = Voice::default();
    v.output = Output::PhoneSpeaker;
    v.start(&p, 0);
    let n = SR as usize / 5;
    let mut x = vec![0.0f32; n];
    let (mut l, mut r, mut s) = (
        [0.0f32; MAX_BLOCK],
        [0.0f32; MAX_BLOCK],
        [0.0f32; MAX_BLOCK],
    );
    let mut i = 0;
    while i < n {
        let k = MAX_BLOCK.min(n - i);
        l.fill(0.0);
        r.fill(0.0);
        v.render(&mut l, &mut r, &mut s, 0, k, None);
        x[i..i + k].copy_from_slice(&l[..k]);
        i += k;
    }
    let main = at(&x, 200.0, 5.0, 100.0);
    for h in 2..6 {
        assert!(
            at(&x, 200.0 * h as f32, 5.0, 100.0) < main * 0.01,
            "harmonic {h}"
        );
    }
}

/// Every partial and the body fit in a voice: the most partials, the body, all heard.
#[test]
fn the_most_partials_all_sound() {
    let mut p = built(Tone {
        partials: Tone::MOST as i32,
        tilt: 1.0,
        ..Tone::default()
    });
    p.hz = 200.0;
    p.body = 0.5;
    let x = offline::render(&p, 200.0);
    for h in 1..=Tone::MOST {
        assert!(at(&x, 200.0 * h as f32, 5.0, 100.0) > 1e-4, "harmonic {h}");
    }
    assert!(at(&x, 100.0, 5.0, 100.0) > 1e-4, "body");
}
