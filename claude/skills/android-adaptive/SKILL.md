---
name: android-adaptive
description: Use when laying out any mawj-rust screen for the tablet (HONOR MagicPad 3, large screen, 165 Hz, Arabic RTL): window sizes, insets, rotation, refresh rate, and keeping layouts identical to Mawj.
---

# Adaptive layout for the tablet

- Target: large-screen tablet first, landscape and portrait. Match Mawj's layout at each width;
  Mawj is the reference, so measure from it, do not redesign.
- Width classes like Compose: compact < 600 dp, medium 600–840 dp, expanded > 840 dp. Use the same
  breakpoints Mawj uses (check its WindowSizeClass usage) so the same layout appears at the same width.
- Navigation rail on the start side (right in RTL) on medium/expanded, exactly as Mawj.
- RTL: the whole UI mirrors; media progress bars and video timelines follow Mawj's choice.
- Insets: respect status bar, navigation bar and display cutout. Full-screen player hides system bars
  (immersive sticky) and restores them on exit.
- Rotation and resize (split screen, freeform) must not restart playback or lose state:
  handle configChanges in the Activity and pass the new size to Slint.
- Refresh rate: request the display's highest mode for the UI; for video, match the content frame
  rate if Mawj does. Animations are time-based, never frame-count based.
- Density: Slint logical pixels = dp; pass the real scale factor from `DisplayMetrics`.
- Text scale: honour the system font scale; no fixed heights that cut text.
- Touch targets ≥ 48 dp. Keyboard and D-pad focus visible if Mawj supports them.
