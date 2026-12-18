//! ربط البحث بالوصف (2.3) وجدول المدّ (2.6) ودليل البرامج
//! (2.9): الواجهات في search/library/livetv، وهنا توصيلها
//! بالبيانات. البحث بالوصف عبر Gemini بمفتاح المستخدم؛
//! جدول المدّ مواعيد إصدارات TMDB العامة بمفتاح المستخدم
//! (لا حلقات أعمال محفوظة، ويُصرَّح بذلك في سطر الحالة)؛
//! الدليل من XMLTV (محفوظ/ترويسة url-tvg/xmltv.php مشتق)
//! بمطابقة tvg-id ثم الاسم، على البطاقات وورقة الدليل.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    ChannelItem, DescribeItem, EpgProgramme, LibraryState, LiveTvState,
    MainWindow, PosterItem, SearchState, TideDay, TideEntry,
};

/// إزاحة التوقيت المحلي للعرض (يوم المدّ وساعة الدليل).
/// TODO(تحقق): تُقرأ منطقة الجهاز الزمنية من Java بدل ثابت
/// الرياض (UTC+3)؛ بلا ذلك تنزاح الساعة خارجها.
const TZ_OFFSET_SECS: i64 = 3 * 3600;
/// نطاق جدول المدّ حول اليوم: أسبوعان ماضيان وخمسة قادمة.
const TIDE_FROM_DAYS: i64 = -14;
const TIDE_TO_DAYS: i64 = 35;
const TIDE_CACHE_SECS: u64 = 12 * 3600;
/// نافذة الدليل المحفوظة بالذاكرة والكاش: ماضٍ قصير وقادم يومان.
const EPG_WINDOW_PAST_SECS: i64 = 6 * 3600;
const EPG_WINDOW_FUTURE_SECS: i64 = 48 * 3600;
const EPG_CACHE_SECS: u64 = 6 * 3600;
/// حدّ حجم مصدر دليل واحد؛ الأكبر يُرفض صراحة لا يُقتطع صامتاً.
const EPG_MAX_BYTES: u64 = 12 * 1024 * 1024;
/// حدّ القنوات المعروضة نفسه في data_ui (معرّفات ch{i} بالترتيب).
const CHANNEL_LIMIT: usize = 500;

fn data_dir() -> PathBuf {
    let dir = crate::jni_player::files_dir();
    if dir.is_empty() {
        std::env::temp_dir()
    } else {
        PathBuf::from(dir)
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn arabic_num(n: i64) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0' => '٠',
            '1' => '١',
            '2' => '٢',
            '3' => '٣',
            '4' => '٤',
            '5' => '٥',
            '6' => '٦',
            '7' => '٧',
            '8' => '٨',
            '9' => '٩',
            other => other,
        })
        .collect()
}

/// أيام منذ 1970-01-01 إلى (سنة، شهر، يوم) بخوارزمية مدنية.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (سنة، شهر، يوم) إلى أيام منذ 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn iso_date(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// تاريخ TMDB ‏`YYYY-MM-DD` إلى أيام؛ غير الصالح None.
fn parse_iso_day(text: &str) -> Option<i64> {
    let mut parts = text.trim().split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// اليوم المحلي (بإزاحة العرض) بأيام منذ العصر.
fn today_days() -> i64 {
    (now_unix() + TZ_OFFSET_SECS).div_euclid(86_400)
}

/// ساعة عرض `HH:MM` بإزاحة التوقيت المحلي.
fn clock_text(unix: i64) -> String {
    let secs = (unix + TZ_OFFSET_SECS).rem_euclid(86_400);
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

// ------------------------------------------------------- جدول المدّ

static TIDE_OFFSET: Mutex<i64> = Mutex::new(0);

#[derive(Clone)]
struct TideRelease {
    day: i64,
    id: String,
    title: String,
    kind_text: String,
    popularity: f64,
}

#[derive(Clone)]
struct TideData {
    fetched_day: i64,
    releases: Vec<TideRelease>,
    status: String,
}

static TIDE_DATA: Mutex<Option<TideData>> = Mutex::new(None);
static TIDE_LOADING: Mutex<bool> = Mutex::new(false);

const TIDE_DECLARATION: &str =
    "مواعيد إصدارات عامة من TMDB (أفلام ومسلسلات جديدة)، لا حلقات أعمالك المحفوظة.";

/// رابط اكتشاف TMDB لنطاق الإصدار؛ المفتاح مفتاح المستخدم
/// وحده ولا يُسجَّل الرابط أبداً.
fn tide_url(segment: &str, key: &core_services::Secret, from: i64, to: i64, page: u32) -> String {
    let date_param = if segment == "movie" {
        "primary_release_date"
    } else {
        "first_air_date"
    };
    format!(
        "https://api.themoviedb.org/3/discover/{segment}?api_key={}&language=ar\
         &sort_by=popularity.desc&include_adult=false&page={page}\
         &{date_param}.gte={}&{date_param}.lte={}",
        core_livetv::percent_encode(key.expose()),
        iso_date(from),
        iso_date(to)
    )
}

/// تحليل نتائج اكتشاف TMDB: العنوان وتاريخ الإصدار والشعبية.
/// يعيد None إن لم يكن الجسم ردّ اكتشاف صالحاً أصلاً.
fn parse_tide_results(body: &str, segment: &str) -> Option<Vec<TideRelease>> {
    let root = core_addons::json::Json::parse(body).ok()?;
    let results = root.get("results")?.as_array()?;
    let (title_key, date_key, kind_text) = if segment == "movie" {
        ("title", "release_date", "فيلم")
    } else {
        ("name", "first_air_date", "مسلسل جديد")
    };
    let mut releases = Vec::new();
    for item in results {
        let Some(id) = item.get("id").and_then(|v| v.as_i64()) else {
            continue;
        };
        let Some(title) = item
            .get(title_key)
            .and_then(|v| v.as_nonempty_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let Some(day) = item
            .get(date_key)
            .and_then(|v| v.as_str())
            .and_then(parse_iso_day)
        else {
            continue;
        };
        releases.push(TideRelease {
            day,
            id: format!("tmdb:{segment}:{id}"),
            title,
            kind_text: kind_text.to_owned(),
            popularity: item
                .get("popularity")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
        });
    }
    Some(releases)
}

/// إصدارات يوم واحد بالأشهر أولاً وبحدّ عرض الخلية.
fn tide_entries_for(releases: &[TideRelease], day: i64, cap: usize) -> Vec<TideEntry> {
    let mut day_releases: Vec<&TideRelease> =
        releases.iter().filter(|r| r.day == day).collect();
    day_releases.sort_by(|a, b| {
        b.popularity
            .partial_cmp(&a.popularity)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    day_releases
        .into_iter()
        .take(cap)
        .map(|r| TideEntry {
            id: r.id.clone().into(),
            title: r.title.clone().into(),
            episode_text: r.kind_text.clone().into(),
        })
        .collect()
}

fn fill_tide(ui: &MainWindow) {
    let state = ui.global::<LibraryState>();
    let month = state.get_calendar_month();
    let offset = *TIDE_OFFSET.lock().unwrap();
    let now_days = today_days();
    // 1970-01-01 خميس؛ الأحد=0.
    let weekday = (now_days + 4).rem_euclid(7);
    let sunday = now_days - weekday + offset * 7;
    let names = ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"];
    let count = if month { 35 } else { 7 };
    let start = if month { sunday - 7 } else { sunday };
    let (_, cur_month, _) = civil(now_days);
    let data = TIDE_DATA.lock().unwrap().clone();
    let releases: &[TideRelease] = data
        .as_ref()
        .map(|d| d.releases.as_slice())
        .unwrap_or(&[]);
    let cap = if month { 3 } else { 5 };
    let days: Vec<TideDay> = (0..count)
        .map(|i| {
            let day = start + i;
            let (_, m, d) = civil(day);
            TideDay {
                day_name: names[(day + 4).rem_euclid(7) as usize].into(),
                date_text: arabic_num(d as i64).into(),
                is_today: day == now_days,
                in_period: !month || m == cur_month,
                entries: ModelRc::new(VecModel::from(tide_entries_for(releases, day, cap))),
            }
        })
        .collect();
    state.set_tide_days(ModelRc::new(VecModel::from(days)));
    let status = match &data {
        Some(data) => data.status.clone(),
        None => format!("يُجلب جدول الإصدارات من TMDB… {TIDE_DECLARATION}"),
    };
    state.set_tide_state_text(status.into());
}

/// جلب خلفي لإصدارات النطاق بكاش قرص بمعرّف دلالي بلا سر؛
/// عند الفشل يبقى القديم إن وُجد ويُصرَّح بالفشل في الحالة.
fn load_tide(weak: slint::Weak<MainWindow>) {
    {
        let mut loading = TIDE_LOADING.lock().unwrap();
        if *loading {
            return;
        }
        *loading = true;
    }
    std::thread::spawn(move || {
        let today = today_days();
        let finish = |data: TideData| {
            *TIDE_DATA.lock().unwrap() = Some(data);
            *TIDE_LOADING.lock().unwrap() = false;
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    fill_tide(&ui);
                }
            });
        };
        let Some(key) = crate::secrets::tmdb_key() else {
            let old = TIDE_DATA.lock().unwrap().clone();
            finish(TideData {
                fetched_day: today,
                releases: old.map(|d| d.releases).unwrap_or_default(),
                status: "جدول المدّ يحتاج مفتاح TMDB من الإعدادات لعرض مواعيد الإصدارات العامة."
                    .to_owned(),
            });
            return;
        };
        let dir = data_dir();
        let from = today + TIDE_FROM_DAYS;
        let to = today + TIDE_TO_DAYS;
        let mut releases: Vec<TideRelease> = Vec::new();
        let mut succeeded = 0;
        let mut failed = 0;
        // ثلاث صفحات اكتشاف لكل نوع: صفحة واحدة (٢٠ نتيجة)
        // تترك معظم أيام النطاق الخمسين فارغة.
        for segment in ["movie", "tv"] {
            let mut segment_ok = false;
            for page in 1..=3u32 {
                let cache_id =
                    format!("tide-{segment}-{}-{}-p{page}", iso_date(from), iso_date(to));
                let url = tide_url(segment, &key, from, to, page);
                match core_net::get_cached_id(&dir, &cache_id, &url, &[], TIDE_CACHE_SECS, 10) {
                    Ok((body, _)) => match parse_tide_results(&body, segment) {
                        Some(mut parsed) => {
                            segment_ok = true;
                            let empty = parsed.is_empty();
                            releases.append(&mut parsed);
                            if empty {
                                break;
                            }
                        }
                        None => break,
                    },
                    Err(_) => break,
                }
            }
            if segment_ok {
                succeeded += 1;
            } else {
                failed += 1;
            }
        }
        if succeeded == 0 {
            let old = TIDE_DATA.lock().unwrap().clone();
            finish(TideData {
                fetched_day: today,
                releases: old.map(|d| d.releases).unwrap_or_default(),
                status: "تعذّر جلب مواعيد الإصدارات من TMDB الآن؛ يُعاد المحاولة عند فتح الجدول."
                    .to_owned(),
            });
            return;
        }
        let status = if releases.is_empty() {
            format!("لا إصدارات عامة معروفة في هذا النطاق. {TIDE_DECLARATION}")
        } else if failed > 0 {
            format!("تعذّر جلب جزء من الإصدارات. {TIDE_DECLARATION}")
        } else {
            TIDE_DECLARATION.to_owned()
        };
        finish(TideData {
            fetched_day: today,
            releases,
            status,
        });
    });
}

/// فتح الجدول يجلب إن لم تُجلب بيانات اليوم بعد.
fn ensure_tide(weak: slint::Weak<MainWindow>) {
    let stale = TIDE_DATA
        .lock()
        .unwrap()
        .as_ref()
        .map_or(true, |d| d.fetched_day != today_days());
    if stale {
        load_tide(weak);
    }
}

// --------------------------------------------------- دليل البرامج

#[derive(Clone)]
struct EpgData {
    guide: core_livetv::Guide,
    /// معرّف قناة الواجهة (ch{i} بترتيب القائمة) ← معرّف الدليل.
    matches: HashMap<String, Option<String>>,
    status: String,
    fetched_unix: i64,
}

static EPG_DATA: Mutex<Option<EpgData>> = Mutex::new(None);
static EPG_LOADING: Mutex<bool> = Mutex::new(false);

/// فكّ ترميز مئوي صغير لقيم استعلام رابط القائمة؛ `+` حرفي.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next()?;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

/// رابط جلب القائمة كما في data_ui: M3U كما هو، وXtream
/// بصيغة player_api/قاعدة باعتماد يُحوَّل إلى get.php
/// (m3u_plus) حتى تأتي ترويسة url-tvg وtvg-id لكل قناة.
/// ملحوظة: data_ui يجلب القائمة لعرضها ويرمي الترويسة
/// وtvg-id، فهذا جلب ثانٍ للقائمة نفسها لا يُستغنى عنه
/// دون تعديل data_ui (خارج نطاق هذه الدفعة).
fn livetv_fetch_url(url: &str) -> String {
    if url.to_ascii_lowercase().contains("get.php") {
        return url.to_owned();
    }
    if let (Some(username), Some(password)) = (
        query_param(url, "username"),
        query_param(url, "password"),
    ) {
        if !username.is_empty() && !password.is_empty() {
            if let Some((scheme, rest)) = url.split_once("://") {
                if let Some(authority) = rest.split('/').next() {
                    if !authority.is_empty() {
                        let base = format!("{scheme}://{authority}");
                        return core_livetv::XtreamCredentials::new(
                            &base, &username, &password,
                        )
                        .full_m3u_url("ts");
                    }
                }
            }
        }
    }
    url.to_owned()
}

/// نصوص now/next/تقدّم لقناة دليل عند الآن.
fn now_next_texts(
    guide: &core_livetv::Guide,
    guide_id: &str,
    now: i64,
) -> (String, String, String, String, f32) {
    let (now_p, next_p) = core_livetv::now_next(guide, guide_id, now);
    let range = |p: &core_livetv::Programme| match p.stop_unix {
        Some(stop) => format!("{} – {}", clock_text(p.start_unix), clock_text(stop)),
        None => clock_text(p.start_unix),
    };
    (
        now_p
            .map(|p| format!("الآن · {}", p.title))
            .unwrap_or_default(),
        now_p.map(range).unwrap_or_default(),
        next_p
            .map(|p| format!("التالي · {}", p.title))
            .unwrap_or_default(),
        next_p.map(range).unwrap_or_default(),
        now_p
            .and_then(|p| core_livetv::programme_progress(p, now))
            .unwrap_or(0.0) as f32,
    )
}

/// تطبيق الدليل على بطاقات القنوات الحالية وآخر قناة وتصنيف
/// اللوحة، مع الحفاظ على بقية حقول كل بطاقة كما هي.
fn apply_epg(ui: &MainWindow) {
    let state = ui.global::<LiveTvState>();
    let Some(data) = EPG_DATA.lock().unwrap().clone() else {
        return;
    };
    state.set_epg_state_text(data.status.clone().into());
    let now = now_unix();
    let channels = state.get_channels();
    let mut rows: Vec<ChannelItem> = Vec::new();
    for i in 0..channels.row_count() {
        if let Some(row) = channels.row_data(i) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return;
    }
    // احتياط الاسم لمن لم يصله tvg-id (قائمة فشل جلبها هنا أو
    // قنوات من مصدر آخر): مطابقة واحدة جماعية لا لكل بطاقة.
    let refs: Vec<core_livetv::ChannelRef> = rows
        .iter()
        .map(|row| core_livetv::ChannelRef {
            epg_id: None,
            name: row.name.to_string(),
            tvg_name: None,
        })
        .collect();
    let by_name = core_livetv::match_guide_channels(&refs, &data.guide, &HashMap::new());
    let mut panel_category = String::new();
    for (i, row) in rows.iter_mut().enumerate() {
        let guide_id = data
            .matches
            .get(row.id.as_str())
            .cloned()
            .flatten()
            .or_else(|| by_name.get(i).cloned().flatten());
        if let Some(guide_id) = guide_id {
            let (now_text, now_time, next_text, next_time, progress) =
                now_next_texts(&data.guide, &guide_id, now);
            row.now_text = now_text.into();
            row.now_time_text = now_time.into();
            row.next_text = next_text.into();
            row.next_time_text = next_time.into();
            row.progress = progress;
        }
        if panel_category.is_empty() && !row.category.is_empty() {
            panel_category = row.category.to_string();
        }
    }
    if state.get_panel_category().is_empty() && !panel_category.is_empty() {
        state.set_panel_category(panel_category.into());
    }
    if state.get_has_last() {
        let mut last = state.get_last_channel();
        if let Some(found) = rows.iter().find(|row| row.id == last.id) {
            last.now_text = found.now_text.clone();
            last.now_time_text = found.now_time_text.clone();
            last.next_text = found.next_text.clone();
            last.next_time_text = found.next_time_text.clone();
            last.progress = found.progress;
            state.set_last_channel(last);
        }
    }
    state.set_channels(ModelRc::new(VecModel::from(rows)));
}

/// جلب خلفي للدليل: مصادر حتى ٣ بحدّ حجم ونافذة زمنية وكاش
/// قرص (اسم ملف الكاش مهشوم فلا يكشف رابطاً باعتماده).
/// كل غياب/فشل/ضغط يُصرَّح به في epg-state-text.
fn load_epg(weak: slint::Weak<MainWindow>) {
    {
        let mut loading = EPG_LOADING.lock().unwrap();
        if *loading {
            return;
        }
        *loading = true;
    }
    std::thread::spawn(move || {
        let finish = |data: EpgData| {
            *EPG_DATA.lock().unwrap() = Some(data);
            *EPG_LOADING.lock().unwrap() = false;
            // تطبيق فوري ثم إعادة بعد مهلتين: تحميل القنوات في
            // data_ui قد ينتهي بعدنا فيكتب بطاقات بلا الآن/التالي.
            for delay_secs in [0u64, 5, 15] {
                if delay_secs > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(delay_secs));
                }
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        apply_epg(&ui);
                    }
                });
            }
        };
        // تهيئة المشغّل وSecureStore غير متزامنة عند الإقلاع.
        let livetv_url = crate::secrets::get_blocking(
            crate::secrets::names::LIVETV_URL,
            std::time::Duration::from_secs(15),
        );
        let saved_epg = crate::secrets::get(crate::secrets::names::LIVETV_EPG_URL);
        let mut header_urls: Vec<String> = Vec::new();
        let mut refs: Vec<core_livetv::ChannelRef> = Vec::new();
        let mut playlist_failed = false;
        if let Some(url) = livetv_url.as_deref().filter(|u| !u.is_empty()) {
            match core_net::get_text(&livetv_fetch_url(url)) {
                Ok(body) => {
                    let playlist = core_livetv::parse_m3u(&body);
                    header_urls = playlist.header.epg_urls.clone();
                    refs = core_livetv::channel_refs(&playlist, CHANNEL_LIMIT);
                }
                Err(_) => playlist_failed = true,
            }
        }
        let sources = core_livetv::collect_epg_sources(
            saved_epg.as_deref(),
            &header_urls,
            livetv_url.as_deref(),
        );
        if sources.is_empty() {
            finish(EpgData {
                guide: core_livetv::Guide::default(),
                matches: HashMap::new(),
                status: "لا رابط دليل برامج: أضف رابط XMLTV من الإعدادات > البث المباشر، \
                         أو استخدم قائمة تحمل url-tvg."
                    .to_owned(),
                fetched_unix: now_unix(),
            });
            return;
        }
        let dir = data_dir();
        let now = now_unix();
        let window = (now - EPG_WINDOW_PAST_SECS, now + EPG_WINDOW_FUTURE_SECS);
        let mut guides: Vec<core_livetv::Guide> = Vec::new();
        let mut gzip_sources = 0;
        let mut failed_sources = 0;
        let mut too_large_sources = 0;
        for source in &sources {
            // المضغوط بالامتداد لا يُنزَّل أصلاً؛ لا فكّ gzip بعد.
            if core_livetv::is_gzip_guide(source, &[]) {
                gzip_sources += 1;
                continue;
            }
            match core_net::get_bytes_cached(&dir, source, EPG_CACHE_SECS, EPG_MAX_BYTES) {
                Ok((bytes, _)) => {
                    if core_livetv::is_gzip_guide(source, &bytes) {
                        gzip_sources += 1;
                        continue;
                    }
                    let text = String::from_utf8_lossy(&bytes);
                    let guide = core_livetv::parse_xmltv(&text, Some(window), None);
                    if guide.programmes.is_empty() && guide.channels.is_empty() {
                        failed_sources += 1;
                    } else {
                        guides.push(guide);
                    }
                }
                Err(core_net::NetError::TooLarge) => too_large_sources += 1,
                Err(_) => failed_sources += 1,
            }
        }
        let guide = core_livetv::merge_guides(guides);
        let status = if guide.programmes.is_empty() {
            if gzip_sources > 0 && failed_sources == 0 && too_large_sources == 0 {
                "رابط الدليل مضغوط (.xml.gz) ولا يُفكّ ضغطه بعد؛ استخدم رابط XML غير مضغوط."
                    .to_owned()
            } else if too_large_sources > 0 && failed_sources == 0 && gzip_sources == 0 {
                "دليل البرامج أكبر من الحد المسموح (١٢ م.ب) فلم يُحمَّل.".to_owned()
            } else {
                "تعذّر جلب دليل البرامج؛ تظهر القنوات بلا الآن/التالي.".to_owned()
            }
        } else if gzip_sources > 0 {
            "أحد روابط الدليل مضغوط (.xml.gz) فتُرك؛ البقية محمّلة.".to_owned()
        } else if failed_sources > 0 || too_large_sources > 0 {
            "تعذّر جلب أحد مصادر الدليل؛ البقية محمّلة.".to_owned()
        } else if playlist_failed {
            "تعذّرت إعادة قراءة القائمة لمطابقة tvg-id؛ طُوبق الدليل بالاسم.".to_owned()
        } else {
            String::new()
        };
        let matched = core_livetv::match_guide_channels(&refs, &guide, &HashMap::new());
        let matches: HashMap<String, Option<String>> = matched
            .into_iter()
            .enumerate()
            .map(|(i, guide_id)| (format!("ch{i}"), guide_id))
            .collect();
        finish(EpgData {
            guide,
            matches,
            status,
            fetched_unix: now_unix(),
        });
    });
}

/// الدليل غائب أو تجاوز عمر الكاش: جلب خلفي جديد.
fn ensure_epg(weak: slint::Weak<MainWindow>) {
    let stale = EPG_DATA
        .lock()
        .unwrap()
        .as_ref()
        .map_or(true, |d| now_unix() - d.fetched_unix > EPG_CACHE_SECS as i64);
    if stale {
        load_epg(weak);
    }
}

/// ورقة دليل قناة: برامجها من الآن-ساعتين إلى +٢٤ ساعة، أو
/// سطر صريح بسبب الفراغ (تحميل/لا رابط/لا مطابقة).
fn open_epg_sheet(ui: &MainWindow, channel_id: &str) {
    let state = ui.global::<LiveTvState>();
    let channels = state.get_channels();
    let mut name = String::new();
    for i in 0..channels.row_count() {
        if let Some(ch) = channels.row_data(i) {
            if ch.id == channel_id {
                name = ch.name.to_string();
            }
        }
    }
    state.set_epg_channel_name(name.clone().into());
    let now = now_unix();
    let data = EPG_DATA.lock().unwrap().clone();
    let mut programmes: Vec<EpgProgramme> = Vec::new();
    if let Some(data) = &data {
        let guide_id = data
            .matches
            .get(channel_id)
            .cloned()
            .flatten()
            .or_else(|| {
                let refs = vec![core_livetv::ChannelRef {
                    epg_id: None,
                    name: name.clone(),
                    tvg_name: None,
                }];
                core_livetv::match_guide_channels(&refs, &data.guide, &HashMap::new())
                    .into_iter()
                    .next()
                    .flatten()
            });
        if let Some(guide_id) = guide_id {
            for (i, p) in core_livetv::programmes_for(
                &data.guide,
                &guide_id,
                now - 2 * 3600,
                now + 24 * 3600,
                30,
            )
            .into_iter()
            .enumerate()
            {
                let is_now = p.start_unix <= now
                    && p.stop_unix.map_or(true, |stop| now < stop);
                let title = match p.season_episode {
                    Some((season, episode)) => {
                        format!("{} · S{season} E{episode}", p.title)
                    }
                    None => p.title.clone(),
                };
                programmes.push(EpgProgramme {
                    id: format!("{guide_id}-{i}").into(),
                    time_text: clock_text(p.start_unix).into(),
                    title: title.into(),
                    is_now,
                    now_text: if is_now {
                        p.stop_unix
                            .map(|stop| {
                                core_livetv::strings::remaining_minutes_label(
                                    ((stop - now).max(0) / 60) as u32,
                                )
                            })
                            .unwrap_or_else(|| core_livetv::strings::AIRING_NOW.to_owned())
                            .into()
                    } else {
                        "".into()
                    },
                });
            }
        }
    }
    if programmes.is_empty() {
        let loading = *EPG_LOADING.lock().unwrap();
        let title = if loading {
            "يُجلب دليل البرامج…".to_owned()
        } else if let Some(data) = &data {
            if data.status.is_empty() {
                core_livetv::strings::NO_GUIDE.to_owned()
            } else {
                data.status.clone()
            }
        } else {
            "يُجلب دليل البرامج…".to_owned()
        };
        programmes.push(EpgProgramme {
            id: "none".into(),
            time_text: "".into(),
            title: title.into(),
            is_now: false,
            now_text: "".into(),
        });
    }
    state.set_epg_programmes(ModelRc::new(VecModel::from(programmes)));
    state.set_epg_open(true);
}

// -------------------------------------------------- البحث بالوصف

fn ask_describe(ui: &MainWindow, text: String) {
    let state = ui.global::<SearchState>();
    if text.trim().is_empty() {
        return;
    }
    let Some(key) = crate::secrets::gemini_key() else {
        state.set_describe_state_text(
            "البحث بالوصف يحتاج مفتاح Gemini من الإعدادات.".into(),
        );
        return;
    };
    state.set_describe_busy(true);
    state.set_describe_state_text("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let config = core_services::gemini::GeminiConfig {
            enabled: true,
            ..core_services::gemini::GeminiConfig::default()
        };
        let prompt = format!(
            "يُبحث عن عمل من وصفه: «{text}». أعد أقرب 6 أعمال، كل سطر بصيغة: العنوان بالعربية|نسبة التطابق رقماً فقط. بلا أي نص آخر."
        );
        let answer = core_services::gemini::generate(&config, &key, &prompt)
            .and_then(|spec| {
                let headers: Vec<(&str, &str)> = spec
                    .headers
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                let body = spec.body.clone().unwrap_or_default();
                core_net::post_json(&spec.url, &body, &headers).ok()
            })
            .and_then(|t| core_addons::json::Json::parse(&t).ok())
            .and_then(|root| core_services::gemini::parse_text(&root))
            .unwrap_or_default();
        let items: Vec<(String, String)> = answer
            .lines()
            .filter_map(|line| {
                let (title, pct) = line.split_once('|')?;
                let title = title.trim().trim_start_matches(['-', '*', ' ']).to_owned();
                let pct = pct.trim().trim_end_matches('%').trim().to_owned();
                if title.is_empty() {
                    None
                } else {
                    Some((title, format!("{pct}% تطابق")))
                }
            })
            .take(6)
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<SearchState>();
                state.set_describe_busy(false);
                if items.is_empty() {
                    state.set_describe_state_text(
                        "لم يُعثر على أعمال مطابقة، يمكن تجربة وصف آخر".into(),
                    );
                }
                let results: Vec<DescribeItem> = items
                    .into_iter()
                    .map(|(title, match_text)| DescribeItem {
                        item: PosterItem {
                            id: title.clone().into(),
                            title: title.into(),
                            poster: Default::default(),
                            rating_text: "".into(),
                            year_text: "".into(),
                            rank: 0,
                        },
                        match_text: match_text.into(),
                    })
                    .collect();
                state.set_describe_results(ModelRc::new(VecModel::from(results)));
            }
        });
    });
}

pub fn bind(ui: &MainWindow) {
    // البحث بالوصف 2.3
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_opened(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_closed(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_submitted(move |t: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_describe(&ui, t.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_voice(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_state_text(
                    "البحث بالصوت غير مربوط بعد؛ يُكتب الوصف في الحقل.".into(),
                );
            }
        });
    }
    // جدول المدّ 2.6
    {
        let weak = ui.as_weak();
        ui.global::<LibraryState>().on_calendar_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<LibraryState>();
                let open = !state.get_calendar_open();
                state.set_calendar_open(open);
                if open {
                    fill_tide(&ui);
                    ensure_tide(ui.as_weak());
                }
            }
        });
    }
    for (delta, which) in [(-1i64, 0), (0, 1), (1, 2)] {
        let weak = ui.as_weak();
        let handler = move || {
            if let Some(ui) = weak.upgrade() {
                let mut offset = TIDE_OFFSET.lock().unwrap();
                if which == 1 {
                    *offset = 0;
                } else {
                    *offset += delta;
                }
                drop(offset);
                fill_tide(&ui);
            }
        };
        match which {
            0 => ui.global::<LibraryState>().on_tide_prev_week(handler),
            1 => ui.global::<LibraryState>().on_tide_this_week(handler),
            _ => ui.global::<LibraryState>().on_tide_next_week(handler),
        }
    }
    {
        let weak = ui.as_weak();
        ui.global::<LibraryState>().on_tide_month_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<LibraryState>();
                state.set_calendar_month(!state.get_calendar_month());
                fill_tide(&ui);
            }
        });
    }
    {
        // ضغط إصدار يفتح صفحة العمل نفسها كضغط بوستر المكتبة.
        let weak = ui.as_weak();
        ui.global::<LibraryState>()
            .on_tide_entry_opened(move |id: SharedString| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<LibraryState>().invoke_poster_opened(id);
                }
            });
    }
    // دليل البرامج 2.9: جلب خلفي عند الإقلاع وتحديث عند فتح
    // ورقة قناة إن قدم، والتطبيق على البطاقات بعد كل جلب.
    load_epg(ui.as_weak());
    {
        let weak = ui.as_weak();
        ui.global::<LiveTvState>()
            .on_channel_epg(move |id: SharedString| {
                if let Some(ui) = weak.upgrade() {
                    ensure_epg(ui.as_weak());
                    open_epg_sheet(&ui, id.as_str());
                }
            });
    }
    {
        let weak = ui.as_weak();
        ui.global::<LiveTvState>().on_epg_closed(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<LiveTvState>().set_epg_open(false);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates_roundtrip() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(parse_iso_day("1970-01-01"), Some(0));
        assert_eq!(parse_iso_day("2026-12-19").map(iso_date).as_deref(), Some("2026-12-19"));
        assert_eq!(parse_iso_day("2026-13-01"), None);
        assert_eq!(parse_iso_day("19/12/2026"), None);
        // نطاق المدّ حول يوم معروف.
        let today = parse_iso_day("2026-12-19").expect("تاريخ");
        assert_eq!(iso_date(today + TIDE_FROM_DAYS), "2026-12-05");
        assert_eq!(iso_date(today + TIDE_TO_DAYS), "2027-01-23");
    }

    #[test]
    fn parses_tide_discover_results() {
        let movies = parse_tide_results(
            r#"{"results":[
                {"id":11,"title":"فيلم قادم","release_date":"2026-12-25","popularity":42.5},
                {"id":12,"title":"بلا تاريخ","release_date":"","popularity":9.0},
                {"title":"بلا معرّف","release_date":"2026-12-25"}
            ]}"#,
            "movie",
        )
        .expect("رد اكتشاف صالح");
        assert_eq!(movies.len(), 1);
        assert_eq!(movies[0].id, "tmdb:movie:11");
        assert_eq!(movies[0].kind_text, "فيلم");
        let shows = parse_tide_results(
            r#"{"results":[{"id":7,"name":"مسلسل جديد","first_air_date":"2026-12-20","popularity":3.0}]}"#,
            "tv",
        )
        .expect("رد اكتشاف صالح");
        assert_eq!(shows[0].id, "tmdb:tv:7");
        assert_eq!(shows[0].kind_text, "مسلسل جديد");
        assert!(parse_tide_results(r#"{"status_message":"Invalid API key"}"#, "movie").is_none());
        // ترتيب اليوم بالأشهر وبحدّ الخلية.
        let day = movies[0].day;
        let mut many = movies.clone();
        many.push(TideRelease {
            day,
            id: "tmdb:movie:99".to_owned(),
            title: "أشهر".to_owned(),
            kind_text: "فيلم".to_owned(),
            popularity: 100.0,
        });
        let entries = tide_entries_for(&many, day, 1);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title.as_str(), "أشهر");
    }

    #[test]
    fn clock_and_livetv_url_derivation() {
        // 2026-12-18T18:00:00Z = 21:00 بتوقيت الرياض.
        let unix = days_from_civil(2026, 12, 18) * 86_400 + 18 * 3600;
        assert_eq!(clock_text(unix), "21:00");
        assert_eq!(
            livetv_fetch_url("https://example.com/list.m3u"),
            "https://example.com/list.m3u"
        );
        assert_eq!(
            livetv_fetch_url("http://host:8080/player_api.php?username=u&password=p"),
            "http://host:8080/get.php?username=u&password=p&type=m3u_plus&output=ts"
        );
        assert_eq!(
            livetv_fetch_url("http://host:8080/get.php?username=u&password=p&type=m3u_plus"),
            "http://host:8080/get.php?username=u&password=p&type=m3u_plus"
        );
    }
}
