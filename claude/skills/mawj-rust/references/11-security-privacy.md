# 11 — Security, privacy, licences

## Secrets

- Repo: none. CI: `mawj-rust_*` secrets only, masked, exported by
  `ci/android.sh`. Values baked into the APK are extractable (accepted for
  a personal app) — so never bake owner credentials.
- Device: Nuvio password, debrid keys, addon URLs, Xtream credentials,
  TMDB/MDBList/OMDb/AI keys → in-app entry → Keystore-encrypted. Show
  lengths only. Never in logs, breadcrumbs, crash reports or exports.
- Logs redact every URL to `https://host/…`.
- `FLAG_SECURE` on screens showing credentials (already toggled via
  `bridge::set_secure_window`).

## Network

- TLS verification always on (custom CA bundle for mpv, see 05).
- No cleartext except where a user-provided IPTV source requires it; scope
  any `usesCleartextTraffic` to that need and warn in the UI.
- User-Agent without email/account data.

## Privacy

- No analytics, no third-party crash SDKs. Diagnostics stay on the device
  until the owner exports them.
- AI features send only what the feature needs (see 12); never account
  ids, email, or full watch history.
- Private mode: no history writes, no AI calls.

## Licences

- mawj-rust is GPL-3.0; Slint used under GPL-3.0; libmpv/FFmpeg GPL.
  Distributing the APK means the corresponding source must be available
  (the public repo satisfies this) and THIRD_PARTY.md must stay accurate.
- Fonts OFL (include the licence text); icons must have a compatible
  licence recorded in THIRD_PARTY.md.
- TMDB and JustWatch attribution are mandatory where their data shows.
- Every new dependency: licence check + a "why" line in THIRD_PARTY.md
  (minimalism rule).
