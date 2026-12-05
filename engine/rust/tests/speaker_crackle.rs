//! The phone speaker's crackle on rapid swipes (2026-12-05): Olex's low, soft clicks stacked into
//! loud bass the speaker can't play. On the phone's speaker the mix keeps its sound in the range
//! the speaker plays. On headphones (`Output::FullRange`, the default) the sound references hold it bit for bit.

use engine::click::{kind, Click, ClickAt, ClickMoment, ClickSetup, ClickTuning, SoundFx};
use engine::sound::{Output, SynthMixer, SR};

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
    eprintln!(
        "full: below 200 {} below 150 {} rms {} peak {}",
        share_below(&full, 200.0),
        share_below(&full, 150.0),
        rms(&full),
        full.iter().fold(0.0f32, |a, v| a.max(v.abs()))
    );
    let sp = swipe(Output::PhoneSpeaker);
    eprintln!(
        "speaker: below 200 {} below 150 {} rms {} exc {} vs {} peak {}",
        share_below(&sp, 200.0),
        share_below(&sp, 150.0),
        rms(&sp),
        excursion(&sp),
        excursion(&full),
        sp.iter().fold(0.0f32, |a, v| a.max(v.abs()))
    );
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
    assert!(
        share_below(&speaker, 150.0) < 0.03,
        "{}",
        share_below(&speaker, 150.0)
    );
    // The cone moves far less, and the clicks are still there.
    let (x_full, x_speaker) = (excursion(&full), excursion(&speaker));
    assert!(x_speaker < 0.6 * x_full, "{x_speaker} vs {x_full}");
    assert!(rms(&speaker) > 0.2 * rms(&full));
    // No step anywhere a speaker would hear as a tick.
    let step = speaker
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.1, "step {step}");
}
