//! Jets bursting from the rim of the solid in a gas (Olex 2026-12-27: "each effect should be
//! controlled separately ... dont overlap parameters and tangle them"). Each one is a jet of its own,
//! with its place, strength, gas, width, life, lean and sway, and each of these has a randomness of
//! its own. [`Control`] says what they are to be, from the settings ([`settings::JETS`]), and
//! [`Jets::rim`] what leaves the rim now, all the way round: the solver blows it into the gas
//! (`gpu::Fluid::rim`).
//!
//! Music blows jets of its own ([`Music`]): one for each note and hit an [`super::music::Ear`] hears.
//!
//! As many jets as asked blow at once. Each has a turn (`slot`) and lives one life after another;
//! a life draws its own dice, so the next one starts elsewhere and is of another strength. Nothing
//! is drawn from the clock: the same settings and moment give the same jets.

use super::music::{Part, Taste, Voice, HIGHEST, LOWEST};
use super::settings::{S, SETTINGS};
use std::f32::consts::TAU;

/// How many places round the rim [`Jets::rim`] works out.
const SAMPLES: usize = 1024;
/// The Strength and Gas at which a jet blows and carries 1, %.
const FULL: f32 = 50.0;
/// The longest the jets' clocks move on at once, s: as the gas's longest step.
const LONGEST: f64 = 0.05;
/// No strand is narrower than this, degrees: about four samples.
const STRAND_LEAST: f32 = 1.5;
/// The furthest a jet leans from straight out, degrees.
const LEAN_MOST: f32 = 80.0;
/// How much of a life's length and of a jet's width the dice may take or add at 100 %: never all.
const DICE_MOST: f32 = 0.9;
/// The most a chance strength or gas gets, times the mean ([`uneven`]).
const UNEVEN_MOST: f32 = 4.0;
/// How far from its turn chance moves a jet's start at 100 %, lives to each side: so far that turns no
/// longer show, and jets start as rain falls, some moments several and some none.
const START_FAR: f32 = 6.0;
/// The share of [`START_FAR`] a little chance uses: half a life to each side at most, its own turn.
const START_NEAR: f32 = 0.5;
/// The jet Thinner is faster leaves as it is, degrees.
const FASTER_FROM: f32 = 24.0;
/// The dice of the music's jets, beside those of the others' slots.
const MUSIC_SLOT: usize = 1 << 12;

/// What the jets are to be. Shares and randomness are 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    /// Jets blowing at once.
    pub count: usize,
    pub strength: f32,
    pub gas: f32,
    /// Degrees of the rim.
    pub width: f32,
    /// How many strands each comes out in.
    pub strands: f32,
    /// Gas that seeps from the whole rim.
    pub haze: f32,
    /// How long one lives, s; none: for ever.
    pub life: Option<f32>,
    /// How much of its life it takes to swell and to die away.
    pub rise: f32,
    pub fall: f32,
    /// How many times round the rim one starts after its neighbour (below 0: anticlockwise).
    pub waves: f32,
    /// Turns a second round the rim, clockwise.
    pub travel: f32,
    /// From straight out, degrees clockwise.
    pub lean: f32,
    /// How far it swings to each side, degrees, how long a whole swing takes, s, and how far behind
    /// its neighbour each one is, degrees of a swing.
    pub sway: f32,
    pub sway_time: f32,
    pub sway_behind: f32,
    pub random: Random,
    /// Another number, other dice.
    pub seed: u32,
    /// The music's jets, if any: they lean, sway, travel and come in strands as the others do.
    pub music: Option<Music>,
}

/// What the jets of the music are to be: each sound's is as wide as its pitch is low, as strong as the
/// sound is loud, and the thinner the faster (Olex 2026-12-31: "the thinner the stream the faster it
/// goes with same pressure").
#[derive(Clone, Copy, Debug)]
pub struct Music {
    pub strength: f32,
    pub gas: f32,
    /// How much faster a thinner jet is: its speed goes as 1 / width to this power.
    pub faster: f32,
    /// The lows', mids' and highs' jets: how strong, and how wide (degrees of the rim).
    pub parts: [(f32, f32); 3],
    pub taste: Taste,
}

impl Music {
    /// The music's jets as settings `v` have them; none: no music is listened to.
    pub fn of(v: &[f32]) -> Option<Music> {
        let g = |s: S| v[s as usize];
        let part = |strength: S, width: S| {
            let least = SETTINGS[width as usize].min;
            (g(strength) / 100.0, g(width).max(least))
        };
        let lows_to = g(S::MUSIC_LOWS_TO).max(1.5 * LOWEST);
        (g(S::MUSIC_POWER) > 0.0).then(|| Music {
            strength: g(S::MUSIC_POWER) / FULL,
            gas: g(S::MUSIC_GAS) / FULL,
            faster: g(S::MUSIC_FASTER) / 100.0,
            parts: [
                part(S::MUSIC_LOWS, S::MUSIC_LOWS_WIDTH),
                part(S::MUSIC_MIDS, S::MUSIC_MIDS_WIDTH),
                part(S::MUSIC_HIGHS, S::MUSIC_HIGHS_WIDTH),
            ],
            taste: Taste {
                lows_to,
                highs_from: g(S::MUSIC_HIGHS_FROM).clamp(1.5 * lows_to, HIGHEST / 1.5),
                quietest: g(S::MUSIC_QUIETEST),
                fall: g(S::MUSIC_FALL),
            },
        })
    }

    /// How wide the jet of a sound at `hz` is, degrees: the lows', mids' and highs' widths at the
    /// middle of each, and what lies between them in between.
    fn width(&self, hz: f32) -> f32 {
        let middle = |a: f32, b: f32| 0.5 * (a.ln() + b.ln());
        let (lows_to, highs_from) = (self.taste.lows_to, self.taste.highs_from);
        let at = [
            middle(LOWEST, lows_to),
            middle(lows_to, highs_from),
            middle(highs_from, HIGHEST),
        ];
        let widths = self.parts.map(|(_, width)| width.ln());
        let k = usize::from(hz.ln() > at[1]);
        let on = ((hz.ln() - at[k]) / (at[k + 1] - at[k])).clamp(0.0, 1.0);
        (widths[k] + (widths[k + 1] - widths[k]) * on).exp()
    }

    /// How strong the jets of `part` are.
    fn share(&self, part: Part) -> f32 {
        self.parts[part as usize].0
    }
}

/// How much of each is left to chance, 0..1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Random {
    pub place: f32,
    pub start: f32,
    pub life: f32,
    pub strength: f32,
    pub gas: f32,
    pub width: f32,
    /// Degrees to each side.
    pub lean: f32,
    pub sway: f32,
}

impl Control {
    /// The jets as settings `v` ([`SETTINGS`]' order) have them; none: no jets.
    pub fn of(v: &[f32]) -> Option<Control> {
        let g = |s: S| v[s as usize];
        let share = |s: S| g(s) / 100.0;
        let count = g(S::JETS).round() as usize;
        let music = Music::of(v);
        (count > 0 || music.is_some()).then(|| Control {
            count,
            strength: g(S::JET_POWER) / FULL,
            gas: g(S::JET_GAS) / FULL,
            width: g(S::JET_WIDTH).max(SETTINGS[S::JET_WIDTH as usize].min),
            strands: g(S::JET_STRANDS),
            haze: share(S::JET_HAZE),
            life: life(v),
            rise: share(S::JET_RISE),
            fall: share(S::JET_FALL),
            waves: g(S::JET_WAVES).round(),
            travel: g(S::JET_TRAVEL) / 60.0,
            lean: g(S::JET_LEAN),
            sway: g(S::JET_SWAY),
            sway_time: g(S::JET_SWAY_TIME).max(SETTINGS[S::JET_SWAY_TIME as usize].min),
            sway_behind: g(S::JET_SWAY_OFFSET),
            random: Random {
                place: share(S::JET_RANDOM_PLACE),
                start: share(S::JET_RANDOM_START),
                life: share(S::JET_RANDOM_LIFE),
                strength: share(S::JET_RANDOM_POWER),
                gas: share(S::JET_RANDOM_GAS),
                width: share(S::JET_RANDOM_WIDTH),
                lean: g(S::JET_RANDOM_LEAN),
                sway: share(S::JET_RANDOM_SWAY),
            },
            seed: g(S::JET_DICE) as u32,
            music,
        })
    }
}

/// How long a jet lives as settings `v` have it, s; none: for ever (Life at its last stop).
fn life(v: &[f32]) -> Option<f32> {
    let (life, s) = (v[S::JET_LIFE as usize], &SETTINGS[S::JET_LIFE as usize]);
    (life < s.max).then_some(life.max(s.min))
}

/// Whether the jets' setting `s` does anything with settings `v`: what only the jets of no music, or
/// only the music's, have does not without them, none does with no jets at all, what is
/// about living and dying does not while they live for ever, nor what is about swinging while they
/// don't swing.
pub fn acts(s: S, v: &[f32]) -> bool {
    let own = v[S::JETS as usize] >= 0.5;
    let music = Music::of(v).is_some();
    match s {
        S::JETS | S::MUSIC_POWER => true,
        S::MUSIC_GAS
        | S::MUSIC_FASTER
        | S::MUSIC_FALL
        | S::MUSIC_LOWS
        | S::MUSIC_LOWS_WIDTH
        | S::MUSIC_MIDS
        | S::MUSIC_MIDS_WIDTH
        | S::MUSIC_HIGHS
        | S::MUSIC_HIGHS_WIDTH
        | S::MUSIC_LOWS_TO
        | S::MUSIC_HIGHS_FROM
        | S::MUSIC_QUIETEST => music,
        S::JET_SWAY_TIME if own || music => v[S::JET_SWAY as usize] > 0.0,
        S::JET_STRANDS
        | S::JET_HAZE
        | S::JET_TRAVEL
        | S::JET_LEAN
        | S::JET_SWAY
        | S::JET_RANDOM_LEAN
        | S::JET_DICE
            if own || music =>
        {
            true
        }
        _ if !own => false,
        S::JET_RISE | S::JET_FALL | S::JET_WAVES | S::JET_RANDOM_START | S::JET_RANDOM_LIFE => {
            life(v).is_some()
        }
        S::JET_SWAY_OFFSET | S::JET_RANDOM_SWAY => v[S::JET_SWAY as usize] > 0.0,
        _ => true,
    }
}

/// What leaves the rim at one place: gas, the push on it straight out and clockwise, and nothing.
pub type Rim = [f32; 4];

/// One jet as it is now.
#[derive(Clone, Copy, Debug)]
struct Jet {
    /// Turns round the rim, 0..1.
    at: f32,
    strength: f32,
    gas: f32,
    width: f32,
    lean: f32,
}

/// The jets' clocks. Each runs at its own setting's speed, so changing one never makes the jets jump.
#[derive(Clone, Copy, Debug, Default)]
pub struct Jets {
    /// Lives, swings and turns round the rim gone by.
    lives: f64,
    swings: f64,
    turns: f64,
    /// When they were last moved on, s.
    last: Option<f64>,
}

/// What each throw of the dice decides.
#[derive(Clone, Copy)]
pub(super) enum Die {
    Place,
    Start,
    Life,
    Strength,
    Gas,
    Width,
    Lean,
    Sway,
    #[cfg(feature = "gpu")]
    Zone,
}

/// A number from -1 to 1 of jet `slot`'s life `k`.
pub(super) fn dice(seed: u32, slot: usize, k: i64, die: Die) -> f32 {
    // (SplitMix64's finish: every bit of the four numbers counts.)
    let mut v = (u64::from(seed) << 40) ^ ((slot as u64) << 24) ^ ((die as u64) << 56);
    v = v.wrapping_add((k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^= v >> 31;
    (v >> 40) as f32 / (1u32 << 23) as f32 - 1.0
}

/// How many times the mean one of many bursts is, by chance `d` (-1 to 1, any as likely) as far as
/// `random` lets it (0: all alike, 1). Bursts in nature aren't even: most are small and a few are
/// many times as big (an exponential's share at `random` 1), with the same mean.
fn uneven(random: f32, d: f32) -> f32 {
    let chance = -(0.5 * (1.0 - d)).max(f32::MIN_POSITIVE).ln();
    (1.0 + random * (chance - 1.0)).min(UNEVEN_MOST)
}

/// How far a jet's start may be from its turn, lives to each side, as `random` (0..1) lets it.
fn start_reach(random: f32) -> f32 {
    START_NEAR * random + (START_FAR - START_NEAR) * random.powi(4)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Jets {
    /// Moves the clocks on to time `t`, s.
    pub fn advance(&mut self, c: &Control, t: f64) {
        let dt = (t - self.last.unwrap_or(t)).clamp(0.0, LONGEST);
        self.last = Some(t);
        if let Some(life) = c.life {
            self.lives += dt / f64::from(life);
        }
        self.swings = (self.swings + dt / f64::from(c.sway_time)).fract();
        self.turns = (self.turns + dt * f64::from(c.travel)).rem_euclid(1.0);
    }

    fn jets(&self, c: &Control) -> Vec<Jet> {
        let mut jets = Vec::with_capacity(c.count * 2);
        let reach = start_reach(c.random.start);
        // The lives that may be blowing now: as far as a start may move, and half the longest life (1.9).
        let far = (reach + 0.95).ceil() as i64 + 1;
        for slot in 0..c.count {
            let turn = slot as f32 / c.count as f32;
            let Some(_) = c.life else {
                jets.push(self.jet(c, slot, 0, 1.0));
                continue;
            };
            let behind = f64::from(c.waves * turn);
            let near = (self.lives - behind).floor() as i64;
            for k in near - far..=near + far {
                let length = 1.0 + DICE_MOST * c.random.life * dice(c.seed, slot, k, Die::Life);
                let late = reach * dice(c.seed, slot, k, Die::Start);
                // (A longer life starts earlier and ends later, so as many blow at once.)
                let start = k as f64 + behind + f64::from(late + 0.5 * (1.0 - length));
                let age = (self.lives - start) as f32 / length;
                if (0.0..1.0).contains(&age) {
                    let swell = if c.rise > 0.0 {
                        smooth(age / c.rise)
                    } else {
                        1.0
                    };
                    let die = if c.fall > 0.0 {
                        smooth((1.0 - age) / c.fall)
                    } else {
                        1.0
                    };
                    jets.push(self.jet(c, slot, k, swell * die));
                }
            }
        }
        jets
    }

    /// Jet `slot` in its life `k`, `alive` of its full self.
    fn jet(&self, c: &Control, slot: usize, k: i64, alive: f32) -> Jet {
        let d = |die| dice(c.seed, slot, k, die);
        let n = c.count as f32;
        // (Squared: a little chance moves a jet within its own stretch of the rim, all of it anywhere.)
        let place = slot as f32 / n + 0.5 * c.random.place * c.random.place * d(Die::Place);
        // Whole swings round the rim, so the last jet follows on to the first.
        let behind = (c.sway_behind / 360.0 * n).round() * slot as f32 / n;
        let swing = self.swings as f32 - behind + 0.5 * c.random.sway * d(Die::Sway);
        let lean = c.lean + c.random.lean * d(Die::Lean) + c.sway * (TAU * swing).sin();
        Jet {
            at: (place + self.turns as f32).rem_euclid(1.0),
            strength: alive * c.strength * uneven(c.random.strength, d(Die::Strength)),
            gas: alive * c.gas * uneven(c.random.gas, d(Die::Gas)),
            width: c.width * (1.0 + DICE_MOST * c.random.width * d(Die::Width)),
            lean: lean.clamp(-LEAN_MOST, LEAN_MOST),
        }
    }

    /// The jet of the music's sound `v`.
    fn of_sound(&self, c: &Control, m: &Music, v: &Voice) -> Jet {
        let k = i64::from(v.number);
        let d = |die| dice(c.seed, MUSIC_SLOT, k, die);
        let place = 0.5 * d(Die::Place);
        let swing = self.swings as f32 + 0.5 * d(Die::Sway);
        let lean = c.lean + c.random.lean * d(Die::Lean) + c.sway * (TAU * swing).sin();
        let width = m.width(v.hz);
        let faster = (FASTER_FROM / width).powf(m.faster);
        let loud = v.loud * m.share(m.taste.part(v.hz));
        Jet {
            at: (place + self.turns as f32).rem_euclid(1.0),
            // (A push gives a jet a speed that goes as its square root; and what leaves faster must be
            // more to leave as dense.)
            strength: loud * m.strength * faster * faster,
            gas: loud * m.gas * faster,
            width,
            lean: lean.clamp(-LEAN_MOST, LEAN_MOST),
        }
    }

    /// What leaves the rim now, with the music's `voices` sounding: [`SAMPLES`] places clockwise round
    /// it, from the left.
    pub fn rim(&self, c: &Control, voices: &[Voice]) -> Vec<Rim> {
        let mut rim = vec![[c.haze, 0.0, 0.0, 0.0]; SAMPLES];
        let music = c.music.iter();
        let sounds = music.flat_map(|m| voices.iter().map(move |v| self.of_sound(c, m, v)));
        for jet in self.jets(c).into_iter().chain(sounds) {
            let (along, out) = jet.lean.to_radians().sin_cos();
            // The width is where it blows half as hard as in its middle.
            let reach = jet.width / 360.0 * SAMPLES as f32;
            let strands = c.strands.min(jet.width / STRAND_LEAST).round().max(1.0);
            let middle = jet.at * SAMPLES as f32;
            for i in (middle - reach).ceil() as i64..=(middle + reach).floor() as i64 {
                let x = (i as f32 - middle) / reach;
                let hump = (0.25 * TAU * x).cos().powi(2);
                // (An odd number has a strand in the middle, an even one a gap.)
                let shift = if strands % 2.0 == 0.0 { 0.25 } else { 0.0 };
                let strand = if strands > 1.0 {
                    (0.5 * TAU * (0.5 * x * strands + shift)).cos().powi(2)
                } else {
                    1.0
                };
                let to = &mut rim[i.rem_euclid(SAMPLES as i64) as usize];
                to[0] += hump * strand * jet.gas;
                to[1] += hump * strand * jet.strength * out;
                to[2] += hump * strand * jet.strength * along;
            }
        }
        rim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: Control = Control {
        count: 12,
        strength: 1.0,
        gas: 1.0,
        width: 8.0,
        strands: 1.0,
        haze: 0.0,
        life: Some(2.0),
        rise: 0.3,
        fall: 0.3,
        waves: 0.0,
        travel: 0.0,
        lean: 0.0,
        sway: 0.0,
        sway_time: 2.0,
        sway_behind: 0.0,
        random: Random {
            place: 0.0,
            start: 0.0,
            life: 0.0,
            strength: 0.0,
            gas: 0.0,
            width: 0.0,
            lean: 0.0,
            sway: 0.0,
        },
        seed: 1,
        music: None,
    };

    fn at(c: &Control, seconds: f32) -> Jets {
        let mut jets = Jets::default();
        for frame in 0..=(seconds * 60.0) as usize {
            jets.advance(c, frame as f64 / 60.0);
        }
        jets
    }

    fn spread(v: impl Iterator<Item = f32>) -> f32 {
        let v: Vec<f32> = v.collect();
        let most = v.iter().copied().fold(f32::MIN, f32::max);
        most - v.iter().copied().fold(f32::MAX, f32::min)
    }

    #[test]
    fn without_chance_all_jets_are_alike_and_evenly_spaced() {
        let jets = at(&EVEN, 1.0).jets(&EVEN);
        assert_eq!(jets.len(), 12);
        for (k, j) in jets.iter().enumerate() {
            assert!((j.at - k as f32 / 12.0).abs() < 1e-5);
            assert_eq!((j.strength, j.width, j.lean), (1.0, 8.0, 0.0));
        }
    }

    /// Each randomness changes its own thing and leaves the others as they were.
    #[test]
    fn each_randomness_changes_only_its_own() {
        let measure = |random: Random| {
            let c = Control {
                random,
                sway: 10.0,
                ..EVEN
            };
            let jets = at(&c, 1.1).jets(&c);
            let step = |j: &[Jet]| j[1].at - j[0].at;
            [
                spread(jets.windows(2).map(step)),
                spread(jets.iter().map(|j| j.strength)),
                spread(jets.iter().map(|j| j.gas)),
                spread(jets.iter().map(|j| j.width)),
                spread(jets.iter().map(|j| j.lean)),
            ]
            .map(|v| v > 1e-3)
        };
        let none = Random::default();
        let cases = [
            (none, [false; 5]),
            (
                Random { place: 0.5, ..none },
                [true, false, false, false, false],
            ),
            (
                Random {
                    strength: 0.5,
                    ..none
                },
                [false, true, false, false, false],
            ),
            (
                Random { gas: 0.5, ..none },
                [false, false, true, false, false],
            ),
            (
                Random { width: 0.5, ..none },
                [false, false, false, true, false],
            ),
            (
                Random { lean: 9.0, ..none },
                [false, false, false, false, true],
            ),
            (
                Random { sway: 1.0, ..none },
                [false, false, false, false, true],
            ),
        ];
        for (random, changed) in cases {
            assert_eq!(measure(random), changed, "{random:?}");
        }
    }

    #[test]
    fn a_new_life_starts_anywhere_on_the_rim() {
        let random = Random {
            place: 1.0,
            ..Random::default()
        };
        let c = Control { random, ..EVEN };
        let mut quarters = [0; 4];
        for life in 0..50 {
            for j in at(&c, 2.0 * life as f32 + 1.0).jets(&c) {
                quarters[(j.at * 4.0) as usize] += 1;
            }
        }
        // 600 jets, 150 a quarter: chance strays by about 11.
        assert!(
            quarters.iter().all(|q| (105..195).contains(q)),
            "{quarters:?}"
        );
    }

    /// However random their starts and lives, as many blow at once on average as asked.
    #[test]
    fn chance_leaves_the_number_of_jets() {
        let random = Random {
            start: 1.0,
            life: 1.0,
            ..Random::default()
        };
        let c = Control { random, ..EVEN };
        let mut jets = Jets::default();
        let mut sum = 0;
        for step in 0..2000 {
            jets.advance(&c, 0.05 * step as f64);
            sum += jets.jets(&c).len();
        }
        let mean = sum as f32 / 2000.0;
        assert!((mean - 12.0).abs() < 0.6, "{mean}");
    }

    /// At any moment means at times many and at times few, as rain falls: for starts that know nothing
    /// of each other, the count strays from its mean by the mean's square root (Poisson).
    #[test]
    fn random_starts_come_in_clusters_and_lulls() {
        let strays = |start: f32| {
            let c = Control {
                random: Random {
                    start,
                    ..Random::default()
                },
                ..EVEN
            };
            let mut jets = Jets::default();
            let counts: Vec<f32> = (0..8000)
                .map(|step| {
                    jets.advance(&c, 0.0437 * step as f64);
                    jets.jets(&c).len() as f32
                })
                .collect();
            let mean = counts.iter().sum::<f32>() / counts.len() as f32;
            (counts.iter().map(|n| (n - mean).powi(2)).sum::<f32>() / counts.len() as f32).sqrt()
        };
        let chance = 12f32.sqrt();
        assert!(strays(0.0) < 0.1, "{}", strays(0.0));
        assert!(
            (strays(1.0) - chance).abs() < 0.15 * chance,
            "{}",
            strays(1.0)
        );
    }

    /// Most bursts are small and a few are big, and the mean stays as set.
    #[test]
    fn random_strengths_are_mostly_small_with_a_few_big() {
        let n = 10_000;
        let all: Vec<f32> = (0..n)
            .map(|k| uneven(1.0, dice(1, 0, k, Die::Strength)))
            .collect();
        let share =
            |most: fn(f32) -> bool| all.iter().filter(|v| most(**v)).count() as f32 / n as f32;
        let mean = all.iter().sum::<f32>() / n as f32;
        assert!((mean - 1.0).abs() < 0.05, "{mean}");
        assert!(share(|v| v < 1.0) > 0.58);
        assert!((0.03..0.08).contains(&share(|v| v > 3.0)));
        assert!(all.iter().all(|v| (0.0..=UNEVEN_MOST).contains(v)));
        assert_eq!(uneven(0.0, 0.9), 1.0);
    }

    #[test]
    fn a_wave_runs_clockwise_and_the_other_way_below_nought() {
        let strongest = |waves: f32, t: f32| {
            let c = Control {
                waves,
                rise: 0.5,
                fall: 0.5,
                ..EVEN
            };
            let jets = at(&c, t).jets(&c);
            let best = jets.iter().max_by(|a, b| a.strength.total_cmp(&b.strength));
            best.expect("jets").at
        };
        let on = |waves| (strongest(waves, 9.5) - strongest(waves, 9.0)).rem_euclid(1.0);
        // A life of 2 s: a quarter of the way round in half a second.
        assert!((on(1.0) - 0.25).abs() < 0.05, "{}", on(1.0));
        assert!((on(-1.0) - 0.75).abs() < 0.05, "{}", on(-1.0));
    }

    #[test]
    fn a_jet_that_lives_for_ever_never_dims() {
        let c = Control { life: None, ..EVEN };
        for t in [0.0, 0.7, 5.0] {
            assert!(at(&c, t).jets(&c).iter().all(|j| j.strength == 1.0));
        }
    }

    #[test]
    fn the_settings_ask_for_no_jets_until_there_are_some() {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        assert!(Control::of(&v).is_none());
        assert!(!acts(S::JET_POWER, &v) && acts(S::JETS, &v));
        v[S::JETS as usize] = 5.0;
        let c = Control::of(&v).expect("jets");
        assert_eq!((c.count, c.strength, c.life), (5, 1.0, Some(2.0)));
        assert!(acts(S::JET_POWER, &v) && acts(S::JET_RISE, &v) && acts(S::JET_SWAY_TIME, &v));
        v[S::JET_LIFE as usize] = 20.0;
        v[S::JET_SWAY as usize] = 0.0;
        assert_eq!(Control::of(&v).expect("jets").life, None);
        assert!(!acts(S::JET_RISE, &v) && !acts(S::JET_SWAY_TIME, &v));
    }

    #[test]
    fn a_lean_turns_the_push_and_keeps_its_strength() {
        let still = Control { life: None, ..EVEN };
        let leaning = Control {
            lean: 30.0,
            ..still
        };
        let push = |c: &Control| {
            let rim = Jets::default().rim(c, &[]);
            rim.iter().map(|r| r[1].hypot(r[2])).sum::<f32>()
        };
        assert!((push(&still) - push(&leaning)).abs() < 1e-2 * push(&still));
        assert!(Jets::default().rim(&leaning, &[])[0][2] > 0.0);
    }

    fn music(faster: f32) -> Music {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        assert!(Music::of(&v).is_none(), "no music until it is asked for");
        v[S::MUSIC_POWER as usize] = FULL;
        v[S::MUSIC_FASTER as usize] = 100.0 * faster;
        Music::of(&v).expect("music")
    }

    fn sound(number: u32, hz: f32, loud: f32) -> Voice {
        Voice::sounding(number, hz, loud)
    }

    /// Olex 2026-12-31: the lows' jets thick, the mids' thinner, the highs' thinnest and fastest.
    #[test]
    fn a_higher_sound_blows_a_thinner_and_faster_jet() {
        let m = music(0.5);
        let c = Control {
            music: Some(m),
            ..EVEN
        };
        let jets =
            [50.0, 700.0, 8000.0].map(|hz| Jets::default().of_sound(&c, &m, &sound(0, hz, 1.0)));
        for pair in jets.windows(2) {
            assert!(pair[0].width > 2.0 * pair[1].width, "{pair:?}");
            assert!(pair[0].strength < pair[1].strength, "{pair:?}");
            // The same thrust: a push over a width.
            let thrust = |j: &Jet| j.strength * j.width;
            assert!((thrust(&pair[0]) / thrust(&pair[1]) - 1.0).abs() < 1e-3);
        }
        let even = music(0.0);
        let as_fast = |hz| {
            Jets::default()
                .of_sound(&c, &even, &sound(0, hz, 1.0))
                .strength
        };
        assert_eq!(as_fast(50.0), as_fast(8000.0));
    }

    #[test]
    fn a_sounds_jet_is_as_strong_as_it_is_loud_and_stays_where_it_opened() {
        let m = music(0.5);
        let c = Control {
            music: Some(m),
            ..EVEN
        };
        let jet = |loud| Jets::default().of_sound(&c, &m, &sound(3, 60.0, loud));
        assert!((jet(1.0).strength / jet(0.25).strength - 4.0).abs() < 1e-3);
        assert_eq!(jet(1.0).at, jet(0.25).at);
    }

    #[test]
    fn the_musics_jets_open_all_round_the_rim() {
        let m = music(0.5);
        let c = Control {
            music: Some(m),
            ..EVEN
        };
        let mut quarters = [0; 4];
        for k in 0..400 {
            quarters[(Jets::default().of_sound(&c, &m, &sound(k, 60.0, 1.0)).at * 4.0) as usize] +=
                1;
        }
        assert!(
            quarters.iter().all(|q| (75..125).contains(q)),
            "{quarters:?}"
        );
    }

    #[test]
    fn music_blows_with_no_other_jets_and_only_its_settings_act() {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        assert!(!acts(S::MUSIC_LOWS, &v) && acts(S::MUSIC_POWER, &v));
        v[S::MUSIC_POWER as usize] = 50.0;
        let c = Control::of(&v).expect("music alone");
        assert!(acts(S::MUSIC_LOWS, &v) && acts(S::JET_LEAN, &v) && !acts(S::JET_POWER, &v));
        let blows = |voices: &[Voice]| Jets::default().rim(&c, voices).iter().any(|r| r[1] > 0.0);
        assert!(!blows(&[]) && blows(&[sound(0, 60.0, 1.0)]));
    }
}
