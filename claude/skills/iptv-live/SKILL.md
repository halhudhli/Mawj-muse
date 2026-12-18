---
name: iptv-live
description: Use when building or fixing the live TV / IPTV side of an Android media app (Falcon, EMBER): M3U/M3U8 playlists, Xtream Codes accounts (live, VOD, series), XMLTV/EPG, channel matching, catch-up, the channel checker, storage/search for huge lists, the live UI (groups, guide grid, zapping) and playback rules on libmpv.
---

# IPTV: M3U, Xtream Codes, XMLTV

Works with `mpv-android` (playback) and the project skills (architecture,
design, Arabic copy). Hosts here: Rust core + Slint UI + thin Java/Kotlin.

There is **no official Xtream Codes specification** (the original product
is gone). Everything below is the de-facto behaviour shared by panels and
open-source clients; providers differ, so parse defensively and test
against fixtures from real (owner-provided) accounts. XMLTV *does* have an
official definition: the DTD in https://github.com/XMLTV/xmltv.

## Golden rules

1. The app ships **no content and no lists**. Sources are entered by the
   user; credentials are secrets (Keystore, never logged, masked in UI).
2. **Respect the provider**: one stream at a time for Xtream unless the
   account reports more (`max_connections`); close the current stream before
   opening the next; no background probing while anything plays.
3. **Big lists are normal** (tens of thousands of VOD items): stream-parse,
   store in SQLite, query per category/page, never hold everything in UI models.
4. Every IPTV feature has a switch; the checker is off by default.
5. Partial failure is normal (dead channels, broken EPG): show what works.

## Read next

| Task | File |
|---|---|
| Add/parse an M3U list | `references/m3u.md` |
| Xtream login, categories, streams, VOD, series, catch-up | `references/xtream.md` |
| Guide data, matching channels to programmes, time zones | `references/xmltv-epg.md` |
| Storage, search (Arabic), refresh, performance | `references/data.md` |
| Live UI: groups, guide grid, zapping, favourites, locks | `references/ui.md` |
| Playback, checker limits, security, testing | `references/ops.md` |
