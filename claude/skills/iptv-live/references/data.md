# Storage, search, refresh, performance

- SQLite (rusqlite, WAL) tables: playlists, categories, channels, vod,
  series, episodes, programmes (indexed by channel_key + start), favourites,
  history, mappings. Store credentials only as a reference to the secure store.
- Import = streaming parse → batched inserts in one transaction per
  ~1,000 rows → swap the playlist's generation atomically when done (the
  old data stays visible until the new import completes).
- UI queries page by category (LIMIT/OFFSET or keyset); models hold only the
  visible window.
- Search: FTS5 table over normalized names. Arabic normalization: strip
  tashkeel and tatweel; unify أ/إ/آ→ا, ى→ي, ة→ه (search key only); map
  Arabic-Indic digits to ASCII; case-fold Latin; also index a transliteration
  if available.
- Logos: same image pipeline as posters (sized to the tile, disk cache, LRU).
- Refresh policy: playlists daily or manual; account info on open; guide
  every few hours; never all at once on startup (stagger, low priority).
- Budgets: import of 50k entries without UI jank (work off the UI thread,
  progress shown); channel list opens < 300 ms from the cache.
