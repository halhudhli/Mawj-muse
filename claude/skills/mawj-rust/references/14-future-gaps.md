# 14 — Things that are easy to miss (check before calling a phase done)

## Product

- Offline: cached home/library, downloaded subtitles, clear offline UI.
- Downloads for offline viewing (debrid/direct only, storage quota,
  resume, Wi-Fi-only switch) — decide scope with the owner.
- Parental controls: profile PIN already server-verified; add content
  rating filters per profile if kids profiles exist.
- Multi-profile edge cases: switching mid-playback, per-profile caches,
  per-profile switches.
- Search: Arabic normalisation (hamza/alef variants, ta marbuta, diacritics,
  Arabic-Indic digits), transliteration of Latin titles.
- Dates: Gregorian + optional Hijri display; time zones for EPG/upcoming.
- Notifications: release reminders, next episode; respect POST_NOTIFICATIONS.
- In-app update notice (ReleaseNotifier) that links to the latest APK.
- Empty-account onboarding: no addons configured → explain how to add
  them in Nuvio.

## Engineering

- Battery/thermal: long playback and scrolling at 165 Hz; drop to 120 Hz
  or 60 Hz when idle/thermal state is high.
- Storage full: cache writes fail gracefully; settings show usage.
- Network changes: Wi-Fi ↔ mobile, captive portals, VPN, IPv6-only.
- Clock skew: token expiry checks tolerate device clock errors.
- Large accounts: thousands of library items, dozens of addons — cap and
  paginate; never O(n²) under a lock.
- Accessibility: contrast, font scale, reduce motion, TalkBack once Slint
  a11y is enabled.
- Localisation: all strings in `strings.slint`; plan for English later
  without hard-coded Arabic in Rust.
- App size: track APK size per release; strip symbols; one ABI (arm64-v8a).
- Crash-free soak with screen-off/on, PiP, Bluetooth audio, HDMI out.

## Platforms later (after tablet gates)

- Android TV: D-pad focus model (focus/open maps naturally), 10-foot UI,
  leanback launcher, no touch assumptions. Re-run Phase 0 on TV hardware.
- Windows: Slint desktop backend + libmpv (gpu-next vo), file paths,
  installer/signing.
- Apple: Slint on iOS is limited; evaluate before promising. Re-run Phase 0.

## Legal/ops

- GPL source availability, attribution screens, third-party licence texts.
- No bundled media; P2P phase needs an explicit switch and the owner's
  decision.
