# Options (set between mpv_create and mpv_initialize unless noted)

| Option | Value | Why |
|---|---|---|
| `vo` | `mediacodec_embed` | zero-copy path (see SKILL.md) |
| `hwdec` | `mediacodec` | required by mediacodec_embed |
| `wid` | Surface as intptr_t | set when the SurfaceView's surface exists (can be set later as a property) |
| `hwdec-codecs` | `all` or a list | only if you need to restrict codecs |
| `cache` | `yes` | network sources |
| `cache-secs` | ~60 (VOD), small for live | read-ahead time |
| `demuxer-max-bytes` | e.g. 150MiB | forward buffer cap |
| `demuxer-max-back-bytes` | e.g. 50MiB | seek-back buffer cap (keeps RAM bounded) |
| `network-timeout` | e.g. 30 | seconds before a stalled read fails |
| `tls-verify` | `yes` | never disable |
| `tls-ca-file` | path to a PEM bundle | see network.md |
| `user-agent` | app name/version | no account data |
| `slang` / `alang` | e.g. `ar,ara,en,eng` | default track preference |
| `sub-codepage` | e.g. `cp1256` fallback | Arabic files that are not UTF-8 (check the option's syntax in your version) |
| `start` | position | resume; set before `loadfile` |
| `keep-open` | `yes` | stay on last frame at end (app decides next action) |

Rules:
- Set options once at creation; per-file values (`start`, headers) right
  before each `loadfile`.
- Observe properties instead of polling: `time-pos`, `duration`, `pause`,
  `paused-for-cache`, `demuxer-cache-duration`, `sub-text`, `track-list`,
  `current-vo`, `hwdec-current`.
- Listen for events: `start-file`, `file-loaded`, `playback-restart`
  (first frame shown → measure time-to-first-frame), `end-file`
  (reason + error), `log-message` (request level `warn` with
  `mpv_request_log_messages`).
- Persist the user's choice per title (audio/sub track ids, delays, speed).
