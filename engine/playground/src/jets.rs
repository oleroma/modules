//! Jets bursting from a round body's rim. Each one is a jet of its own, with its place, strength,
//! gas, width, life, lean and sway, and each of these has a randomness of its own. [`Control`] says
//! what they are to be, and [`Jets::rim`] what leaves the rim now, all the way round.
//!
//! As many jets as asked blow at once. Each has a turn (`slot`) and lives one life after another;
//! a life draws its own dice, so the next one starts elsewhere and is of another strength. Nothing
//! is drawn from the clock: the same settings and moment give the same jets.

use std::f32::consts::TAU;

/// How many places round the rim [`Jets::rim`] works out.
pub const SAMPLES: usize = 1024;
/// No strand is narrower than this, degrees: about four samples.
const STRAND_LEAST: f32 = 1.5;
/// The furthest a jet leans from straight out, degrees.
const LEAN_MOST: f32 = 80.0;
/// How much of a life's length and of a jet's width the dice may take or add at 100 %: never all.
const DICE_MOST: f32 = 0.9;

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

/// What leaves the rim at one place: gas, and the push on it straight out and clockwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rim {
    pub gas: f32,
    pub out: f32,
    pub along: f32,
}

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
}

/// What each throw of the dice decides.
#[derive(Clone, Copy)]
enum Die {
    Place,
    Start,
    Life,
    Strength,
    Gas,
    Width,
    Lean,
    Sway,
}

/// A number from -1 to 1 of jet `slot`'s life `k`.
fn dice(seed: u32, slot: usize, k: i64, die: Die) -> f32 {
    // (SplitMix64's finish: every bit of the four numbers counts.)
    let mut v = (u64::from(seed) << 40) ^ ((slot as u64) << 24) ^ ((die as u64) << 56);
    v = v.wrapping_add((k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^= v >> 31;
    (v >> 40) as f32 / (1u32 << 23) as f32 - 1.0
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Jets {
    pub fn advance(&mut self, c: &Control, dt: f32) {
        let dt = f64::from(dt);
        if let Some(life) = c.life {
            self.lives += dt / f64::from(life);
        }
        self.swings = (self.swings + dt / f64::from(c.sway_time)).fract();
        self.turns = (self.turns + dt * f64::from(c.travel)).rem_euclid(1.0);
    }

    fn jets(&self, c: &Control) -> Vec<Jet> {
        let mut jets = Vec::with_capacity(c.count * 2);
        for slot in 0..c.count {
            let turn = slot as f32 / c.count as f32;
            let Some(_) = c.life else {
                jets.push(self.jet(c, slot, 0, 1.0));
                continue;
            };
            let behind = f64::from(c.waves * turn);
            let near = (self.lives - behind).floor() as i64;
            for k in near - 2..=near + 2 {
                let length = 1.0 + DICE_MOST * c.random.life * dice(c.seed, slot, k, Die::Life);
                let late = 0.5 * c.random.start * dice(c.seed, slot, k, Die::Start);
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
            strength: alive * c.strength * (1.0 + c.random.strength * d(Die::Strength)),
            gas: alive * c.gas * (1.0 + c.random.gas * d(Die::Gas)),
            width: c.width * (1.0 + DICE_MOST * c.random.width * d(Die::Width)),
            lean: lean.clamp(-LEAN_MOST, LEAN_MOST),
        }
    }

    /// What leaves the rim now: [`SAMPLES`] places clockwise round it, from the left.
    pub fn rim(&self, c: &Control) -> Vec<Rim> {
        let still = Rim {
            gas: c.haze,
            ..Rim::default()
        };
        let mut rim = vec![still; SAMPLES];
        for jet in self.jets(c) {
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
                to.gas += hump * strand * jet.gas;
                to.out += hump * strand * jet.strength * out;
                to.along += hump * strand * jet.strength * along;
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
    };

    fn at(c: &Control, seconds: f32) -> Jets {
        let mut jets = Jets::default();
        for _ in 0..(seconds * 60.0) as usize {
            jets.advance(c, 1.0 / 60.0);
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
        for _ in 0..2000 {
            jets.advance(&c, 0.05);
            sum += jets.jets(&c).len();
        }
        let mean = sum as f32 / 2000.0;
        assert!((mean - 12.0).abs() < 0.6, "{mean}");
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
    fn a_lean_turns_the_push_and_keeps_its_strength() {
        let still = Control { life: None, ..EVEN };
        let leaning = Control {
            lean: 30.0,
            ..still
        };
        let push = |c: &Control| {
            let rim = Jets::default().rim(c);
            rim.iter().map(|r| r.out.hypot(r.along)).sum::<f32>()
        };
        assert!((push(&still) - push(&leaning)).abs() < 1e-2 * push(&still));
        assert!(Jets::default().rim(&leaning)[0].along > 0.0);
    }
}
