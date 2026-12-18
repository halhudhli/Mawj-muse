# Diagnosing problems

## Load failures (`-13` = MPV_ERROR_LOADING_FAILED, include/mpv/client.h)
Generic. The cause is in the log just before `end-file`:
| Log shows | Cause | Fix |
|---|---|---|
| HTTP 403 | expired debrid link, missing headers/cookies | resolve link again; headers via list append |
| HTTP 404 | dead link | next source |
| certificate / TLS error | no CA bundle | `tls-ca-file` |
| "Invalid data found" | server returned HTML/JSON error page | next source; show reason |
| unsupported codec/container | device or build limit | next source |
Always show the user: an Arabic one-line reason + the error code + the last
5 warn/error log lines with **host only** (no path/query: links carry tokens),
copyable, with "try another source".

## Video problems
| Symptom | Check | Likely cause |
|---|---|---|
| Audio plays, picture black | `current-vo`, `hwdec-current`, surface attached? | `wid` not set / surface destroyed / z-order |
| Purple/green picture | recent hwdec change | live hwdec switch → reopen at position |
| Crash after minutes of playback | fd count, sync_file count | non-embed path (gpu/copy/TextureView) |
| Stutter | `paused-for-cache`, `demuxer-cache-duration`, dropped frames | network/cache, thermal |

## Leak watchdog (passive, always on in test builds)
Every 10 s, off the UI thread, log: number of fds in /proc/self/fd, how many
link to `sync_file` and `dmabuf`, VmRSS from /proc/self/status. Release gate:
sync_file stable (±50) over 60 minutes, RSS growth < 50 MB/h.

## Without adb
Show on next launch the last exit reason
(`ActivityManager.getHistoricalProcessExitReasons`: native crash tombstone,
ANR trace, low memory) and let the user share it; include `current-vo`,
`hwdec-current` and the watchdog log.
