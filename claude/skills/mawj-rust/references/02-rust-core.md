# 02 — Rust core: networking, concurrency, caching, errors

## HTTP

- Client: `ureq` 3 (HTTP/1.1, rustls, gzip/brotli) via shared agents in
  `core.rs` (`agent()`). Never create an Agent per request.
- Timeouts: set per request (`.config().timeout_global(..).build()`), not
  by picking between two agents. Defaults: session/sync 15 s, manifests
  6 s, catalogs 10 s, streams 10 s + one retry only for network/5xx/429,
  artwork 8 s.
- Respect `429 Retry-After`; cap backoff; never retry contract errors.
- Size caps on every body (`read_capped`). JSON parse failures map to
  `CoreError::Contract`, never panic.
- Never log URLs (addon URLs carry secrets). Diagnostics use host +
  pattern only (`images::url_pattern`).
- User-Agent: app name/version only. No email or account data.
- HTTP/2 question: only after the scheduler + caches are in and the
  performance lab shows connection setup still dominates. Then move the
  artwork/catalog client to `reqwest` (rustls + http2, small tokio
  runtime). Do not route Rust networking through OkHttp/JNI.

## Concurrency patterns

- Fan-out with streaming results: `mpsc` channel, publish each result as
  it arrives (streams, catalogs, manifests). Never `scope` + `join` all
  when downstream work could start earlier.
- Bounded pools: N workers pulling from a shared queue; N fixed at
  creation (network 6, decode 3 on this SoC; tune with the perf lab).
- Priority: visible row/index first; re-prioritise when scrolling stops.
- Cancellation: generation counters; workers check before network and
  before publishing.
- Single-flight for session refresh (rotating refresh tokens).

## Caching (store.rs)

| Data | Where | TTL / policy |
|---|---|---|
| Session, profile choice | Keystore-encrypted slot | until invalid |
| Addon rows, manifests | JSON on disk | stale-while-revalidate, ≤24 h |
| Catalog first pages, composed home rows | JSON on disk | show instantly, refresh every launch |
| Library, progress | JSON on disk | refresh every launch |
| TMDB details/images | JSON on disk | 1 day details, 7 days images |
| Poster bytes | `images.rs` disk cache (SHA-256 names, 512 MB LRU) | 7 days |
| Poster bucket (downscaled) | disk, raw RGBA/QOI | skip decode on warm start |

- Writes are atomic: temp file + rename. Version every cache file
  (`{"v":N,...}`) and discard on mismatch instead of crashing.
- In memory keep one copy per poster: `slint::SharedPixelBuffer`
  (cheap clone, Send) → `Image::from_rgba8(buf.clone())`.

## Errors

- `CoreError` variants: Network, RateLimited{retry_after}, SessionInvalid,
  Server{status}, Contract(&'static str), …  Map each to an Arabic,
  impersonal message at the UI edge, never in core.
- A failure in one addon/catalog never fails the screen; show partial
  results + a small «تعذّر تحميل بعض المصادر — إعادة» chip.

## Secrets in code

- `Secret` type: no Debug/Display leakage, zeroised on drop, `masked_hint`
  shows length only.
- Addon base URLs and query strings are `Secret`.

## Tests

- Host tests in `core.rs`: fixtures for session, profiles, manifests,
  catalogs, streams, URL encoding, scoring, delta merge, TMDB selection.
- Add a fixture for every bug fixed in parsing or scoring.
- Run: `cargo test --workspace` (host) (CI does this before the Android build).
