# Material: the liquid's physics

Port of swipely `data/LiquidPhysics.kt` (`engine::material::LiquidPhysics`): the liquid's settings
(density %, viscosity step, flow index n in hundredths, temperature °C, slip %, grip %, eddies %)
and what they make of its motion (`fluid::SurfaceMotion`), as swipely's `ItemStyle.gooSurfaceMotion`:

- cP = 10^(viscosity / 25), viscosity in -50..100; thin = 30 / cP; rho = density / 100 in 0.3..3.
- slosh = slip / 100; settle = 3000 · rho · √thin ms, past 15,000 a tenth as fast, in 80..45,000;
  inertia = 700 · rho ms; curve = (n − 1) · 1.5; drift = temperature / 20 · thin^0.25 in 0..4;
  turbulence = 0.6 · (rho · thin)^0.35, past 1.5 at 0.18 of the rate, times eddies / 100, in 0..3;
  drive = grip / 100 / √rho.

The same `f32` maths and `Math.pow` on doubles. Checked by `material.rs`'s tests.
