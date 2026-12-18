# 15 — Incident playbooks

Start every incident by asking the owner for: version (Settings → build
info), what she tapped, a screen recording if possible, and exports from
the crash reader + performance lab. Never ask for adb.

| Symptom | Likely causes | First checks | Fix direction |
|---|---|---|---|
| App closes right after the splash, no dialog | Native crash in loadLibrary/RegisterNatives; GameActivity version mismatch; lib name mismatch; missing ABI lib; Rust panic in android_main | Exit reason REASON_CRASH_NATIVE trace on next launch; `android.app.lib_name`; games-activity vs android-activity headers; `lib/arm64-v8a` list via `aapt2 dump`/unzip in CI | Align versions; panic hook writing to file; guard startup |
| ANR / freeze | Blocking I/O or long lock on UI thread; JNI call blocking; render notifier locking state | ANR trace (main thread stack + lock holder) | Move work off UI; atomics for per-frame reads |
| Slow home/posters | Cold start, barriers, unbounded threads, oversized images | Perf lab timeline + counters | See 08 root causes |
| Scroll jank | Effects on many cards, model rebuilds, lock contention, decode on UI | Scroll p95 with effect switches on/off | Transform/opacity only; persistent models |
| Source won't open (-13) | 403 expired link/missing headers, TLS CA, HTML error page, codec | Failure panel log lines, host | Headers via change-list append; CA bundle; next fallback |
| Black video, audio plays | Surface not attached/z-order; vo/hwdec mismatch | HUD current-vo/hwdec-current | Reattach wid; never change hwdec live |
| Purple/green picture | Live hwdec switch; color format path | Recent decoder changes | Reopen at position instead of live switch |
| fd/sync_file growth → crash after minutes | TextureView/SurfaceTexture/copy paths | Watchdog export | Keep mediacodec_embed on SurfaceView |
| Session lost after update | Debug-signed reinstall; Keystore invalidation | Signing state in build info | Persistent signing secrets; clear re-login message |
| Login/profile fails | Clock skew, rotated refresh token, server change | Error tag, time | Single-flight refresh; tolerant expiry |
| Build red | AGP/Gradle mismatch, Kotlin plugin, cargo-ndk dir, assets in res/, apt deps | Failed step log | See the CI section in SKILL.md |
| Live channel stalls | Xtream connection limit, checker running, cache too large | Concurrent connections, checker state | One connection; checker off during playback |

After any incident: add a regression item (10) and, if parsing-related,
a fixture.
