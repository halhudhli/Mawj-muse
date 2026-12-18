# تحقق موج (halhudhli/mawj @ 28fa0ca) — بطاقات سلوك لبناء mawj-rust

طريقة القراءة: `get_file_contents` عند `sha=28fa0ca` فقط، طلب واحد كل مرة مع انتظار ~8 ثوانٍ. `search_code` رجع `incomplete_results=true` ونتائج فارغة في كل المحاولات، فلم يُعتمد عليه. لا 429 حقيقي (تنبيه واحد كان كاذباً: الرقم داخل SHA).
اختصار المسارات: `B = composeApp/src/commonMain/kotlin/com/nuvio/app`، و`A = composeApp/src/androidMain/kotlin/com/nuvio/app`.
«مؤكد» = حرفياً في الكود عند هذا الالتزام. «غير مؤكد» = استنتاج من مكتبة/قياسي أو لم يُقرأ.

---

## 1) الحساب / auth

**مؤكد:**
- الخادم Supabase (مكتبة supabase-kt: Auth + Postgrest + Functions + Storage + Realtime). العميل يُبنى من `ServerConfigurationRepository.active`: `backendUrl` + `publishableKey`، وUser-Agent = `NuvioMobile/<VERSION_NAME>`، مهلة طلب 30s واتصال 15s.
  - `B/core/network/SupabaseProvider.kt`، `B/core/network/ServerConfiguration.kt`
- الافتراضي الرسمي (قابل للتجاوز بـ`local.properties`/بيئة `NUVIO_SUPABASE_URL` و`NUVIO_SUPABASE_ANON_KEY` و`NUVIO_SUPABASE_FALLBACK_URL`):
  - الأساسي: `https://api.nuvio.tv`
  - الاحتياطي (fallback عند فشل أصل/502/503/504/520–526 لأسباب SSL/timeout/DNS…): `https://api-two.nuvioapp.space`
  - المفتاح المنشور الافتراضي `sb_publishable_…` موجود حرفياً في `composeApp/build.gradle.kts` (سطرا توليد `SupabaseConfig`) — يُنسخ من هناك، لا يُخترع. قدرات الرسمي: `emailPasswordAuth=true, tvLogin=true, watchParty=true`. خادم مخصص ممكن فقط إن فعّلت `AppFeaturePolicy.customServerConnectionsEnabled`.
  - `composeApp/build.gradle.kts`، `B/core/network/SupabaseEndpointConfig.kt` (فيه حرفياً `/rest/v1/` و`/realtime/v1?nuvio_realtime=1`)
- تسجيل الدخول/إنشاء الحساب: SDK فقط، بلا REST حرفي في المستودع:
  - `client.auth.signInWith(Email){ email; password }`
  - `client.auth.signUpWith(Email){ email; password }`
  - بعدهما `trustNextSessionWithoutValidation=true` (تخطي تحقق فوري واحد).
  - `B/core/auth/AuthRepository.kt`
- الجلسة: حالة من `client.auth.sessionStatus`: `Authenticated(session.user.id, session.user.email, isAnonymous=false)` / `NotAuthenticated` / `Initializing` / `RefreshFailure→Unauthenticated`. عند أول جلسة مخزنة يُتحقق بـ`retrieveUserForCurrentSession(false)`؛ خطأ 401/403 أو JWT invalid/expired/malformed أو user not found/deleted أو FK على `auth.users`/`user_id` ⇒ مسح الجلسة محلياً + `LocalAccountDataCleaner.wipe(userId)` + خروج. خطأ شبكة آخر ⇒ إبقاء الحالة المخزنة.
- بدون حساب: محلي فقط، لا خادم: `Uuid.random()` يُحفظ ويُعامل كـ`Authenticated(isAnonymous=true, email=null)`. الحفظ أندرويد: SharedPreferences `nuvio_auth` مفتاح `anonymous_user_id`.
  - `B/core/auth/AuthStorage.kt`، `A/core/auth/AuthStorage.android.kt`، `B/core/auth/AuthModels.kt`
- خروج: `client.auth.signOut()` (للمجهول: مسح محلي فقط)، وعند فشله `clearSession()`، ثم مسح بيانات الحساب المحلية. حذف حساب: Edge Function اسمها حرفياً `delete-account` ثم signOut ومسح محلي.
- رابط الجهاز (device link): 
  1. RPC `start_device_login_session` بمعاملات `p_device_nonce` (UUID عشوائي)، `p_redirect_base_url` (`https://nuvio.tv/link` للرسمي، أو `<backendUrl>/link` للمخصص)، `p_device_name`، `p_device_type="mobile"`. الاستجابة قائمة، أول عنصر: `device_code`, `user_code`, `verification_uri_complete`, `poll_interval_seconds` (افتراضي 3، يُحصر 2–10). الرمز المعروض: أول 6 أبجدي/رقمي كبيراً بصيغة `XXX-XXX`.
  2. استطلاع RPC `poll_tv_login_session` بـ`p_code=device_code`, `p_device_nonce`، كل `poll_interval`، حتى 120 محاولة، ويتحمل 3 فشلات متتالية. `status`: `pending` يكمل، `approved` ينتقل للإكمال، غير ذلك = منتهٍ.
  3. إكمال: Edge Function `tv-logins-exchange` بجسم `{code, device_nonce}`. الاستجابة: `access_token`, `refresh_token`, `token_type?` (افتراضي `bearer`), `expires_in?` (إلزامي >0 عملياً)، `user?` (وإلا `retrieveUser(accessToken)`). ثم `auth.importSession(UserSession(accessToken, refreshToken, expiresIn, tokenType, user))`.
  - `B/core/auth/DeviceLinkAuthRepository.kt`
- نصوص عربية حرفية (`composeApp/src/commonMain/composeResources/values-ar/strings.xml`): «مرحبًا بعودتك»، «سجّل الدخول للوصول إلى مكتبتك وتقدم المشاهدة»، «أنشئ حسابًا لمزامنة بياناتك بين الأجهزة»، «البريد الإلكتروني»، «كلمة المرور»، «تسجيل الدخول»، «إنشاء حساب»، «المتابعة بدون حساب»، «سيتم حفظ بياناتك محليًا فقط»، «شاهد مكتبتك أينما كنت»، «الدخول عبر رابط»، «فتح nuvio.tv/link»، «بانتظار الموافقة…»، «انتهت صلاحية هذا الرمز.»، «تعذّر الدخول عبر الرابط.»، «فشل تسجيل الدخول»، «فشل إنشاء الحساب». وفي `B/features/auth/AuthScreen.kt` حرفياً: «البوابة».

**غير مؤكد (لا يظهر حرفياً في المستودع):**
- مسارات REST القياسية لـSupabase التي يستدعيها SDK عادة (`/auth/v1/signup`، `/auth/v1/token?grant_type=password|refresh_token`، `/auth/v1/user`، `/auth/v1/logout`، ترويسات `apikey` و`Authorization: Bearer …`)، ومسارات PostgREST (`/rest/v1/<table>`، `/rest/v1/rpc/<fn>`) وFunctions (`/functions/v1/<name>`). مؤكد فقط نمط `/rest/v1/` و`/realtime/v1` و`/storage/v1/object/public/avatars/…` (الأخير في `B/features/profiles/ProfileModels.kt`). تُتحقق عملياً قبل الاعتماد.
- مكان حفظ رمز جلسة Supabase على أندرويد: الكود يثبّت `install(Auth)` بلا إعداد مخصص، فالحفظ افتراضي المكتبة؛ مكانه الدقيق غير مؤكد من هذا المستودع. المؤكد سلوكياً: الجلسة تبقى بعد الإغلاق وتُستعاد وتُتحقق كما أعلاه، و`access_token`+`refresh_token`+`expires_in` هي مكوّناتها.

---

## 2) المزامنة (core/sync وما يتصل بها)

**مؤكد — النطاق والترتيب** (`B/core/sync/SyncManager.kt`):
- كل شيء بمفتاح `profile_id` (رقم الملف، 1..6) عدا الملفات نفسها. السحب الكامل بترتيب: إعدادات الملف ← بيانات اعتماد المزوّدين ← الإضافات ← (الإضافات البرمجية إن فُعّلت) ثم بالتوازي: المكتبة، مصدر التقدم/المشاهَد النشط، المجموعات، إعدادات كتالوجات الرئيسية، الخوادم الوسائطية. فشل خطوة لا يوقف الباقي.
- سحب نشاط عند المقدمة (بعد 2.5s، بحد أدنى دقيقتين بينهما): مكتبة + تقدم/مشاهَد فقط. سحب دوري كل 15 دقيقة. حد أدنى 10s بين السحوبات الكاملة لنفس الملف.
- طلبات الدفع تحمل غالباً `p_origin_client_id`: معرّف ثابت للجهاز بصيغة `nuvio-mobile-` + 32 حرفاً [a-z0-9] (`B/core/sync/SyncClientIdentity.kt`).

**مؤكد — النهايات والصيغ** (كلها PostgREST RPC/جدول عبر SDK؛ المسار الحرفي غير مؤكد كما في §1):
- الملفات الشخصية (`B/features/profiles/ProfileRepository.kt`, `ProfileModels.kt`): `sync_pull_profiles` (بلا معاملات) → قائمة `{id, user_id, profile_index, name, avatar_color_hex (افتراضي #1E88E5), avatar_id?, avatar_url?, profile_background_id?, profile_background_url?, uses_primary_addons, uses_primary_plugins, pin_enabled, pin_locked_until?, created_at, updated_at}`. دفع `sync_push_profiles {p_client_max_profiles=6, p_profiles:[{profile_index,name,avatar_color_hex,uses_primary_addons,uses_primary_plugins,avatar_id?,avatar_url?,profile_background_id?,profile_background_url?}], p_origin_client_id}` ثم سحب. حذف بيانات ملف: `sync_delete_profile_data`. PIN: `verify_profile_pin {p_profile_index?, p_pin}`، `set_profile_pin {…, p_pin, p_current_pin?}`، `clear_profile_pin`، `clear_profile_pin_with_account_password`، `sync_pull_profile_locks` → `{profile_index, pin_enabled, pin_locked_until?}`؛ نتيجة التحقق `{unlocked, retry_after_seconds, message?}`. للمجهول: لا مزامنة ملفات (محلي).
- الإضافات: جدول `addons` قراءة `select where profile_id=? order by sort_order asc` → `{url, name?, enabled=true, sort_order=0}`؛ دفع RPC `sync_push_addons {p_profile_id, p_addons:[{url,name,enabled,sort_order}], p_origin_client_id}` (debounce 500ms). خادم فارغ + محلي موجود أول مرة ⇒ ترحيل المحلي دفعاً؛ خادم فارغ بعد سحب سابق ⇒ إبقاء المحلي. (`B/features/addons/AddonRepository.kt`)
- المكتبة (`B/features/library/sync/SupabaseLibrarySyncAdapter.kt`): `sync_pull_library {p_profile_id,p_limit,p_offset}`، `sync_get_library_delta_cursor {p_profile_id}` → Long، `sync_pull_library_delta {p_profile_id,p_since_event_id,p_limit}`، `sync_push_library_items {p_profile_id,p_items,p_origin_client_id}`، `sync_delete_library_items {p_profile_id,p_keys,p_origin_client_id}`. العنصر: `{content_id, content_type, name, poster?, poster_shape=POSTER|SQUARE|LANDSCAPE, background?, logo?, description?, release_info?, imdb_rating?, genres[], addon_base_url?, added_at}`؛ الدلتا تضيف `{event_id, operation}`. دفع دلتا محلي (upserts/deletes) بـdebounce 500ms، ويُتخطى للمجهول.
- تقدم المشاهدة (`B/features/watching/sync/SupabaseProgressSyncAdapter.kt`): `sync_pull_watch_progress {p_profile_id, p_since_last_watched?, p_limit?}`، `sync_get_watch_progress_delta_cursor`، `sync_pull_watch_progress_delta {p_profile_id,p_since_event_id,p_limit}`، `sync_push_watch_progress {p_profile_id,p_entries,p_origin_client_id}`، `sync_delete_watch_progress {p_profile_id,p_keys,p_origin_client_id}`. العنصر: `{content_id, content_type, video_id, season?, episode?, position (ms), duration (ms), last_watched (epoch ms), progress_key}`؛ الدلتا تضيف `{event_id, operation}`.
- المشاهَد (`B/features/watching/sync/SupabaseWatchedSyncAdapter.kt`): `sync_pull_watched_items {p_profile_id,p_page,p_page_size}`، `sync_get_watched_items_delta_cursor`، `sync_pull_watched_items_delta`، `sync_push_watched_items {p_profile_id,p_items,…}`، `sync_delete_watched_items {p_profile_id,p_keys,…}`. الحقول الظاهرة: `content_id, content_type, watched_at` (+`event_id, operation` للدلتا).
- إعدادات الملف (`B/core/sync/ProfileSettingsSync.kt`): `sync_pull_profile_settings_blob {p_profile_id, p_platform}` → `{profile_id, settings_json, updated_at?}`؛ دفع `sync_push_profile_settings_blob {p_profile_id, p_platform, p_settings_json}` (debounce 1500ms). الـblob: `{version=4, features:{theme_settings, poster_card_style_settings_payload, custom_poster_url_pattern, custom_poster_enabled_screens, card_depth_style_settings_payload, player_settings, stream_badge_settings, debrid_settings, tmdb_settings, mdblist_settings, meta_screen_settings_payload, collection_mobile_settings_payload, continue_watching_settings_payload, trakt_settings_payload, trakt_comments_settings, notifications_settings:{episode_release_alerts_enabled=false}}}` — أغلبها JsonObject/payload نصي كما تُحفظ محلياً.
- بيانات اعتماد المزوّدين (`B/core/sync/ProviderCredentialSync.kt`): `sync_pull_provider_credentials {p_profile_id}`؛ `sync_push_provider_credentials {p_profile_id, p_credentials:[{provider, credential_json}]}`. تشمل مفاتيح debrid (`debrid:<id>`) وTMDB وMDBList وAnimeSkip client id وIntroDB API key. (مفتاح Gemini ليس منها — §6.)
- المجموعات (`B/features/collection/CollectionSyncService.kt`): `sync_pull_collections {p_profile_id}`؛ `sync_push_collections {p_profile_id, p_collections_json, …}`.
- إعدادات كتالوجات الرئيسية (`B/features/home/HomeCatalogSettingsSyncService.kt`): `sync_pull_home_catalog_settings {p_profile_id, p_platform}`؛ `sync_push_home_catalog_settings {p_profile_id, p_platform, p_settings_json}`.
- الخوادم الوسائطية (`B/core/sync/MediaServerSync.kt`): `sync_pull_media_servers {p_profile_id}` → `{servers_json:[…]}`؛ دفع بـ`{p_profile_id, p_servers}`.
- مصدر التقدم قابل للتبديل (Nuvio Sync افتراضياً، أو Trakt/Simkl كمزوّدَي تقدم/مشاهَد/مكتبة/تقييم) — `B/features/watchprogress/WatchProgressSourceCoordinator.kt`، `B/core/tracking/TrackingProviderBootstrap.kt`.

**حُسمت لاحقاً:** `MOBILE_SYNC_PLATFORM = "mobile"` و`HOME_CATALOG_SHARED_SYNC_PLATFORM = "home_catalog_shared"` حرفياً في `B/core/sync/SyncPlatform.kt`.
**غير مؤكد بعد:** نهاية مزامنة الإضافات البرمجية (التنفيذ الفعلي في مصدر flavor غير مقروء؛ الواجهة `B/features/plugins/PluginRepository.kt` فيها `pullFromServer(profileId)` فقط)، وبنية `p_collections_json`/`servers_json` الداخلية بالتفصيل.

---

## 3) الإضافات (addons)

**مؤكد** (`B/features/addons/AddonRepository.kt`, `AddonModels.kt`, `AddonPlatform.kt`, `A/features/addons/AddonPlatform.android.kt`):
- نعم، افتراضية مضمّنة بروابطها:
  - دائماً تُضمّن عند التهيئة (built-in): `https://opensubtitlesv3-pro.dexter21767.com/eyJsYW5ncyI6WyJhcmFiaWMiXSwic291cmNlIjoiYWxsIiwiYWlUcmFuc2xhdGVkIjp0cnVlLCJhdXRvQWRqdXN0bWVudCI6ZmFsc2V9/manifest.json` (OpenSubtitles v3 Pro عربي).
  - تُزرع مرة واحدة أول تشغيل ثم تصبح عادية قابلة للحذف ويبقى حذفها: `https://v3-cinemeta.strem.io/manifest.json` (Cinemeta). علامة الزرع `default_catalog_seeded_v1` في LuxoPrefs.
- التثبيت: رابط manifest بأسلوب Stremio. التطبيع: قصّ، `stremio://`→`https://`، بلا مخطط يُضاف `https://`، حذف fragment، وإلحاق `/manifest.json` إن غاب (مع إبقاء query). تكرار نفس الرابط ⇒ خطأ «هذه الإضافة مثبتة بالفعل.». يُجلب manifest بـGET ويُحلَّل قبل الإضافة؛ فشل ⇒ «تعذر تحميل Manifest». النموذج: `{id, name, description, version, logoUrl?, resources:[{name,types,idPrefixes}], types, idPrefixes, catalogs:[{type,id,name,extra:[{name,isRequired,options,optionsLimit}]}], behaviorHints:{configurable,configurationRequired,adult,p2p}, transportUrl}`.
- الحفظ المحلي أندرويد: SharedPreferences `nuvio_addons`: مفتاح `installed_manifest_urls_<profileId>` (روابط مفصولة بـ`\n` بالترتيب) و`installed_manifest_enabled_states_<profileId>` (أسطر `url\ttrue|false`). الملف الثانوي مع `uses_primary_addons` يستخدم إضافات الملف 1 ولا يدفع.
- كل تغيير (إضافة/حذف/ترتيب/تفعيل) يحفظ محلياً ويدفع للخادم (§2). المعطّلة لا تُحدَّث manifests الخاصة بها ولا تدخل الرئيسية/البحث عن ترجمة.
- نصوص حرفية: «الإضافات»، «رابط الإضافة»، «تثبيت الإضافة»، «جارٍ التثبيت»، «تم تثبيت الإضافة»، «لا توجد إضافات مثبتة بعد.»، «أضف رابط Manifest لبدء تحميل الكتالوجات والبيانات الوصفية ومصادر البث أو الترجمات إلى موج.»، «أدخل رابط الإضافة.»، «نشط»، «معطل»، «قابل للإعداد».

---

## 4) الرئيسية (home)

**مؤكد** (`B/features/home/HomeScreen.kt`, `HomeRepository.kt`, `HomeCatalogDefinitions.kt`, `HomeCatalogSettingsRepository.kt`, `B/features/luxo/MawjHome.kt`):
- مصادر الصفوف: (أ) كتالوجات الإضافات المفعّلة: كل `catalog` في manifest بلا `extra` إلزامي يصبح صفاً، مفتاحه `<manifest.id>:<type>:<catalog.id>`، عنوانه الافتراضي «%1$s - %2$s» (اسم الكتالوج مترجماً عربياً إن عُرف + نوع المحتوى)، ويُزال التكرار بـ`type:catalogName`؛ (ب) كتالوجات خوادم وسيطة متصلة (`ServerCatalog.homeDefinitions()`) تلحق بعدها؛ (ج) المجموعات (collections) كصفوف/مجلدات؛ (د) صفوف خاصة ثابتة الموضع (أدناه). جلب كل صف: `fetchCatalogPage(manifestUrl,type,catalogId,maxItems=18)`، توازي حتى 6، مهلة 30s، معاينة 18 عنصراً و«عرض الكل» عند وجود المزيد.
- الترتيب الافتراضي: ترتيب الإضافات كما هي مثبّتة (sort_order) ثم كتالوجات كل إضافة بترتيب manifest، ثم الخوادم، ثم المجموعات بعد الكتالوجات في قائمة الإعدادات الموحدة. كل صف مفعّل افتراضياً (`enabled=true`) وكمصدر hero افتراضياً (`heroSourceEnabled=true` بحد أقصى لعدد المصادر)، وقابل لإعادة الترتيب/التعطيل/عنوان مخصص، ويُزامَن (§2).
- ترتيب الشاشة من الأعلى (وضع «موج» `mawjStage=true` افتراضياً):
  1. Hero (مفعّل افتراضياً، `FULL_BLEED`، trailer مطفأ افتراضياً): حتى 8 عناصر مخلوطة عشوائياً ببذرة ثابتة من عناصر صفوف الكتالوجات المسموحة كمصدر hero، بلا تكرار `type:id`؛ إن فرغت الكتالوجات فمن المجموعات المفعّلة (حتى 6 مصادر × 8، round-robin ثم خلط، حد 8).
  2. «متابعة المشاهدة» ثم صف القادم/التالي (upcoming) إن وجد — من تقدم المشاهدة + up-next للحلقات، الأحدث أولاً والقادم بالأقرب تاريخاً.
  3. «بوصلة المزاج» (صف أمزجة يجمّع من صفوف الرئيسية المحمّلة حسب النوع).
  4. بطاقة «وش أشوف الليلة؟» (`LuxoTonightCard`).
  5. صفوف الكتالوجات بترتيب الإعدادات.
  6. «الجزر»: المجموعات كتبويبات ومجلداتها بطاقات (بدل صف لكل مجموعة في وضع موج).
  7. شريط العدّ التنازلي (`LuxoCountdownStrip`) أخيراً.
  - عند إطفاء `mawjStage` تظهر بدلاً/إضافةً: بانر الموسم، العدّ التنازلي قبل الصفوف، «لأنه تمت مشاهدة…»، بطاقة الاكتشاف، وصف لكل مجموعة في موضعه بالإعدادات.
- فراغ: بلا إضافات نشطة/خوادم/مجموعات تظهر متابعة المشاهدة ثم بطاقة فراغ؛ نصوص حرفية: «لا توجد صفوف متاحة للرئيسية»، «لا توفر الإضافات المثبتة حاليًا كتالوجات متوافقة مع الشاشة الرئيسية من دون بيانات إضافية مطلوبة.»، «ثبّت وتحقق من إضافة واحدة على الأقل قبل تحميل صفوف الكتالوجات في الرئيسية.»، «عرض الكل».

**غير مؤكد:** حد مصادر hero الرقمي، وتفاصيل خوارزمية up-next/الأمزجة/«الليلة» الداخلية (لم تُقرأ ملفاتها كاملة).

---

## 5) المشغّل

**مؤكد — اختيار المحرك** (`B/features/player/PlayerModels.kt`, `PlayerSettingsRepository.kt`, `A/features/player/PlayerEngine.android.kt`, `B/features/player/LuxoAvEnhance.kt`):
- إعداد `androidPlaybackEngine`: `Auto` (الافتراضي) / `ExoPlayer` / `libmpv`، يُحفظ بالاسم.
- `Auto`: يبدأ libmpv فقط إن فُعّل أيٌّ من تحسينات الصورة التي تتطلبه (تنعيم الحركة `smoothMotion`، أو upscale>0، أو deband) — وكلها مطفأة افتراضياً — وإلا يبدأ ExoPlayer. إن فشل ExoPlayer في Auto يتحول تلقائياً إلى libmpv لنفس المصدر. الاختيار الصريح لا يتحول.
- libmpv افتراضياً: `vo=gpu-next` (بديل `gpu` للتوافق؛ الملف المحلي يُفرض له `gpu`)، فك ترميز عتادي مفعّل، وميزة «فك ترميز آمن» `safeHwdec=true` افتراضياً (mediacodec-copy بدل zero-copy). [تفاصيل المسار الآمن المفروض لنسخة Rust في بطاقة المرحلة 0، لا هنا.]

**مؤكد — ترجمة/صوت:**
- افتراضيات: لغة صوت مفضلة `device` (لغة الجهاز) وثانوية لا شيء؛ لغة ترجمة مفضلة `none` (بلا ترجمة تلقائية) وثانوية لا شيء؛ خيارات أيضاً `original` للصوت و`forced` للترجمة. (`PlayerSettingsRepository.kt`, `PlayerLanguagePreferences.kt` — تطبيع رموز اللغات وaliases مثل `ara→ar`.)
- ترجمات خارجية من الإضافات المفعّلة ذات مورد `subtitles`/`subtitle` المطابق للنوع وبادئة المعرّف: GET متوازٍ بمهلة 10s لكل إضافة، استجابة `{subtitles:[{id?,url,lang|language|languageCode|locale|label}]}`؛ تُدمج مع المدمجة في قائمة اختيار واحدة. (`B/features/player/AddonSubtitleLoader.kt`)
- اختيار المسار يدوي من قوائم الصوت/الترجمة، مع تأخير ترجمة قابل للضبط، وترجمة عربية عبر Gemini كميزة (§6)، وذاكرة صوت/ترجمة/سرعة لكل مسلسل (`seriesMemory=true`).

**مؤكد — تخطي المقدمة** (`B/features/player/skip/*`, `PlayerSettingsRepository.kt`):
- `skipIntroEnabled=true` افتراضياً؛ زر تخطٍّ يظهر داخل المقطع («تخطي المقدمة»/«تخطي الملخص»/«تخطي النهاية» حرفياً). التخطي التلقائي `autoSkipSegmentTypes` فارغ افتراضياً (يُفعَّل لكل نوع على حدة). AnimeSkip مطفأ افتراضياً ويحتاج client id؛ إرسال المقدمات مطفأ افتراضياً.
- مصادر المقاطع بدمج أولوية لكل فئة (افتتاحية/نهاية/ملخص): IntroDB أولاً (بـIMDb+موسم+حلقة؛ للأفلام outro/post-credits مع قصّ النهاية قبل مشهد ما بعد الاعتمادات)، ثم AnimeSkip (GraphQL، AniList id + client id)، ثم AniSkip (MAL id). أنواع: intro/recap/outro/post-credits وما يقابلها أنمي.

**مؤكد — PiP** (`A/features/player/PlayerPictureInPictureManager.android.kt`):
- أندرويد 8+ مع ميزة PiP بالجهاز. أثناء تشغيل فعلي: Android 12+ `setAutoEnterEnabled(active && playing)` + seamless resize؛ قبل 12 يُدخل عند `onUserLeaveHint` إن كان نشطاً ويشغّل. نسبة أبعاد من حجم الفيديو محصورة بين 1/2.39 و2.39. إغلاق نافذة PiP دون عودة للمقدمة خلال 250ms ⇒ إيقاف مؤقت. لا مفتاح إعداد منفصل ظاهر في هذا الملف.
- `miniPlayerEnabled=true` افتراضياً (مشغّل مصغّر داخل التطبيق، منفصل عن PiP).

**حُسمت لاحقاً بقراءة `SkipIntroApi.kt` عند الالتزام نفسه:** AniSkip قاعدته `https://api.aniskip.com/v2/` ونهايته `skip-times/<malId>/<episode>?<types>&episodeLength=0`؛ تحويل المعرّفات ARM قاعدته `https://arm.haglund.dev/api/v2/` (`imdb?id=…&include=myanimelist,anilist,kitsu` و`ids?source=…&id=…&include=…`)؛ AnimeSkip قاعدته `https://api.anime-skip.com/` ونهايته `graphql` بـPOST؛ IntroDB قاعدته `IntroDbConfig.URL` (قيمتها لم تُقرأ بعد) ونهاياته `<base>/segments?imdb_id=…&season=…&episode=…` وللأفلام `…&is_movie=true` والإرسال `<base>/submit` بمفتاح API.
**غير مؤكد بعد:** قيمة `IntroDbConfig.URL` الحرفية، وقواعد اختيار مسار تلقائي دقيقة عند تعارض اللغات.

---

## 6) Gemini

**مؤكد** (`B/features/luxo/LuxoGeminiKey.kt`, `B/features/details/LuxoCompanion.kt`, `B/features/luxo/LuxoFeatures.kt`, `composeApp/build.gradle.kts`):
- أين يُدخل: الإعدادات ← «المزايا» بلوك «🔑 مفتاح Gemini» (إضافة/اختبار/تغيير/حذف، عرض مقنّع أول 4 وآخر 4)، وأيضاً داخل ورقة «رفيق موج» عند غياب المفتاح. نص حرفي: «يُنشأ مجاناً من aistudio.google.com ← Get API key، ويُحفظ على هذا الجهاز فقط.» و«الصق المفتاح هنا»، «حفظ»، «اختبار»، «المفتاح يعمل ✓»، «حُفظ المفتاح ✓»، «حُذف المفتاح». اختبار المفتاح يرسل «أجب بكلمة واحدة: تمام».
- الحفظ: ملف محلي `luxo/gemini_api_key` عبر AppFileCache، على الجهاز فقط، لا يُزامَن (§2). إن غاب المحلي يُستخدم مفتاح مضمّن وقت البناء `LuxoGeminiConfig.KEY` من خاصية `LUXO_GEMINI_KEY` (فارغة افتراضياً في المستودع).
- النموذج والنهاية: POST `https://generativelanguage.googleapis.com/v1beta/models/<model>:generateContent` بترويسة `x-goog-api-key: <key>` و`Content-Type: application/json`، مهلة 60s. جسم `{contents:[{parts:[{inline_data:{mime_type,data}}?, {text:prompt}]}], tools?:[{google_search:{}}]}` (بحث Google اختياري للأسئلة الحرة). الرد يُقرأ من `candidates[0].content.parts[].text`.
- سلسلة النماذج: المثبّت `gemini-3.5-flash-lite` أولاً (3 محاولات)، ثم `gemini-flash-lite-latest`، `gemini-flash-latest`، `gemini-2.5-flash-lite`. عند 429/500/502/503/504 إعادة بعد 1.5s×المحاولة ثم النموذج التالي؛ 404 للنموذج التالي؛ 400 مع البحث ⇒ إعادة بلا بحث؛ خطأ مفتاح/صلاحية ⇒ توقف فوري «تعذّر رد الرفيق: …». فشل الكل: «Gemini مشغول الآن على كل النماذج المتاحة (…)…»؛ فشل اتصال: «تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح.».
- الميزات المعتمدة عليه (نص البلوك حرفياً): «تعتمد عليه: رفيق موج، ترجمة موج، البحث بالوصف وبالصورة، «أين قيلت هذه العبارة؟»، «من في المشهد؟»، الموسيقى التصويرية، مواقع التصوير، «هل تعلم؟»، بين الرواية والشاشة، دليل الأهل، اختبار الحلقة، واقتراح المساء.» الرفيق نفسه: ملخص بلا حرق، شرح نهاية، طاقم، لماذا يعجبك، مشابهات، نبذة شخص/أفضل أعماله/من أين أبدأ/طرائف، وتلخيص حتى حلقة وصلها المشاهد، وأسئلة حرة (صوتية أيضاً).
- مفاتيح الميزات في `LuxoFeatures` (تُحفظ JSON بمفتاح `features_v1`): `subtitleTranslate`, `describeSearch`, `imageSearch`, `quoteFinder`, `whoInScene`, `soundtrack`, `filmingLocations`, `trivia`, `bookVsScreen`, `parentsGuide`, `episodeQuiz`, `eveningPick`, `arabicTranslate`, `companionVoice`, `endingExplained` — **كلها `true` افتراضياً، ليست مطفأة**. لكن بلا مفتاح (محلي أو مضمّن بناءً) تطلب الميزة إدخاله ولا تعمل. أي: الافتراضي «مفعّلة بانتظار مفتاح»، خلاف خطة Rust «مطفأة افتراضياً بمفتاح المستخدم» — قرار نسخة Rust يبقى كما في الخطة إن أُريد، لكنه ليس سلوك موج الحالي.

**غير مؤكد:** هل نسخة الإصدار الفعلية تُبنى بمفتاح `LUXO_GEMINI_KEY` مضمّن (لا يظهر في المستودع)، ومكان AppFileCache الدقيق على القرص.

---

## تحديث 2026-12-18 (تشغيلات 113–116)
- حُسم `p_platform`: `"mobile"` و`"home_catalog_shared"` (§2).
- حُسمت المشاهدة الجماعية من الكود: RPCs `watch_party_*` وقناة Realtime خاصة `watch-party:<id>` وعتبات مزامنة 250/80/1500ms (بطاقة `party-realtime.md`).
- نهايات تخطي المقدمة المؤكدة: AniSkip `https://api.aniskip.com/v2/`، وARM `https://arm.haglund.dev/api/v2/`، وAnimeSkip `https://api.anime-skip.com/graphql`. قيمة `IntroDbConfig.URL` مولّدة وقت البناء ولا تظهر حرفياً؛ تبقى غير مؤكدة ولا تُخترع.
- الباقي غير المؤكد بصدق: مسارات Supabase REST القياسية (تُستخدم عملياً في نسخة Rust)، مكان حفظ جلسة SDK، مزامنة الإضافات البرمجية، بنية collections/servers_json، حد مصادر hero وخوارزميات up-next/الأمزجة، مفتاح Gemini المضمّن في إصدار موج.
