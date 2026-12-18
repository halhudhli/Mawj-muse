# Playback, checker, security, testing

## Playback (with mpv-android)
- Live: small cache (`cache-secs` ~10–20), small back buffer, reconnect on;
  per-entry User-Agent/Referer from `#EXTVLCOPT`/playlist settings.
- Xtream: stop the current stream before opening another (connection limit).
- HLS vs TS: prefer m3u8 when allowed (better recovery); fall back to ts.
- Measure zap time (tap → first frame) and show it in diagnostics.

## Channel checker (optional, off by default)
- Xtream: **max 1 concurrent probe**, never during playback, delay between
  probes, stop on provider refusal (HTTP 403/429/"max connections"),
  respect `max_connections`.
- Public M3U: up to 8 concurrent probes.
- Probe = open + read the first bytes (or the HLS playlist) with a short
  timeout; record ok / timeout / status; never keep streaming.
- Results are badges, not deletions.

## Security & privacy
- Credentials and full URLs: Keystore, masked in UI, redacted in logs
  (`https://host/…`), excluded from exports and crash reports.
- Many providers are HTTP-only: allow cleartext only for user-added IPTV
  hosts, and show a small "unencrypted connection" note.
- No telemetry; no list sharing; no bundled lists.

## Testing
- Fixtures: M3U (Arabic names, quotes with commas, missing tags, CRLF,
  Windows-1256, gzip), Xtream JSON variants (strings vs numbers, null,
  base64 EPG, episodes as object/array), XMLTV (missing stop, no offset,
  multiple langs, huge file streamed).
- A local mock Xtream server for development (open-source clients such as
  IPTVnator ship mock servers for Xtream/Stalker; use the idea, not code).
- On-device acceptance: add list, open group, zap 10 channels, guide
  scroll both axes, catch-up (if available), 30-min live soak, export diagnostics.

## References (reputable)
- XMLTV DTD: https://github.com/XMLTV/xmltv/blob/master/xmltv.dtd
- iptv-org lists and API: https://github.com/iptv-org/iptv , https://github.com/iptv-org/api
- Open-source clients to study behaviour (not to copy code):
  IPTVnator https://github.com/4gray/iptvnator ,
  M3UAndroid https://github.com/oxyroid/M3UAndroid
