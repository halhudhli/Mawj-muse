---
name: mpv-android
description: Use when embedding or debugging libmpv on Android (Falcon, EMBER or any Rust/Java/Kotlin host): the safe zero-copy video path, surface handling, network/TLS/headers, subtitles under mediacodec_embed, load-failure diagnosis, leak watchdog and a pre-release checklist. Grounded in the official mpv manual.
---

# libmpv on Android

Built from the official mpv documentation (mpv-player/mpv, DOCS/man and
include/mpv/client.h, checked at commit af46702, mpv 0.42 development) plus
field results on a HONOR MagicPad 3 (Snapdragon 8 Gen 3, Android 17).
When this file and the docs of the mpv build you ship disagree, the docs win:
check the version inside your AAR first.

## The one rule

Video goes **straight from MediaCodec to a SurfaceView**:

```
vo     = mediacodec_embed
hwdec  = mediacodec
wid    = (intptr_t) android.view.Surface of a dedicated SurfaceView
```

The manual: `mediacodec_embed` "Renders IMGFMT_MEDIACODEC frames directly to
an android.view.Surface. Requires --hwdec=mediacodec … and
--wid=(intptr_t)(*android.view.Surface)" (DOCS/man/vo.rst).

Do **not** use on this class of device: `vo=gpu`/`gpu-next` with
`gpu-context=android`, `hwdec=mediacodec-copy`, SurfaceTexture, TextureView,
ImageReader, or any path that pulls frames into the app. On Snapdragon 8 Gen 3
+ Android 17 these leaked one sync_file descriptor per frame until the app
was killed after minutes of playback. An emulator cannot reveal this (no real
MediaCodec); only a soak on the real tablet can.

Never change `hwdec` live while a file plays (produced a purple picture). If a
software fallback is needed: save the position, set `start`, `loadfile` again.

## What mediacodec_embed takes away — and how to give it back

The manual: "many of mpv's features (subtitle rendering, OSD/OSC, video
filters, etc) are not available with this driver." So:

- **Subtitles** are drawn by the app UI over the video (Slint or views):
  parse SRT/VTT yourself, or render ASS with libass into a bitmap overlay
  updated only on change. Read the current text from mpv's `sub-text`
  property (observe it) for embedded tracks.
- **Controls/OSD** are app UI on a transparent surface above the video.
- **Zoom/aspect** = resize/position the SurfaceView, not mpv video filters.
- **Video filters/shaders** (Anime4K, deband) are unavailable on this path —
  don't promise them, or gate them behind a separate, measured mode.

Details: `references/surface-and-ui.md`.

## Read next

| Task | File |
|---|---|
| Options to set and when | `references/options.md` |
| Opening network sources, TLS, headers, debrid links | `references/network.md` |
| Surface lifecycle, overlay UI, subtitles, PiP | `references/surface-and-ui.md` |
| "-13", black video, purple picture, stalls, crashes | `references/diagnostics.md` |
| Before every release | `references/checklist.md` |

Official sources (read the version you ship):
- Manual: https://mpv.io/manual/stable/ (options, VOs, input commands, properties, events)
- Source/docs: https://github.com/mpv-player/mpv (DOCS/man, include/mpv/client.h)
- Android reference app: https://github.com/mpv-android/mpv-android
