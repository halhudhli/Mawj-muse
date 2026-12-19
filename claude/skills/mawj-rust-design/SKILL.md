---
name: mawj-rust-design
description: Use when building or changing any screen, component, motion or text in mawj-rust: Mawj's «بحر موج» identity (tokens, typography, components, home order, sea background, sounds), the Mawj motion personality translated to Slint, the touch model and the Arabic copy rules.
---

# mawj-rust design: «بحر موج»

The look must match Mawj exactly. The source of truth is Mawj's own
`DESIGN.md`, copied here as `references/DESIGN-mawj.md` (from
halhudhli/mawj@28fa0ca). Read it before any screen.

## Tokens → `ui/theme.slint` (one global, no hex in screens)
sea #070D14 · sea-raised #0D1620 · sea-card #121C26 · sea-crest #2E5470 ·
gold #D6B36A · gold-deep #A9843F · gold-light #F1DDA6 · ink #EEF2F6 ·
ink-strong #F6F1E4 · muted #A9B6C4 · faint #8796A8 · on-gold #070D14 ·
success #6FC3A5 · warning #E0A050 · danger #E0786A.
Spacing 6/10/16/22/30/48, poster-gap 22, row-gap 30, page-gutter 48.
Radius 10/14/16/20/28/pill. Shimmer colours #0F1A25 → #1D2C3B.

## Typography
- Titles: the same serif Mawj shows on the tablet (Compose
  `FontFamily.Serif` = the Android system serif). Use the system font if
  Slint can reach it; otherwise bundle the same family (OFL) and compare
  screenshots side by side with Mawj until they match.
- Body: IBM Plex Sans Arabic (OFL), tabular figures for times/counters.
- Scale from DESIGN-mawj.md (display 60, title-lg 28, title-md 22, body 15,
  label 13, caption 12).

## The sea (signature, must be cheap)
- Five wave layers drifting slowly (14–24 s cycles), fading deeper toward
  the bottom, behind every page; never inside heroes or posters.
- In Slint: pre-rendered wave images (one per layer) moved with
  translate/opacity only, driven by an animation that runs only while the
  screen is visible; pause during fast scroll; stop when reduce-motion is on.
  Never a per-frame Rust redraw. Measure: scroll p95 ≤ 8.3 ms with the sea on.

## Motion (Mawj personality: premium + calm, no bounce)
- Signature easing cubic-bezier(0.4, 0, 0.2, 1); entrances
  cubic-bezier(0.05, 0.7, 0.1, 1); exits cubic-bezier(0.3, 0, 1, 1).
- Durations: quick 150 ms, standard 300 ms, slow 500 ms; reveal
  (poster → stage) 600–900 ms but never blocking touch.
- Posters never move at rest. Stagger 30–60 ms, total < 500 ms.
- Only transforms and opacity; no animated size/clip/padding.
- Success: icon scale 1 → 1.06 → 1 (300 ms) + gold tint + sound cue if on.
- Error: horizontal shake ±8 px, 320 ms. Loading: shimmer in content shape.
- Reduce motion: skip ambient and decorative, shorten the rest.

## Components and screens
Follow DESIGN-mawj.md: poster 200 px (user choice 150/170/200/236), 2:3,
radius 16, gold rating badge; continue card 16:9 360 px with gold progress;
chips 40 px pill; primary button 50 px pill gold; cards sea-raised with
gold hairline; toast #13202D with gold border.
Home order: hero («مدّ الليلة» eyebrow, serif title, gold play) → continue
watching → mood compass → «ماذا يُشاهَد الليلة؟» → catalog rows → «الجزر» →
next-episode card. Other screens: copy order and sections from Mawj code
(skill `mawj-parity`).

## Icons and sound
- Gentleface (MIT) animated icons (33) and the six openers: exact list, play windows,
  where each is used and how to port them → `references/motion-icons-and-openers.md`.
  Player icons as in Mawj.
- Sea sound cues (open, back, add, error), CC0 sources listed in Mawj's
  SOUNDS-CREDITS.md, each behind its switch; played through Java SoundPool.

## Touch (tablet)
Targets ≥ 48 dp; back always pops; RTL rail on the right as in Mawj.
Match Mawj's existing interaction (tap opens, long-press menus) unless the
owner approves a change.

## Words
Formal Arabic, impersonal voice, no gendered address, «موج» without «ال»,
no English labels. Copy Mawj's strings verbatim.
