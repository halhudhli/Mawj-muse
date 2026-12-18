# XMLTV and guide data

Official format: the XMLTV DTD (https://github.com/XMLTV/xmltv/blob/master/xmltv.dtd).
- Root `<tv>`; `<channel id="…">` elements (with `<display-name>`, `<icon>`)
  then `<programme start="…" stop="…" channel="…">` with `<title>`,
  `<sub-title>`, `<desc>`, `<category>`, `<episode-num system="xmltv_ns|onscreen">`,
  `<icon>`, `<rating>`, `<previously-shown>`, `<new>`.
- Time format: `YYYYMMDDhhmmss ±hhmm` (seconds or offset may be missing;
  missing offset = UTC per spec, but providers often mean local time —
  apply `tvg-shift`/user offset setting).
- `start`/`stop` form a half-open interval; `stop` is optional (use the
  next programme's start).
- `xmltv_ns` episode numbers are zero-based `season.episode.part` with
  optional `/total`.

## Parsing
- Files are large (100 MB+ uncompressed). Stream-parse (e.g. quick-xml
  reader in Rust), gzip via flate2; never build a DOM.
- Keep a rolling window (e.g. −6 h … +48 h), drop the rest.
- Multiple `lang` titles: prefer `ar`, then the user's second language, then any.
- Cap string lengths; ignore unknown elements.

## Matching channels to programmes (the hard part)
Order of keys, stop at the first hit:
1. Xtream `epg_channel_id` / M3U `tvg-id` == XMLTV `channel@id` (case-insensitive, trimmed).
2. Normalized `tvg-name`/name == normalized `display-name`
   (lowercase, strip quality tags like HD/FHD/4K/SD, strip country
   prefixes "AR:", "|SA|", punctuation, Arabic normalization).
3. User's manual mapping (store it; it wins next time).
Report unmatched channels in diagnostics; never drop a channel because it
has no guide. Joins must keep channels with zero programmes.

## Refresh
- Refresh guide at most every few hours or on demand; show "last updated".
- Xtream short EPG for the focused channel only (now/next), full guide from
  `xmltv.php` or the user's EPG URL in the background.
