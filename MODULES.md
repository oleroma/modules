# Modules

Every module in this repo, its latest version and which repos use it.
Update this table in the same commit as a version bump (`<module>/VERSION`) or a change of users.

Status: **planned** (copies exist in apps, nothing extracted yet), **active**
(in this repo, at least one app uses it), **retired**.

| Module | Purpose | Languages | Version | Status | Used by |
|---|---|---|---|---|---|
| engine | Simulation engine: physics, materials, lighting, animation and sound, as swipely's goo dot does it (see `engine/PLAN.md`), and the goo's look as one shader source (AGSL, HLSL, WGSL, Rust), with live tuning from a JSON file, reloadable as a file of its own (engine.dll, pushed library); an app's whole menu drawn from a list (`engine::menu`); Goo lab, the engine live in a web page; a fluid on the graphics card (Wall's gas) | Rust (one core), Android bridge, shader generator, engine.dll, WebAssembly Goo lab | 0.78.0 | active | swipely (engine-v0.2.0, behind the Diag → Engine switch); oryx-win (moving onto it); Wall (its gas, `engine::link::gas`, from 0.19.0) |
| glow | Neon light inside a panel, worked out as light (rim, halo, bloom, OKLCH colours) | Kotlin, Rust | none | planned | copies: swipely `data/GlowModel.kt`, `data/Lamp*.kt`; oryx-win `src/glow.rs` |
| goo | The goo dot's liquid: fluid simulation, dye, sparkles, surface motion and the spring that moves it between items | Kotlin, Rust | none | planned | copies: swipely `menu/FluidSim.kt`, `menu/GooPhysics.kt`, `menu/SurfaceMotion.kt`, `data/LiquidPhysics.kt`; oryx-win `src/goo.rs`, `src/spring.rs` (branch `stable-prompt-lines`) |
| quickcalc | Typed maths, unit and currency conversion, durations, exchange-rate format | Kotlin, Rust | none | planned | copies: oryx `Calculator.kt`, `Converter.kt`, `ExchangeRates.kt`, `PhoneActions.parseDuration`; oryx-win `src/calc.rs`, `src/units.rs`, `src/duration.rs`, `src/rates.rs` |
| iconpacks | Reading installed launcher icon packs (Nova/ADW/Apex/Go) | Kotlin | none | planned | copies: swipely `catalog/IconPacks.kt`; oryx `IconPacks.kt` |

When a module becomes active, replace "copies:" with the repos and the tag
each one pins, such as `swipely (glow-v1.0.0)`.
