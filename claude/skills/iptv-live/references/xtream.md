# Xtream Codes (de-facto API)

Base: `{scheme}://{host}:{port}` (user enters server URL + username + password).

## Login / account
`GET /player_api.php?username=U&password=P`
- `user_info`: `auth` (1/0), `status` (Active/Expired/Banned/Disabled),
  `exp_date` (unix seconds or null), `max_connections`, `active_cons`,
  `is_trial`, `allowed_output_formats` (e.g. ["m3u8","ts"]).
- `server_info`: `url`, `port`, `https_port`, `server_protocol`,
  `timezone`, `timestamp_now`, `time_now`.
- Show the account card: status, expiry (Gregorian + optional Hijri),
  connections used/allowed. Expired/banned → clear Arabic message.
- Use `server_info.server_protocol`/ports when building stream URLs if
  they differ from what the user typed.

## Catalogue actions (`player_api.php?…&action=`)
| Action | Extra params | Returns |
|---|---|---|
| `get_live_categories` | | [{category_id, category_name, parent_id}] |
| `get_live_streams` | `category_id` optional | [{stream_id, name, stream_icon, epg_channel_id, category_id, tv_archive, tv_archive_duration, added, …}] |
| `get_vod_categories` | | categories |
| `get_vod_streams` | `category_id` optional | [{stream_id, name, stream_icon, rating, container_extension, tmdb?, …}] |
| `get_vod_info` | `vod_id` | {info:{…, tmdb_id?, plot, cast, duration, …}, movie_data:{stream_id, container_extension}} |
| `get_series_categories` | | categories |
| `get_series` | `category_id` optional | [{series_id, name, cover, plot, rating, tmdb?, …}] |
| `get_series_info` | `series_id` | {info, seasons[], episodes:{"1":[{id, episode_num, title, container_extension, info}]}} |
| `get_short_epg` | `stream_id`, `limit` | {epg_listings:[{title, description, start, end, start_timestamp, stop_timestamp}]} |
| `get_simple_data_table` | `stream_id` | full listing for that channel (with `now_playing`/`has_archive` on many panels) |
Notes:
- Many panels return EPG `title`/`description` **base64-encoded**: decode
  when the text is valid base64 and decodes to valid UTF-8; else use as-is.
- Field types vary (numbers as strings, `null`, empty arrays vs objects,
  `episodes` as object keyed by season or as array): parse defensively.
- Prefer per-category requests on huge accounts; cache by category.
- `tmdb`/`tmdb_id` when present lets VOD/series reuse the media-center
  pages (TMDB metadata, Arabic overview).

## Stream URLs
- Live: `{base}/live/{U}/{P}/{stream_id}.{ext}` (`ext` from
  `allowed_output_formats`; prefer `m3u8` if allowed, else `ts`).
- Movie: `{base}/movie/{U}/{P}/{stream_id}.{container_extension}`
- Episode: `{base}/series/{U}/{P}/{episode_id}.{container_extension}`
- Catch-up (when `tv_archive=1`): commonly
  `{base}/timeshift/{U}/{P}/{duration_min}/{start YYYY-MM-DD:HH-MM}/{stream_id}.ts`
  or `/streaming/timeshift.php?username=…&password=…&stream=…&start=…&duration=…`;
  start time in the **server's timezone**. Provider-dependent: test, and
  hide catch-up if it fails.
- Full M3U: `{base}/get.php?username=U&password=P&type=m3u_plus&output=ts|m3u8`
- Full XMLTV: `{base}/xmltv.php?username=U&password=P`
- These URLs contain the password: never log, never show, never share.

## Stalker/MAG portals
Different protocol (portal URL + MAC address → token handshake, then
channel/EPG calls). In scope for mawj-rust because Mawj supports it: copy
the exact behaviour from Mawj's `features/livetv/LiveTvPortalProviders.kt`
(session caching, headers, channel and EPG fetch) via a behaviour card.
