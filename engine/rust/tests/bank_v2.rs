//! Sound bank v2 (`engine/spec/sound/SLOTS.md`): a carried-over v1 bank sounds as v1 did, every
//! source plays, and no bank ever crackles (the "never crackle" fuzz, a port of swipely's
//! `ArtifactTest`: no clicks where nothing is struck, no clipping, no DC, nothing above 12 kHz).

use engine::bank::json::Json;
use engine::bank::mixer::BankMixer;
use engine::bank::*;
use engine::body::GelBody;
use engine::feedback::{event as ev, signal as sig};
use engine::sound::{signal, Instrument, Patch, SoundBank, State, SynthMixer, Trigger, SR};
use std::path::PathBuf;

fn spec(f: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../spec/sound/v2")
            .join(f),
    )
    .unwrap()
}

/// A small deterministic random source for the fuzz.
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn i(&mut self, lo: i32, hi: i32) -> i32 {
        lo + ((self.f() * (hi - lo + 1) as f32) as i32).min(hi - lo)
    }
}

/// Body signals for `follow`: a kicked body ringing (as swipely's `FeedbackSignals`).
fn signals(b: &GelBody, t: f32) -> [f32; sig::N] {
    let mut s = [0f32; sig::N];
    s[sig::TIME] = t;
    s[sig::AWAKE] = if b.awake() { 1.0 } else { 0.0 };
    s[sig::CORE] = b.swing();
    s[sig::CORE_VEL] = b.swing_vel();
    s[sig::RIM] = b.flat();
    s[sig::RIM_VEL] = b.flat_vel();
    s[sig::HZ] = b.rim_hz();
    s[sig::CORE_HZ] = b.hz();
    s[sig::SETTLE_MS] = b.settle_ms();
    s[sig::KICKS] = b.kicks() as f32;
    s
}

/// A click note as `engine::click` makes them, roughly.
fn click_note(hz: f32) -> Patch {
    Patch {
        instrument: Instrument::Ratchet,
        hz,
        level: 0.3,
        sharp: 0.65,
        ring: 13,
        body: 0.35,
        seed: 3,
        vary: 0.3,
        hold: 0.5,
        release_ms: 80.0,
        ..Patch::default()
    }
}

#[test]
fn a_carried_over_bank_sounds_as_v1_did() {
    let v1 = Json::parse(&spec("presets-v1.json")).unwrap();
    let (old, _) = carry::read_v1(&v1);
    let new = carry::from_v1(&v1, [true; 3]);
    let mut a = SynthMixer::new(192);
    let mut b = BankMixer::new(192);
    a.set_bank(old);
    b.set_bank(new);
    for m in [&mut a.volume, &mut b.volume] {
        *m = 0.8;
    }
    let mut body = GelBody::new();
    body.configure(6.0, 300.0);
    body.rim_springs(800.0, 0.0, 0.0);
    let mut differ = 0usize;
    for k in 0..800 {
        let t_ms = (k * 4) as i64;
        if k % 120 == 10 {
            body.kick(
                if k % 240 == 10 { 1.0 } else { -1.0 },
                2.0,
                0.0,
                4.0,
                4,
                true,
            );
            for (kind, d, s, w) in [
                (ev::SNAP, 0.0, 2.0, 1.0),
                (ev::LANDING, 60.0, 0.8, -1.0),
                (ev::RIM, 30.0, 0.9, 0.0),
                (ev::GLINT, 0.0, 0.7, 0.3),
                (ev::WALL, 5.0, 0.6, -0.5),
            ] {
                a.event(kind, d, s, w);
                b.event(kind, d, s, w);
            }
            let mut p = click_note(1_800.0);
            p.source = Patch::CLICK;
            p.kick = 2.0;
            a.start(&mut p.clone());
            assert!(b.click(&mut p, 0).is_some());
        }
        if k % 120 == 70 {
            a.release_held();
            b.release_held();
        }
        body.advance_to(t_ms);
        let s = signals(&body, t_ms as f32 / 1000.0);
        a.follow(&s, 0.0);
        b.follow(&s, 0.0);
        a.render(1.0);
        b.render(1.0);
        differ += a.out.iter().zip(&b.out).filter(|(x, y)| x != y).count();
    }
    assert_eq!(differ, 0, "samples that differ from v1");
}

#[test]
fn a_carried_over_bank_follows_the_liquid_as_v1_did() {
    // The liquid's drivers now have a fixed soft lag (v1 let each effect choose): the sound may
    // differ in detail, not in how loud it is over time.
    let v1 = Json::parse(&spec("presets-v1.json")).unwrap();
    let (old, _) = carry::read_v1(&v1);
    let mut a = SynthMixer::new(192);
    let mut b = BankMixer::new(192);
    a.set_bank(old);
    b.set_bank(carry::from_v1(&v1, [true; 3]));
    let (mut ea, mut eb) = (vec![0f64; 30], vec![0f64; 30]);
    for k in 0..3000 {
        let t = k as f32 * 192.0 / SR as f32;
        let e = (0.5 + 0.5 * (t * 2.0).sin()) * if t < 10.0 { 1.0 } else { 0.0 };
        for (liq, churn) in [(&mut a as &mut dyn Feed, 0), (&mut b as &mut dyn Feed, 1)] {
            let _ = churn;
            liq.feed(e, 0.6 * e, (t * 0.7).sin());
        }
        a.render(1.0);
        b.render(1.0);
        let at = (t / 0.4) as usize;
        if at < 30 {
            ea[at] += a.out.iter().map(|x| (*x as f64).powi(2)).sum::<f64>();
            eb[at] += b.out.iter().map(|x| (*x as f64).powi(2)).sum::<f64>();
        }
    }
    // Where the liquid has calmed and its held sound was let go: v1 fades it from as loud as it
    // was, v2 still lifts it to its full level first (the review's number 39).
    const LET_GO: [usize; 3] = [5, 13, 21];
    for k in 0..30 {
        if ea[k] < 1e-6 && eb[k] < 1e-6 {
            continue;
        }
        if LET_GO.contains(&k) {
            assert!(ea[k] < eb[k], "window {k}: v1 fades");
            continue;
        }
        let db = 10.0 * (eb[k].max(1e-12) / ea[k].max(1e-12)).log10();
        assert!(
            db.abs() < 3.0,
            "window {k}: {db:.1} dB from v1 ({} vs {})",
            ea[k],
            eb[k]
        );
    }
}

trait Feed {
    fn feed(&mut self, e: f32, flow: f32, side: f32);
}
impl Feed for SynthMixer {
    fn feed(&mut self, e: f32, flow: f32, side: f32) {
        self.liquid(e, flow, side);
        self.churn(e, 0.8 * e);
    }
}
impl Feed for BankMixer {
    fn feed(&mut self, e: f32, flow: f32, side: f32) {
        self.liquid(e, flow, side);
        self.churn(e, 0.8 * e);
    }
}

#[test]
fn the_click_plays_only_on_its_moments() {
    let mut b = BankMixer::new(192);
    let v1 = Json::parse(r#"{"click":[],"sounds":[]}"#).unwrap();
    b.set_bank(carry::from_v1(&v1, [true, false, true]));
    assert!(b.click(&mut click_note(1000.0), 0).is_some());
    assert!(b.click(&mut click_note(1000.0), 1).is_none());
    assert!(b.click(&mut click_note(1000.0), 2).is_some());
}

fn source_sound(src: Source, strike: &[Trigger], hold: Option<Hold>) -> Sound {
    let mut s = Sound::new("x", "x", src);
    s.level = 80;
    s.strike = strike.to_vec();
    s.hold = hold;
    s.env = Env {
        a: 10,
        d: 200,
        s: 70,
        r: 150,
    };
    s
}

/// The mixer's left channel over `blocks`, `each` before each block.
fn run(m: &mut BankMixer, blocks: usize, mut each: impl FnMut(&mut BankMixer, usize)) -> Vec<f32> {
    let mut out = Vec::with_capacity(blocks * m.block);
    for k in 0..blocks {
        each(m, k);
        m.render(1.0);
        out.extend(m.out.iter().step_by(2));
    }
    out
}

fn energy(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum::<f32>()
}

#[test]
fn every_source_sounds() {
    let mut body = GelBody::new();
    body.configure(5.0, 400.0);
    body.rim_springs(1_500.0, 0.0, 0.0);
    for (name, src, strike, hold) in [
        (
            "modes",
            Source::Modes(Modes::default()),
            vec![Trigger::Snap],
            None,
        ),
        (
            "modes held",
            Source::Modes(Modes::default()),
            vec![],
            Some(Hold {
                d: signal::WOBBLE,
                at: 3,
            }),
        ),
        (
            "liquid",
            Source::Liquid(Liquid::default()),
            vec![Trigger::Snap],
            None,
        ),
        (
            "liquid held",
            Source::Liquid(Liquid::default()),
            vec![],
            Some(Hold {
                d: signal::EDDIES,
                at: 10,
            }),
        ),
        (
            "particles",
            Source::Particles(Particles::default()),
            vec![Trigger::Flash],
            None,
        ),
        (
            "synth",
            Source::Synth(Synth::default()),
            vec![Trigger::Snap],
            None,
        ),
    ] {
        let mut m = BankMixer::new(192);
        m.set_bank(Bank {
            sounds: vec![source_sound(src, &strike, hold)],
        });
        let x = run(&mut m, 500, |m, k| {
            if k == 5 {
                body.kick(1.0, 2.0, 0.0, 4.0, 4, true);
                m.event(ev::SNAP, 0.0, 2.0, 1.0);
            }
            if k % 7 == 0 {
                m.event(ev::GLINT, 0.0, 0.8, 0.0);
            }
            body.advance_to(k as i64 * 4);
            m.follow(&signals(&body, k as f32 * 0.004), 0.0);
            m.modes(&body.modes());
            m.churn(0.6, 0.4);
        });
        assert!(energy(&x) > 1e-3, "{name}: silent ({})", energy(&x));
        assert!(x.iter().all(|v| v.is_finite()));
    }
}

/// The worst click in `x` (`ArtifactTest.worstClick`): the largest ratio of one sample's
/// curvature to the curvature's RMS over the 10 ms round it.
fn worst_click(x: &[f32]) -> (f32, usize) {
    let n = x.len();
    let mut d2 = vec![0f32; n];
    for i in 2..n {
        d2[i] = x[i] - 2.0 * x[i - 1] + x[i - 2];
    }
    let w = SR as usize / 100;
    let mut sq = vec![0f64; n + 1];
    for i in 0..n {
        sq[i + 1] = sq[i] + (d2[i] as f64) * (d2[i] as f64);
    }
    let (mut worst, mut at) = (0f32, 0usize);
    for i in w..n.saturating_sub(w) {
        let a = d2[i].abs();
        if a < 1e-4 {
            continue;
        }
        let rms = (((sq[i + w] - sq[i - w]) / (2 * w) as f64).sqrt() as f32).max(1e-6);
        if a / rms > worst {
            worst = a / rms;
            at = i;
        }
    }
    (worst, at)
}

/// Share of `x`'s energy above `hz` (a Hann-windowed DFT of 1024 samples, every other window).
fn share_above(x: &[f32], hz: f32) -> f64 {
    let n = 1024;
    let (mut high, mut all) = (0f64, 0f64);
    let mut at = 0;
    while at + n <= x.len() {
        let w: Vec<f64> = (0..n)
            .map(|i| {
                x[at + i] as f64
                    * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos())
            })
            .collect();
        for k in (1..n / 2).step_by(3) {
            let (mut re, mut im) = (0f64, 0f64);
            for (j, v) in w.iter().enumerate() {
                let a = 2.0 * std::f64::consts::PI * (k * j) as f64 / n as f64;
                re += v * a.cos();
                im -= v * a.sin();
            }
            let p = re * re + im * im;
            all += p;
            if k as f32 * SR as f32 / n as f32 > hz {
                high += p;
            }
        }
        at += 8 * n;
    }
    if all > 0.0 {
        high / all
    } else {
        0.0
    }
}

fn random_drive(r: &mut Rng) -> Drive {
    let from = r.i(0, 60);
    Drive {
        d: r.i(0, 13),
        amt: r.i(-100, 100),
        from,
        to: r.i(from + 1, 100),
    }
}

fn random_sound(r: &mut Rng, held: bool, k: i32) -> Sound {
    let src = match r.i(0, 3) {
        0 => Source::Synth(Synth {
            notes: Notes::Instrument(Instrument::of(r.i(0, 10))),
            hz: r.i(60, 8_000),
            sharp: r.i(0, 100),
            ring: r.i(0, 100),
            body: r.i(0, 100),
            glide: r.i(25, 400),
            glide_ms: r.i(0, 300),
            vary: r.i(0, 100),
            penta: r.f() < 0.3,
        }),
        1 => Source::Modes(Modes {
            transpose: r.i(0, 8),
            modes: r.i(1, 31) as u8,
            balance: r.i(0, 100),
        }),
        2 => Source::Liquid(Liquid {
            grain: r.i(0, 100),
            bubbles: r.i(0, 100),
        }),
        _ => Source::Particles(Particles {
            grain_ms: r.i(2, 200),
            hz: r.i(60, 8_000),
            density: r.i(1, 200),
            noise: r.f() < 0.5,
        }),
    };
    let mut s = Sound::new(&format!("f{k}"), "f", src);
    s.level = r.i(0, 100);
    s.reverb = r.i(0, 100);
    s.env = Env {
        a: r.i(0, 300),
        d: r.i(0, 2_000),
        s: r.i(0, 100),
        r: r.i(5, 1_000),
    };
    if held {
        s.hold = Some(Hold {
            d: [
                signal::STIR,
                signal::FLOW,
                signal::EDDIES,
                signal::SHEAR,
                signal::FINGER,
                signal::WOBBLE,
            ][r.i(0, 5) as usize],
            at: r.i(1, 60),
        });
    } else {
        s.strike = (0..r.i(1, 3))
            .map(|_| {
                [
                    Trigger::Snap,
                    Trigger::Landing,
                    Trigger::Rim,
                    Trigger::Flash,
                    Trigger::Wall,
                    Trigger::Bubble,
                    Trigger::Starts(State::Eddies),
                    Trigger::Ends(State::Stir),
                ][r.i(0, 7) as usize]
            })
            .collect();
    }
    for drives in s.slots.iter_mut() {
        for _ in 0..r.i(0, 2) {
            drives.push(random_drive(r));
        }
    }
    s
}

/// Drives `m` for `blocks` with a sim that moves as swipes do (jittery, at the frame rate), its
/// events struck only when `events`; left channel.
fn fuzz_run(
    m: &mut BankMixer,
    r: &mut Rng,
    blocks: usize,
    events: bool,
    swap: Option<&[Bank]>,
) -> Vec<f32> {
    let mut body = GelBody::new();
    body.configure(3.0 + 6.0 * r.f(), 150.0 + 500.0 * r.f());
    body.rim_springs(2_000.0 * r.f(), 0.0, 0.0);
    let seed = r.f() * 10.0;
    let mut frame = [0f32; 4];
    run(m, blocks, |m, k| {
        let t = k as f32 * 192.0 / SR as f32 + seed;
        if k % 4 == 0 {
            // A frame: the sim's numbers step, as the engine's frames bring them.
            let j = if k % 16 == 0 { 0.1 } else { 0.0 };
            frame = [
                (0.5 + 0.5 * (t * 2.3).sin() + j).clamp(0.0, 1.0),
                (0.5 + 0.5 * (t * 3.1).cos()).clamp(0.0, 1.0),
                (0.5 + 0.5 * (t * 1.7).sin() * (t * 0.4).sin() + j).clamp(0.0, 1.0),
                (t * 0.9).sin(),
            ];
            if k % 200 == 20 {
                body.kick(
                    if k % 400 == 20 { 1.0 } else { -1.0 },
                    1.0 + 2.0 * r.f(),
                    0.0,
                    4.0,
                    4,
                    true,
                );
            }
            body.advance_to(k as i64 * 4);
            let mut s = signals(&body, t);
            s[sig::ENERGY] = frame[0];
            s[sig::FLOW] = frame[1];
            s[sig::EDDIES] = frame[2];
            s[sig::SHEAR] = frame[0] * frame[1];
            s[sig::SIDE] = frame[3];
            s[sig::FINGER] = frame[1] * 5_000.0;
            m.follow(&s, 0.0);
            m.modes(&body.modes());
        }
        if let Some(banks) = swap {
            if k % 150 == 149 {
                m.set_bank(banks[(k / 150) % banks.len()].clone());
            }
        }
        if events && k % 9 == 0 {
            let kind = 1 + (k / 9) as i32 % 5;
            m.event(
                kind,
                (k % 3) as f32 * 20.0,
                0.3 + r.f() * 2.0,
                r.f() * 2.0 - 1.0,
            );
        }
    })
}

fn check_clean(what: &str, x: &[f32], clicks: Option<f32>) {
    assert!(x.iter().all(|v| v.is_finite()), "{what}: not finite");
    let peak = x.iter().fold(0f32, |a, v| a.max(v.abs()));
    assert!(peak <= BankMixer::CEIL + 1e-4, "{what}: peaks at {peak}");
    let dc = x.iter().map(|v| *v as f64).sum::<f64>() / x.len() as f64;
    assert!(dc.abs() < 0.01, "{what}: DC {dc}");
    let high = share_above(x, 12_500.0);
    assert!(high < 0.01, "{what}: {:.2} % above 12.5 kHz", high * 100.0);
    if let Some(limit) = clicks {
        let (w, at) = worst_click(x);
        assert!(
            w < limit,
            "{what}: a click {w:.1} times its surroundings at {:.3} s",
            at as f32 / SR as f32
        );
    }
}

#[test]
fn held_banks_never_crackle() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..24 {
        let mut m = BankMixer::new(192);
        m.max_voices = r.i(1, 8);
        m.stereo = r.f();
        m.room = r.f();
        let bank = Bank {
            sounds: (0..r.i(1, 4))
                .map(|k| random_sound(&mut r, true, k))
                .collect(),
        };
        m.set_bank(bank.clone());
        let x = fuzz_run(&mut m, &mut r, 1_000, false, None);
        check_clean(
            &format!(
                "held case {case} {:?}",
                bank.sounds.iter().map(|s| s.source).collect::<Vec<_>>()
            ),
            &x,
            Some(25.0),
        );
    }
}

#[test]
fn swapping_held_banks_never_crackles() {
    let mut r = Rng(0x1234_5678_9ABC_DEF1);
    for case in 0..6 {
        let banks: Vec<Bank> = (0..3)
            .map(|_| Bank {
                sounds: (0..r.i(1, 3))
                    .map(|k| random_sound(&mut r, true, k))
                    .collect(),
            })
            .collect();
        let mut m = BankMixer::new(192);
        m.max_voices = 2;
        m.set_bank(banks[0].clone());
        let x = fuzz_run(&mut m, &mut r, 1_000, false, Some(&banks));
        check_clean(&format!("swap case {case}"), &x, Some(25.0));
    }
}

#[test]
fn struck_banks_stay_clean() {
    let mut r = Rng(0xDEAD_BEEF_CAFE_F00D);
    for case in 0..24 {
        let mut m = BankMixer::new(r.i(64, 256) as usize);
        m.max_voices = r.i(1, 12);
        m.stereo = r.f();
        m.volume = 1.0;
        let bank = Bank {
            sounds: (0..r.i(1, 8))
                .map(|k| {
                    let held = r.f() < 0.3;
                    random_sound(&mut r, held, k)
                })
                .collect(),
        };
        m.set_bank(bank);
        let x = fuzz_run(&mut m, &mut r, 1_000, true, None);
        check_clean(
            &format!(
                "struck case {case} {:?}",
                m.bank().sounds.iter().map(|s| s.source).collect::<Vec<_>>()
            ),
            &x,
            None,
        );
    }
}

#[test]
fn the_presets_play_cleanly() {
    let mut r = Rng(0x0517_2026_1201_0001);
    let mut m = BankMixer::new(192);
    let mut all = Bank::presets();
    for s in all.sounds.iter_mut() {
        s.on = true;
    }
    m.set_bank(all);
    m.volume = 1.0;
    let x = fuzz_run(&mut m, &mut r, 2_000, true, None);
    assert!(energy(&x) > 1e-2, "silent");
    check_clean("presets", &x, None);
    // Held only (nothing struck): no clicks either.
    let mut m = BankMixer::new(192);
    let mut held = Bank::presets();
    held.sounds.retain(|s| s.hold.is_some());
    m.set_bank(held);
    let x = fuzz_run(&mut m, &mut r, 1_000, false, None);
    check_clean("held presets", &x, Some(25.0));
}

#[test]
fn the_detector_finds_a_click() {
    let n = SR as usize;
    let s = |i: usize| 0.03 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / SR as f32).sin();
    let clean: Vec<f32> = (0..n).map(s).collect();
    let stepped: Vec<f32> = (0..n)
        .map(|i| s(i) + if i > n / 2 { 0.003 } else { 0.0 })
        .collect();
    assert!(worst_click(&clean).0 < 3.0);
    assert!(worst_click(&stepped).0 > 12.0);
}

#[test]
fn particles_keep_to_their_density() {
    let mut m = BankMixer::new(192);
    let mut s = source_sound(
        Source::Particles(Particles {
            grain_ms: 20,
            hz: 2_000,
            density: 20,
            noise: false,
        }),
        &[Trigger::Flash],
        None,
    );
    s.env = Env::default();
    m.set_bank(Bank { sounds: vec![s] });
    let mut most = 0;
    for k in 0..1_000 {
        for _ in 0..5 {
            m.event(ev::GLINT, 0.0, 1.0, 0.0);
        }
        m.render(1.0);
        if k > 500 {
            most = most.max(m.grains.iter().filter(|g| g.active).count());
        }
    }
    // 20 a second, 20 ms each: at most one or two at once once the first burst is spent.
    assert!(most <= 2, "{most} grains at once");
}

#[test]
fn v1_banks_still_load() {
    let b = Bank::from_json(&spec("presets-v1.json")).unwrap();
    assert_eq!(b.sounds[0].id, carry::CLICK_ID);
    let _ = SoundBank::default();
}
