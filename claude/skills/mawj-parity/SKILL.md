---
name: mawj-parity
description: Use when porting any Mawj feature or screen to mawj-rust: how to read the Kotlin code as a specification, write a behaviour card, keep texts/switches identical, track PARITY.md, and prove parity on the tablet.
---

# Mawj → mawj-rust parity method

Source of truth: `halhudhli/mawj` at commit `28fa0ca` (pin it; re-pin only
on purpose). Kotlin lives in `composeApp/src/commonMain/kotlin/com/nuvio/app/`
(`features/*`, `core/*`) and `composeApp/src/androidMain` (platform code).

## Where things are in Mawj
| Need | Look in |
|---|---|
| Feature switches (names, Arabic labels, descriptions, defaults) | `LuxoFeatures` (data class) and `LuxoFeatureSwitches.kt` (rows) |
| Arabic UI strings | `composeApp/src/commonMain/composeResources/values-ar/strings.xml` (+ `values/` for keys) and literal strings in `features/luxo/*` |
| Theme, colours, typography, sea | `DESIGN.md`, `core/ui/ThemeColors.kt`, `core/ui/MawjStage.kt`, `design/` |
| Sounds | `SOUNDS-CREDITS.md`, `MawjSounds` / `MawjSoundPlayer`, android `res/raw` |
| Navigation and tabs | `App.kt`, `RootTabHost.kt`, `MainTabsDestination.kt`, `*Destinations.kt` |
| Title page section order | the details screen in `features/details/` (hero → actions → meta → production → cast → media hub → trailers → seasons/episodes → extra info → rails) |
| Player | `features/player/` (+ androidMain player code) |

## For every feature: three steps
1. **Read** the Kotlin files for the feature and write
   `parity/<feature>.md`:
   ```
   # <feature>
   Source: <paths in mawj@28fa0ca>
   Switch: <LuxoFeatures field> — «<Arabic label>» — default <on/off>
   What the user sees: <screens, order, states: loading/empty/error/offline>
   Data: <endpoints, caches, refresh rules>
   Texts (verbatim Arabic): «…», «…»
   Edge cases: <…>
   Differences allowed: <only internal ones>
   ```
2. **Build** from the card (Rust crate + Slint screen), not from the Kotlin.
3. **Record** one row in `PARITY.md`:
   | feature | mawj source | switch | crate | status (card/built/verified) | tablet-tested (date, version) |

## Rules
- Texts and switch labels are copied **verbatim** from Mawj (they already
  follow the formal impersonal Arabic rule and «موج» without «ال»). If a Mawj
  text breaks the rule, keep it identical and list it for the owner.
- Same defaults, same order of screens and sections, same behaviours. Any
  visible difference is recorded in the card and asked about.
- Do not port Mawj's known mistakes: blocking string reads during
  composition (ANR), TextureView/copy video paths, live hwdec switch.
- Kotlin-only libraries (Compose, Coil, Ktor) are replaced by Rust/Slint
  equivalents; their *behaviour* must match. Java-usable libraries that Mawj
  depends on (Media3/ExoPlayer, mpv-android-lib) are kept and driven from
  the Java layer, so playback behaves exactly as in Mawj.
- Nothing is added or dropped: features Mawj has (Trakt, Simkl, wetrakr,
  Discord, party, Stalker portals…) are ported as they are.
- "Verified" means tested by the owner on the tablet, never the emulator.

## Progress report (every release)
- Count of PARITY.md rows by status, per phase.
- List of rows that changed this release, with test steps for the owner.
