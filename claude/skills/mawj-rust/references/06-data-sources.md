# 06 — Data sources and protocols

## Nuvio (account, profiles, sync, addons)

- Use the account exactly as the owner configured it in Nuvio: profiles
  (with server-verified PIN), addons and their order, library, progress,
  watched.
- Read-only first. Write-back (progress/watched) only behind a switch,
  after a backup of the server state and an acceptance test on a second
  device; order writes by `event_id`.
- Session: rotating refresh token → single-flight refresh; on
  SessionInvalid after one refresh, return to login with a clear message.
- The spec is Mawj itself: features/auth, features/profiles, core/sync, features/addons, features/watchprogress in halhudhli/mawj@28fa0ca. Fixtures in tests.

## Stremio addon protocol

- Manifest: `{base}/manifest.json` (+ original query string). Resources:
  catalog, meta, stream, subtitles; `types`, `idPrefixes`, `catalogs[]`
  with `extra` (search, genre, skip). `behaviorHints.configurable` etc.
- Catalog: `{base}/catalog/{type}/{id}[/{extra}].json` → `metas[]`.
  Pagination with `skip` only if declared.
- Meta: `{base}/meta/{type}/{id}.json` → `meta` with `videos[]` for series.
- Stream: `{base}/stream/{type}/{id}.json` → `streams[]` (url | infoHash
  + fileIdx, name/title/description, behaviorHints: filename, videoSize,
  bingeGroup, proxyHeaders, notWebReady).
- Subtitles: `{base}/subtitles/{type}/{id}.json` → `subtitles[]` (id, url, lang).
- Series ids: `tt123:1:2` (season:episode). Encode path segments; keep `:`.
- Manifests change rarely: cache ≤24 h and refresh in background.
- An addon failing must never block others or the screen.

## TMDB (Arabic first)

- Key: built-in from CI secret or user-entered in Settings (Keystore).
  Show key length only. Validate with `/configuration` or `/authentication`.
- Every request with `language=ar-SA`; fall back to `en-US` per field when
  empty (overview, tagline, biography). Images: `include_image_language=
  ar,null,en`; prefer Arabic logos/posters, textless backdrops.
- Use `append_to_response` (credits/aggregate_credits, videos, images,
  external_ids, watch/providers, release_dates|content_ratings) to make
  one request per title.
- Image sizes: posters w342 (cards) / w500 (detail), backdrops w780/w1280,
  profiles w185, logos w300/w500. Never `original` in lists.
- Attribution required: TMDB logo + notice in About; JustWatch credit
  wherever watch providers are shown.
- Rate limit is generous but not unlimited: cache and batch.

## Ratings

- MDBList (user key) for IMDb/RT/Metacritic/Letterboxd aggregates; OMDb
  (user key) as fallback. Trakt, Simkl and wetrakr are in scope because Mawj has them (phase 5); copy their behaviour from features/trakt, features/simkl, features/wetrakr.

## Anime

- Jikan v4 (MAL, no key): episodes with `filler`/`recap` flags; respect
  rate limits (~3 req/s); map TMDB↔MAL once and cache.
- AniList GraphQL (no key): seasonal schedule, airing times.
- AniSkip: intro/outro timestamps by MAL id + episode.

## Wiki/extra facts (open data before AI)

- Wikidata: filming locations (P915), based on (P144), awards; query by
  IMDb id (P345) through the SPARQL endpoint or entity API.
- MusicBrainz: soundtrack release groups (UA must identify the app; 1 req/s).
- IntroDB: intro segments by IMDb id + season/episode.

## Data hygiene

- Normalise ids (`tt…`, `tmdb:…`, `kitsu:…`, `mal:…`) at the edge.
- Every external payload is parsed defensively (missing fields, wrong
  types, huge arrays → cap).
