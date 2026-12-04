# Feature parity

Which features each app has, and which gaps can close. Mainly oryx (Android) against
oryx-win (Windows); Linux gets a column once it starts. This is the one parity doc for
Olex's apps: oryx and oryx-win keep none of their own.

✅ has it · 🌿 on an open branch · ❌ missing (a gap) · n/a doesn't apply to that platform · ❔ not checked

Checked on 2026-12-04 against each repo's `main` (oryx `91173a5`, oryx-win `a14d0ad`).
Rows marked ❌ are what a read of the code found, to be confirmed by Olex. Module names the
`modules` module the feature is (or could become, "candidate") when both apps have it.

oryx-win has two launchers on the same library and settings file: the GPUI Oryx and Oryx (Rune),
which grows beside it (`rune/README.md`). The oryx-win column is the GPUI Oryx; Rune has a
subset of its Settings for now.

## Summary

- **oryx-win is ahead on look and on answers:** the goo tab, glow, click sounds, shape
  morphing, the answer popup's page view, search by meaning across apps and settings, and the
  Look page. All of these could come to Android.
- **oryx is ahead on deck power and AI depth:** chains with ★, Wait steps, Assistants and
  Personal sources. All of these could come to Windows.
- **Each has things the other can't have**, listed in the last two tables.

## Both have it

| Feature | Module | Notes |
|---|---|---|
| App search, ranked by name and initials | candidate | win `search.rs` "ranked as the Android app does" |
| Deck of items that take typed text to apps | candidate | win `deck.rs` ported from `DeckItem.kt`/`Actions.kt` |
| Saved text items | | deck item "Text" on both |
| Copy, Share and Link deck items | | |
| Settings pages as deck items | | Android settings pages; Windows Settings and Control Panel |
| `!` commands | | Termux on Android, the chosen shell on Windows |
| Calculator | quickcalc | win `calc.rs` ported from `Calculator.kt` |
| Unit and currency conversion | quickcalc | same rate source |
| Timers from typed lengths | quickcalc | win `duration.rs` ported from `parseDuration` |
| Search suggestions (Google) | | same endpoint |
| Screenshots | | deck item; Android takes them through its accessibility service |
| Per-item icons (default, another app's, emoji or letters) | | Android adds icon packs, Windows icon files |
| Offline sources (Kiwix / Wikipedia ZIM) | candidate | catalog and mirrors in both |
| Local AI answers | | on-device on Android, `llama-server` on Windows |
| Deep answers (many sources in the background) | | |
| Answer history, searchable | candidate | format could be shared |
| Answers searched by meaning (embeddings) | | |

## Gaps either app could close

| Feature | oryx (Android) | oryx-win (Windows) | Module | Notes |
|---|---|---|---|---|
| Chains: several deck steps in a row, saved with ★ | ✅ | ❌ | | |
| Wait step inside a chain | ✅ | ❌ | | comes with chains |
| Assistants (sources in priority order, own model and instructions, templates) | ✅ | ❌ | | win has only a wait-before-answer setting |
| Personal sources (own folders indexed, PDFs, summaries) | ✅ | ❌ | | win's Sources page has ZIM books only |
| Goo marker on the chosen tab | ❌ | ✅ | engine | the engine already has an Android bridge |
| Click sounds (synth) | ❌ | ✅ | engine | |
| Glow inside panels | ❌ | ✅ | glow | ported from swipely |
| Rounded-shape morphing for buttons and panels | ❌ | ✅ | | win `shape.rs` |
| Answer popup page view (web page, offline article) | ❌ | ✅ | | WebView2 on Windows; Android has WebView. Keeps no sign-ins |
| Apps and settings found by meaning | ❌ | ✅ | | oryx's embeddings serve answers only |
| Separate popup and answer-window models | ❌ | ✅ | | oryx picks a model per Assistant instead |
| Look settings (theme, corners, tile size, gaps) | ❌ | ✅ | | oryx uses the Material theme |

## Android only, by platform

| Feature | Why Windows doesn't have it |
|---|---|
| Contacts in search | Windows has no common contacts store |
| Icon packs | a launcher convention on Android; Windows uses icon files instead |
| Phone buttons as deck items (Home, Back, Recents, Notifications, Split screen) | phone navigation. Windows has its own buttons (Lock, volume…) as searchable Shortcuts |
| Flashlight | no torch on a PC |
| Fill the box (Gemini and other apps' share targets) | Olex's rule for oryx-win: never paste into other apps |
| Works beside the normal launcher, kept out of Recents | how Android apps stay warm |

## Windows only, by platform

| Feature | Why Android doesn't have it |
|---|---|
| Global hotkey, tray icon, hotkey taps | Android opens apps from the launcher, not a key |
| Shortcut remaps, wheel stepping | Android can't remap keys system-wide without root |
| Windows buttons (Lock, Sleep, Play/Pause, volume) as Shortcuts | Android's equivalents are the phone buttons above |
| Presence (IR camera dims and locks) | 🌿 `presence`; needs a Windows Hello camera |
| Self-update, start at login | Android gets builds through Obtainium |
| A shared local AI server other apps can use | `llama-server` keeps running after Oryx quits; Android runs the model inside Oryx |
| A second launcher to compare (Oryx (Rune)) | a Windows experiment, not a feature to port |

## Shared visuals (swipely ↔ oryx ↔ oryx-win)

| Feature | swipely | oryx | oryx-win | Module |
|---|---|---|---|---|
| Glow / lamp | ✅ | ❌ | ✅ | glow |
| Goo dot and its liquid | ✅ | ❌ | ✅ | engine |
| Click sounds (synth) | ✅ | ❌ | ✅ | engine |
