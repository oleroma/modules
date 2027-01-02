//! What music plays now, heard from its samples: each note and each hit as a voice of its own
//! ([`Voice`]), with its pitch and how loud it is, for as long as it sounds. The jets of a gas blow
//! as these do ([`super::jets`]; Olex 2026-12-31: "lows control thick jets, they persist as long as
//! low and they as strong as any low at any moment").
//!
//! A row of filters splits the sound by pitch, as an ear does: finely where notes are, coarsely in
//! the bass and the treble, where hits are. A sound that stands out in the row and has just begun is a
//! new voice. It follows its sound as that glides, is as loud as the sound at every moment, and dies
//! away once it ends. All of it runs in the sound's own time, 200 times a second, so it is the same at
//! every frame rate.

use super::follow::Beats;
use super::settings::{S, SETTINGS};
use std::f32::consts::TAU;

/// The pitches the filters cover, Hz, and where notes are told apart finely.
pub const LOWEST: f32 = 40.0;
pub const HIGHEST: f32 = 14_000.0;
const NOTES: std::ops::Range<f32> = 160.0..3000.0;
/// The filters in an octave among the notes, and elsewhere.
const FINE: f32 = 12.0;
const COARSE: f32 = 4.0;
/// How sharp each filter is (its pitch over its width), as fine as its neighbours are close.
const FINE_SHARP: f32 = 18.0;
const COARSE_SHARP: f32 = 3.5;
/// How often what sounds is looked at, s.
const TICK: f32 = 0.005;
/// How loud a sound of some strength seems: twice as loud for ten times the power (Stevens).
const LOUDNESS: f32 = 0.6;
/// Each part's loudest is remembered this long, s, and what is quieter is measured by it: the song's
/// volume doesn't matter, and its quiet passages stay quiet.
const REMEMBERED: f32 = 12.0;
/// The least strength it is measured by (1: a full-scale tone), so hiss alone is silence; and the least
/// of the loudest part's.
const LOUDEST_LEAST: f32 = 3e-3;
const PART_LEAST: f32 = 0.1;
/// A loud sound hides much quieter ones beside it: from this many dB below it, and so many more an
/// octave above it and below it, at most the last.
const HIDES: f32 = 9.0;
const HIDES_ABOVE: f32 = 12.0;
const HIDES_BELOW: f32 = 18.0;
const HIDES_MOST: f32 = 40.0;
/// How many times stronger than it just was a sound that is struck anew becomes (6 dB).
const STRUCK: f32 = 2.0;
/// The same of a sound below the notes or above them (3.5 dB), when it grew so much within [`QUICK`] ticks:
/// in a full song a kick drum hits on top of a bass that holds, and a hi-hat over cymbals that ring, and adds
/// less to it than it would to silence. (A wobbling bass, or two that beat, grow as much, but slower. Less
/// than this found hardly any more hats, but more jets where nothing hit.)
const STRUCK_QUICK: f32 = 1.5;
const QUICK: usize = 4;
/// How long a strike counts as just now, s; how long a note's must have lasted first, so that its
/// harmonics, which are quicker to show, aren't taken for notes; and how close two are to be one sound's.
const JUST_NOW: f32 = 0.05;
const SETTLES: f32 = 0.02;
const TOGETHER: f32 = 0.06;
/// The last harmonic told by its pitch alone. Higher ones lie so close that many a note is near one: it is
/// one where one of the two below it sounds too, with at least this share of its power.
const HARMONICS: f32 = 3.0;
const BESIDE: f32 = 0.5;
/// A sound that swelled up without a strike is a voice once it has stood out this long, s.
const SWELLED: f32 = 0.15;
/// How far from a sound no other counts, octaves: beside a note, and beside a hit, which sounds all
/// over the row.
const NOTE_APART: f32 = 0.1;
const HIT_APART: f32 = 0.7;
/// A note is a peak that falls to this share of it within so many octaves to both sides.
const NOTE_FALLS: f32 = 0.4;
const NOTE_WITHIN: f32 = 0.2;
/// The least loudness (0..1) a voice starts at, and that a dying one is still heard at.
const STARTS: f32 = 0.08;
const HEARD: f32 = 0.02;
/// How long a hit takes to be as loud as it gets, s: a kick's boom is slower than its beater.
const SWELLS: f32 = 0.1;
/// How long a voice goes on through a hole in its sound, s, and through a louder sound that hides or covers
/// it: an ear hears a note go on behind a drum's hit.
const GAP: f32 = 0.06;
const BEHIND: f32 = 0.4;
/// A sound that still has this share of the most it had, as remembered so long, s, is held, not dying down
/// as a hit does; one that covers it has ended once it has less than so many times its strength.
const HELD: f32 = 0.5;
const MOST: f32 = 1.0;
const OVER: f32 = 1.4;
/// How fast a voice's pitch follows its sound's, s.
const GLIDE: f32 = 0.03;
/// A beat ([`Beat`]): how long it takes to die down, s, how long what it was lately is remembered, s, and
/// how much of it is how loud the sound is and how much that it just got louder, by how much at once.
const BEAT_FALL: f32 = 0.12;
const BEAT_LATELY: f32 = 0.8;
const BEAT_LOUD: f32 = 0.6;
const BEAT_HIT: f32 = 0.7;
const BEAT_RISE: f32 = 1.0 / 3.0;
/// With no samples for this long, s, it is silent: sound comes in pieces, not one each frame.
const PATIENCE: f64 = 0.15;

/// Lows, mids or highs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Lows,
    Mids,
    Highs,
}

/// How to listen.
#[derive(Clone, Copy, Debug)]
pub struct Taste {
    /// The lows end and the highs begin here, Hz.
    pub lows_to: f32,
    pub highs_from: f32,
    /// The quietest sound heard, dB below its part's loudest.
    pub quietest: f32,
    /// How long a voice takes to die away once its sound has ended, s.
    pub fall: f32,
}

impl Taste {
    /// How to listen as settings `v` have it.
    pub fn of(v: &[f32]) -> Taste {
        let g = |s: S| v[s as usize];
        let lows_to = g(S::LOWS_TO).max(1.5 * LOWEST);
        Taste {
            lows_to,
            highs_from: g(S::HIGHS_FROM).clamp(1.5 * lows_to, HIGHEST / 1.5),
            quietest: g(S::QUIETEST),
            fall: g(S::NOTE_FALL).max(SETTINGS[S::NOTE_FALL as usize].min),
        }
    }

    pub fn part(&self, hz: f32) -> Part {
        if hz < self.lows_to {
            Part::Lows
        } else if hz < self.highs_from {
            Part::Mids
        } else {
            Part::Highs
        }
    }
}

/// One note or hit.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    /// Its number: each has the next.
    pub number: u32,
    pub hz: f32,
    /// How loud it is now, 0..1 of its part's loudest.
    pub loud: f32,
    /// The loudest it has been.
    pub loudest: f32,
    /// Seconds since it started.
    pub age: f32,
    /// The strength it just had, by which it is told that it is struck again.
    was: f32,
    /// The most strength it has had lately.
    most: f32,
    /// How long it has not been heard, s, and whether a hit covers it now.
    unheard: f32,
    covered: bool,
    /// Its filter while it sounds; none: it is dying away.
    sounds: Option<usize>,
}

impl Voice {
    fn new(number: u32, hz: f32, loud: f32, strength: f32, band: usize) -> Voice {
        Voice {
            number,
            hz,
            loud,
            loudest: loud,
            age: 0.0,
            was: strength,
            most: strength,
            unheard: 0.0,
            covered: false,
            sounds: Some(band),
        }
    }

    /// Whether it sounds in one of `bands`.
    fn is_in(&self, bands: &std::ops::Range<usize>) -> bool {
        self.sounds.is_some_and(|at| bands.contains(&at))
    }

    /// Whether it goes on as it was, not dying down as a hit does.
    fn is_held(&self) -> bool {
        self.was >= HELD * self.most
    }

    /// Goes on a tick unheard, as it was; or ends, when that has been for longer than `most`, s.
    fn waits(&mut self, most: f32) {
        self.unheard += TICK;
        if self.unheard > most {
            self.sounds = None;
        }
    }
}

#[cfg(test)]
impl Voice {
    /// A sound for the jets' tests.
    pub fn sounding(number: u32, hz: f32, loud: f32) -> Voice {
        Voice::new(number, hz, loud, 0.0, 0)
    }
}

/// The strength a sound at `hz` just had, a tick on from `was`, as it has `now`: down with it at once,
/// up slowly.
fn just_had(was: f32, now: f32, hz: f32) -> f32 {
    let up = 1.0 - (-TICK / (6.0 / hz).max(0.06)).exp();
    was + (now - was) * if now < was { 1.0 } else { up }
}

/// A second-order band-pass filter that leaves its own pitch as strong as it was.
#[derive(Clone, Copy, Default)]
struct Pass {
    gain: f32,
    back: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Pass {
    fn new(hz: f32, sharp: f32, rate: f32) -> Pass {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let wide = sin / (2.0 * sharp);
        let whole = 1.0 + wide;
        Pass {
            gain: wide / whole,
            back: [2.0 * cos / whole, (wide - 1.0) / whole],
            ..Pass::default()
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.gain * (x - self.x[1]) + self.back[0] * self.y[0] + self.back[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// One of the row's filters and what it hears.
struct Band {
    hz: f32,
    passes: [Pass; 2],
    power: f32,
    /// How fast its power follows a rise and a fall, a share a sample.
    rise: f32,
    fall: f32,
    /// The bands beside it: within [`NOTE_APART`], as far as a sound glides from it in a tick
    /// ([`NOTE_WITHIN`] among the notes, [`HIT_APART`] elsewhere), and within [`HIT_APART`].
    apart: [std::ops::Range<usize>; 3],
    /// The strength it just had round it, by which a strike is told.
    was: f32,
    /// The strength round it in each of the last ticks, the oldest first.
    before: [f32; QUICK],
    /// When it was last struck, and when a voice last started there, s.
    struck: f32,
    started: f32,
    /// How long it has stood out with no voice of its own, s.
    alone: f32,
}

/// How loud a strength `share` of the loudest is, 0..1: nothing below the quietest heard.
fn above(share: f32, taste: &Taste) -> f32 {
    let least = 10f32.powf(taste.quietest.min(-1.0) / 20.0).powf(LOUDNESS);
    ((share.powf(LOUDNESS) - least) / (1.0 - least)).max(0.0)
}

/// The least time between two starts of voices at `hz`, s: a drum roll's, or a few of its waves.
fn again(hz: f32) -> f32 {
    (4.0 / hz).max(0.08)
}

/// How hard a sound beats: a held one moves it some, a hit fully, and it dies down after.
#[derive(Clone, Copy, Debug, Default)]
struct Beat {
    loud: f32,
    lately: f32,
}

impl Beat {
    /// A tick on, the sound as loud as `loud` (0..1).
    fn tick(&mut self, loud: f32) {
        self.loud = loud.min(1.0).max(self.loud * (-TICK / BEAT_FALL).exp());
        self.lately += (self.loud - self.lately) * (1.0 - (-TICK / BEAT_LATELY).exp());
    }

    fn now(&self) -> f32 {
        let hit = ((self.loud - self.lately) / BEAT_RISE).clamp(0.0, 1.0);
        (BEAT_LOUD * self.loud + BEAT_HIT * hit).min(1.0)
    }
}

/// Listens to one sound.
pub struct Ear {
    rate: f32,
    bands: Vec<Band>,
    /// How much of band `j`'s strength band `k` must have to be heard beside it (`k` rows of `j`).
    hides: Vec<f32>,
    /// The loudest strength lately in the lows, mids and highs.
    loudest: [f32; 3],
    /// The same of all of it at once.
    loudest_whole: f32,
    /// How hard it all beats, then its lows, mids and highs ([`super::follow::Source::ALL`]).
    beats: [Beat; 4],
    voices: Vec<Voice>,
    next: u32,
    /// Its clock, s, and how far it is into the next tick.
    now: f32,
    into: f32,
    /// When it was last [`Ear::keep`]t, and whether it has heard anything since.
    kept: Option<f64>,
    waited: f64,
    fresh: bool,
}

impl Ear {
    /// An ear for sound of `rate` samples a second.
    pub fn new(rate: f32) -> Ear {
        let rate = rate.max(8000.0);
        let pitches: Vec<f32> = std::iter::successors(Some(LOWEST), |hz| {
            let an_octave = if NOTES.contains(hz) { FINE } else { COARSE };
            Some(hz * (1.0 / an_octave).exp2())
        })
        .take_while(|hz| *hz <= HIGHEST.min(0.45 * rate))
        .collect();
        let octaves = |a: f32, b: f32| (a / b).log2();
        // (A little over: neighbours an even step apart count as within that step.)
        let within = |hz: f32, by: f32| {
            let near = |p: &f32| octaves(*p, hz).abs() < by * 1.01;
            let first = pitches.iter().position(near).unwrap_or(0);
            first..first + pitches.iter().filter(|p| near(p)).count()
        };
        let follows = |seconds: f32| 1.0 - (-1.0 / (seconds * rate)).exp();
        let bands = pitches
            .iter()
            .map(|&hz| {
                let (sharp, reach) = if NOTES.contains(&hz) {
                    (FINE_SHARP, NOTE_WITHIN)
                } else {
                    (COARSE_SHARP, HIT_APART)
                };
                Band {
                    hz,
                    passes: [Pass::new(hz, sharp, rate); 2],
                    power: 0.0,
                    rise: follows((1.0 / hz).max(0.003)),
                    fall: follows((3.0 / hz).max(0.025)),
                    apart: [NOTE_APART, reach, HIT_APART].map(|by| within(hz, by)),
                    was: 0.0,
                    before: [0.0; QUICK],
                    struck: f32::MIN,
                    started: f32::MIN,
                    alone: 0.0,
                }
            })
            .collect();
        let hides = pitches
            .iter()
            .flat_map(|&k| pitches.iter().map(move |&j| (k, j)))
            .map(|(k, j)| {
                let up = octaves(k, j);
                let more = if up > 0.0 {
                    HIDES_ABOVE * up
                } else {
                    -HIDES_BELOW * up
                };
                10f32.powf(-(HIDES + more).min(HIDES_MOST) / 20.0)
            })
            .collect();
        Ear {
            rate,
            bands,
            hides,
            loudest: [LOUDEST_LEAST; 3],
            loudest_whole: LOUDEST_LEAST,
            beats: [Beat::default(); 4],
            voices: Vec::new(),
            next: 0,
            now: 0.0,
            into: 0.0,
            kept: None,
            waited: 0.0,
            fresh: false,
        }
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// The voices sounding or dying away now.
    pub fn voices(&self) -> &[Voice] {
        &self.voices
    }

    /// How hard the music beats now: all of it, and its lows, mids and highs.
    pub fn beats(&self) -> Beats {
        self.beats.map(|b| b.now())
    }

    /// Whether anything of what it heard is still to die away.
    fn rings(&self) -> bool {
        !self.voices.is_empty() || self.beats.iter().any(|b| b.loud > HEARD)
    }

    /// Hears the next `samples` (-1..1).
    pub fn hear(&mut self, samples: &[f32], taste: &Taste) {
        self.fresh |= !samples.is_empty();
        for &x in samples {
            // (A sample that is no number would sound for ever.)
            let x = if x.is_finite() { x } else { 0.0 };
            for b in &mut self.bands {
                let [first, second] = &mut b.passes;
                let y = second.run(first.run(x));
                let power = 2.0 * y * y;
                let follow = if power > b.power { b.rise } else { b.fall };
                b.power += (power - b.power) * follow;
            }
            self.into += 1.0 / self.rate;
            if self.into >= TICK {
                self.into -= TICK;
                self.tick(taste);
            }
        }
    }

    /// Called each frame at time `t`, s: once no samples come any more, it hears silence, so the
    /// voices of a paused song die away.
    pub fn keep(&mut self, t: f64, taste: &Taste) {
        let dt = (t - self.kept.unwrap_or(t)).clamp(0.0, 0.1);
        self.kept = Some(t);
        self.waited = if self.fresh { 0.0 } else { self.waited + dt };
        self.fresh = false;
        if self.waited > PATIENCE && self.rings() {
            self.hear(&vec![0.0; (dt * f64::from(self.rate)) as usize], taste);
            self.fresh = false;
        }
    }

    /// How strong each band sounds, music's treble made up for (it has about 3 dB less an octave).
    fn strong(&self, k: usize) -> f32 {
        self.bands[k].power.sqrt() * (self.bands[k].hz / 1000.0).sqrt()
    }

    /// How strong each band is heard: nothing where a louder one hides it.
    fn strengths(&self) -> Vec<f32> {
        let raw: Vec<f32> = self.bands.iter().map(|b| b.power.sqrt()).collect();
        let row = |k: usize| &self.hides[k * raw.len()..(k + 1) * raw.len()];
        (0..raw.len())
            .map(|k| {
                let hidden = raw.iter().zip(row(k)).any(|(l, share)| raw[k] < l * share);
                if hidden {
                    0.0
                } else {
                    self.strong(k)
                }
            })
            .collect()
    }

    /// How loud strengths `s` are, 0..1 of their part's loudest lately.
    fn loudness(&mut self, s: &[f32], taste: &Taste) -> Vec<f32> {
        for l in &mut self.loudest {
            *l = (*l * (-TICK / REMEMBERED).exp()).max(LOUDEST_LEAST);
        }
        for (b, &s) in self.bands.iter().zip(s) {
            let l = &mut self.loudest[taste.part(b.hz) as usize];
            *l = l.max(s);
        }
        let most = self.loudest.iter().copied().fold(0.0, f32::max);
        self.bands
            .iter()
            .zip(s)
            .map(|(b, s)| {
                let l = self.loudest[taste.part(b.hz) as usize].max(PART_LEAST * most);
                above(s / l, taste)
            })
            .collect()
    }

    fn tick(&mut self, taste: &Taste) {
        self.now += TICK;
        let strength = self.strengths();
        let loud = self.loudness(&strength, taste);
        self.beat(&strength, &loud, taste);
        self.strikes(&strength, &loud);
        self.follow(&strength, &loud, taste);
        self.start(&strength, &loud);
        self.voices.retain(|v| v.sounds.is_some() || v.loud > HEARD);
    }

    /// Each beat goes on with what sounds.
    fn beat(&mut self, strength: &[f32], loud: &[f32], taste: &Taste) {
        let whole = strength.iter().map(|s| s * s).sum::<f32>().sqrt();
        let kept = self.loudest_whole * (-TICK / REMEMBERED).exp();
        self.loudest_whole = kept.max(LOUDEST_LEAST).max(whole);
        let mut now = [0.0; 4];
        now[0] = above(whole / self.loudest_whole, taste);
        for (b, loud) in self.bands.iter().zip(loud) {
            let part = &mut now[1 + taste.part(b.hz) as usize];
            *part = part.max(*loud);
        }
        for (beat, loud) in self.beats.iter_mut().zip(now) {
            beat.tick(loud);
        }
    }

    /// Marks the bands struck now. What a band just had is taken with its neighbours', so a sound
    /// gliding past strikes nothing.
    fn strikes(&mut self, strength: &[f32], loud: &[f32]) {
        for (k, b) in self.bands.iter_mut().enumerate() {
            let near = strength[b.apart[1].clone()]
                .iter()
                .copied()
                .fold(0.0, f32::max);
            let quick = !NOTES.contains(&b.hz) && near > STRUCK_QUICK * b.was.max(b.before[0]);
            let is_struck = quick || near > STRUCK * b.was;
            if is_struck && loud[k] > 0.05 && self.now - b.struck > again(b.hz) {
                b.struck = self.now;
            }
            b.before.rotate_left(1);
            b.before[QUICK - 1] = near;
            b.was = just_had(b.was, near, b.hz);
        }
    }

    /// Each voice goes on with its sound, or dies away.
    fn follow(&mut self, strength: &[f32], loud: &[f32], taste: &Taste) {
        let kept = (-TICK / taste.fall.max(TICK)).exp();
        let glide = 1.0 - (-TICK / GLIDE).exp();
        let mut taken = vec![false; self.bands.len()];
        let mut voices = std::mem::take(&mut self.voices);
        for i in 0..voices.len() {
            let (older, rest) = voices.split_at_mut(i);
            let (v, younger) = rest.split_first_mut().expect("voice i");
            v.age += TICK;
            let Some(at) = v.sounds else {
                v.loud *= kept;
                continue;
            };
            let near = self.near(at);
            let strongest = near
                .clone()
                .max_by(|a, b| strength[*a].total_cmp(&strength[*b]));
            let to = strongest.unwrap_or(at);
            if loud[to] <= 0.0 {
                // Hidden by another sound, its own may well go on; else there is a hole in it.
                let hidden = strength[at] <= 0.0 && self.strong(at) > HELD * v.was;
                v.loud *= if hidden { 1.0 } else { kept };
                v.waits(if hidden { BEHIND } else { GAP });
                continue;
            }
            if self.is_behind(v, to, strength, younger) {
                continue;
            }
            // It has come down to a note it covered, or has run into an older voice's.
            let down = |o: &Voice| o.covered && o.is_in(&near) && strength[to] < o.was * OVER;
            let ends = v.sounds.is_none()
                || older.iter().any(down)
                || std::mem::replace(&mut taken[to], true);
            let mut others = older.iter().chain(younger.iter());
            let to = if ends {
                None
            } else if let Some(low) = self.harmonic_of(v, to, strength) {
                // It goes on as the lower one, whose strike is past, unless that one has a voice.
                let round = &self.bands[low].apart[2];
                let has = others.any(|o| !o.covered && o.is_in(round));
                taken[low] |= !has;
                (!has).then_some(low)
            } else {
                Some(to)
            };
            v.sounds = to;
            let Some(to) = to else { continue };
            // (While it is still being struck, what it has is what it had.)
            v.was = if v.age < again(self.bands[to].hz) {
                strength[to]
            } else {
                just_had(v.was, strength[to], self.bands[to].hz)
            };
            v.most = (v.most * (-TICK / MOST).exp()).max(v.was);
            v.hz *= (self.bands[to].hz / v.hz).powf(glide);
            v.loud = (v.loud * kept).max(loud[to]);
            v.loudest = v.loudest.max(v.loud);
        }
        self.voices = voices;
    }

    /// The bands a sound in band `at` may have glided to in a tick: among the notes the next one at most,
    /// as another note may be two away.
    fn near(&self, at: usize) -> std::ops::Range<usize> {
        if NOTES.contains(&self.bands[at].hz) {
            at.saturating_sub(1)..(at + 2).min(self.bands.len())
        } else {
            self.bands[at].apart[1].clone()
        }
    }

    /// How many times stronger than it just was a voice in band `at` must be to be struck anew.
    fn struck_by(&self, at: usize) -> f32 {
        let b = &self.bands[at];
        if !NOTES.contains(&b.hz) && self.now - b.struck < JUST_NOW {
            STRUCK_QUICK
        } else {
            STRUCK
        }
    }

    /// Whether held note `v` goes on behind a hit in its band, now `to`, as it was. A drum hit again while
    /// it still rings is another voice's instead, and this one is over.
    fn is_behind(&self, v: &mut Voice, to: usize, strength: &[f32], younger: &[Voice]) -> bool {
        let band = &self.bands[to];
        let is_hit = self.now - band.struck < SWELLS && v.age > again(band.hz);
        if is_hit && !v.covered && strength[to] > v.was * self.struck_by(to) {
            if !v.is_held() {
                v.sounds = None;
                return false;
            }
            v.covered = true;
            v.unheard = 0.0;
        }
        if v.covered && strength[to] > v.was * OVER {
            if v.unheard < BEHIND {
                v.unheard += TICK;
                return true;
            }
            // By now it is the hit's own sound.
            let near = self.near(to);
            if younger.iter().any(|o| o.is_in(&near)) {
                v.sounds = None;
            }
        }
        v.covered = false;
        v.unheard = 0.0;
        false
    }

    /// The louder and lower sound, struck as young voice `v` began, whose harmonic `v` in band `to` turns
    /// out to be, now that it shows.
    fn harmonic_of(&self, v: &Voice, to: usize, strength: &[f32]) -> Option<usize> {
        let with_it = |low: &usize| (self.now - v.age - self.bands[*low].struck).abs() < TOGETHER;
        let young = v.age < SWELLED;
        let low = young.then(|| overtone_of(&self.bands, to, strength));
        low.flatten().filter(with_it)
    }

    /// Starts the voices of what stands out and has none.
    fn start(&mut self, strength: &[f32], loud: &[f32]) {
        for k in 0..self.bands.len() {
            let [note, within, hit] = self.bands[k].apart.clone();
            let stands_out = |over: &std::ops::Range<usize>| {
                loud[k] >= STARTS && strength[over.clone()].iter().all(|s| *s <= strength[k])
            };
            let falls = |mut side: std::ops::Range<usize>| {
                side.any(|j| strength[j] < NOTE_FALLS * strength[k])
            };
            let is_note = NOTES.contains(&self.bands[k].hz)
                && falls(within.start..k)
                && falls(k + 1..within.end);
            let covers = |v: &Voice| v.covered && v.is_in(&within);
            let own = self.bands[k].struck;
            let with_it = |b: &&Band| self.now - own < SWELLED && (b.struck - own).abs() < TOGETHER;
            let struck = self.bands[hit.clone()].iter().filter(with_it).count();
            // (What covers a note is a hit, and so is what sounds all over.)
            let is_hit = struck > hit.len() / 2 || self.voices.iter().any(covers);
            let round = if is_note && !is_hit { note } else { hit };
            if !stands_out(&round) {
                self.bands[k].alone = 0.0;
                continue;
            }
            let has = |v: &Voice| !v.covered && v.is_in(&round);
            // (Of several the strongest: an older one may still ring beside it.)
            let stronger =
                |a: &usize, b: &usize| self.voices[*a].was.total_cmp(&self.voices[*b].was);
            let had = (0..self.voices.len())
                .filter(|i| has(&self.voices[*i]))
                .max_by(stronger);
            let hz = self.bands[k].hz;
            self.bands[k].alone += TICK;
            if had.is_some() {
                self.bands[k].alone = 0.0;
            }
            let since = self.now - self.bands[k].struck;
            let settled = if NOTES.contains(&hz) { SETTLES } else { 0.0 };
            let due = match had {
                Some(i) => strength[k] > self.voices[i].was * self.struck_by(k),
                None => (settled..JUST_NOW).contains(&since) || self.bands[k].alone > SWELLED,
            };
            let lately = self.now - self.bands[k].started < again(hz);
            if !due || lately || overtone_of(&self.bands, k, strength).is_some() {
                continue;
            }
            // Struck again: that voice ends, and a new one starts. A held note goes on behind it.
            if let Some(v) = had.map(|i| &mut self.voices[i]) {
                if !v.is_held() {
                    v.sounds = None;
                } else if !(settled..JUST_NOW).contains(&since) {
                    continue;
                }
            }
            for b in &mut self.bands[round] {
                b.started = self.now;
            }
            self.voices
                .push(Voice::new(self.next, hz, loud[k], strength[k], k));
            self.next = self.next.wrapping_add(1);
        }
    }
}

/// The loudest of the clearly louder, lower sounds struck with band `k`'s that have it as a harmonic, if
/// any: one note, not two.
fn overtone_of(bands: &[Band], k: usize, strength: &[f32]) -> Option<usize> {
    let own = &bands[k];
    let has_it = |j: &usize| {
        let (b, times) = (&bands[*j], own.hz / bands[*j].hz);
        let beside = &strength[b.apart[1].clone()];
        strength[*j] > 0.0
            && beside.iter().all(|s| *s <= strength[*j])
            && b.power > 2.0 * own.power
            && (b.struck - own.struck).abs() < TOGETHER
            && times.round() >= 2.0
            && (times.round() <= HARMONICS || {
                let below = |n: f32| own.hz * (1.0 - n / times.round());
                let is = |b: &Band, hz: f32| (b.hz / hz).log2().abs() < 1.0 / FINE;
                let beside = |b: &Band| is(b, below(1.0)) || is(b, below(2.0));
                // (Not so near that it hears this one.)
                bands[..own.apart[1].start]
                    .iter()
                    .any(|b| beside(b) && b.power > BESIDE * own.power)
            })
            && (times / times.round()).log2().abs() < 1.0 / FINE
    };
    let lower = (0..k).filter(has_it);
    let loudest = lower.max_by(|a, b| strength[*a].total_cmp(&strength[*b]));
    loudest.filter(|_| NOTES.contains(&own.hz))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;
    const TASTE: Taste = Taste {
        lows_to: 200.0,
        highs_from: 3000.0,
        quietest: -24.0,
        fall: 0.12,
    };

    fn tone(hz: f32, t: f32) -> f32 {
        (TAU * hz * t).sin()
    }

    /// A kick drum's hit, `t` s after it: a tone falling from 145 to 45 Hz.
    fn kick(t: f32) -> f32 {
        let waves = 45.0 * t + 100.0 * 0.04 * (1.0 - (-t / 0.04).exp());
        // (Swelling in 5 ms: one that starts at once clicks, which is a high sound of its own.)
        let swell = (0.5 * TAU * (t / 0.005).min(1.0) / 2.0).sin().powi(2);
        0.8 * swell * (TAU * waves).sin() * (-t / 0.12).exp()
    }

    fn noise(i: usize) -> f32 {
        let mut v = (i as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
        v = (v ^ (v >> 15)).wrapping_mul(0x85eb_ca6b);
        v = (v ^ (v >> 13)).wrapping_mul(0xc2b2_ae35);
        (v ^ (v >> 16)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Hears `seconds` of `sound` in the pieces a frame at 60 Hz brings; what `each` makes of the
    /// voices then, a frame.
    fn listen<T>(
        seconds: f32,
        sound: impl Fn(usize, f32) -> f32,
        each: impl Fn(&[Voice]) -> T,
    ) -> Vec<T> {
        let all: Vec<f32> = (0..(seconds * RATE) as usize)
            .map(|i| sound(i, i as f32 / RATE))
            .collect();
        let mut ear = Ear::new(RATE);
        all.chunks(800)
            .map(|c| {
                ear.hear(c, &TASTE);
                each(ear.voices())
            })
            .collect()
    }

    /// The pitches of the voices sounding after `seconds`, low to high.
    fn sounding(seconds: f32, sound: impl Fn(usize, f32) -> f32) -> Vec<f32> {
        let held = |v: &[Voice]| -> Vec<f32> {
            let mut hz: Vec<f32> = v
                .iter()
                .filter(|v| v.sounds.is_some())
                .map(|v| v.hz)
                .collect();
            hz.sort_by(f32::total_cmp);
            hz
        };
        listen(seconds, sound, held).pop().expect("frames")
    }

    /// How many voices of `part` have started after `seconds`.
    fn started(part: Part, seconds: f32, sound: impl Fn(usize, f32) -> f32) -> usize {
        // (By what each has become: a kick's click is high for a moment.)
        let frames = listen(seconds, sound, |v| {
            v.iter().map(|v| (v.number, v.hz)).collect::<Vec<_>>()
        });
        let last: std::collections::BTreeMap<u32, f32> = frames.into_iter().flatten().collect();
        last.values().filter(|hz| TASTE.part(**hz) == part).count()
    }

    #[test]
    fn a_held_bass_is_one_voice_as_long_as_it_sounds() {
        let bass = |_: usize, t: f32| if t < 3.0 { 0.4 * tone(60.0, t) } else { 0.0 };
        let numbers = listen(4.0, bass, |v| {
            v.iter()
                .filter(|v| v.sounds.is_some())
                .map(|v| v.number)
                .collect::<Vec<_>>()
        });
        assert!(numbers[20..175]
            .iter()
            .all(|n| *n == numbers[20] && n.len() == 1));
        assert!(
            numbers[220..].iter().all(Vec::is_empty),
            "it ended with its sound"
        );
    }

    #[test]
    fn a_voice_is_as_loud_as_its_sound_is_at_that_moment() {
        // Swelling and fading, twice.
        let bass = |_: usize, t: f32| 0.4 * (0.55 - 0.45 * (TAU * 0.5 * t).cos()) * tone(60.0, t);
        let loud = listen(4.0, bass, |v| v.iter().map(|v| v.loud).fold(0.0, f32::max));
        // (The loudest at 1 and 3 s, the quietest at 2 s, a tenth as strong: a quarter as loud.)
        assert!(
            loud[60] > 0.95 && loud[180] > 0.85,
            "{} {}",
            loud[60],
            loud[180]
        );
        assert!(loud[122] < 0.25 && loud[122] > 0.0, "{}", loud[122]);
    }

    #[test]
    fn each_kick_is_a_new_low_voice_and_only_that() {
        let hits = |_: usize, t: f32| kick(t % 0.5);
        assert_eq!(started(Part::Lows, 4.0, hits), 8);
        assert_eq!(started(Part::Mids, 4.0, hits), 0);
        assert_eq!(started(Part::Highs, 4.0, hits), 0);
    }

    /// Olex 2027-01-01: "lows are not firing" in full songs: a kick adds too little to a bass that holds to
    /// be twice as strong as it.
    #[test]
    fn each_kick_over_a_held_bass_opens_a_low_voice() {
        // (The bass makes room for the kick, as songs are mixed.)
        let song = |_: usize, t: f32| {
            let bass: f32 = (1..6).map(|h| tone(55.0 * h as f32, t) / h as f32).sum();
            let room = 1.0 - 0.6 * (-(t % 0.5) / 0.1).exp();
            (1.4 * (kick(t % 0.5) + 0.45 * room * bass)).tanh()
        };
        let began = |v: &[Voice]| {
            let new = v.iter().filter(|v| v.age < 0.05 && v.hz < 200.0);
            new.count() > 0
        };
        let heard = listen(6.0, song, began);
        // (From the second on: the first finds the ear empty.)
        let caught = (2..12).filter(|k| heard[k * 30..k * 30 + 6].contains(&true));
        assert!(caught.count() >= 9);
    }

    /// A bass that wobbles grows as much as a kick adds to one that holds, but slowly: it is struck once.
    #[test]
    fn a_wobbling_bass_is_no_row_of_kicks() {
        let song = |_: usize, t: f32| {
            let open = 60.0 + 400.0 * (0.5 + 0.5 * tone(3.0, t));
            let harmonic = |h: f32| tone(55.0 * h, t) / h / (1.0 + (55.0 * h / open).powi(2));
            0.5 * (1..12).map(|h| harmonic(h as f32)).sum::<f32>()
        };
        let began = |v: &[Voice]| v.iter().filter(|v| v.age < 0.02 && v.hz < 200.0).count();
        let later = &listen(6.0, song, began)[60..];
        assert_eq!(later.iter().sum::<usize>(), 0);
    }

    /// The numbers of the voices sounding within half a tone of `hz` (`wide` octaves) in each frame, heard
    /// down to `quietest` dB.
    fn held(
        (hz, wide): (f32, f32),
        quietest: f32,
        seconds: f32,
        sound: impl Fn(usize, f32) -> f32,
    ) -> Vec<Vec<u32>> {
        let taste = Taste { quietest, ..TASTE };
        let all: Vec<f32> = (0..(seconds * RATE) as usize)
            .map(|i| sound(i, i as f32 / RATE))
            .collect();
        let mut ear = Ear::new(RATE);
        let is = |v: &&Voice| v.sounds.is_some() && (v.hz / hz).log2().abs() < wide;
        let pieces = all.chunks(800);
        pieces
            .map(|c| {
                ear.hear(c, &taste);
                ear.voices().iter().filter(is).map(|v| v.number).collect()
            })
            .collect()
    }

    /// Olex 2027-01-01: "if it's punchy bass it produces one thick punch of gas".
    #[test]
    fn a_kick_that_still_rings_as_the_next_one_hits_is_one_voice_each() {
        // (So quiet a tail is heard that each does.)
        let hits = |_: usize, t: f32| kick(t % 0.5);
        let heard = held((60.0, 2.0), -28.0, 4.0, hits);
        let mut last = None;
        for (k, hit) in heard.chunks(30).enumerate() {
            // (The one before is over by the sixth frame.)
            let own = &hit[5];
            assert!(own.len() == 1 && last != Some(own[0]), "kick {k}: {hit:?}");
            assert!(hit[5..29].iter().all(|v| v == own), "kick {k}: {hit:?}");
            last = Some(own[0]);
        }
    }

    /// Olex 2027-01-01: "if it some long mid, it's lives while that mid is playing".
    #[test]
    fn notes_held_through_drums_are_one_voice_each_as_long_as_they_sound() {
        let chord = [262.0, 330.0, 392.0];
        let band = |i: usize, t: f32| {
            let snare = 0.3 * noise(i) * (-((t + 0.5) % 1.0) / 0.06).exp();
            let notes: f32 = chord.iter().map(|hz| 0.08 * tone(*hz, t)).sum();
            kick(t % 0.5) + 0.3 * tone(55.0, t) + notes + snare
        };
        for hz in chord {
            let heard = held((hz, 0.1), -24.0, 4.0, band);
            let own = heard[30].first().copied();
            let all = own.is_some_and(|own| heard[30..].iter().all(|v| v.contains(&own)));
            assert!(all, "{hz}: {heard:?}");
        }
    }

    #[test]
    fn a_kick_over_a_held_bass_is_a_voice_of_its_own_and_the_bass_goes_on() {
        let over = |_: usize, t: f32| {
            let bass = 0.25 * tone(55.0, t) * (t / 0.02).min(1.0);
            bass + if t > 1.0 { kick(t % 0.5) } else { 0.0 }
        };
        let heard = held((60.0, 2.0), -24.0, 4.0, over);
        let bass = heard[50][0];
        assert!(heard[50..].iter().all(|v| v.contains(&bass)), "{heard:?}");
        let kicks: std::collections::BTreeSet<u32> =
            heard[60..].iter().flatten().copied().collect();
        assert_eq!(kicks.len(), 1 + 6, "{heard:?}");
    }

    #[test]
    fn a_note_that_trembles_about_the_quietest_heard_is_one_voice() {
        // A loud note, then one that is heard and not heard ten times a second.
        let sound = |_: usize, t: f32| {
            let quiet = 0.05 * (1.0 + 0.4 * (TAU * 10.0 * t).sin());
            let loud = if t < 0.5 { 0.5 } else { 0.0 };
            tone(440.0, t) * if t < 1.0 { loud } else { quiet }
        };
        let heard = held((440.0, 0.1), -22.0, 3.0, sound);
        let own = heard[90].first().copied();
        let all = own.is_some_and(|own| heard[90..].iter().all(|v| *v == [own]));
        assert!(all, "{heard:?}");
    }

    #[test]
    fn a_note_over_ringing_kicks_is_not_taken_for_their_harmonic() {
        for hz in [392.0, 440.0, 523.0, 587.0] {
            let sound = |_: usize, t: f32| {
                let lead = if t > 0.1 { 0.1 * tone(hz, t) } else { 0.0 };
                0.8 * tone(50.0, t % 0.5) * (-(t % 0.5) / 0.35).exp() + lead
            };
            let heard = held((hz, 0.1), -24.0, 2.0, sound);
            let own = heard[30].first().copied();
            let all = own.is_some_and(|own| heard[30..].iter().all(|v| v.contains(&own)));
            assert!(all, "{hz}: {heard:?}");
        }
    }

    #[test]
    fn notes_a_whole_tone_apart_stay_two() {
        let two = |_: usize, t: f32| 0.1 * tone(440.0, t) + 0.15 * tone(494.0, t);
        let heard = sounding(1.5, two);
        assert_eq!(heard.len(), 2, "{heard:?}");
    }

    #[test]
    fn a_chords_notes_are_voices_of_their_own() {
        let notes = [262.0, 330.0, 392.0, 523.0];
        let heard = sounding(1.0, |_, t| notes.iter().map(|hz| 0.1 * tone(*hz, t)).sum());
        assert_eq!(heard.len(), 4, "{heard:?}");
        for (hz, note) in heard.iter().zip(notes) {
            assert!((hz / note).log2().abs() < 1.0 / FINE, "{hz} for {note}");
        }
    }

    #[test]
    fn a_notes_harmonics_are_not_voices_beside_it() {
        // A string's: each harmonic as weak as it is high.
        let string = |_: usize, t: f32| -> f32 {
            (1..10)
                .map(|h| 0.3 / h as f32 * tone(220.0 * h as f32, t))
                .sum()
        };
        let heard = sounding(0.4, string);
        assert_eq!(heard.len(), 1, "{heard:?}");
    }

    #[test]
    fn each_hat_is_a_burst_of_a_few_high_voices() {
        let hats = |i: usize, t: f32| 0.2 * noise(i) * (-(t % 0.25) / 0.03).exp();
        let n = started(Part::Highs, 4.0, hats);
        assert!((16..=40).contains(&n), "{n} for 16 hats");
    }

    /// Olex 2027-01-02: "We don't skip any highs".
    #[test]
    fn each_hat_over_a_ringing_cymbal_opens_a_high_voice() {
        let song = |i: usize, t: f32| {
            let hat = 2.4 * noise(i) * (-(t % 0.25) / 0.03).exp();
            0.1 * (hat + noise(i + 1_000_000))
        };
        let began = |v: &[Voice]| v.iter().any(|v| v.age < 0.05 && v.hz > 3000.0);
        let heard = listen(6.0, song, began);
        let caught = (4..24).filter(|k| heard[k * 15..k * 15 + 6].contains(&true));
        let caught = caught.count();
        assert!(caught >= 19, "{caught}");
    }

    #[test]
    fn a_whole_band_is_heard_part_by_part() {
        let chord = |t: f32| -> f32 {
            [262.0, 330.0, 392.0]
                .iter()
                .map(|hz| 0.08 * tone(*hz, t))
                .sum()
        };
        let band = |i: usize, t: f32| {
            let hat = 0.15 * noise(i) * (-(t % 0.25) / 0.03).exp();
            kick(t % 0.5) + 0.3 * tone(55.0, t) + chord(t) + hat
        };
        let lows = started(Part::Lows, 4.0, band);
        assert!((8..=10).contains(&lows), "{lows} for 8 kicks over a bass");
        let highs = started(Part::Highs, 4.0, band);
        assert!((16..=45).contains(&highs), "{highs} for 16 hats");
        let mids = started(Part::Mids, 4.0, band);
        assert!((3..=24).contains(&mids), "{mids}");
    }

    #[test]
    fn the_songs_volume_does_not_matter_but_hiss_is_silence() {
        let at = |volume: f32| {
            listen(
                2.0,
                |_, t| volume * kick(t % 0.5),
                |v| v.iter().map(|v| v.loud).fold(0.0, f32::max),
            )
        };
        for (a, b) in at(1.0).iter().zip(at(0.1)) {
            assert!((a - b).abs() < 0.02, "{a} {b}");
        }
        assert!(listen(2.0, |i, _| 1e-4 * noise(i), <[Voice]>::len)
            .iter()
            .all(|n| *n == 0));
    }

    /// The beats after each frame of `sound`.
    fn beats(seconds: f32, sound: impl Fn(usize, f32) -> f32) -> Vec<Beats> {
        let all: Vec<f32> = (0..(seconds * RATE) as usize)
            .map(|i| sound(i, i as f32 / RATE))
            .collect();
        let mut ear = Ear::new(RATE);
        let pieces = all.chunks(800);
        pieces
            .map(|c| {
                ear.hear(c, &TASTE);
                ear.beats()
            })
            .collect()
    }

    #[test]
    fn a_kick_beats_in_the_lows_and_the_whole_and_dies_down() {
        let b = beats(2.0, |_, t| kick(t % 1.0));
        let most = |k: usize| b[60..70].iter().map(|b| b[k]).fold(0.0, f32::max);
        assert!(most(0) > 0.9 && most(1) > 0.9, "{} {}", most(0), most(1));
        assert!(b[115][0] < 0.1 && b[115][1] < 0.1, "{:?}", b[115]);
        assert!(b.iter().flatten().all(|b| (0.0..=1.0).contains(b)));
    }

    #[test]
    fn a_hat_beats_in_the_highs_and_not_in_the_lows() {
        let b = beats(2.0, |i, t| {
            // (A hat has no lows: each sample less the one before.)
            let hiss = noise(i) - noise(i.saturating_sub(1));
            0.2 * hiss * (-(t % 0.5) / 0.03).exp() + 0.3 * tone(440.0, t)
        });
        let most = |k: usize| b[60..].iter().map(|b| b[k]).fold(0.0, f32::max);
        assert!(most(3) > 0.9 && most(1) < 0.5, "{} {}", most(3), most(1));
    }

    #[test]
    fn a_held_sound_moves_it_some_and_a_hit_fully() {
        let b = beats(4.0, |_, t| 0.4 * tone(60.0, t));
        let (held, hit) = (b[235][1], b[..30].iter().map(|b| b[1]).fold(0.0, f32::max));
        assert!(hit > 0.95 && (0.5..0.7).contains(&held), "{hit} {held}");
    }

    #[test]
    fn a_song_that_stops_coming_dies_away() {
        let mut ear = Ear::new(RATE);
        let bass: Vec<f32> = (0..RATE as usize)
            .map(|i| 0.4 * tone(60.0, i as f32 / RATE))
            .collect();
        ear.hear(&bass, &TASTE);
        ear.keep(0.0, &TASTE);
        ear.keep(0.1, &TASTE);
        assert_eq!(
            ear.voices().len(),
            1,
            "a gap between two pieces is no silence"
        );
        for k in 2..20 {
            ear.keep(0.1 * f64::from(k), &TASTE);
        }
        assert!(ear.voices().is_empty());
        assert!(ear.beats().iter().all(|b| *b < 0.05), "{:?}", ear.beats());
    }
}
