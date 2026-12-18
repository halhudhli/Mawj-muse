---
name: mawj-rust
description: Use for any work on mawj-rust (temporary name): the exact-replica rebuild of the Mawj media-center app in Rust + Slint + thin Java for the owner's Android tablet. Roles, fixed decisions, architecture, video path, CI/delivery, phases and which reference to read.
---

# mawj-rust — exact replica of Mawj in Rust

Goal: rebuild **Mawj** (halhudhli/mawj, v1.0.183, commit 28fa0ca, Kotlin
Multiplatform + Compose, GPL-3.0, itself built on Nuvio Enhanced) as an
**exact replica**: same screens, features, switches, texts and look — with a
Rust core, a Slint UI and a thin Java layer. Only the inside changes.

## Roles
- **Owner**: decides; tests on the tablet only (HONOR MagicPad 3, Snapdragon
  8 Gen 3, Android 17, 165 Hz, touch). No PC, no adb. Talk to her in Saudi
  dialect, detailed, with examples.
- **Muse**: builds, pushes, releases.
- **Claude**: plans and reviews; proposals phrased as questions; no code
  pushed unless the owner asks.
- The repo lives on its own GitHub account; never mix with EMBER or Falcon.

## Fixed decisions
0. **Change nothing.** The owner wants Mawj itself, only in Rust. No new
   features, no redesign, no removed features, no "improvements" to texts
   or flows. Every visible difference is a bug unless the owner approves it.
1. Mawj's code is the **specification**: read it, write a behaviour card,
   build from the card (skill `mawj-parity`). Never translate line by line.
2. Languages: Rust (core), Slint (all UI), **Java** for Android services.
   No Kotlin code is written (prebuilt AARs may depend on kotlin-stdlib).
3. Licence GPL-3.0; credit Mawj and Nuvio Enhanced in THIRD_PARTY.md.
4. New, empty repository (not a fork).
5. Look = Mawj's «بحر موج» identity (skill `mawj-rust-design`).
6. Open question to settle before phase 0: applicationId — new (installs next
   to Mawj; recommended) or Mawj's own (replaces it; needs Mawj's signing key).

## Video path (non-negotiable on this tablet)
`vo=mediacodec_embed` + `hwdec=mediacodec` on a dedicated SurfaceView,
Slint UI on a transparent surface above. Mawj ships **two engines**: mpv
and ExoPlayer (Media3 1.8, a Java library) — keep both, with Mawj's own
selection rules; Media3 is driven from the Java layer. Never vo=gpu, mediacodec-copy,
TextureView, SurfaceTexture (sync_file leak → crash after minutes). Never
switch hwdec live (purple picture). Subtitles are drawn by Slint because
this path does not render them. Details: skill `mpv-android`.

## Delivery
- Done = installable APK on a fixed link + Arabic tap-by-tap test steps +
  "untested on the tablet" until the owner confirms. The emulator is an
  internal check, never the delivery.
- Every push to main publishes `latest-build/<app>-arm64.apk`.
- Persistent signing from day one; keystore backed up off GitHub.
- Fixed workflow file that only calls a script; versions in a `.conf` file
  (`*.env` is usually gitignored); scripts invoked with `bash`.
- Known build pitfalls: AGP 9 needs Gradle ≥ its minimum and has built-in
  Kotlin (if Gradle is used at all); cargo-ndk 4 must run inside the crate
  dir; aapt rejects non-.png/.xml files in res/drawable; host `cargo test`
  with Slint needs `libfontconfig1-dev pkg-config`.

## Architecture (summary)
- Cargo workspace: `core-model`, `core-net`, `core-store`, `feat-*` (one per
  Mawj feature area), `app` (wiring, screens, JNI bridge).
- UI thread never blocks; fixed worker pools with priority; results batched
  to the UI; no state lock in per-frame code; on-disk versioned caches;
  show cached first, refresh in background; no join-all barriers.
- Files under ~1,500 lines. Every feature has its Mawj switch.

## Phases (each ends with green CI + APK + PARITY.md update + owner acceptance)
0 skeleton (repo, CI, signing, latest-build, crash/exit reader, build info,
sea theme, splash, mpv safe path playing a test file 60 min) ·
1 auth/profiles/sync/addons/catalogs/home · 2 details/streams/debrid/player ·
3 library/progress/collections/search · 4 settings + all luxo switches,
sounds, sea, taste, account, person, company, countdown · 5 tmdb/mdblist/
ratings/anilist/trakt/simkl/wetrakr/tracking/autosync · 6 live TV (M3U, Xtream, Stalker portal, XMLTV EPG — as in
features/livetv)/servers/cloud/downloads/p2p · 7 party/discord/notifications/updater/whatsnew/
membership/shuffle/trailer · 8 Gemini features.
Out of scope now: iOS, desktop, store flavours, the TV app.

## Which reference to read
| Task | Read |
|---|---|
| Rust networking, concurrency, caching, errors | `references/02-rust-core.md` |
| Nuvio, Stremio addons, TMDB, ratings, anime | `references/06-data-sources.md` |
| Speed, smoothness, memory, measuring on device | `references/08-performance.md` |
| Tests and owner acceptance without adb | `references/10-testing-qa.md` |
| Secrets, privacy, licences | `references/11-security-privacy.md` |
| Upgrades and long-term upkeep | `references/13-maintenance.md` |
| Easy-to-miss items | `references/14-future-gaps.md` |
| Something is broken | `references/15-incidents.md` |
Companion skills: `mawj-parity`, `mawj-rust-design`, `slint`, `mpv-android`,
`iptv-live`, `ember-implementer` (generic definition of done/recipes).
