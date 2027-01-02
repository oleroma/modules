//! Jets bursting from the rim of the solid in a gas (Olex 2026-12-27: "each effect should be
//! controlled separately ... dont overlap parameters and tangle them"). Each one is a jet of its own,
//! with its place, strength, gas, width, life, lean and sway, and each of these has a randomness of
//! its own. [`Control`] says what they are to be, from the settings ([`settings::JETS`]), and
//! [`Jets::rim`] what leaves the rim now, all the way round: the solver blows it into the gas
//! (`gpu::Fluid::rim`).
//!
//! Music opens more of them ([`Notes`]): one for each note and hit an [`super::music::Ear`] hears. What of
//! the jets follows how loud the music is ([`super::follow`]) is in the settings they are made from.
//!
//! As many jets as asked blow at once. Each has a turn (`slot`) and lives one life after another;
//! a life draws its own dice, so the next one starts elsewhere and is of another strength. Nothing
//! is drawn from the clock: the same settings and moment give the same jets.

use super::follow;
use super::music::{Taste, Voice, HIGHEST, LOWEST};
use super::settings::{S, SETTINGS};
use std::collections::HashMap;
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
/// The widest jet, degrees.
const WIDEST: f32 = 120.0;
/// How long the number of jets that never die takes to wander to another, s (that of others: a life).
const WANDER: f32 = 4.0;
/// The dice of the notes' jets, and of how many jets there are, beside those of the others' slots.
const NOTE_SLOT: usize = 1 << 12;
const COUNT_SLOT: usize = NOTE_SLOT + 1;
/// How many places a sound's jet tries, for one in sight ([`Sight`]) and clear of the other jets: on a rim
/// that shows a quarter of itself about 16 are seen.
const TRIES: usize = 64;
/// How long the place of a sound's jet still counts as taken once it has closed, s: its gas is still there.
const LINGERS: f64 = 0.6;

/// Where the solid and its gas are on the screen, so the music's jets may blow where they are seen.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// The solid's centre and radius, and the gas's rectangle (left, top, width, height).
    pub body: [f32; 3],
    pub rect: [f32; 4],
    /// How far out from the rim a jet must still be inside the rectangle.
    pub room: f32,
}

impl Sight {
    /// Whether a jet `at` turns round the rim (clockwise from the left) is in sight, its room too.
    fn sees(&self, at: f32) -> bool {
        let ([cx, cy, r], [x, y, w, h]) = (self.body, self.rect);
        let (sin, cos) = (TAU * at).sin_cos();
        let far = r + self.room;
        let (px, py) = (cx - far * cos, cy - far * sin);
        (x..=x + w).contains(&px) && (y..=y + h).contains(&py)
    }

    /// How much of the rim is in sight, 0..1.
    fn share(&self) -> f32 {
        const LOOKS: usize = 128;
        let seen = (0..LOOKS).filter(|k| self.sees(*k as f32 / LOOKS as f32));
        seen.count() as f32 / LOOKS as f32
    }

    /// Whether a sound's further jet opens in sight too, `seen` of the `blowing` ones like it being there: no
    /// more do than a rim all in sight would have on the part that is. (All of them there ran together.)
    fn wants(&self, seen: usize, blowing: usize) -> bool {
        (seen + 1) as f32 <= self.share() * (blowing + 1) as f32
    }
}

/// What the jets are to be. Shares and randomness are 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    /// Jets evenly round the rim as set, and how many of them, and of as many more between them as it
    /// takes, blow at once now: on average, as chance leaves it ([`Random::count`]).
    pub count: usize,
    pub now: f32,
    pub strength: f32,
    pub gas: f32,
    /// Degrees of the rim.
    pub width: f32,
    /// How much faster a thinner jet is: its speed goes as 1 / width to this power, from `width`.
    pub faster: f32,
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
    /// The music's, if any.
    pub notes: Option<Notes>,
}

/// The jets the music's notes and hits open: each is a jet as the others are, as strong as its sound is
/// loud, and as wide as its pitch is low (Olex 2026-12-31: "lows control thick jets").
#[derive(Clone, Copy, Debug)]
pub struct Notes {
    /// The lows', mids' and highs' jets: how strong and how wide, times the others, and how many of them one
    /// sound blows at most.
    pub parts: [(f32, f32, usize); 3],
    pub taste: Taste,
    /// How much stronger, how much fuller of gas and how much wider a louder sound's jets are: 0 all alike,
    /// 1 as much as it is louder.
    pub louder: [f32; 3],
    /// How far from the others each opens: 0 anywhere, 1 where it is furthest from them.
    pub apart: f32,
    /// Where they are seen; none: they may open anywhere.
    pub sight: Option<Sight>,
}

impl Notes {
    /// The notes' jets as settings `v` have them; none: no note opens one.
    pub fn of(v: &[f32]) -> Option<Notes> {
        let share = |s: S| v[s as usize] / 100.0;
        let parts = [
            (S::NOTE_LOWS, S::NOTE_LOWS_WIDTH, S::NOTE_LOWS_JETS),
            (S::NOTE_MIDS, S::NOTE_MIDS_WIDTH, S::NOTE_MIDS_JETS),
            (S::NOTE_HIGHS, S::NOTE_HIGHS_WIDTH, S::NOTE_HIGHS_JETS),
        ];
        let parts = parts.map(|(strength, width, jets)| {
            let least = SETTINGS[width as usize].min / 100.0;
            let jets = v[jets as usize].round().max(1.0) as usize;
            (share(strength), share(width).max(least), jets)
        });
        parts.iter().any(|(s, ..)| *s > 0.0).then(|| Notes {
            parts,
            taste: Taste::of(v),
            louder: [S::NOTE_LOUD, S::NOTE_LOUD_GAS, S::NOTE_LOUD_WIDTH].map(share),
            apart: share(S::NOTE_APART),
            sight: None,
        })
    }

    /// `of` each part (the lows', mids' and highs') for a sound at `hz`: each part's at its middle, what lies
    /// between two of them in between, and half as steeply on beyond the lowest and the highest. So no two
    /// pitches' jets are alike, and one pitch's always are (Olex 2027-01-02: "logic should stay solid, not
    /// random variation").
    fn at_pitch(&self, hz: f32, of: [f32; 3]) -> f32 {
        let middle = |a: f32, b: f32| 0.5 * (a.ln() + b.ln());
        let (lows_to, highs_from) = (self.taste.lows_to, self.taste.highs_from);
        let at = [
            middle(LOWEST, lows_to),
            middle(lows_to, highs_from),
            middle(highs_from, HIGHEST),
        ];
        let hz = hz.clamp(LOWEST, HIGHEST).ln();
        let k = usize::from(hz > at[1]);
        let on = (hz - at[k]) / (at[k + 1] - at[k]);
        let on = match on {
            on if on < 0.0 => 0.5 * on,
            on if on > 1.0 => 0.5 + 0.5 * on,
            on => on,
        };
        of[k] * (of[k + 1] / of[k]).powf(on)
    }

    /// How many times as wide as the others the jet of a sound at `hz` is.
    fn width(&self, hz: f32) -> f32 {
        self.at_pitch(hz, self.parts.map(|(_, width, _)| width))
    }

    /// How strong the jets of a sound at `hz` are, times the others: a low voice's, which are wide, need more
    /// than a high one's to come as far. A part with none has none at any pitch, and bends no other's.
    fn strength(&self, hz: f32) -> f32 {
        let own = self.parts[self.taste.part(hz) as usize].0;
        if own <= 0.0 {
            return 0.0;
        }
        let of = self.parts.map(|(s, ..)| if s > 0.0 { s } else { own });
        self.at_pitch(hz, of)
    }

    /// How strong and how full of gas (0..1 of its part's most) the jets of sound `v` are now, and how wide,
    /// of its pitch's width, as loud as it has been. They die down as the sound does, whatever it has been.
    fn louder(&self, v: &Voice) -> [f32; 3] {
        let most = v.loudest.max(v.loud).clamp(1e-3, 1.0);
        let [strong, gas, wide] = self.louder.map(|by| most.powf(by));
        let left = v.loud / most;
        [left * strong, left * gas, wide]
    }

    /// How many jets sound `v` blows: by chance, from one to as many as its part may have, each as likely.
    fn many(&self, seed: u32, v: &Voice) -> usize {
        let most = self.parts[self.taste.part(v.hz) as usize].2;
        let chance = 0.5 + 0.5 * dice(seed, NOTE_SLOT, i64::from(v.number), Die::Count);
        (1 + (chance * most as f32) as usize).min(most)
    }
}

/// How much of each is left to chance, 0..1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Random {
    pub count: f32,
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
    /// The jets as settings `set` ([`SETTINGS`]' order) have them, which the music leaves at `v` now
    /// ([`follow::driven`]); none: no jets.
    pub fn of(set: &[f32], v: &[f32]) -> Option<Control> {
        let g = |s: S| v[s as usize];
        let share = |s: S| g(s) / 100.0;
        let count = set[S::JETS as usize].round() as usize;
        let notes = Notes::of(v);
        (count > 0 || notes.is_some()).then(|| Control {
            count,
            now: now(S::JETS, set, v),
            strength: g(S::JET_POWER) / FULL,
            gas: g(S::JET_GAS) / FULL,
            width: g(S::JET_WIDTH).max(SETTINGS[S::JET_WIDTH as usize].min),
            faster: share(S::JET_THIN_FASTER),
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
                count: share(S::JET_RANDOM_COUNT),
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
            notes,
        })
    }

    /// How many jets may ever blow with the number as it is now: what chance makes of it at most.
    fn slots(&self) -> usize {
        ((self.now * (1.0 + self.random.count)).ceil() as usize).max(self.count)
    }

    /// Each slot's place round the rim (turns), and how many others blow before it does. The first
    /// [`Control::count`] are evenly spaced, and those that come after lie between them, the later the
    /// closer. As the number falls and grows, neighbours go and come last, so the jets stay spread.
    fn places(&self) -> Vec<(f32, usize)> {
        let n = self.count;
        let mut spread: Vec<usize> = (0..n).collect();
        spread.sort_by_key(|k| (*k as u32).reverse_bits());
        let mut places = vec![(0.0, 0); n];
        for (rank, k) in spread.iter().enumerate() {
            places[*k] = (*k as f32 / n as f32, rank);
        }
        for slot in n..self.slots() {
            // (A half, then a quarter, three quarters, an eighth... of the way to the next.)
            let round = slot / n;
            let between = (round as u32).reverse_bits() as f32 / (1u64 << 32) as f32;
            places.push(((spread[slot % n] as f32 + between) / n as f32, slot));
        }
        places
    }
}

/// How many jets (or beams: setting `s`) blow at once on average as the music leaves them at `v`.
pub fn now(s: S, set: &[f32], v: &[f32]) -> f32 {
    let (set, v) = (set[s as usize], v[s as usize]);
    // (Left alone, a whole number.)
    if v == set {
        set.round()
    } else {
        v
    }
}

/// How long a jet lives as settings `v` have it, s; none: for ever (Life at its last stop).
fn life(v: &[f32]) -> Option<f32> {
    let (life, s) = (v[S::JET_LIFE as usize], &SETTINGS[S::JET_LIFE as usize]);
    (life < s.max).then_some(life.max(s.min))
}

/// Whether the jets' setting `s` does anything with settings `v`: the notes' own do not while no note
/// opens a jet, those of when and where jets start do not with none but the notes', none does with no
/// jets at all, what is about living and dying does not while they live for ever, nor what is about
/// swinging while they don't swing. How to listen does while anything hears the music.
pub fn acts(s: S, v: &[f32]) -> bool {
    let own = v[S::JETS as usize] >= 0.5;
    let notes = Notes::of(v).is_some();
    let sways = v[S::JET_SWAY as usize] > 0.0;
    match s {
        S::JETS | S::NOTE_LOWS | S::NOTE_MIDS | S::NOTE_HIGHS => true,
        S::LOWS_TO | S::HIGHS_FROM | S::QUIETEST => notes || follow::any(v),
        S::NOTE_LOWS_WIDTH | S::NOTE_MIDS_WIDTH | S::NOTE_HIGHS_WIDTH => notes,
        S::NOTE_LOWS_JETS | S::NOTE_MIDS_JETS | S::NOTE_HIGHS_JETS => notes,
        S::NOTE_LOUD | S::NOTE_LOUD_GAS | S::NOTE_LOUD_WIDTH => notes,
        S::DEVICE_POWER | S::DEVICE_GAS | S::DEVICE_WIDTH => {
            (own || notes) && v[S::DEVICE_VOLUME as usize] > 0.5
        }
        S::NOTE_APART | S::NOTE_ROOM | S::NOTE_FALL => notes,
        S::JET_RANDOM_COUNT | S::JET_RANDOM_PLACE => own,
        S::JET_LIFE => own,
        S::JET_RISE | S::JET_FALL | S::JET_WAVES | S::JET_RANDOM_START | S::JET_RANDOM_LIFE => {
            own && life(v).is_some()
        }
        S::JET_SWAY_TIME | S::JET_RANDOM_SWAY => (own || notes) && sways,
        S::JET_SWAY_OFFSET => own && sways,
        _ => own || notes,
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
#[derive(Clone, Debug, Default)]
pub struct Jets {
    /// Lives, wanderings of their number, swings and turns round the rim gone by.
    lives: f64,
    wanders: f64,
    swings: f64,
    turns: f64,
    /// When they were last moved on, s.
    last: Option<f64>,
    /// Where on the rim (turns) the jets of each sound that is heard opened, by its number. They stay
    /// there as long as it lasts, however the solid turns or moves.
    opened: HashMap<u32, Opened>,
}

/// The jets a sound opened.
#[derive(Clone, Debug)]
struct Opened {
    /// Its part, as [`Notes::parts`] has them.
    part: usize,
    places: Vec<f32>,
    /// Half the width of each, turns.
    halves: Vec<f32>,
    /// When it was last heard, s.
    heard: f64,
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
    /// (The same number with and without the one before: another would be other dice.)
    Count = 9,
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

/// The dice of jet `one` of a sound: a row of [`TRIES`] for each after the first, for its places.
fn note_slot(one: usize) -> usize {
    NOTE_SLOT + one * 2 * TRIES
}

/// Where on the rim (turns) jet `one` of the music's sound `v` opens, the solid having `turned` so far:
/// by chance, in sight or out of it as `seen` says ([`Sight::wants`]), if any of the rim is, and as far from
/// the jets that blow (`taken`: where each is, and half its width, turns) as [`Notes::apart`] asks.
fn place_of(
    seed: u32,
    n: &Notes,
    v: &Voice,
    (one, turned): (usize, f32),
    seen: bool,
    taken: &[(f32, f32)],
) -> f32 {
    let throw = |again: usize| {
        let slot = note_slot(one) + if again == 0 { 0 } else { TRIES + again };
        0.5 * dice(seed, slot, i64::from(v.number), Die::Place)
    };
    let mut places: Vec<f32> = (0..TRIES).map(throw).collect();
    if let Some(sight) = n.sight {
        let first = places[0];
        places.retain(|at| sight.sees(at + turned) == seen);
        if places.is_empty() {
            places.push(first);
        }
    }
    // How far the nearest jet's side is from each.
    let clear = |at: f32| {
        let side = |(other, half): &(f32, f32)| {
            let gap = (at - other).rem_euclid(1.0);
            gap.min(1.0 - gap) - half
        };
        taken.iter().map(side).fold(1.0, f32::min)
    };
    let room: Vec<f32> = places.iter().map(|at| clear(*at)).collect();
    let (least, most) = room
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), r| (a.min(*r), b.max(*r)));
    // The first throw clear enough, not the clearest: a lone jet's next would always open right opposite.
    let enough = least + n.apart * (most - least);
    let k = room.iter().position(|r| *r >= enough).unwrap_or(0);
    places[k]
}

impl Jets {
    /// Moves the clocks on to time `t`, s.
    pub fn advance(&mut self, c: &Control, t: f64) {
        let dt = (t - self.last.unwrap_or(t)).clamp(0.0, LONGEST);
        self.last = Some(t);
        if let Some(life) = c.life {
            self.lives += dt / f64::from(life);
        }
        self.wanders += dt / f64::from(c.life.unwrap_or(WANDER));
        self.swings = (self.swings + dt / f64::from(c.sway_time)).fract();
        self.turns = (self.turns + dt * f64::from(c.travel)).rem_euclid(1.0);
    }

    /// How many jets blow at once now, as chance leaves their number.
    fn number(&self, c: &Control) -> f32 {
        if c.random.count <= 0.0 {
            return c.now;
        }
        let k = self.wanders.floor();
        let at = |k: i64| dice(c.seed, COUNT_SLOT, k, Die::Count);
        let (from, to) = (at(k as i64), at(k as i64 + 1));
        let chance = from + (to - from) * smooth((self.wanders - k) as f32);
        c.now * (1.0 + c.random.count * chance)
    }

    fn jets(&self, c: &Control) -> Vec<Jet> {
        let mut jets = Vec::with_capacity(c.count * 2);
        let reach = start_reach(c.random.start);
        let number = self.number(c);
        // The lives that may be blowing now: as far as a start may move, and half the longest life (1.9).
        let far = (reach + 0.95).ceil() as i64 + 1;
        for (slot, (turn, before)) in c.places().into_iter().enumerate() {
            // (The last one of an uneven number blows in part.)
            let on = (number - before as f32).clamp(0.0, 1.0);
            if on <= 0.0 {
                continue;
            }
            let Some(_) = c.life else {
                jets.push(self.jet(c, (slot, turn), 0, on));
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
                    jets.push(self.jet(c, (slot, turn), k, on * swell * die));
                }
            }
        }
        jets
    }

    /// Jet `slot`, whose place is `turn` round the rim, in its life `k`, `alive` of its full self.
    fn jet(&self, c: &Control, (slot, turn): (usize, f32), k: i64, alive: f32) -> Jet {
        // (Squared: a little chance moves a jet within its own stretch of the rim, all of it anywhere.)
        let place =
            turn + 0.5 * c.random.place * c.random.place * dice(c.seed, slot, k, Die::Place);
        // Whole swings round the rim, so the last jet follows on to the first.
        let behind = (c.sway_behind / 360.0 * c.count as f32).round() * turn;
        self.blown(c, (slot, k), place, behind, ([alive; 2], c.width, 1.0))
    }

    /// Opens the jets of each of `voices` not heard before, as many as chance makes them
    /// ([`Notes::many`]), away from `others` and from each other, and forgets those long ended.
    fn open(&mut self, c: &Control, n: &Notes, voices: &[Voice], others: &[Jet]) {
        let now = self.last.unwrap_or(0.0);
        for v in voices {
            if let Some(o) = self.opened.get_mut(&v.number) {
                o.heard = now;
            }
        }
        self.opened.retain(|_, o| now - o.heard <= LINGERS);
        let turned = self.turns as f32;
        for v in voices {
            if self.opened.contains_key(&v.number) {
                continue;
            }
            let half = |jet: &Jet| jet.width / 720.0;
            let mut taken: Vec<(f32, f32)> =
                others.iter().map(|j| (j.at - turned, half(j))).collect();
            for o in self.opened.values() {
                taken.extend(o.places.iter().copied().zip(o.halves.iter().copied()));
            }
            // Those of its part (lows, mids or highs) whose sounds still last.
            let part = n.taste.part(v.hz) as usize;
            let blowing = self.opened.values();
            let blowing = blowing.filter(|o| o.part == part && o.heard == now);
            let mut alike: Vec<f32> = blowing.flat_map(|o| &o.places).copied().collect();
            let before = taken.len();
            // (It opens before its sound is as loud as it gets: room for the widest it may become.)
            let mut full = *v;
            full.loudest = 1.0;
            for one in 0..n.many(c.seed, v) {
                // (Every sound shows; its other jets leave the part in sight no fuller than the rest.)
                let seen = one == 0
                    || n.sight.is_none_or(|sight| {
                        let seen = alike.iter().filter(|at| sight.sees(**at + turned));
                        sight.wants(seen.count(), alike.len())
                    });
                let place = place_of(c.seed, n, v, (one, turned), seen, &taken);
                alike.push(place);
                taken.push((place, half(&self.of_note(c, n, &full, (one, place)))));
            }
            let (places, halves) = taken.split_off(before).into_iter().unzip();
            let heard = now;
            self.opened.insert(
                v.number,
                Opened {
                    part,
                    places,
                    halves,
                    heard,
                },
            );
        }
    }

    /// Jet `one` of the music's sound `v`, which opened at `place`, as strong as the sound is loud. Each
    /// has dice of its own, so no two are alike but for what the settings leave to no chance.
    fn of_note(&self, c: &Control, n: &Notes, v: &Voice, (one, place): (usize, f32)) -> Jet {
        let [strong, gas, wide] = n.louder(v);
        let alive = [strong, gas].map(|x| x * n.strength(v.hz));
        self.blown(
            c,
            (note_slot(one), i64::from(v.number)),
            place,
            0.0,
            (alive, c.width * n.width(v.hz), wide),
        )
    }

    /// The jet of throw `(slot, k)` of the dice at `place` (turns), its swing `behind`, as strong and as full of gas as `alive` of its full
    /// self and `wide` degrees but for chance, of which a quiet sound leaves `share`.
    fn blown(
        &self,
        c: &Control,
        (slot, k): (usize, i64),
        place: f32,
        behind: f32,
        ([strong, full], wide, share): ([f32; 2], f32, f32),
    ) -> Jet {
        let d = |die| dice(c.seed, slot, k, die);
        let swing = self.swings as f32 - behind + 0.5 * c.random.sway * d(Die::Sway);
        let lean = c.lean + c.random.lean * d(Die::Lean) + c.sway * (TAU * swing).sin();
        let width = (wide * (1.0 + DICE_MOST * c.random.width * d(Die::Width))).min(WIDEST);
        // (A push gives a jet a speed that goes as its square root; and what leaves faster must be more
        // to leave as dense.)
        let faster = (c.width / width.max(STRAND_LEAST)).powf(c.faster);
        // (A quiet sound's jet isn't faster for being narrower: it has less behind it.)
        let width = width.min((width * share).max(STRAND_LEAST));
        Jet {
            at: (place + self.turns as f32).rem_euclid(1.0),
            strength: strong
                * c.strength
                * uneven(c.random.strength, d(Die::Strength))
                * faster
                * faster,
            gas: full * c.gas * uneven(c.random.gas, d(Die::Gas)) * faster,
            width,
            lean: lean.clamp(-LEAN_MOST, LEAN_MOST),
        }
    }

    /// What leaves the rim now, with the music's `voices` sounding: [`SAMPLES`] places clockwise round
    /// it, from the left.
    pub fn rim(&mut self, c: &Control, voices: &[Voice]) -> Vec<Rim> {
        let mut rim = vec![[c.haze, 0.0, 0.0, 0.0]; SAMPLES];
        let mut jets = self.jets(c);
        if let Some(n) = &c.notes {
            self.open(c, n, voices, &jets);
            for v in voices {
                let places = self.opened[&v.number].places.iter().copied().enumerate();
                jets.extend(places.map(|one| self.of_note(c, n, v, one)));
            }
        }
        for jet in jets {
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
        now: 12.0,
        strength: 1.0,
        gas: 1.0,
        width: 8.0,
        faster: 0.0,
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
            count: 0.0,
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
        notes: None,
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
        assert!(Control::of(&v, &v).is_none());
        assert!(!acts(S::JET_POWER, &v) && acts(S::JETS, &v));
        v[S::JETS as usize] = 5.0;
        let c = Control::of(&v, &v).expect("jets");
        assert_eq!((c.count, c.strength, c.life), (5, 1.0, Some(2.0)));
        assert!(acts(S::JET_POWER, &v) && acts(S::JET_RISE, &v) && acts(S::JET_SWAY_TIME, &v));
        v[S::JET_LIFE as usize] = 20.0;
        v[S::JET_SWAY as usize] = 0.0;
        assert_eq!(Control::of(&v, &v).expect("jets").life, None);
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

    fn notes(faster: f32) -> Control {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        assert!(Notes::of(&v).is_none(), "none until they are asked for");
        for s in [S::NOTE_LOWS, S::NOTE_MIDS, S::NOTE_HIGHS] {
            v[s as usize] = 100.0;
        }
        Control {
            count: 0,
            now: 0.0,
            faster,
            notes: Notes::of(&v),
            ..EVEN
        }
    }

    fn note(c: &Control, number: u32, hz: f32, loud: f32) -> Jet {
        let n = c.notes.expect("notes");
        let v = Voice::sounding(number, hz, loud);
        let place = place_of(c.seed, &n, &v, (0, 0.0), true, &[]);
        Jets::default().of_note(c, &n, &v, (0, place))
    }

    /// Olex 2026-12-31: the lows' jets thick, the mids' thinner, the highs' thinnest and fastest.
    #[test]
    fn a_higher_sound_blows_a_thinner_and_faster_jet() {
        let c = notes(0.5);
        let jets = [50.0, 700.0, 8000.0].map(|hz| note(&c, 0, hz, 1.0));
        for pair in jets.windows(2) {
            assert!(pair[0].width > 2.0 * pair[1].width, "{pair:?}");
            assert!(pair[0].strength < pair[1].strength, "{pair:?}");
            // The same thrust: a push over a width.
            let thrust = |j: &Jet| j.strength * j.width;
            assert!((thrust(&pair[0]) / thrust(&pair[1]) - 1.0).abs() < 1e-3);
        }
        let as_fast = |hz| note(&notes(0.0), 0, hz, 1.0).strength;
        assert_eq!(as_fast(50.0), as_fast(8000.0));
    }

    #[test]
    fn a_notes_jet_is_as_strong_as_it_is_loud_and_stays_where_it_opened() {
        let jet = |loud| note(&notes(0.5), 3, 60.0, loud);
        assert!((jet(1.0).strength / jet(0.25).strength - 4.0).abs() < 1e-3);
        assert_eq!(jet(1.0).at, jet(0.25).at);
    }

    /// Olex 2027-01-01: "volume in the track (louder bass gets stronger and thicker for example, specifics
    /// you decide) would be controllable by sliders".
    #[test]
    fn a_louder_sound_blows_a_stronger_fuller_and_wider_jet_as_the_sliders_say() {
        let jet = |louder, v: &Voice| {
            let mut c = notes(0.0);
            let n = c.notes.as_mut().expect("notes");
            n.louder = louder;
            let n = *n;
            Jets::default().of_note(&c, &n, v, (0, 0.0))
        };
        let [loud, quiet] = [1.0, 0.25].map(|l| Voice::sounding(3, 60.0, l));
        for (louder, more) in [
            ([1.0, 1.0, 0.0], [4.0, 4.0, 1.0]),
            ([0.0, 0.5, 0.5], [1.0, 2.0, 2.0]),
            ([2.0, 0.0, 1.0], [16.0, 1.0, 4.0]),
        ] {
            let (a, b) = (jet(louder, &loud), jet(louder, &quiet));
            let times = [a.strength / b.strength, a.gas / b.gas, a.width / b.width];
            for (is, more) in times.iter().zip(more) {
                assert!((is / more - 1.0).abs() < 1e-3, "{louder:?}: {times:?}");
            }
        }
        // Narrower for being quiet isn't faster for being thin: what is louder still blows harder.
        let mut c = notes(1.0);
        c.notes.as_mut().expect("notes").louder = [1.0; 3];
        let n = c.notes.expect("notes");
        let of = |v| Jets::default().of_note(&c, &n, v, (0, 0.0));
        assert!((of(&loud).strength / of(&quiet).strength - 4.0).abs() < 1e-3);
        // As the sound dies its jet does too, as wide as it was, even where all blow alike.
        let mut dying = loud;
        dying.loud = 0.25;
        let (a, b) = (jet([0.0, 0.0, 1.0], &loud), jet([0.0, 0.0, 1.0], &dying));
        assert!((a.strength / b.strength - 4.0).abs() < 1e-3 && a.width == b.width);
    }

    /// A sound is quiet as it starts: its jet keeps the room it takes once the sound is at its loudest.
    #[test]
    fn a_jet_opens_with_room_for_as_wide_as_it_may_become() {
        let mut c = notes(0.0);
        c.notes.as_mut().expect("notes").louder = [1.0; 3];
        let n = c.notes.expect("notes");
        let half = |loud| {
            let mut jets = Jets::default();
            jets.open(&c, &n, &[Voice::sounding(3, 60.0, loud)], &[]);
            jets.opened[&3].halves[0]
        };
        assert_eq!(half(0.1), half(1.0));
    }

    /// One set of sliders: a note's jet takes the jets' own strength, gas, width and randomness.
    #[test]
    fn a_notes_jet_is_a_jet_as_the_others_are() {
        let c = notes(0.0);
        let twice = Control {
            strength: 2.0,
            gas: 3.0,
            width: 16.0,
            ..c
        };
        let (a, b) = (note(&c, 1, 400.0, 1.0), note(&twice, 1, 400.0, 1.0));
        assert!((b.strength / a.strength - 2.0).abs() < 1e-4);
        assert!((b.gas / a.gas - 3.0).abs() < 1e-4 && (b.width / a.width - 2.0).abs() < 1e-4);
        let uneven = Control {
            random: Random {
                strength: 1.0,
                ..Random::default()
            },
            ..c
        };
        let all = spread((0..50).map(|k| note(&uneven, k, 400.0, 1.0).strength));
        assert!(all > 1.0, "{all}");
    }

    #[test]
    fn the_notes_jets_open_all_round_the_rim() {
        let c = notes(0.5);
        let mut quarters = [0; 4];
        for k in 0..400 {
            quarters[(note(&c, k, 60.0, 1.0).at * 4.0) as usize] += 1;
        }
        assert!(
            quarters.iter().all(|q| (75..125).contains(q)),
            "{quarters:?}"
        );
    }

    /// Olex 2027-01-02: "different mids they could also slightly variate", "as well as highs and lows", "logic
    /// should stay solid, not random variation".
    #[test]
    fn a_sounds_pitch_and_nothing_else_shapes_its_jets() {
        let c = Control {
            notes: notes(0.5).notes.map(|n| Notes {
                parts: [(4.0, 3.5, 5), (2.5, 1.5, 5), (4.5, 0.75, 5)],
                ..n
            }),
            ..notes(0.5)
        };
        for hz in [
            50.0, 110.0, 190.0, 210.0, 440.0, 1000.0, 2900.0, 3100.0, 9000.0,
        ] {
            let one = note(&c, 1, hz, 1.0);
            for other in 2..20 {
                let other = note(&c, other, hz, 1.0);
                let same = |f: fn(&Jet) -> f32| f(&one) == f(&other);
                assert!(same(|j| j.strength) && same(|j| j.gas) && same(|j| j.width));
            }
            // A whole tone up: another jet, but a like one, where the parts meet too.
            let up = note(&c, 1, hz * 1.12, 1.0);
            for (a, b) in [(one.width, up.width), (one.strength, up.strength)] {
                assert!(a != b && (a / b).ln().abs() < 0.25, "{hz}: {a} {b}");
            }
            assert!(up.width < one.width, "{hz}");
        }
        // A part with none has none, and leaves the others theirs.
        let mut n = c.notes.expect("notes");
        n.parts[1].0 = 0.0;
        assert_eq!(n.strength(600.0), 0.0);
        assert!(n.strength(60.0) > 3.0 && n.strength(9000.0) > 3.0);
    }

    /// Olex 2027-01-02: "I want to see jet firing on each beat ... We don't skip any highs or lows or mids. So
    /// each beat should have at least 1 jet", "voice does not [have] any jets".
    #[test]
    fn every_beat_of_a_full_song_blows_a_jet_in_sight() {
        const RATE: f32 = 48_000.0;
        let noise = |i: usize| {
            let v = (i as u32 ^ 0x5bd1_e995).wrapping_mul(0x9e37_79b9);
            let v = (v ^ (v >> 15)).wrapping_mul(0x85eb_ca6b);
            (v ^ (v >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        let sin = |x: f32| (TAU * x).sin();
        // Kicks on 1 and 3, snares on 2 and 4, hats between, a held bass, and a voice that sings a new note
        // every half second with a tremble in it.
        let sung = [262.0, 330.0, 294.0, 392.0, 349.0, 220.0];
        let mut was = 0.0;
        let song = (0..(8.0 * RATE) as usize).map(|i| {
            let t = i as f32 / RATE;
            let (k, s, h, v) = (
                t % 1.0,
                (t + 0.5) % 1.0,
                (t + 0.125) % 0.25,
                (t + 0.3) % 0.5,
            );
            let kick =
                (k / 0.005).min(1.0) * sin(45.0 * k - 4.0 * (-k / 0.04).exp()) * (-k / 0.12).exp();
            let snare = (sin(185.0 * s) * 0.5 + 0.6 * noise(i)) * (-s / 0.07).exp();
            let hiss = noise(i) - was;
            was = noise(i);
            let hat = 0.5 * hiss * (-h / 0.03).exp();
            let hz = sung[((t + 0.3) / 0.5) as usize % sung.len()];
            let at = hz * v + 0.02 * hz / 35.0 * sin(5.5 * v);
            let swell = (v / 0.04).min(1.0) * ((0.45 - v) / 0.05).clamp(0.0, 1.0);
            let voice: f32 = (1..6).map(|h| sin(h as f32 * at) / h as f32).sum();
            let bass = sin(55.0 * t) + 0.4 * sin(110.0 * t);
            (0.9 * kick + 0.5 * snare + 0.25 * hat + 0.2 * swell * voice + 0.15 * bass).tanh()
        });
        let song: Vec<f32> = song.collect();
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        for (s, to) in [
            (S::NOTE_LOWS, 400.0),
            (S::NOTE_MIDS, 250.0),
            (S::NOTE_HIGHS, 450.0),
            (S::NOTE_LOWS_JETS, 5.0),
            (S::NOTE_MIDS_JETS, 5.0),
            (S::NOTE_HIGHS_JETS, 5.0),
            (S::QUIETEST, -28.0),
        ] {
            v[s as usize] = to;
        }
        let sight = Sight {
            body: [0.0, 50.0, 30.0],
            rect: [0.0, 0.0, 100.0, 100.0],
            room: 6.0,
        };
        let mut c = Control::of(&v, &v).expect("notes");
        let n = c.notes.as_mut().expect("notes");
        n.sight = Some(sight);
        let taste = n.taste;
        let (mut ear, mut jets) = (super::super::music::Ear::new(RATE), Jets::default());
        // When each sound's jets opened, and of which part it is.
        let mut began: HashMap<u32, (f32, f32)> = HashMap::new();
        for (frame, piece) in song.chunks(800).enumerate() {
            let t = frame as f32 / 60.0;
            ear.hear(piece, &taste);
            jets.advance(&c, f64::from(t));
            jets.rim(&c, ear.voices());
            for v in ear.voices() {
                let places = &jets.opened[&v.number].places;
                assert!((1..=5).contains(&places.len()));
                assert!(places.iter().any(|at| sight.sees(*at)));
                began.entry(v.number).or_insert((t, v.hz)).1 = v.hz;
            }
        }
        // (The first second finds the ear empty.)
        let blew = |first: f32, every: f32, from: f32, to: f32| {
            let beats = (0..)
                .map(|k| first + k as f32 * every)
                .take_while(|t| *t < 7.8);
            let (mut all, mut hit) = (0, 0);
            for beat in beats {
                let own = |(t, hz): &(f32, f32)| {
                    (-0.02..0.12).contains(&(t - beat)) && (from..to).contains(hz)
                };
                all += 1;
                hit += usize::from(began.values().any(own));
            }
            (hit, all)
        };
        for (name, (hit, all)) in [
            ("kicks", blew(1.0, 1.0, 20.0, 200.0)),
            ("snares", blew(1.5, 1.0, 120.0, 16_000.0)),
            ("hats", blew(1.125, 0.25, 3000.0, 20_000.0)),
            ("sung notes", blew(1.2, 0.5, 200.0, 3000.0)),
        ] {
            assert_eq!(hit, all, "{name}");
        }
    }

    /// The notes' jets with at most `most` for one sound, seen as `sight` says.
    fn several(most: f32, sight: Option<Sight>) -> Control {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        v[S::NOTE_HIGHS as usize] = 100.0;
        v[S::NOTE_HIGHS_JETS as usize] = most;
        let n = Notes::of(&v).expect("notes");
        Control {
            notes: Some(Notes { sight, ..n }),
            ..notes(0.5)
        }
    }

    /// Where the jets of high sound `number` opened, from `jets`.
    fn opened(jets: &mut Jets, c: &Control, number: u32) -> Vec<f32> {
        jets.rim(c, &[Voice::sounding(number, 8000.0, 1.0)]);
        jets.opened[&number].places.clone()
    }

    /// Olex 2027-01-01: "I don't really like that it shoots jets symmetrically in all directions, it should
    /// be randomized direction and number of jets".
    #[test]
    fn a_sound_blows_a_chance_number_of_jets_at_chance_places() {
        let mut c = several(4.0, None);
        c.notes.as_mut().expect("notes").apart = 0.0;
        let mut numbers = [0; 5];
        let mut gaps = vec![];
        for k in 0..400 {
            let at = opened(&mut Jets::default(), &c, k);
            numbers[at.len()] += 1;
            gaps.extend(at.windows(2).map(|w| (w[1] - w[0]).rem_euclid(1.0)));
        }
        assert_eq!(numbers[0], 0);
        assert!(
            numbers[1..].iter().all(|n| (70..130).contains(n)),
            "{numbers:?}"
        );
        // Any gap between two is as likely as any other.
        for tenth in 0..10 {
            let inside = |g: &&f32| (**g * 10.0) as usize == tenth;
            let share = gaps.iter().filter(inside).count() as f32 / gaps.len() as f32;
            assert!((0.05..0.15).contains(&share), "{tenth}: {share}");
        }
        // The random sliders reach each jet by itself.
        let leaning = Control {
            random: Random {
                lean: 40.0,
                ..Random::default()
            },
            ..c
        };
        let (n, v) = (c.notes.expect("notes"), Voice::sounding(1, 8000.0, 1.0));
        let lean = |one| Jets::default().of_note(&leaning, &n, &v, (one, 0.0)).lean;
        assert!(spread((0..4).map(lean)) > 5.0);
    }

    /// Olex 2027-01-01: "fire next jet in space where further from any active jets so that they don't pile up".
    #[test]
    fn a_new_jet_opens_away_from_those_that_blow() {
        let nearest = |apart: f32, together: u32| {
            let mut c = several(1.0, None);
            c.notes.as_mut().expect("notes").apart = apart;
            let mut least = vec![];
            for k in 0..100 {
                let mut jets = Jets::default();
                let first = 1000 * k;
                let voices: Vec<Voice> = (first..first + together)
                    .map(|n| Voice::sounding(n, 8000.0, 1.0))
                    .collect();
                // (One after another, each while the ones before it sound.)
                for n in 1..=voices.len() {
                    jets.rim(&c, &voices[..n]);
                }
                let at = |v: &Voice| jets.opened[&v.number].places[0];
                let last = at(&voices[voices.len() - 1]);
                let gap = |v| (at(v) - last).rem_euclid(1.0);
                let gaps = voices[..voices.len() - 1].iter().map(gap);
                least.push(gaps.map(|g: f32| g.min(1.0 - g)).fold(1.0, f32::min));
            }
            least.sort_by(f32::total_cmp);
            (least[5], least[50])
        };
        let (few, usual) = nearest(0.6, 5);
        let (few_by_chance, usual_by_chance) = nearest(0.0, 5);
        assert!(few > 0.05 && few > 4.0 * few_by_chance, "{few}");
        assert!(usual > 1.3 * usual_by_chance, "{usual} {usual_by_chance}");
        // Beside a single one it opens anywhere on the far side, not always right opposite.
        let (near, half) = nearest(0.6, 2);
        assert!(near > 0.25 && half < 0.45, "{near} {half}");
    }

    /// Short hits are over before the next one comes, but their gas is still there.
    #[test]
    fn a_place_stays_taken_a_moment_after_its_jet_has_closed() {
        let c = several(1.0, None);
        let mut jets = Jets::default();
        for k in 0..40u32 {
            jets.advance(&c, f64::from(k) * 0.2);
            let at = opened(&mut jets, &c, k)[0];
            if let Some(before) = k.checked_sub(1).and_then(|b| jets.opened.get(&b)) {
                let gap = (at - before.places[0]).rem_euclid(1.0);
                assert!(gap.min(1.0 - gap) > 0.05, "{k}");
            }
            assert!(jets.opened.len() <= 5);
        }
    }

    /// Alone on the rim, one jet opens where it always did.
    #[test]
    fn at_most_one_jet_is_the_one_there_was() {
        let c = several(1.0, None);
        for k in 0..50 {
            let was = 0.5 * dice(c.seed, NOTE_SLOT, i64::from(k), Die::Place);
            assert_eq!(opened(&mut Jets::default(), &c, k), [was]);
        }
    }

    /// A record half off the screen's left edge, as Wall's: a lone sound's jet opens on the half that shows.
    #[test]
    fn a_jet_opens_in_sight_and_stays_there() {
        let sight = Sight {
            body: [0.0, 50.0, 30.0],
            rect: [0.0, 0.0, 100.0, 100.0],
            room: 6.0,
        };
        let c = several(4.0, Some(sight));
        for k in 0..200 {
            let mut jets = Jets::default();
            let at = opened(&mut jets, &c, k);
            assert!(sight.sees(at[0]), "{k}");
            // The solid turns half round and moves off: they stay where they opened on it.
            jets.turns = 0.5;
            let far = Sight {
                body: [100.0, 50.0, 30.0],
                ..sight
            };
            assert_eq!(opened(&mut jets, &several(4.0, Some(far)), k), at);
        }
        // With nothing in sight they open anyway.
        let none = Sight {
            body: [-500.0, 50.0, 30.0],
            ..sight
        };
        assert!(!opened(&mut Jets::default(), &several(1.0, Some(none)), 1).is_empty());
    }

    /// Olex 2027-01-02, of a record mostly off the screen: "all jets are bunching up in area of rim that left on
    /// screen and it makes them much more intense ... Fix that behavior so that they look same way on first
    /// screen as on second one".
    #[test]
    fn a_rim_partly_in_sight_has_as_many_jets_on_that_part_as_one_all_in_sight() {
        let sight = Sight {
            body: [0.0, 50.0, 30.0],
            rect: [0.0, 0.0, 100.0, 100.0],
            room: 6.0,
        };
        let seen = |hides: bool| {
            let c = several(5.0, hides.then_some(sight));
            let mut jets = Jets::default();
            let mut all = 0;
            for step in 0..200u32 {
                // Six hats at a time, one new each time.
                let sounds: Vec<Voice> = (step..step + 6)
                    .map(|n| Voice::sounding(n, 8000.0, 1.0))
                    .collect();
                jets.advance(&c, f64::from(step) * 0.05);
                jets.rim(&c, &sounds);
                for v in &sounds {
                    let at = &jets.opened[&v.number].places;
                    let there = at.iter().filter(|at| sight.sees(**at)).count();
                    assert!(!hides || there >= 1, "each sound shows");
                    all += there;
                }
            }
            all as f32 / 200.0
        };
        let (part, whole) = (seen(true), seen(false));
        assert!((part / whole - 1.0).abs() < 0.15, "{part} {whole}");
        // A kick among all those hats is the only one of its kind: it shows.
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        v[S::NOTE_LOWS as usize] = 100.0;
        v[S::NOTE_HIGHS as usize] = 100.0;
        let c = Control {
            notes: Notes::of(&v).map(|n| Notes {
                sight: Some(sight),
                ..n
            }),
            ..notes(0.5)
        };
        let sounds = |k: u32| {
            let hats = (0..10).map(move |n| Voice::sounding(100 * k + n, 8000.0, 1.0));
            hats.chain([Voice::sounding(100 * k + 10, 60.0, 1.0)])
                .collect::<Vec<_>>()
        };
        for k in 0..50 {
            let mut jets = Jets::default();
            jets.rim(&c, &sounds(k));
            assert!(sight.sees(jets.opened[&(100 * k + 10)].places[0]), "{k}");
        }
    }

    #[test]
    fn notes_blow_with_no_other_jets_and_only_what_they_use_acts() {
        let mut v: Vec<f32> = SETTINGS.iter().map(|s| s.default).collect();
        assert!(!acts(S::NOTE_FALL, &v) && acts(S::NOTE_LOWS, &v) && !acts(S::LOWS_TO, &v));
        v[S::NOTE_LOWS as usize] = 50.0;
        let c = Control::of(&v, &v).expect("notes alone");
        assert!(acts(S::NOTE_FALL, &v) && acts(S::JET_POWER, &v) && acts(S::LOWS_TO, &v));
        assert!(!acts(S::JET_LIFE, &v) && !acts(S::JET_RANDOM_PLACE, &v));
        let blows = |voices: &[Voice]| Jets::default().rim(&c, voices).iter().any(|r| r[1] > 0.0);
        assert!(!blows(&[]) && blows(&[Voice::sounding(0, 60.0, 1.0)]));
    }

    /// As many as asked at any number, still spread round the rim, and those that blow stay in place.
    #[test]
    fn as_the_music_moves_their_number_jets_come_and_go_between_the_others() {
        let blowing = |now: f32| {
            let c = Control {
                now,
                life: None,
                ..EVEN
            };
            Jets::default().jets(&c)
        };
        let sum = |j: &[Jet]| j.iter().map(|j| j.strength).sum::<f32>();
        for now in [0.0, 0.4, 5.0, 12.0, 17.5, 24.0, 40.0] {
            assert!((sum(&blowing(now)) - now).abs() < 1e-3, "{now}");
        }
        let twice: Vec<f32> = blowing(24.0).iter().map(|j| j.at).collect();
        for j in blowing(12.0) {
            assert!(twice.iter().any(|at| (at - j.at).abs() < 1e-5));
        }
        let mut twice = twice;
        twice.sort_by(f32::total_cmp);
        assert!(twice
            .windows(2)
            .all(|p| (p[1] - p[0] - 1.0 / 24.0).abs() < 1e-5));
    }

    #[test]
    fn a_random_number_of_jets_wanders_about_the_one_set() {
        let c = Control {
            random: Random {
                count: 1.0,
                ..Random::default()
            },
            ..EVEN
        };
        let mut jets = Jets::default();
        let numbers: Vec<f32> = (0..40_000)
            .map(|step| {
                jets.advance(&c, 0.05 * step as f64);
                jets.number(&c)
            })
            .collect();
        let mean = numbers.iter().sum::<f32>() / numbers.len() as f32;
        assert!((mean - 12.0).abs() < 0.8, "{mean}");
        let most = numbers.iter().copied().fold(0.0, f32::max);
        let least = numbers.iter().copied().fold(f32::MAX, f32::min);
        assert!(least < 2.0 && most > 22.0 && most <= 24.0, "{least} {most}");
        assert_eq!(jets.number(&EVEN), 12.0);
    }

    #[test]
    fn a_jet_as_wide_as_width_is_as_fast_whatever_thinner_is_faster_says() {
        let fast = Control {
            faster: 1.0,
            ..EVEN
        };
        let (a, b) = (at(&EVEN, 1.0).jets(&EVEN), at(&fast, 1.0).jets(&fast));
        assert!(a.iter().zip(&b).all(|(a, b)| a.strength == b.strength));
    }
}
