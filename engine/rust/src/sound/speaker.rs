//! What the mix plays through: a phone's small speaker can't move enough air below a few hundred Hz,
//! so bass sent to it only overdrives it, and it crackles. [`SpeakerBass`] gives the speaker the
//! low notes' overtones instead: the ear hears the missing low note from them (the missing
//! fundamental), and the speaker gets only what it can play.

use super::*;

/// Where the mix plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Output {
    /// Headphones, a car, a big speaker: anything that plays the whole range. The mix goes out as it is.
    #[default]
    FullRange,
    /// The phone's own speaker: its bass becomes overtones ([`SpeakerBass`]).
    PhoneSpeaker,
}

/// A cascade of biquads (direct form II transposed), one state per stage.
#[derive(Clone, Debug)]
struct Biquads {
    c: Vec<[f32; 5]>,
    z: Vec<[f32; 2]>,
}

/// The Q of each stage of a fourth-order Butterworth filter, and of a second-order one.
const BUTTERWORTH_4: [f32; 2] = [0.5412, 1.3066];
const BUTTERWORTH_2: [f32; 1] = [std::f32::consts::FRAC_1_SQRT_2];

/// Which side of its frequency a filter keeps.
#[derive(Clone, Copy)]
enum Pass {
    Low,
    High,
}

impl Biquads {
    fn new(pass: Pass, hz: f32, qs: &[f32]) -> Self {
        let w = 2.0 * std::f64::consts::PI * hz as f64 / SR as f64;
        let cw = w.cos() as f32;
        let sw = w.sin() as f32;
        let c = qs
            .iter()
            .map(|q| {
                let alpha = sw / (2.0 * q);
                let a0 = 1.0 + alpha;
                let (b0, b1) = match pass {
                    Pass::Low => ((1.0 - cw) / 2.0 / a0, (1.0 - cw) / a0),
                    Pass::High => ((1.0 + cw) / 2.0 / a0, -(1.0 + cw) / a0),
                };
                [b0, b1, b0, -2.0 * cw / a0, (1.0 - alpha) / a0]
            })
            .collect::<Vec<_>>();
        let z = vec![[0.0; 2]; c.len()];
        Self { c, z }
    }

    fn process(&mut self, x: &mut [f32]) {
        for (c, z) in self.c.iter().zip(self.z.iter_mut()) {
            let [b0, b1, b2, a1, a2] = *c;
            let [mut z1, mut z2] = *z;
            for v in x.iter_mut() {
                let i = *v;
                let y = b0 * i + z1;
                z1 = b1 * i - a1 * y + z2;
                z2 = b2 * i - a2 * y;
                *v = y;
            }
            *z = [flush(z1), flush(z2)];
        }
    }

    fn clear(&mut self) {
        self.z.fill([0.0; 2]);
    }
}

/// A filter state too small to matter, as zero (no denormals in the silence after a note).
fn flush(z: f32) -> f32 {
    if z.abs() < 1e-20 {
        0.0
    } else {
        z
    }
}

/// The phone speaker's bass as overtones. The mix splits at [`HZ`](Self::HZ): above it plays as
/// it is; below it, its overtones 2 to 6 times its pitch take its place, [`LEVEL`](Self::LEVEL)
/// as loud: the ear hears 300 to 600 Hz about 12 dB more readily than 100 Hz (ISO 226, 60 phon),
/// so they sound as loud as the bass did, and they move the speaker's cone about a quarter as far.
/// Each overtone is a Chebyshev polynomial of the bass, normalised by its envelope, so a pure low
/// note gives exactly its overtones whatever its level, with no fizz of a clipper.
#[derive(Clone, Debug)]
pub struct SpeakerBass {
    high_l: Biquads,
    high_r: Biquads,
    low: Biquads,
    band_high: Biquads,
    band_low: Biquads,
    env: f32,
    env_keep: f32,
    bass: Vec<f32>,
}

impl SpeakerBass {
    /// Where the speaker stops playing well, Hz: the split.
    pub const HZ: f32 = 300.0;
    /// The top of the overtones it adds, Hz.
    pub const TOP_HZ: f32 = 2_400.0;
    /// How fast the bass's envelope falls, ms: slower than a period of the lowest note.
    pub const ENV_MS: f32 = 60.0;
    /// The overtones' level against the bass they replace (-12 dB).
    pub const LEVEL: f32 = 0.25;
    /// How much of each overtone, 2 to 6 times the pitch (their squares sum to 1).
    const OVERTONES: [f32; 5] = [0.559, 0.508, 0.457, 0.356, 0.305];

    pub fn new(block: usize) -> Self {
        Self {
            high_l: Biquads::new(Pass::High, Self::HZ, &BUTTERWORTH_4),
            high_r: Biquads::new(Pass::High, Self::HZ, &BUTTERWORTH_4),
            low: Biquads::new(Pass::Low, Self::HZ, &BUTTERWORTH_4),
            band_high: Biquads::new(Pass::High, Self::HZ, &BUTTERWORTH_4),
            band_low: Biquads::new(Pass::Low, Self::TOP_HZ, &BUTTERWORTH_2),
            env: 0.0,
            env_keep: jm::exp(-1000.0 / (SR as f32 * Self::ENV_MS)),
            bass: vec![0.0; block],
        }
    }

    /// `left` and `right` (the first `frames` of each) made fit for the speaker, in place.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        let bass = &mut self.bass[..frames];
        for (b, (l, r)) in bass.iter_mut().zip(left.iter().zip(right.iter())) {
            *b = 0.5 * (l + r);
        }
        self.low.process(bass);
        for b in bass.iter_mut() {
            *b = Self::overtones(*b, &mut self.env, self.env_keep);
        }
        self.band_high.process(bass);
        self.band_low.process(bass);
        self.high_l.process(left);
        self.high_r.process(right);
        for (b, (l, r)) in bass.iter().zip(left.iter_mut().zip(right.iter_mut())) {
            *l += b;
            *r += b;
        }
    }

    /// The overtones of bass sample `x`, `env` its envelope (rises at once, falls by `keep` a sample).
    fn overtones(x: f32, env: &mut f32, keep: f32) -> f32 {
        *env = jm::max(x.abs(), *env * keep);
        if *env < 1e-9 {
            *env = 0.0;
            return 0.0;
        }
        let u = x / *env;
        let (mut before, mut now) = (u, 2.0 * u * u - 1.0);
        let mut sum = 0.0;
        for a in Self::OVERTONES {
            sum += a * now;
            (before, now) = (now, 2.0 * u * now - before);
        }
        sum * *env * Self::LEVEL
    }

    pub fn clear(&mut self) {
        for f in [
            &mut self.high_l,
            &mut self.high_r,
            &mut self.low,
            &mut self.band_high,
            &mut self.band_low,
        ] {
            f.clear();
        }
        self.env = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Energy of `x` between `lo` and `hi` Hz (a plain DFT over those bins).
    fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
        let n = x.len();
        let df = SR as f32 / n as f32;
        let mut e = 0.0f64;
        let mut k = (lo / df).ceil() as usize;
        while (k as f32) * df < hi && k < n / 2 {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let hann = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
                let v = &(*v as f64 * hann);
                let a = 2.0 * std::f64::consts::PI * (k * i) as f64 / n as f64;
                re += v * a.cos();
                im -= v * a.sin();
            }
            e += re * re + im * im;
            k += 1;
        }
        e as f32
    }

    fn sine(hz: f32, level: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| level * (2.0 * PI * hz * i as f32 / SR as f32).sin())
            .collect()
    }

    /// A low note through [`SpeakerBass`], a block at a time; the last `keep` samples.
    fn through(x: &[f32], keep: usize) -> Vec<f32> {
        let block = 192;
        let mut s = SpeakerBass::new(block);
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (cl, cr) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            let n = cl.len();
            s.process(cl, cr, n);
        }
        assert_eq!(l, r);
        l[l.len() - keep..].to_vec()
    }

    #[test]
    fn a_low_note_becomes_its_overtones() {
        let n = 4_800;
        let x = sine(92.5, 0.6, SR as usize / 2);
        let y = through(&x, n);
        let total = band(&y, 0.0, 24_000.0);
        // Nothing left of the note itself (under -40 dB), nor of anything the speaker can't play.
        let note = band(&x[x.len() - n..], 0.0, 24_000.0);
        assert!(band(&y, 0.0, 150.0) < 1e-4 * note, "bass left");
        assert!(band(&y, 0.0, 250.0) < 2e-3 * note, "bass left");
        // Its overtones carry it, at the level that sounds as loud.
        let x_rms = (x[x.len() - n..].iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
        let y_rms = (y.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
        assert!(
            y_rms > 0.6 * SpeakerBass::LEVEL * x_rms && y_rms < SpeakerBass::LEVEL * x_rms,
            "rms {y_rms} vs {x_rms}"
        );
        for h in [4.0, 5.0, 6.0] {
            let f = 92.5 * h;
            assert!(band(&y, f - 15.0, f + 15.0) > 0.05 * total, "overtone {h}");
        }
    }

    #[test]
    fn a_high_note_plays_as_it_is() {
        let n = 4_800;
        let x = sine(1_000.0, 0.5, SR as usize / 4);
        let y = through(&x, n);
        let tail = &x[x.len() - n..];
        let diff = y
            .iter()
            .zip(tail)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        // The split's phase turns it a little; its level stays.
        let y_pk = y.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!((y_pk - 0.5).abs() < 0.02, "peak {y_pk}, diff {diff}");
    }

    #[test]
    fn its_output_never_jumps() {
        // Notes that start and stop at once, loud and soft: the overtones follow without a step.
        let mut x = vec![0.0; SR as usize / 2];
        for (k, s) in x.iter_mut().enumerate() {
            let t = k as f32 / SR as f32;
            let on = (t * 25.0) as i32 % 2 == 0;
            let level = if (t * 7.0) as i32 % 2 == 0 { 0.9 } else { 0.1 };
            if on {
                *s = level * (2.0 * PI * 110.0 * t).sin();
            }
        }
        let y = through(&x, x.len());
        let step = y
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let x_step = x
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(step <= x_step, "step {step} vs input {x_step}");
    }
}
