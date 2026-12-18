---
name: android-anr-audit
description: Use when the app freezes, starts slowly, shows "not responding", or before releasing any screen in mawj-rust: find and remove main-thread blocking in the Java layer, Slint event loop and Rust code.
---

# ANR and jank audit (no adb available)

The owner has only the tablet: no adb, no PC. So the app must report on itself.

## Rules
- The UI thread (Android main thread / Slint event loop) never does: network, disk, JSON parsing
  of large payloads, image decoding, database queries, `thread::sleep`, `block_on`, lock waits.
- One bounded worker pool (e.g. 4–6 threads) plus one async runtime. No `thread::spawn` in loops.
- No join-all barriers on startup: the first screen renders from cache, then each row fills in when its data arrives.
- Locks: never hold a `Mutex` while doing I/O or while calling into Slint/Java. Never lock shared
  state inside a render notifier or a Slint callback that runs per frame.
- Images: decode and downscale on workers to the size shown; keep one cached copy per size, not duplicates.
- Startup budget: first frame under 1 s on the tablet; heavy init deferred until after first frame.

## Built-in watchdog (because there is no adb)
- A watchdog thread posts a tick to the UI thread every 1 s; if it is not handled within 4 s,
  record a "UI stall" with the current screen and the last action.
- Record startup timings (process start, native loaded, first frame, home ready).
- Show them in a hidden diagnostics page in settings (behind a switch), with a "copy report" button,
  so the owner can paste the report to the builder.

## Audit steps
1. grep for `block_on`, `.lock()`, `thread::sleep`, `thread::spawn`, `std::fs`, `reqwest::blocking`/`ureq` on UI paths.
2. Check every Slint callback and JNI entry: does it return within a few ms?
3. Check startup sequence for sequential awaits that could run in parallel or be deferred.
4. Write findings as: file:line, what blocks, how long it can block, fix.
