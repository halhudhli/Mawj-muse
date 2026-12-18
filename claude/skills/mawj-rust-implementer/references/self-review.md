# Self-review before every push

Blocking (must all pass):
1. Diff contains no keys, tokens, passwords, addon URLs, emails.
2. `.github/workflows/` untouched.
3. Nothing on the UI thread that can wait (grep new code for `call()`, `read`, `fs::`, `lock()` in callbacks/timers/render notifier).
4. No new `std::thread::spawn` inside loops or per-row/per-item paths.
5. Every new user-visible string is in `strings.slint`, formal Arabic, impersonal, no gendered imperative.
6. New feature has its switch and its four states.
7. `versionName`/`versionCode` bumped in both places if releasing.
8. THIRD_PARTY.md updated for new dependencies (licence + why).
9. The video path is unchanged unless the change is about it (vo/hwdec/surface).
10. Files are complete; no TODO/stub.

Advisory:
- Would a slow or dead addon/source make this screen wait? Fix if yes.
- Could this run twice concurrently (double tap, re-sync)? Guard it.
- What does the owner see if it fails offline?
- Is `player.rs` getting too big for this change? Split by feature.
- Did you add a regression item/fixture for the bug you fixed?
