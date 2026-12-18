# Release checklist (real tablet, not emulator)

- [ ] HUD/diagnostics show `current-vo=mediacodec_embed`, `hwdec-current=mediacodec`.
- [ ] 1080p H.264 and 4K HEVC (HDR10 if available) play; seek works.
- [ ] HTTPS debrid source plays (TLS bundle in place).
- [ ] A source with comma-containing headers plays (list append).
- [ ] Arabic SRT renders RTL with correct shaping; ASS renders if supported.
- [ ] Background → foreground and PiP keep position; no reload.
- [ ] 60-minute soak: sync_file stable ±50, RSS growth < 50 MB.
- [ ] A forced failure (bad link) shows reason + log lines + next-source action.
- [ ] Time-to-first-frame recorded (loadfile → playback-restart).
- [ ] Release notes say what was tested on the tablet and what was only emulated.
