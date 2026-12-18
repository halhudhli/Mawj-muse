# Surface lifecycle and UI over video

## Layering
- Video: its own SurfaceView. UI: a transparent surface above it
  (`setZOrderMediaOverlay(true)` on the UI surface, `PixelFormat.TRANSLUCENT`,
  EGL config with alpha), or plain views above it.
- A UI drawn in another Activity cannot sit over the video; keep player and
  overlay in one window when the design needs controls/subtitles over video.

## Lifecycle
- `surfaceCreated` → set `wid` (attach) → `vo` becomes active.
- `surfaceDestroyed` (background, PiP change, rotation) → set `vid=no` or
  detach `wid` *before* the surface dies, keep the position; re-attach on the
  next `surfaceCreated`. Do not reload the file just because the surface changed.
- `surfaceChanged` (size) → update geometry; zoom/aspect are done here.

## Subtitles under mediacodec_embed
- mpv will not draw them. Options:
  1. Text tracks: observe `sub-text` (and `sub-start`/`sub-end` if needed) and
     render in the UI with an Arabic font, RTL, outline/shadow.
  2. External SRT/VTT: parse in the app, sync to `time-pos` + `sub-delay`.
  3. ASS: libass in the app, render to a bitmap only when the frame changes.
- Decode text as UTF-8; fall back to Windows-1256 for Arabic; strip BOM.

## PiP and background
- PiP: hide app chrome, keep the video SurfaceView, re-show chrome on exit.
- Background playback (audio): a media foreground service with
  MediaSession for hardware keys; release it when playback stops.
