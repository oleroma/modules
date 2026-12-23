//! The goo's sounds as they play in the mixer: how a held one ends, what a new snap calls off, and
//! that a struck note always gets to play.

use engine::feedback::event as ev;
use engine::sound::{param, signal, Effect, Instrument, Patch, Sound, SoundBank, State};
use engine::sound::{SynthMixer, Trigger, SR};

const BLOCK: usize = 192;

/// A mixer with one sound on `trigger`.
fn mixer(trigger: Trigger, sound: Sound) -> SynthMixer {
    let mut m = SynthMixer::new(BLOCK);
    m.volume = 1.0;
    m.set_bank(SoundBank {
        click_effects: Vec::new(),
        sounds: vec![Sound {
            trigger: Some(trigger),
            ..sound
        }],
    });
    m
}

fn blocks(ms: usize) -> usize {
    (ms * SR as usize / 1000).div_ceil(BLOCK)
}

/// The loudest it gets over `ms`.
fn peak(m: &mut SynthMixer, ms: usize) -> f32 {
    (0..blocks(ms)).fold(0.0, |p, _| {
        m.render(1.0);
        m.out.iter().fold(p, |p, v| p.max(v.abs()))
    })
}

/// How many of the bank's notes sound now.
fn sounding(m: &SynthMixer) -> usize {
    let on = |v: &&engine::sound::Voice| v.active && !v.waiting() && v.source >= 0;
    m.voices.iter().filter(on).count()
}

fn held() -> Sound {
    Sound {
        on: true,
        trigger: None,
        instrument: Instrument::Sine,
        hz: 600,
        sharp_pct: 65,
        ring_level: 50,
        body_pct: 0,
        attack_ms: 0,
        release_ms: 400,
        glide_pct: 100,
        glide_ms: 0,
        level_pct: 100,
        reverb_pct: 0,
        vary_pct: 0,
        pentatonic: false,
        chance_pct: 100,
        gap_ms: 0,
        effects: Vec::new(),
        gate_pct: 20,
    }
}

#[test]
fn a_held_sound_never_swells_as_its_state_calms() {
    let mut m = mixer(Trigger::While(State::Stir), held());
    m.liquid(0.3, 0.0, 0.0);
    peak(&mut m, 500);
    let steady = peak(&mut m, 200);
    assert!(steady > 1e-3, "it sounds: {steady}");
    for k in (0..30).rev() {
        m.liquid(0.01 * k as f32, 0.0, 0.0);
        let p = peak(&mut m, 40);
        assert!(p <= steady * 1.05, "{p} over the {steady} it held");
    }
}

#[test]
fn a_held_sound_never_swells_when_the_settings_change() {
    let mut m = mixer(Trigger::While(State::Stir), held());
    m.liquid(0.3, 0.0, 0.0);
    peak(&mut m, 500);
    let steady = peak(&mut m, 200);
    m.set_bank(SoundBank::default());
    let p = peak(&mut m, 300);
    assert!(p <= steady * 1.05, "{p} over the {steady} it held");
}

#[test]
fn a_rim_sound_a_new_snap_called_off_holds_none_back() {
    // Snaps 60 ms apart, each foretelling a rim hit 140 ms on: the next snap calls the first off.
    let sound = Sound {
        gap_ms: 200,
        ..held()
    };
    let mut m = mixer(Trigger::Rim, sound);
    m.event(ev::SNAP, 0.0, 1.0, 1.0);
    m.event(ev::RIM, 140.0, 1.0, 0.0);
    peak(&mut m, 60);
    assert_eq!(sounding(&m), 0, "it waits");
    m.event(ev::SNAP, 0.0, 1.0, 1.0);
    m.event(ev::RIM, 140.0, 1.0, 0.0);
    peak(&mut m, 60);
    assert_eq!(sounding(&m), 0, "the first was called off");
    peak(&mut m, 90);
    assert_eq!(sounding(&m), 1, "the second plays");
    // One that did play holds the next back, as its gap says.
    m.event(ev::SNAP, 0.0, 1.0, 1.0);
    m.event(ev::RIM, 100.0, 1.0, 0.0);
    peak(&mut m, 110);
    assert_eq!(sounding(&m), 1);
}

#[test]
fn an_effect_follows_every_rim_hit_a_snap_foretells() {
    // A held sound silent but for its rim envelope.
    let mut sound = held();
    sound.effects = vec![Effect {
        signal: signal::ENV_RIM,
        param: param::LEVEL,
        amount_pct: 100,
        curve: 0,
        smooth: 0,
        fade_ms: 20,
    }];
    let mut m = mixer(Trigger::While(State::Stir), sound);
    m.liquid(1.0, 0.0, 0.0);
    peak(&mut m, 500);
    m.event(ev::SNAP, 0.0, 1.0, 1.0);
    for ms in [50.0, 250.0, 450.0] {
        m.event(ev::RIM, ms, 1.0, 0.0);
    }
    let mut quietest = f32::MAX;
    for hit in 1..=3 {
        let before = peak(&mut m, 45);
        let at = peak(&mut m, 40);
        assert!(
            at > 0.02 && at > 4.0 * before,
            "hit {hit}: {before} to {at}"
        );
        quietest = quietest.min(at);
        peak(&mut m, 115);
    }
    // A new snap calls off those that haven't come.
    m.event(ev::RIM, 100.0, 1.0, 0.0);
    m.event(ev::SNAP, 0.0, 1.0, 1.0);
    let after = peak(&mut m, 200);
    assert!(
        after < 0.1 * quietest,
        "called off: {after}, a hit {quietest}"
    );
}

#[test]
fn every_repeat_of_fast_clicks_plays() {
    // Five repeats a second apart, a pick every 80 ms.
    const PICKS: usize = 40;
    let mut m = SynthMixer::new(BLOCK);
    m.max_voices = 16;
    let mut started = std::collections::HashSet::new();
    let mut see = |m: &SynthMixer| {
        for v in m.voices.iter().filter(|v| v.active && !v.waiting()) {
            started.insert(v.order);
        }
    };
    for k in 0..PICKS + 60 {
        if k < PICKS {
            for i in 0..5 {
                m.start(&mut Patch {
                    source: Patch::CLICK,
                    level: 0.1,
                    delay_ms: 1_000.0 * i as f32,
                    ..Patch::default()
                });
            }
        }
        for _ in 0..blocks(80) {
            m.render(1.0);
            see(&m);
        }
    }
    assert_eq!(started.len(), 5 * PICKS, "notes heard");
}
