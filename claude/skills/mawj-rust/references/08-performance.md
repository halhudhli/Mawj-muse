# 08 — Performance: budgets, design rules, measuring on the tablet

## Budgets

| Metric | Target |
|---|---|
| Scroll frame p95 | ≤ 8.3 ms (120 Hz); stretch ≤ 6 ms (165 Hz) |
| First home row visible, warm start | < 400 ms |
| First home row visible, cold start, good network | < 2.5 s |
| 90 % of first-screen posters, warm | < 800 ms |
| First source listed | < 3 s |
| Tap source → first frame (debrid) | < 2.5 s |
| Poster memory | < 120 MB |
| RSS growth in 60 min playback | < 50 MB |
| sync_file drift in 60 min | ±50 |
| ANRs in soak | 0 |

## Root causes seen in mawj-rust reviews (don't reintroduce)

1. Cold start every launch (no disk cache of home/manifests).
2. Barriers: waiting for all pulls/all manifests before catalogs.
3. Unbounded threads: a new worker pool per catalog row.
4. Render notifier locking the shared state every frame.
5. Two in-memory copies of each poster; decoding full-size JPEGs on each
   launch; library/metahub posters not resized at the URL.
6. Effective stream timeout longer than intended (agent selection).

## Design rules

- Show cached first, refresh in background, swap in place.
- Stream results; never join-all when downstream can start.
- Fixed pools with priority by visibility; per-host connection limit.
- Request the right image size from the source; cache the downscaled bucket.
- Keep locks microseconds long; no locks in per-frame code.
- Work proportional to the viewport, not to the catalog size.

## Performance lab (Settings → Diagnostics)

- Startup timeline (ms from process start): session, profiles, addons,
  library, progress, each manifest (addon name, ms, error), first row,
  first poster, 90 % first-screen posters, posters done.
- Counters: active threads peak, concurrent HTTP peak, cache hit %,
  decode p50/p95, max state-lock wait, scroll frame p50/p95, dropped frames.
- Playback: time-to-first-frame, failure code + last log lines (host only).
- Export: copy + Android share sheet (text). No URLs, no secrets.

## Measurement protocol (owner, before/after each release)

1. Force stop from Android settings → open, 3× (cold).
2. Home → reopen, 3× (warm).
3. Scroll home to the end twice.
4. Open the same 3 titles, load sources, play the first.
5. Export the report after each round and send it to Muse.
Compare medians; a change ships only if it does not regress any budget.
