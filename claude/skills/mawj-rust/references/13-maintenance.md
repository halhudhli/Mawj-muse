# 13 — Maintenance and long-term upkeep

## Dependency upgrades (one at a time, each its own release)

- **Slint** is pinned exactly (`=x.y.z`, crate + slint-build + backend).
  Upgrade: read the changelog, bump all three together, rebuild, run the
  perf lab and the regression list (10). Never float the version.
- **libmpv AAR**: check codec/TLS changes; re-verify `current-vo`,
  `hwdec-current`, sync_file soak, and HTTPS playback.
- **ureq/rustls/serde/decoders**: `cargo update -p <crate>`, tests, soak.
- **AGP/Gradle/NDK/JDK**: change `ci/versions.conf` + Gradle files; read
  AGP release notes for the minimum Gradle; NDK keeps 16 KB page alignment.
- Monthly: `cargo outdated`-style review and RustSec advisories
  (`cargo audit` can run in CI as a non-blocking step).

## Android platform changes

- On every targetSdk bump or new Android release on the tablet: re-read
  behaviour changes (foreground services, background starts, insets,
  predictive back, permissions, intents), then run full acceptance.
- Keep minSdk 35 unless a port requires lowering it (then re-test JNI and
  surface behaviour on the lowest version).

## External API drift

- TMDB, Nuvio, addons, Jikan/AniList, Wikidata, MusicBrainz, Xtream panels
  change without notice. Defensive parsing + fixtures + a "source health"
  section in Diagnostics (last success time, last error tag per source).
- When an addon breaks, the rest of the app must keep working; show which
  addon failed by name.

## Data and cache migrations

- Every persisted file carries a version. On mismatch: migrate if cheap,
  otherwise discard and refetch. Never crash on old data.
- Keystore keys can be invalidated (device security change): detect,
  wipe the secure slots, ask to log in again with a clear message.
- Cache budgets enforced on startup (images 512 MB LRU; JSON caches small).

## Backups and recovery

- Before enabling any write-back to Nuvio: export the current state and
  keep it on device + shareable.
- Settings export/import (switches, preferences, no secrets) as a file.
- Keep the release keystore backed up offline (losing it forces reinstall).

## Repo hygiene

- Split large files before they become unreadable (player.rs).
- Keep PLAN.md, acceptance docs, THIRD_PARTY.md and README current with
  each phase; stale docs mislead the next reviewer.
- Every merged change: what/why in the commit message; no secrets.
