//! A click felt: the vibration that follows its sound (swipely `Haptics.followed`), with the bounce
//! of the goo dot after it ([`BounceTaps`]).

use super::Pulses;
use crate::taps::BounceTaps;

/// The vibration's steps, ms.
pub const STEP_MS: i32 = 5;
/// The shortest burst a pulse gets, ms: the motor needs a few to spin up.
const LEAST_MS: f32 = 10.0;
/// The longest burst a pulse can be set to, and the longest vibration, ms.
const MOST_MS: i32 = 300;
const TOTAL_MS: f32 = 1_000.0;

/// How the app wants its clicks felt: how strong (0..1), the longest a pulse is (ms), every repeat or
/// the first alone, and how strong the bounce is against the click (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felt {
    pub strength: f32,
    pub length_ms: i32,
    pub repeats: bool,
    pub bounce: f32,
}

/// `p` as a vibration: how strong the motor runs (0..255) in each [`STEP_MS`], with a tap as long and
/// as shaped as a pulse at each of `taps` (ms, strength), which never weakens a pulse it meets.
/// Empty when nothing of it is felt.
pub fn vibration(p: &Pulses, f: &Felt, taps: (&[f32], &[f32])) -> Vec<i32> {
    let n = taps.0.len().min(taps.1.len());
    let count = if f.repeats { p.count.max(1) } else { 1 };
    // (Whole steps, the last one begun still felt; never longer than set.)
    let most = f.length_ms.clamp(STEP_MS, MOST_MS) / STEP_MS;
    let whole = (p.attack_ms + p.decay_ms * 1.5).max(LEAST_MS) / STEP_MS as f32;
    let each = whole.ceil().min(most as f32) * STEP_MS as f32;
    let decay = p.decay_ms.max(LEAST_MS);
    let total = (p.gap_ms * (count - 1) as f32 + each)
        .max(BounceTaps::length_ms(n, taps.0, each))
        .min(TOTAL_MS);
    let step = STEP_MS as f32;
    let strength = f.strength.clamp(0.0, 1.0) * p.level.clamp(0.0, 1.0);
    let pulse = |u: f32| match u {
        _ if u < 0.0 || u >= each => 0.0,
        _ if u < p.attack_ms => (u / p.attack_ms).max(0.3),
        _ => (-(u - p.attack_ms) / decay).exp(),
    };
    let felt = |j: usize| {
        let t = j as f32 * step + step / 2.0;
        let (mut sum, mut level) = (0.0, 1.0);
        for i in 0..count {
            sum += level * pulse(t - i as f32 * p.gap_ms);
            level *= p.fade;
        }
        ((sum.min(1.0) * strength * 255.0) as i32).clamp(0, 255)
    };
    let steps = ((total / step).ceil() as usize).max(1);
    let mut amps: Vec<i32> = (0..steps).map(felt).collect();
    let k = strength * f.bounce.clamp(0.0, 1.0);
    BounceTaps::mix(
        &mut amps,
        STEP_MS,
        n,
        taps.0,
        taps.1,
        each,
        p.attack_ms,
        decay,
        k,
    );
    if amps.iter().all(|a| *a == 0) {
        amps.clear();
    }
    amps
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLICK: Pulses = Pulses {
        count: 2,
        gap_ms: 40.0,
        fade: 0.5,
        attack_ms: 0.5,
        decay_ms: 8.0,
        level: 1.0,
    };
    const FELT: Felt = Felt {
        strength: 1.0,
        length_ms: 30,
        repeats: true,
        bounce: 1.0,
    };

    #[test]
    fn each_repeat_is_felt_as_it_sounds() {
        let v = vibration(&CLICK, &FELT, (&[], &[]));
        // 12.5 ms a pulse, the second 40 ms on and half as strong.
        assert_eq!(v.len(), 11);
        let (first, second) = (v[0], v[8]);
        assert!(first > 180 && v[1] < first, "{v:?}");
        assert!((second * 2 - first).abs() <= 2, "{v:?}");
        assert_eq!(v[5], 0, "quiet between them");
        let once = Felt {
            repeats: false,
            ..FELT
        };
        assert_eq!(vibration(&CLICK, &once, (&[], &[])).len(), 3);
        let short = Felt {
            length_ms: 14,
            ..once
        };
        let v = vibration(&CLICK, &short, (&[], &[]));
        assert_eq!(v.len(), 2, "no longer than set");
        let off = Felt {
            strength: 0.0,
            ..FELT
        };
        assert!(vibration(&CLICK, &off, (&[], &[])).is_empty());
    }

    #[test]
    fn the_bounce_comes_after_it_and_never_weakens_it() {
        let plain = vibration(&CLICK, &FELT, (&[], &[]));
        let v = vibration(&CLICK, &FELT, (&[40.0, 100.0], &[0.1, 0.8]));
        assert_eq!(v[..plain.len()], plain[..], "a weak tap on a strong pulse");
        assert!(v[20] > 150 && v[15] == 0, "{v:?}");
    }
}
