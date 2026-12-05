//! The phone speaker's crackle on rapid swipes (2026-12-05): Olex's low, soft clicks stacked into
//! loud bass the speaker can't play. On the phone's speaker the mix drops what the speaker can't
//! play and keeps each note's own overtones, and adds nothing: build 576 made overtones by bending
//! the whole mix, which mixed notes into each other (a third of its output was off-pitch tones) and
//! crackled worse. On headphones (`Output::FullRange`, the default) the sound references hold it
//! bit for bit.

use engine::click::{kind, Click, ClickAt, ClickMoment, ClickSetup, ClickTuning, SoundFx};
use engine::sound::{Output, Patch, SynthMixer, SR};

const BLOCK: usize = 192;
/// A rapid swipe: an item every this many ms, over a level of this many items.
const PICK_MS: i64 = 35;
const ITEMS: i32 = 10;

/// Olex's sound on 2026-11-29: Soft at note 42 (92 Hz), the Music box tune, two pulses 1 ms apart,
/// full volume and full contrast.
fn olex() -> ClickSetup {
    ClickSetup {
        on: true,
        volume_pct: 100,
        tuning: ClickTuning {
            instrument: "soft".into(),
            pitch_note: 42,
            sharpness_pct: 17,
            ring_level: 13,
            body_pct: 0,
            repeat_count: 2,
            repeat_gap_ms: 1,
            ..Default::default()
        },
        fx: SoundFx {
            melody: "music_box".into(),
            contrast_pct: 100,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// One second of a rapid swipe back and forth over a level, played to `output`: the left channel.
fn swipe(output: Output) -> Vec<f32> {
    let s = olex();
    let mut m = SynthMixer::new(BLOCK);
    let (voices, room, stereo, volume, viscosity, settle_ms) = s.mixer();
    (
        m.max_voices,
        m.room,
        m.stereo,
        m.volume,
        m.viscosity,
        m.settle_ms,
    ) = (voices, room, stereo, volume, viscosity, settle_ms);
    m.output = output;
    let mut click = Click::new();
    let mut notes = vec![];
    let mut out = vec![];
    let blocks = SR as usize / BLOCK;
    let mut next_ms = 0i64;
    let mut pick = 0;
    for b in 0..blocks {
        let now_ms = (b * BLOCK * 1000 / SR as usize) as i64;
        while next_ms <= now_ms {
            let index = (pick % (2 * ITEMS - 2) - (ITEMS - 1)).abs();
            let at = ClickAt {
                index,
                count: ITEMS,
                key: None,
                ys: None,
            };
            let moment = ClickMoment {
                kick: 1.0,
                speed: 1.0,
                x: None,
                now_ms: next_ms,
            };
            notes.clear();
            click.play(&s, kind::TICK, Some(&at), moment, &mut notes);
            for p in notes.iter_mut() {
                m.start(p);
            }
            next_ms += PICK_MS;
            pick += 1;
        }
        m.render(1.0);
        out.extend(m.out.iter().step_by(2));
    }
    out
}

/// The share of `x`'s energy below `hz` (a first-order split, run both ways so it doesn't shift).
fn share_below(x: &[f32], hz: f32) -> f32 {
    let k = 1.0 - (-2.0 * std::f32::consts::PI * hz / SR as f32).exp();
    let mut low = x.to_vec();
    for _ in 0..4 {
        let mut y = 0.0;
        for v in low.iter_mut() {
            y += (*v - y) * k;
            *v = y;
        }
        low.reverse();
    }
    let e = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
    e(&low) / e(x)
}

/// How far the speaker's cone moves for `x`: a small speaker's cone follows the signal below its
/// resonance (about 800 Hz) and less and less above it.
fn excursion(x: &[f32]) -> f32 {
    let k = 1.0 - (-2.0 * std::f32::consts::PI * 800.0 / SR as f32).exp();
    let (mut a, mut b) = (0.0, 0.0);
    let cone: Vec<f32> = x
        .iter()
        .map(|v| {
            a += (v - a) * k;
            b += (a - b) * k;
            b
        })
        .collect();
    rms(&cone)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn rapid_low_clicks_reach_into_the_bass() {
    let full = swipe(Output::FullRange);
    assert!(
        share_below(&full, 200.0) > 0.1,
        "{}",
        share_below(&full, 200.0)
    );
}

#[test]
fn on_the_speaker_rapid_low_clicks_keep_out_of_the_bass() {
    let full = swipe(Output::FullRange);
    let speaker = swipe(Output::PhoneSpeaker);
    let e = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
    // What the speaker can't play is gone: under 150 Hz, -20 dB of what it was (the gentle split
    // that measures it lets some of what stays above count too; the cut itself is -40 dB at 92 Hz).
    let low = |x: &[f32]| e(x) * share_below(x, 150.0);
    assert!(
        low(&speaker) < 1e-2 * low(&full),
        "{} vs {}",
        low(&speaker),
        low(&full)
    );
    // The cone moves far less, and the notes' overtones still carry the clicks.
    let (x_full, x_speaker) = (excursion(&full), excursion(&speaker));
    assert!(x_speaker < 0.6 * x_full, "{x_speaker} vs {x_full}");
    assert!(rms(&speaker) > 0.2 * rms(&full));
    // Nothing louder than before anywhere.
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    assert!(
        peak(&speaker) <= peak(&full) * 1.05,
        "{} vs {}",
        peak(&speaker),
        peak(&full)
    );
}

/// Two of Olex's notes ringing together (92.5 and 138.6 Hz, Soft, held), half a second on `output`.
fn two_notes(output: Output) -> Vec<f32> {
    let mut m = SynthMixer::new(BLOCK);
    m.output = output;
    for hz in [92.5, 138.6] {
        let mut p = Patch {
            instrument: engine::sound::Instrument::Soft,
            hz,
            level: 0.3,
            hold: 1.0,
            ..Default::default()
        };
        m.start(&mut p);
    }
    let mut out = vec![];
    for _ in 0..SR as usize / BLOCK {
        m.render(1.0);
        out.extend(m.out.iter().step_by(2));
    }
    out[out.len() / 2..].to_vec()
}

/// The share of `x`'s energy above `from` Hz that lies off every multiple of `notes` (within 4 Hz).
fn off_pitch(x: &[f32], notes: &[f32], from: f32) -> f32 {
    let n = x.len();
    let df = SR as f32 / n as f32;
    let (mut on, mut off) = (0.0f64, 0.0f64);
    for k in (from / df) as usize..n / 2 {
        let f = k as f32 * df;
        if f > 3_000.0 {
            break;
        }
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
            let a = 2.0 * std::f64::consts::PI * (k * i) as f64 / n as f64;
            re += *v as f64 * hann * a.cos();
            im -= *v as f64 * hann * a.sin();
        }
        let p = re * re + im * im;
        let near = notes.iter().any(|h| {
            let m = (f / h).round();
            m >= 1.0 && (f - m * h).abs() < 4.0
        });
        if near {
            on += p;
        } else {
            off += p;
        }
    }
    (off / (on + off)) as f32
}

#[test]
fn the_speaker_adds_no_tone_of_its_own() {
    let notes = [92.5, 138.6];
    let full = off_pitch(&two_notes(Output::FullRange), &notes, 250.0);
    let speaker = off_pitch(&two_notes(Output::PhoneSpeaker), &notes, 250.0);
    assert!(
        speaker <= full + 0.002,
        "off pitch: speaker {speaker}, headphones {full}"
    );
}
