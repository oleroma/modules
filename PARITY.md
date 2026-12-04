# Feature parity

Which features each app has. Mainly oryx (Android) against oryx-win (Windows);
Linux gets a column once it starts.

✅ has it · 🌿 on an open branch · ❌ missing (a gap) · n/a doesn't apply to that platform · ❔ not checked

First filled on 2026-11-30 from a read of each repo's `main` (oryx `0d6f8ff`,
oryx-win `ad9967b`); checked again on 2026-12-04 (oryx `c7f347d`, oryx-win `882194d`).
Rows marked ❌ are what the code scan found, to be confirmed by Olex.

oryx-win has two launchers on the same library and settings file: the GPUI Oryx and Oryx (Rune),
which grows beside it (`rune/README.md`). The oryx-win column is the GPUI Oryx; Rune has a
subset of its Settings for now.

## oryx vs oryx-win

| Feature | oryx (Android) | oryx-win (Windows) | Module | Notes |
|---|---|---|---|---|
| App search, ranked by name and initials | ✅ | ✅ | candidate | win `search.rs` "ranked as the Android app does" |
| Deck of items that take typed text to apps | ✅ | ✅ | candidate | win `deck.rs` ported from `DeckItem.kt`/`Actions.kt` |
| Chains: several deck steps in a row, saved with ★ | ✅ | ❌ | | |
| Saved text items | ✅ | ✅ | | deck item "Text" |
| `!` commands | ✅ Termux | ✅ shell | | |
| Calculator | ✅ | ✅ | quickcalc | win `calc.rs` ported from `Calculator.kt` |
| Unit and currency conversion | ✅ | ✅ | quickcalc | same rate source |
| Timers from typed lengths | ✅ | ✅ | quickcalc | win `duration.rs` ported from `parseDuration` |
| Search suggestions (Google) | ✅ | ✅ | | same endpoint |
| Contacts | ✅ | ❌ | | Windows has no common contacts store |
| Icon packs | ✅ | n/a | iconpacks | win uses icons from files instead |
| Offline sources (Kiwix / Wikipedia ZIM) | ✅ | ✅ | candidate | catalog and mirrors in both |
| Local AI answers | ✅ on-device | ✅ llama-server | | different engines, same idea |
| Deep answers (many sources in the background) | ✅ | ✅ | | |
| Answer history, searchable | ✅ | ✅ | candidate | format could be shared |
| Search by meaning (embeddings) | ✅ | ✅ | | |
| Assistants (sources in priority order, templates) | ✅ | ❌ | | win has only a wait-before-answer setting |
| Personal sources (own folders indexed, PDFs, summaries) | ✅ | ❌ | | |
| Screenshots | ✅ accessibility | ✅ | | deck item "Screenshot" |
| Glow inside panels | ❌ | ✅ | glow | ported from swipely |
| Goo marker on the chosen tab | ❌ | ✅ | engine | the shared engine's liquid in the tab's frame |
| Rounded-shape morphing for buttons and panels | ❌ | ✅ | | win `shape.rs`; no morphing found in oryx |
| Answer popup page view (web page, offline article) | ❌ | ✅ | | WebView2 on Windows; no WebView found in oryx |
| Settings pages in search | n/a | ✅ | | Windows Settings and Control Panel |
| Shortcut remaps, hotkey taps, wheel stepping | n/a | ✅ | | Windows input |
| Presence (IR camera dims and locks) | n/a | 🌿 `presence` | | |
| Self-update, start at login | n/a | ✅ | | |

## Shared visuals (swipely ↔ oryx-win)

| Feature | swipely | oryx | oryx-win | Module |
|---|---|---|---|---|
| Glow / lamp | ✅ | ❌ | ✅ | glow |
| Goo dot and its liquid | ✅ | ❌ | ✅ | engine |
| Click sounds (synth) | ✅ | ❌ | ✅ | engine |
