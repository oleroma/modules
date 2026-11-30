# Modules: the idea

## Goal
Reusable features shared across Olex's apps, so a feature is built once and used everywhere, including in future projects. Fluid (goo) and glow already moved from swipely to oryx-win. Apps that do the same job, like oryx and oryx-win, reach feature parity in phases.

Targets: Android and Windows now, Linux later, no macOS.

## Shape
- One shared repo, `oleroma/modules`, with a folder per module.
- Each module is versioned on its own, with tags such as `goo-v1.2.0`, and apps pin a tag.
- Split a module into its core logic, a small interface, thin platform adapters and config. Rendering and input stay in each app.
- Extract only what two apps already share. Don't guess at future reuse.
- swipely and oryx are Kotlin, oryx-win is Rust. So a module is a spec, shared test cases, and a Kotlin implementation and a Rust implementation that both pass those cases.

## Tracking
- `MODULES.md`: each module, its version and the repos that use it.
- `PARITY.md`: feature parity across repos, especially oryx against oryx-win.

## Candidates, in order
1. **glow**: swipely (`GlowModel`, `Lamp`) and oryx-win (`glow.rs`). It's small and merged in both, so it makes a good first module.
2. **goo**: the fluid simulation, surface motion and the spring between items. It's in swipely and in oryx-win (`goo.rs`, `spring.rs`), and should wait until oryx-win's `stable-prompt-lines` branch merges.
3. **quickcalc**: the calculator, unit and currency conversion, and timer lengths. oryx's version was ported to oryx-win.
4. **iconpacks**: swipely and oryx, both Kotlin, so the same code can be shared.
5. Later: app search ranking, the deck item format, Kiwix catalogs, the answer history format.

## Parity gaps (oryx vs oryx-win, from a code read, to confirm)
1. Windows is missing assistants (sources in priority order, templates).
2. Windows is missing personal sources (own folders, PDFs, summaries).
3. Windows is missing chains of deck steps saved with ★.
4. Android is missing glow and the goo marker.
5. Not checked yet: saved text and screenshots on Windows, shape morphing and the page view on Android.

No app code changes until Olex says go.
