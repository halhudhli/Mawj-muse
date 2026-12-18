# Definition of done (per feature or fix)

A change is done only when every applicable line is true.

## Function
- [ ] Does what the plan/acceptance doc says, on the MagicPad 3 layout (landscape 3:2, ~1600×1067 logical).
- [ ] Works with RTL; numbers/Latin inside Arabic render in the right order.
- [ ] Has a switch in Settings (name + one-line description); default chosen deliberately.
- [ ] States: loading (shape skeleton), empty (why + one action), error (cached + retry), offline.
- [ ] Partial failure (one addon/source) never fails the whole screen.

## Performance
- [ ] No network/disk/decode/blocking JNI on the UI thread.
- [ ] No per-item `thread::spawn`; uses existing pools/schedulers.
- [ ] No state lock in per-frame code; locks held for microseconds.
- [ ] Results stream in (no join-all barriers when work could start earlier).
- [ ] Images requested at card size; one in-memory copy.
- [ ] Scroll p95 measured with the feature on and off (perf lab) — no regression past 8.3 ms.

## Robustness
- [ ] Defensive parsing; size caps; timeouts per request.
- [ ] Stale results dropped via generation counters.
- [ ] Persisted data versioned; old versions migrate or are discarded.
- [ ] Process death / background / PiP / rotation keep the user's place.

## Security & privacy
- [ ] No secrets or full URLs in logs, breadcrumbs, exports, crash reports.
- [ ] Credentials via native EditText sheet → Keystore; FLAG_SECURE where shown.
- [ ] AI/network features send only what they need.

## Quality
- [ ] Host tests for parsing/ranking/merging logic; fixture per bug.
- [ ] `cargo test --lib` and the secret scan pass locally or in CI.
- [ ] No TODOs, stubs, dead code, or commented-out blocks.
- [ ] Docs updated (README status, acceptance steps, THIRD_PARTY.md).

## Diagnostics
- [ ] I/O features report counters/timings to the perf lab.
- [ ] Failures show a short Arabic reason + a copyable technical tag (no URLs).
