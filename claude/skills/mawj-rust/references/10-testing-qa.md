# 10 — Testing and acceptance

## Automated (CI, every push)

- `cargo test --lib` in `crates/`: parsers (manifest, catalog, meta,
  streams, subtitles, M3U, XMLTV, Xtream), URL encoding, scoring, delta
  merges, cache versioning, TMDB image selection, Arabic labels.
- `scripts/scan_secrets.py`: blocks keys/tokens/URLs with credentials.
- Add a regression fixture for every parsing or ranking bug.
- Slint: compile-time checks via `slint-build`; keep logic out of .slint.

## Owner acceptance (the only device testing)

- Each phase has `PHASE-N-ACCEPTANCE.md` with numbered steps, expected
  result, and measurable criteria (values read from HUD/diagnostics).
- Steps are written for a tablet-only owner: where to tap, what should
  appear, what to export. No adb, no PC.
- Standard rounds per release: install/update, login/profile/PIN, home
  cold/warm, scroll, title page, sources, play debrid + direct, subtitles
  Arabic SRT/ASS, resume, PiP, background/foreground, live TV channel,
  EPG, 60-min soak with watchdog export.

## Without adb: what the app must provide

- Crash/exit reader on next launch (native crash, ANR, low memory),
  copy/share.
- Performance lab export (08).
- Player failure panel: code + last log lines (host only).
- Build info screen: versionName/Code, commit, Slint/mpv versions, device,
  Android version, 120/165 Hz state.

## Regression list (always re-check)

- Purple/green picture after decoder changes.
- sync_file/fd growth during playback (TextureView-class regressions).
- Text input in GameActivity (IME letters).
- Session lost after update (signing).
- Arabic text shaping/RTL order with numbers.
- Home scroll smoothness after adding any visual effect.
