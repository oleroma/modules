//! The liquid's material: what its settings (density, viscosity, flow index, temperature, slip,
//! grip, eddies) make of how it moves ([`fluid::SurfaceMotion`]).
//!
//! Port of swipely `data/LiquidPhysics.kt`, the same `f32` maths (Kotlin's `Float.pow` is
//! `Math.pow` on doubles), so the same settings give swipely's numbers. Its texts stay in each app.

use crate::fluid::SurfaceMotion;
use crate::jm;

/// The liquid's physical settings, as swipely's Settings → Goo has them (its integer steps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiquidPhysics {
    /// Density, % of water's.
    pub density: i32,
    /// Viscosity as a log step: `10^(step / 25)` cP.
    pub viscosity: i32,
    /// Flow index n, in hundredths (100 plain, more thickens when stirred hard).
    pub flow: i32,
    /// Temperature, °C (0..100).
    pub temperature: i32,
    /// Slip against its walls, % (swipely's Slosh).
    pub slip: i32,
    /// How firmly a finger grips it, % (swipely's Slosh direction).
    pub grip: i32,
    /// How much of the eddies its density and thinness give it, %.
    pub eddies: i32,
}

impl Default for LiquidPhysics {
    fn default() -> Self {
        LiquidPhysics {
            density: Self::DENSITY,
            viscosity: Self::VISCOSITY,
            flow: Self::FLOW,
            temperature: Self::TEMPERATURE,
            slip: 0,
            grip: Self::GRIP,
            eddies: Self::EDDIES,
        }
    }
}

fn pow(a: f32, b: f32) -> f32 {
    (a as f64).powf(b as f64) as f32
}

fn knee(v: f32, at: f32, past: f32) -> f32 {
    if v <= at {
        v
    } else {
        at + (v - at) * past
    }
}

impl LiquidPhysics {
    pub const DENSITY: i32 = 100;
    pub const MIN_DENSITY: i32 = 30;
    pub const MAX_DENSITY: i32 = 300;
    pub const VISCOSITY: i32 = 37;
    pub const MIN_VISCOSITY: i32 = -50;
    pub const MAX_VISCOSITY: i32 = 100;
    pub const EDDIES: i32 = 100;
    pub const MAX_EDDIES: i32 = 200;
    pub const MAX_TURBULENCE: f32 = 3.0;
    const TURBULENCE_KNEE: f32 = 1.5;
    const TURBULENCE_PAST: f32 = 0.18;
    const SETTLE_KNEE: f32 = 15000.0;
    const SETTLE_PAST: f32 = 0.1;
    pub const FLOW: i32 = 140;
    pub const MIN_FLOW: i32 = 50;
    pub const MAX_FLOW: i32 = 200;
    pub const TEMPERATURE: i32 = 20;
    pub const GRIP: i32 = 80;
    const REF_CP: f32 = 30.0;

    /// Centipoise for a viscosity step.
    pub fn cp_of(step: i32) -> f32 {
        pow(
            10.0,
            step.clamp(Self::MIN_VISCOSITY, Self::MAX_VISCOSITY) as f32 / 25.0,
        )
    }

    fn rho(&self) -> f32 {
        self.density.clamp(Self::MIN_DENSITY, Self::MAX_DENSITY) as f32 / 100.0
    }

    pub fn cp(&self) -> f32 {
        Self::cp_of(self.viscosity)
    }

    fn thin(&self) -> f32 {
        Self::REF_CP / self.cp()
    }

    pub fn slosh(&self) -> f32 {
        self.slip.clamp(0, 100) as f32 / 100.0
    }

    pub fn settle_ms(&self) -> f32 {
        jm::coerce(
            knee(
                3000.0 * self.rho() * jm::sqrt(self.thin()),
                Self::SETTLE_KNEE,
                Self::SETTLE_PAST,
            ),
            80.0,
            45000.0,
        )
    }

    pub fn inertia_ms(&self) -> f32 {
        700.0 * self.rho()
    }

    pub fn curve(&self) -> f32 {
        (self.flow.clamp(Self::MIN_FLOW, Self::MAX_FLOW) as f32 / 100.0 - 1.0) * 1.5
    }

    pub fn drift(&self) -> f32 {
        jm::coerce(
            self.temperature.clamp(0, 100) as f32 / 20.0 * pow(self.thin(), 0.25),
            0.0,
            4.0,
        )
    }

    pub fn turbulence(&self) -> f32 {
        jm::coerce(
            knee(
                0.6 * pow(self.rho() * self.thin(), 0.35),
                Self::TURBULENCE_KNEE,
                Self::TURBULENCE_PAST,
            ) * self.eddies.clamp(0, Self::MAX_EDDIES) as f32
                / 100.0,
            0.0,
            Self::MAX_TURBULENCE,
        )
    }

    pub fn drive(&self) -> f32 {
        self.grip.clamp(0, 200) as f32 / 100.0 / jm::sqrt(self.rho())
    }

    /// How it moves, as swipely's `ItemStyle.gooSurfaceMotion` makes it: with Slosh size
    /// `finer` (0..1) and the body's Squash `squash` (0..1).
    pub fn motion(&self, finer: f32, squash: f32) -> SurfaceMotion {
        SurfaceMotion {
            slosh: self.slosh(),
            settle_ms: self.settle_ms(),
            curve: self.curve(),
            inertia_ms: self.inertia_ms(),
            drift: self.drift(),
            turbulence: self.turbulence(),
            finer,
            drive: self.drive(),
            squash,
        }
    }
}

/// One design unit (a CSS px, a dp) on the screen, mm: Android's dp is 1/160 inch.
pub const MM_PER_DIP: f32 = 25.4 / 160.0;
/// Gravity, mm a second².
pub const GRAVITY_MM: f32 = 9810.0;

/// The liquid as a real layer: what the fluid on the graphics card is stepped from, every number
/// in real units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Density, times water's.
    pub density: f32,
    /// Viscosity at 20 °C, centipoise (mPa·s; water 1).
    pub cp: f32,
    /// Flow index n: 1 plain, below thins when stirred hard, above thickens.
    pub flow_index: f32,
    /// Temperature, °C: warmer is thinner, as water is.
    pub temperature: f32,
    /// How deep the layer is at rest, mm: the glass under it drags it (3 ν / d²) and its weight
    /// sets how fast its waves run (√(g d)).
    pub depth: f32,
    /// Compressibility, 0 to 1: how much it heaps up where pushed. 0 sealed (it never piles up);
    /// above, a layer `depth` deep held flat by a weight that compressibility takes away: its
    /// waves run at √(g d / (1 + 99 c)), at 1 a tenth as fast as water's. (A real 5 mm layer of
    /// water heaps a hundredth as high as the processor's liquid did; 1 heaps as that did.)
    pub compress: f32,
}

impl Layer {
    /// Water's viscosity falls by this, kelvin, in exp(B (1 / T − 1 / 293.15 K)) (Andrade): 1.0
    /// cP at 20 °C, 0.28 at 100 °C.
    const ANDRADE_K: f32 = 1740.0;
    /// How much easier than water's it heaps at compressibility 1.
    const SOFTEST: f32 = 99.0;

    /// How thick it flows, mm² a second (kinematic viscosity: centipoise over density, at its
    /// temperature).
    pub fn nu(&self) -> f32 {
        let t = self.temperature.clamp(0.0, 100.0) + 273.15;
        let warm = (Self::ANDRADE_K * (1.0 / t - 1.0 / 293.15)).exp();
        self.cp.max(1e-3) * warm / self.density.max(0.05)
    }

    /// How fast the glass under it slows it, a second: a layer `depth` deep sliding over a wall
    /// (its flow parabolic, the top free) loses 3 ν / d² of its speed a second.
    pub fn drag(&self) -> f32 {
        3.0 * self.nu() / (self.depth.max(0.05) * self.depth.max(0.05))
    }

    /// How fast its waves run, mm a second; 0 sealed.
    pub fn wave(&self) -> f32 {
        if self.compress <= 0.0 {
            return 0.0;
        }
        (GRAVITY_MM * self.depth.max(0.05) / (1.0 + Self::SOFTEST * self.compress.min(1.0))).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_give_swipelys_numbers() {
        let p = LiquidPhysics::default();
        // 10^(37/25) cP, about 30.2: almost the reference thickness.
        assert!((p.cp() - 30.199517).abs() < 1e-3, "{}", p.cp());
        assert!((p.settle_ms() - 2990.074).abs() < 0.01, "{}", p.settle_ms());
        assert_eq!(p.inertia_ms(), 700.0);
        assert!((p.curve() - 0.6).abs() < 1e-6);
        assert!((p.drift() - 0.998344).abs() < 1e-5, "{}", p.drift());
        assert!(
            (p.turbulence() - 0.598610).abs() < 1e-5,
            "{}",
            p.turbulence()
        );
        assert!((p.drive() - 0.8).abs() < 1e-6);
        assert_eq!(p.slosh(), 0.0);
    }

    #[test]
    fn settings_are_clamped_and_knees_soften() {
        let thick = LiquidPhysics {
            viscosity: 500,
            density: 1000,
            ..LiquidPhysics::default()
        };
        assert_eq!(thick.cp(), LiquidPhysics::cp_of(100));
        assert!(thick.settle_ms() >= 80.0);
        let thin = LiquidPhysics {
            viscosity: -50,
            density: 300,
            eddies: 200,
            ..LiquidPhysics::default()
        };
        assert!(thin.settle_ms() <= 45000.0 && thin.settle_ms() > 15000.0);
        assert!(thin.turbulence() <= LiquidPhysics::MAX_TURBULENCE);
        let m = thin.motion(0.4, 0.3);
        assert_eq!(
            (m.finer, m.squash, m.settle_ms),
            (0.4, 0.3, thin.settle_ms())
        );
    }
}
