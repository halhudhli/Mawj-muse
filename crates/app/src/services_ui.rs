//! الربط الحي بالخدمات الخارجية: TMDB وMDBList وAniList وTrakt
//! وSimkl بمفاتيح المستخدم المحفوظة آمناً (secrets.rs).
//!
//! قواعد صارمة:
//! - كل طلب على خيط خلفي (المستدعي يضمن؛ scrobble/pull تنشئ
//!   خيطها)، بمهلة قصيرة، وكاش قرص عبر core-net بمعرّف دلالي
//!   بلا سر حيث ينفع الكاش (إثراء/رائج/بحث/تقييمات).
//! - بلا مفتاح: لا طلب ولا خطأ ولا تغيير في الواجهة. AniList
//!   استثناء: GraphQL عام بلا مفتاح، والرمز اختياري إن حُفظ.
//! - لا تسجيل لمفاتيح أو روابط كاملة أبداً؛ الفشل صامت دائماً
//!   (None/قائمة فارغة) ولا يعطّل مشاهدة ولا تنقّلاً.
//! - مفاتيح الإعدادات tmdb.enabled/mdblist.enabled: الافتراضي
//!   غير مؤكد من موج (TODO في core-settings)؛ إدخال المستخدم
//!   مفتاحه يُعدّ تفعيلاً، ولا يُطفأ إلا بإطفاء صريح (false).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use core_addons::json::Json;
use core_services::{anilist, mdblist, simkl, tmdb, trakt, MediaIds, MediaKind, RequestSpec};

pub use core_services::trakt::ScrobbleAction;

/// مهلة طلب خدمة واحد بالثواني (اتصال+قراءة تقريباً).
const TIMEOUT_SECS: u64 = 8;
const DETAILS_CACHE_SECS: u64 = 24 * 3600;
const TRENDING_CACHE_SECS: u64 = 6 * 3600;
const SEARCH_CACHE_SECS: u64 = 6 * 3600;
const RATINGS_CACHE_SECS: u64 = 24 * 3600;
/// لغة TMDB؛ TODO(تحقق): لغة موج الدقيقة وتراجعها.
const TMDB_LANGUAGE: &str = "ar";

/// مرجع عمل محلول من معرّف الكتالوج/الحلقة.
#[derive(Debug, Clone)]
pub struct WorkRef {
    pub kind: MediaKind,
    pub ids: MediaIds,
    pub season_episode: Option<(i64, i64)>,
}

fn kind_from_type(type_: &str) -> MediaKind {
    match type_ {
        "movie" => MediaKind::Movie,
        "anime" => MediaKind::Anime,
        _ => MediaKind::Series,
    }
}

fn is_imdb_id(text: &str) -> bool {
    text.len() > 2
        && text.starts_with("tt")
        && text[2..].chars().all(|c| c.is_ascii_digit())
}

/// تحليل معرّف عمل/حلقة كما يأتي من الكتالوجات:
/// `tt…` و`tt…:موسم:حلقة` و`tmdb:123` و`tmdb:movie|tv:123`
/// و`anilist:123` و`mal:123`. غير المعروف يبقى بلا معرّفات
/// (لا طلبات خدمة له إلا بحث TMDB/AniList بالعنوان).
pub fn parse_work_ref(type_: &str, id: &str) -> WorkRef {
    let mut kind = kind_from_type(type_);
    let mut ids = MediaIds::default();
    let mut season_episode = None;
    let parts: Vec<&str> = id.split(':').collect();
    match parts.as_slice() {
        [single] if is_imdb_id(single) => ids.imdb = Some((*single).to_owned()),
        [base, season, episode] if is_imdb_id(base) => {
            ids.imdb = Some((*base).to_owned());
            if let (Ok(s), Ok(e)) = (season.parse::<i64>(), episode.parse::<i64>()) {
                season_episode = Some((s, e));
            }
        }
        ["tmdb", number] => ids.tmdb = number.parse().ok(),
        ["tmdb", segment, number] => {
            kind = if *segment == "movie" {
                MediaKind::Movie
            } else {
                MediaKind::Series
            };
            ids.tmdb = number.parse().ok();
        }
        ["anilist", number] => {
            kind = MediaKind::Anime;
            ids.anilist = number.parse().ok();
        }
        ["mal", number] => {
            kind = MediaKind::Anime;
            ids.mal = number.parse().ok();
        }
        _ => {}
    }
    WorkRef {
        kind,
        ids,
        season_episode,
    }
}

/// انتظار قصير لجاهزية الحفظ الآمن عند الإقلاع؛ خيوط خلفية فقط.
fn wait_secrets() {
    if cfg!(target_os = "android") {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !crate::secrets::available() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn secret(name: &str) -> Option<core_services::Secret> {
    crate::secrets::service_secret(name).filter(|s| !s.is_empty())
}

/// مفتاح إعداد صريح الإطفاء فقط يوقف الخدمة (انظر رأس الملف).
fn setting_enabled(dir: &PathBuf, id: &str) -> bool {
    core_settings::SettingsStore::load_from(&dir.join("settings.json"))
        .map(|store| store.effective_bool(id) != Some(false))
        .unwrap_or(true)
}

/// تنفيذ طلب بلا كاش (scrobble/مزامنة)؛ الفشل None صامتاً.
fn execute(spec: &RequestSpec) -> Option<String> {
    let headers: Vec<(&str, &str)> = spec
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    core_net::send_text(
        spec.method == core_services::HttpMethod::Post,
        &spec.url,
        spec.body.as_deref(),
        &headers,
        TIMEOUT_SECS,
    )
    .ok()
}

/// تنفيذ طلب مع كاش قرص بمعرّف دلالي بلا سر.
fn execute_cached(
    dir: &PathBuf,
    cache_id: &str,
    spec: &RequestSpec,
    max_age_secs: u64,
) -> Option<String> {
    let headers: Vec<(&str, &str)> = spec
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let result = if spec.method == core_services::HttpMethod::Post {
        core_net::post_cached_id(
            dir,
            cache_id,
            &spec.url,
            spec.body.as_deref().unwrap_or_default(),
            &headers,
            max_age_secs,
            TIMEOUT_SECS,
        )
    } else {
        core_net::get_cached_id(
            dir,
            cache_id,
            &spec.url,
            &headers,
            max_age_secs,
            TIMEOUT_SECS,
        )
    };
    result.ok().map(|(body, _)| body)
}

fn kind_segment(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Movie => "movie",
        MediaKind::Series | MediaKind::Anime => "tv",
    }
}

// ---------------------------------------------------------------- TMDB

/// تفاصيل TMDB لعمل: حلّ المعرّف (tmdb مباشرة، أو find بـIMDb،
/// أو بحث بالعنوان أول نتيجة — أخيراً فقط لغياب المعرّفات)،
/// ثم details مع credits/images/similar. بلا مفتاح أو مطفأ
/// صراحة: None بلا أي طلب.
pub fn fetch_tmdb_details(
    dir: &PathBuf,
    work: &WorkRef,
    title: &str,
) -> Option<tmdb::Details> {
    wait_secrets();
    if !setting_enabled(dir, "tmdb.enabled") {
        return None;
    }
    let key = secret(crate::secrets::names::TMDB_API_KEY)?;
    let tmdb_id = match work.ids.tmdb {
        Some(id) => Some(id),
        None => match &work.ids.imdb {
            Some(imdb) => {
                let spec = tmdb::find_by_external_id(imdb, "imdb_id", &key, TMDB_LANGUAGE);
                let body = execute_cached(
                    dir,
                    &format!("tmdb-find-{imdb}"),
                    &spec,
                    DETAILS_CACHE_SECS,
                )?;
                let root = Json::parse(&body).ok()?;
                tmdb::parse_find_results(&root).first().map(|t| t.tmdb_id)
            }
            None if !title.trim().is_empty() => {
                let spec = tmdb::search(work.kind, title.trim(), &key, TMDB_LANGUAGE);
                let body = execute_cached(
                    dir,
                    &format!(
                        "tmdb-search-{}-{}",
                        kind_segment(work.kind),
                        title.trim().to_lowercase()
                    ),
                    &spec,
                    SEARCH_CACHE_SECS,
                )?;
                let root = Json::parse(&body).ok()?;
                tmdb::parse_results(&root).first().map(|t| t.tmdb_id)
            }
            None => None,
        },
    }?;
    let spec = tmdb::details(work.kind, tmdb_id, &key, TMDB_LANGUAGE);
    let body = execute_cached(
        dir,
        &format!(
            "tmdb-details-{}-{tmdb_id}-{TMDB_LANGUAGE}",
            kind_segment(work.kind)
        ),
        &spec,
        DETAILS_CACHE_SECS,
    )?;
    let root = Json::parse(&body).ok()?;
    tmdb::parse_details(&root)
}

/// عنصر صف رائج جاهز للرئيسية.
#[derive(Debug, Clone)]
pub struct TrendingItem {
    pub id: String,
    pub type_: String,
    pub title: String,
    pub rating: String,
    pub year: String,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
}

/// صفا TMDB الرائج (أفلام/مسلسلات الأسبوع) للرئيسية؛ بلا
/// مفتاح قائمة فارغة ولا يتغير شيء. معرّف العنصر tmdb:… حتى
/// تفتح صفحة العمل وتُثرى؛ المصادر للإضافات قد لا تحلّه
/// (TODO: ربط imdb عبر external_ids عند فتح العمل).
pub fn fetch_trending_rows(dir: &PathBuf) -> Vec<(String, String, Vec<TrendingItem>)> {
    wait_secrets();
    if !setting_enabled(dir, "tmdb.enabled") {
        return Vec::new();
    }
    let Some(key) = secret(crate::secrets::names::TMDB_API_KEY) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (kind, row_id, label) in [
        (MediaKind::Movie, "tmdb-trending-movie", "TMDB الرائج — أفلام"),
        (MediaKind::Series, "tmdb-trending-tv", "TMDB الرائج — مسلسلات"),
    ] {
        let spec = tmdb::trending(kind, &key, TMDB_LANGUAGE);
        let Some(body) = execute_cached(
            dir,
            &format!("tmdb-trending-{}-{TMDB_LANGUAGE}", kind_segment(kind)),
            &spec,
            TRENDING_CACHE_SECS,
        ) else {
            continue;
        };
        let Ok(root) = Json::parse(&body) else {
            continue;
        };
        let items: Vec<TrendingItem> = tmdb::parse_results(&root)
            .into_iter()
            .take(24)
            .filter(|t| !t.title.is_empty())
            .map(|t| TrendingItem {
                id: format!("tmdb:{}:{}", kind_segment(kind), t.tmdb_id),
                type_: if kind == MediaKind::Movie {
                    "movie".to_owned()
                } else {
                    "series".to_owned()
                },
                title: t.title,
                rating: t
                    .vote_average
                    .filter(|v| *v > 0.0)
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_default(),
                year: t.year.map(|y| y.to_string()).unwrap_or_default(),
                poster_url: t.poster_path.map(|p| tmdb::image_url(&p, "w500")),
                backdrop_url: t.backdrop_path.map(|p| tmdb::image_url(&p, "w1280")),
            })
            .collect();
        if !items.is_empty() {
            rows.push((row_id.to_owned(), label.to_owned(), items));
        }
    }
    rows
}

// ------------------------------------------------------------- MDBList

/// تقييمات MDBList بمعرّف IMDb (المفضّل) أو TMDB؛ بلا مفتاح
/// أو بلا معرّف: None بلا طلب.
pub fn fetch_mdblist_ratings(
    dir: &PathBuf,
    work: &WorkRef,
    tmdb_id: Option<i64>,
) -> Option<mdblist::Ratings> {
    wait_secrets();
    if !setting_enabled(dir, "mdblist.enabled") {
        return None;
    }
    let key = secret(crate::secrets::names::MDBLIST_API_KEY)?;
    let (spec, cache_id) = match &work.ids.imdb {
        Some(imdb) => (
            mdblist::ratings_by_imdb(imdb, &key),
            format!("mdblist-imdb-{imdb}"),
        ),
        None => {
            let id = tmdb_id.or(work.ids.tmdb)?;
            (
                mdblist::ratings_by_tmdb(work.kind, id, &key),
                format!("mdblist-tmdb-{}-{id}", kind_segment(work.kind)),
            )
        }
    };
    let body = execute_cached(dir, &cache_id, &spec, RATINGS_CACHE_SECS)?;
    let root = Json::parse(&body).ok()?;
    let ratings = mdblist::parse_ratings(&root);
    if ratings.ratings.is_empty() {
        None
    } else {
        Some(ratings)
    }
}

/// أسطر تقييم جاهزة للعرض (تسمية عربية، قيمة منسقة)، بحد 6.
pub fn mdblist_lines(ratings: &mdblist::Ratings) -> Vec<(String, String)> {
    ratings
        .ratings
        .iter()
        .filter_map(|rating| {
            let (label, percent) = match rating.source.to_ascii_lowercase().as_str() {
                "imdb" => ("IMDb", false),
                "tmdb" => ("TMDB", false),
                "tomatoes" | "rotten_tomatoes" | "rottentomatoes" => {
                    ("Rotten Tomatoes", true)
                }
                "metacritic" => ("Metacritic", true),
                "trakt" => ("Trakt", false),
                "letterboxd" => ("Letterboxd", false),
                "myanimelist" | "mal" => ("MyAnimeList", false),
                _ => return None,
            };
            let value = match (rating.value, rating.score) {
                (Some(value), _) if percent => format!("{value:.0}%"),
                (Some(value), _) => format!("{value:.1}"),
                (None, Some(score)) => format!("{score:.0}"),
                (None, None) => return None,
            };
            Some((format!("تقييم {label}"), value))
        })
        .take(6)
        .collect()
}

// ------------------------------------------------------------- AniList

/// بحث أنمي AniList (GraphQL عام؛ رمز المستخدم اختياري إن
/// حُفظ). كاش قرص بمعرّف الاستعلام؛ الفشل قائمة فارغة.
pub fn anilist_search(dir: &PathBuf, query: &str) -> Vec<anilist::AnimeTitle> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    wait_secrets();
    let token = secret(crate::secrets::names::ANILIST_ACCESS_TOKEN);
    let spec = anilist::search_with_token(query, 1, token.as_ref());
    let Some(body) = execute_cached(
        dir,
        &format!("anilist-search-{}", query.to_lowercase()),
        &spec,
        SEARCH_CACHE_SECS,
    ) else {
        return Vec::new();
    };
    Json::parse(&body)
        .map(|root| anilist::parse_search_results(&root))
        .unwrap_or_default()
}

/// بيانات أنمي لصفحة العمل: بمعرّف AniList إن وُجد، وإلا أول
/// نتيجة بحث بالعنوان (للأعمال المصنفة أنمي فقط يستدعيها
/// المستدعي).
pub fn fetch_anilist_details(
    dir: &PathBuf,
    work: &WorkRef,
    title: &str,
) -> Option<anilist::AnimeTitle> {
    wait_secrets();
    if let Some(id) = work.ids.anilist {
        let token = secret(crate::secrets::names::ANILIST_ACCESS_TOKEN);
        let spec = anilist::media_with_token(id, token.as_ref());
        let body = execute_cached(
            dir,
            &format!("anilist-media-{id}"),
            &spec,
            DETAILS_CACHE_SECS,
        )?;
        let root = Json::parse(&body).ok()?;
        return anilist::parse_media_root(&root);
    }
    anilist_search(dir, title).into_iter().next()
}

/// وصف AniList قد يحمل وسوم HTML بسيطة رغم asHtml:false.
pub fn strip_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

// ------------------------------------------------------- Trakt/Simkl

/// منع تكرار نفس فعل scrobble لنفس العمل خلال ثوانٍ (إغلاق +
/// إيقاف + انتهاء قد تتزامن).
static LAST_SCROBBLE: Mutex<Option<(String, i64)>> = Mutex::new(None);

fn scrobble_deduped(action: ScrobbleAction, work_id: &str) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let key = format!("{}:{work_id}", action.segment());
    let mut last = LAST_SCROBBLE.lock().unwrap();
    if let Some((previous, at)) = last.as_ref() {
        if *previous == key && now - *at < 4 {
            return true;
        }
    }
    *last = Some((key, now));
    false
}

/// scrobble/checkin عند بدء التشغيل وإيقافه المؤقت وانتهائه
/// إلى Trakt وSimkl بمفاتيح المستخدم، على خيط خلفي واحد.
/// بلا معرّفات قابلة للربط أو بلا مفاتيح: لا شيء. الفشل صامت.
pub fn scrobble_async(
    action: ScrobbleAction,
    type_: &str,
    work_id: &str,
    episode_id: Option<&str>,
    progress_percent: f64,
) {
    if scrobble_deduped(action, work_id) {
        return;
    }
    let mut work = parse_work_ref(type_, work_id);
    if work.season_episode.is_none() {
        if let Some(episode) = episode_id {
            let episode_ref = parse_work_ref(type_, episode);
            work.season_episode = episode_ref.season_episode;
            if work.ids.imdb.is_none() {
                work.ids.imdb = episode_ref.ids.imdb;
            }
            if work.ids.tmdb.is_none() {
                work.ids.tmdb = episode_ref.ids.tmdb;
            }
            if work.ids.anilist.is_none() {
                work.ids.anilist = episode_ref.ids.anilist;
            }
        }
    }
    if work.ids.imdb.is_none() && work.ids.tmdb.is_none() && work.ids.anilist.is_none() {
        return;
    }
    let progress = if progress_percent.is_finite() {
        progress_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    std::thread::spawn(move || {
        wait_secrets();
        if let (Some(client), Some(token)) = (
            secret(crate::secrets::names::TRAKT_CLIENT_ID),
            secret(crate::secrets::names::TRAKT_ACCESS_TOKEN),
        ) {
            let spec = trakt::scrobble(
                action,
                work.kind,
                &work.ids,
                work.season_episode,
                progress,
                &client,
                &token,
            );
            let _ = execute(&spec);
        }
        if let (Some(client), Some(token)) = (
            secret(crate::secrets::names::SIMKL_CLIENT_ID),
            secret(crate::secrets::names::SIMKL_ACCESS_TOKEN),
        ) {
            let spec = simkl::scrobble(
                action,
                work.kind,
                &work.ids,
                work.season_episode,
                progress,
                &client,
                &token,
            );
            let _ = execute(&spec);
        }
    });
}

/// قراءة تقدم محفوظ من Trakt/Simkl (sync/playback) وتحويله
/// لصيغة التقدم المحلي (النوع، id، العنوان، موضع ثوانٍ، مدة
/// ثوانٍ). النسبة وحدها لا تكفي للاستئناف: المدة من الرد إن
/// وُجدت وإلا من TMDB (كاش، بحد 8 محاولات حلّ)؛ ما تعذّرت
/// مدته يُتخطى بصدق بدل موضع مخترع. خيط خلفي عند المستدعي.
pub fn pull_playback_progress(
    dir: &PathBuf,
) -> Vec<(String, String, String, f64, f64)> {
    wait_secrets();
    let mut items: Vec<trakt::PlaybackItem> = Vec::new();
    if let (Some(client), Some(token)) = (
        secret(crate::secrets::names::TRAKT_CLIENT_ID),
        secret(crate::secrets::names::TRAKT_ACCESS_TOKEN),
    ) {
        for kind in [MediaKind::Movie, MediaKind::Series] {
            let spec = trakt::sync_playback(kind, &client, &token);
            if let Some(body) = execute(&spec) {
                if let Ok(root) = Json::parse(&body) {
                    items.extend(trakt::parse_playback(&root));
                }
            }
        }
    }
    if let (Some(client), Some(token)) = (
        secret(crate::secrets::names::SIMKL_CLIENT_ID),
        secret(crate::secrets::names::SIMKL_ACCESS_TOKEN),
    ) {
        for kind in [MediaKind::Movie, MediaKind::Series, MediaKind::Anime] {
            let spec = simkl::sync_playback(kind, &client, &token);
            if let Some(body) = execute(&spec) {
                if let Ok(root) = Json::parse(&body) {
                    items.extend(simkl::parse_playback(&root, kind));
                }
            }
        }
    }
    let mut out: Vec<(String, String, String, f64, f64)> = Vec::new();
    let mut runtime_resolves = 0;
    for item in items {
        if !(1.0..95.0).contains(&item.progress_percent) {
            continue;
        }
        let kind = item.kind.unwrap_or(MediaKind::Series);
        let (type_, base_id) = match (&item.ids.imdb, item.ids.tmdb, item.ids.anilist) {
            (Some(imdb), _, _) => (
                if kind == MediaKind::Movie {
                    "movie"
                } else {
                    "series"
                },
                imdb.clone(),
            ),
            (None, Some(tmdb_id), _) => (
                if kind == MediaKind::Movie {
                    "movie"
                } else {
                    "series"
                },
                format!("tmdb:{}:{tmdb_id}", kind_segment(kind)),
            ),
            (None, None, Some(anilist_id)) => {
                ("anime", format!("anilist:{anilist_id}"))
            }
            (None, None, None) => continue,
        };
        let id = match item.season_episode {
            Some((season, episode)) if item.ids.imdb.is_some() => {
                format!("{base_id}:{season}:{episode}")
            }
            _ => base_id,
        };
        if out.iter().any(|(_, existing, _, _, _)| *existing == id) {
            continue;
        }
        let runtime_minutes = match item.runtime_minutes.filter(|r| *r > 0) {
            Some(runtime) => Some(runtime),
            None if runtime_resolves < 8 => {
                runtime_resolves += 1;
                let work = WorkRef {
                    kind,
                    ids: item.ids.clone(),
                    season_episode: item.season_episode,
                };
                fetch_tmdb_details(dir, &work, &item.title)
                    .and_then(|details| details.runtime_minutes)
            }
            None => None,
        };
        let Some(runtime_minutes) = runtime_minutes.filter(|r| *r > 0) else {
            continue;
        };
        let duration = runtime_minutes as f64 * 60.0;
        let position = duration * item.progress_percent / 100.0;
        out.push((
            type_.to_owned(),
            id,
            item.title,
            position,
            duration,
        ));
        if out.len() >= 50 {
            break;
        }
    }
    out
}
