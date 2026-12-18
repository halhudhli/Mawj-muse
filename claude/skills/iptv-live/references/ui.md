# Live TV UI (tablet, touch, RTL)

- **Entry**: a separate section/tab; sources list (each playlist/account
  with status, expiry, last refresh) → groups → channels.
- **Groups as chapters** on the start (right) side; channels as tiles with
  logo, number, name, now/next with a thin progress bar.
- **Guide grid**: channels vertically, time horizontally (RTL: time flows
  right→left — decide once and keep consistent), now-line, virtualized in
  both axes (only visible rows × visible time window are instantiated).
  Jump to now; ±1 day; tap programme → details (title, time, description,
  catch-up action if available).
- **Player for live**: channel banner on zap (logo, number, now/next) for
  ~3 s; swipe up/down to zap; on-screen number pad (commit after ~1.2 s);
  last-channel toggle; "reconnecting…" state instead of black.
- **Favourites** (per profile), recent channels, custom groups.
- **Parental lock**: categories matching adult keywords hidden by default,
  unlock with the profile PIN; kids profile never shows them.
- **Badges**: geo-blocked / not 24-7 / offline (from checker), catch-up.
- **VOD/series from Xtream** reuse the media-center title page when a TMDB
  id is available; otherwise a simple page from `get_vod_info`/`get_series_info`.
- Copy (formal Arabic, impersonal): «يُعاد الاتصال…»، «انتهى اشتراك هذا
  الحساب»، «القناة غير متاحة حاليًا»، «لا يوجد دليل برامج لهذه القناة».
- All states: loading (shape skeleton), empty («لا توجد قوائم بعد — إضافة
  قائمة»), error (cached + retry), offline.
