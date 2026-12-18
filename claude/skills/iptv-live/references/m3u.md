# M3U / M3U8 playlists

## Format (de-facto "extended M3U" used by IPTV)
```
#EXTM3U url-tvg="https://…/guide.xml.gz" tvg-shift="0"
#EXTINF:-1 tvg-id="aljazeera.qa" tvg-name="Al Jazeera" tvg-logo="https://…/aj.png" group-title="News" tvg-chno="12" catchup="default" catchup-days="3",Al Jazeera
#EXTVLCOPT:http-user-agent=SomeUA
#EXTVLCOPT:http-referrer=https://…
https://host/live/stream.m3u8
```
- Header attributes: `url-tvg` / `x-tvg-url` (EPG URL, may hold several
  comma-separated), `tvg-shift` (hours), sometimes `catchup*` defaults.
- `#EXTINF:<duration> <attributes>,<display name>` — the name is everything
  after the **last comma that is outside quotes**; attributes are
  `key="value"` pairs (values may contain spaces, commas, Arabic).
- Common attributes: `tvg-id` (EPG key), `tvg-name`, `tvg-logo`,
  `group-title`, `tvg-chno`, `tvg-shift`, `catchup`, `catchup-days`,
  `catchup-source`, `tvg-rec`.
- Per-entry options before the URL: `#EXTVLCOPT:http-user-agent=…`,
  `#EXTVLCOPT:http-referrer=…`, `#KODIPROP:…`, `#EXTGRP:<group>`.
- The URL is the next non-comment, non-empty line.

## Parsing rules
- Read as UTF-8; on invalid bytes try Windows-1256 (Arabic lists) then
  Latin-1; strip BOM; accept `\r\n` and `\n`.
- Stream line by line (lists can be 50+ MB); do not load into one String
  if avoidable; gzip-compressed lists are common (`.gz` or Content-Encoding).
- Tolerate: missing `#EXTM3U`, missing attributes, duplicate entries,
  URLs without `#EXTINF`, unknown tags (ignore), very long lines (cap).
- An Xtream `get.php?username=…&password=…&type=m3u_plus` URL is really an
  Xtream account: offer to switch to the Xtream API (faster, with VOD/series
  and EPG) — detect by `get.php` / `player_api.php` in the URL.
- Group names: trim, collapse spaces; keep original for display.
- Channel identity for favourites/history: hash of (playlist id, tvg-id or
  name, normalized URL without credentials) — URLs alone change.

## Public lists
- iptv-org (https://github.com/iptv-org/iptv) publishes per-country/category
  M3U files and an API of channels/guides
  (https://github.com/iptv-org/api). Respect its notes on legality and
  geo-blocking; show "may be unavailable in your region" badges.
