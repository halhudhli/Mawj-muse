# Motion icons and openers (الأشكال المتحركة والافتتاحيات)

Mawj has two kinds of moving shapes. Both are part of the look and must be ported exactly.

## 1. Animated icons (33) — `MawjMotionIcon`
- Source: Gentleface animated icons, MIT, © andaja. Files: Mawj
  `composeResources/files/motion/*.svg` (copied to `claude/reference/motion/` with LICENSE.txt).
- Each icon is a 16×16 SVG animated with SMIL (`<animate>`, `<animateTransform>`,
  `<animateMotion>`, clip paths, masks). Mawj reads the SVG once and draws it at any time `t`
  (`core/ui/MawjMotionIcon.kt`, ~400 lines). Rest pose = t 0.
- Port: the same interpreter in Rust (parse once, evaluate at `t`, output path commands +
  transforms), drawn by a Slint `Path` whose `commands` are updated from Rust while playing.
  Do NOT convert to GIF/Lottie/sprite sheets (timing and tint would drift).
- Tint = the colour Mawj passes (gold when selected, muted otherwise).
- Switch: «أيقونات متحركة» (`mawjAnimatedIcons`). Off, or TV light mode → icon stays still at t 0.
- Play window per icon `[start, end, full]` seconds (from `MawjMotion.frames`):

| icon | start | end | full |
|---|---|---|---|
| home-write | .25 | 2.25 | 2.9 |
| clapperboard-clap | .3 | 1.6 | 2.4 |
| tv-channel | .25 | 3.2 | 3.6 |
| sparkles-spark | .3 | 1.95 | 2.8 |
| bookmarks-cycle | .2 | 2.1 | 3 |
| search-scan | .25 | 2.6 | 3 |
| book-open-turn | .25 | 2.3 | 3.2 |
| radio-tower-broadcast | .25 | 2.3 | 3.2 |
| film-advance | .25 | 1.6 | 2.6 |
| clock-spin | .25 | 3.35 | 3.6 |
| calendar-flip | .25 | 2.2 | 3 |
| popcorn-pop | .2 | 2.2 | 2.8 |
| monitor-share-flick | .25 | 1.65 | 2.6 |
| podium-rise | .3 | 2.4 | 3.2 |
| replay-rewind | .25 | 2.4 | 3 |
| monitor-play-video | .25 | 3 | 3.2 |
| dice-tumble | .2 | 2.85 | 3.2 |
| ship-wheel-spin | .25 | 2.7 | 3.2 |
| remote-control-fire | .25 | 2.75 | 3.2 |
| baby-rock | .25 | 2 | 2.6 |
| eye-hide | .25 | 1.96 | 4.2 |
| user-switch-swap | .25 | 1.55 | 2.6 |
| champagne-glasses-clink | .2 | 2.3 | 3 |
| brush-paint | .25 | 2.7 | 3.2 |
| puzzle-plug | .2 | 2.75 | 3 |
| play-circle-start | .3 | 2 | 2.8 |
| link-connect | .25 | 1.8 | 2.6 |
| bell-ring | .2 | 1.5 | 2.6 |
| sync-chase | .25 | 2 | 3 |
| sliders-move | .3 | 2.4 | 3 |
| download-absorb | .2 | 2 | 2.8 |
| info-drop | .2 | 2.2 | 3 |

Playback rules (from `MawjMotionIcon`):
- "once": jump to `start`, play linearly to `end`, snap back to 0.
- First appearance does not play, unless `playOnAppear`.
- `loop`: plays 0 → full repeatedly.
- `startDelayMs` lets a group move one after another.

Where Mawj uses them:
- **Side rail** (`LuxoNavRail.kt`, `MainTabsDestination.kt`), 23 dp, plays once when a tab becomes
  selected: الرئيسية home-write · أفلام clapperboard-clap · مسلسلات tv-channel · أنمي sparkles-spark ·
  قوائمي bookmarks-cycle · بحث search-scan · المكتبة book-open-turn · البث المباشر radio-tower-broadcast.
- **Profile hub halls and «أدوات موج»** (`LuxoProfileHub.kt`), 20 dp inside a 38 dp box (radius 12,
  gold 12 %), `playOnAppear`, delay `250 + 140 × (index mod 12)` ms. By title:
  ذوقي sparkles-spark · السلاسل film-advance · كم عندي وقت clock-spin · تقويم الأنمي calendar-flip ·
  ماذا نشاهد معاً popcorn-pop · الشاشة الثانية monitor-share-flick · ترتيبي الخاص podium-rise ·
  ما بدأته ولم يكتمل replay-rewind · يوتيوب monitor-play-video · خمّن العمل dice-tumble ·
  عجلة الاختيار ship-wheel-spin · التحكم بالشاشة remote-control-fire · ملف الأطفال baby-rock ·
  الوضع الخاص eye-hide · الحساب user-switch-swap · سهرة جماعية champagne-glasses-clink ·
  المظهر brush-paint · المحتوى puzzle-plug · التشغيل play-circle-start · التكاملات link-connect ·
  الإشعارات bell-ring · التتبع sync-chase · متقدم sliders-move · التحديثات download-absorb · حول info-drop.

## 2. Openers (6) — `features/splash/MawjIdents.kt`
Drawn with Canvas (no video). Chosen in Settings → شاشة الدخول; default طلوع القمر; «عشوائي» and
«بدون افتتاحية» also exist; on TV default is off.

| style | Arabic title | length | what happens |
|---|---|---|---|
| Moonrise | طلوع القمر | 5.0 s | gold moon rises behind the sea in a starry night, light reflects on the waves, a play button is carved in it, «مَوج» appears |
| Strands | شرائط الضوء | 4.4 s | the moon glows, then bursts into a curtain of gold and turquoise light strands that close back into the logo |
| Searchlights | الكشّافات | 4.6 s | searchlights sway over a misty sea, then all meet on the moon, it glows, the name appears |
| Pulse | النبض | 4.2 s | violet and blue light pulses spread in the dark, a cinematic glare line reveals the logo |
| Glass | الزجاج | 4.4 s | a glass pane turns and shines in light, moon and waves inside it, its reflection below |
| Curtains | الستائر الملوّنة | 4.0 s | curtains in sea and moon colours slide away one by one, then a wave is drawn under the name |

Port each `@Composable` ident in MawjIdents.kt shape by shape (positions, colours, easing, timings)
to a Slint component driven by one time property; compare frame stills at 0 %, 25 %, 50 %, 75 %, 100 %.

## 3. Other moving shapes to keep
- Sea background: five wave layers drifting 14–24 s, gold crests (see main skill).
- Theatre curtain reveal when opening a company/channel page (seen in the owner's screen recording).
- Membership card shine/tilt in «ذوقي».
- Optional background video `files/worlds/sea.mp4` behind switch «خلفية فيديو».
