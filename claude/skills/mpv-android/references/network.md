# Network sources

## TLS
- Many Android mpv builds ship FFmpeg/mbedTLS without a CA store, so HTTPS
  fails until `tls-ca-file` points at a PEM bundle.
- Either copy a bundled `cacert.pem` (some AARs include one in assets) to an
  internal file, or build a PEM from `AndroidCAStore` (system aliases; more
  current). Do it once at app start on a background thread — not on the
  play button path.
- Keep `tls-verify=yes`.

## Headers (Stremio `behaviorHints.proxyHeaders.request`, debrid, IPTV)
- `http-header-fields` is a string *list* option: a plain set splits on
  commas, so a value such as `Accept: a, b` or a cookie breaks.
- The manual's list-option rules: `-append` adds a single item and does not
  interpret escapes. So: clear the list, then for each header
  `change-list http-header-fields append "Key: Value"` (or set the
  `http-header-fields-append` option per item).
- Put `User-Agent` in `user-agent`; drop `Range` (mpv manages ranges).
- Referer/cookies have dedicated options (`referrer`, `cookies`,
  `cookies-file`) — prefer them when the source gives them separately.

## Backends
- Newer mpv can serve http(s) through an internal **libcurl** backend
  (HTTP/2 and HTTP/3 when the server offers them). Without libcurl at build
  time, FFmpeg's networking is used. Check which one your AAR has (verbose log).
- With the FFmpeg backend, reconnect behaviour can be tuned through
  `stream-lavf-o` (e.g. `reconnect=1,reconnect_streamed=1,
  reconnect_on_network_error=1,reconnect_delay_max=5`). The manual warns
  unknown keys are ignored silently: verify in a verbose log. These do not
  apply to the libcurl backend.

## Debrid / expiring links
- Resolve the link right before `loadfile`; links fetched minutes earlier may
  return 403.
- On failure, try the next ranked source once, then show the reason.

## Live/IPTV
- Small `cache-secs`, small `demuxer-max-back-bytes`, auto-reconnect on.
- Xtream accounts often allow one connection: stop the current stream
  (`stop`) before loading the next channel.
