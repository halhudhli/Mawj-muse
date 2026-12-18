//! ربط رفيق موج (1.5) وصفحة الممثل (1.6) وصفحة القناة (1.7).
//! الرفيق يسأل Gemini بمفتاح المستخدم المحفوظ مشفّراً؛ بلا
//! مفتاح يوجّه إلى الإعدادات ولا يُخترع جواب. سؤال الصوت عبر
//! RecognizerIntent في MainActivity (Java رقيقة): نشاط التعرف
//! في النظام يملك إذن الميكروفون، فلا RECORD_AUDIO في
//! المانيفست (SpeechRecognizer المباشر يحتاجه وهو غير معلن).
//!
//! صفحتا الممثل والشركة من TMDB بمفتاح المستخدم
//! (`secrets::tmdb_key`): الممثل يُحلّ معرّفه ببحث الاسم لأن
//! طاقم العمل يصل بالاسم فقط من صفحة العمل، ثم person مع
//! combined_credits؛ والشركة/الشبكة بمعرّفها الواصل من
//! صفحة العمل مع discover لأعمالها. كل جلب على خيط خلفي
//! بكاش قرص core-net بمعرّف دلالي بلا سر (نمط services_ui)،
//! والصور عبر images::load_images، وبلا مفتاح يبقى التصريح
//! الصادق داخل الشاشة ولا يُطلب شيء.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use core_addons::json::Json;
use core_services::tmdb;
use core_services::{MediaKind, RequestSpec};
use jni::objects::{GlobalRef, JClass, JString};
use jni::JNIEnv;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::images::{load_images, ImageRequest, PixelBuffer};
use crate::{
    CompanyState, CompanionState, DetailsState, DnaItem, EraItem, MainWindow,
    PersonState, Phase1Nav, Phase1Screen, PosterItem,
};

const TIMEOUT_SECS: u64 = 8;
const CACHE_SECS: u64 = 24 * 3600;
/// حلّ اسم الممثل إلى معرّف ثابت عملياً؛ كاش أطول.
const SEARCH_CACHE_SECS: u64 = 7 * 24 * 3600;
const TMDB_LANGUAGE: &str = "ar";

static UI_WEAK: Mutex<Option<slint::Weak<MainWindow>>> = Mutex::new(None);
/// جيلا فتح الصفحتين: نتيجة جلب قديم لا تلوّث فتحاً أحدث.
static PERSON_GEN: AtomicU64 = AtomicU64::new(0);
static COMPANY_GEN: AtomicU64 = AtomicU64::new(0);

fn data_dir() -> PathBuf {
    let dir = crate::jni_player::files_dir();
    if dir.is_empty() {
        std::env::temp_dir()
    } else {
        PathBuf::from(dir)
    }
}

/// إطفاء TMDB الصريح في الإعدادات يوقف الجلب ولو حُفظ
/// المفتاح (نفس قاعدة services_ui).
fn tmdb_enabled() -> bool {
    core_settings::SettingsStore::load_from(&data_dir().join("settings.json"))
        .map(|store| store.effective_bool("tmdb.enabled") != Some(false))
        .unwrap_or(true)
}

/// تنفيذ طلب TMDB مع كاش قرص بمعرّف دلالي بلا سر (نمط
/// services_ui::execute_cached؛ الفشل None صامتاً).
fn fetch_cached(
    dir: &PathBuf,
    cache_id: &str,
    spec: &RequestSpec,
    max_age_secs: u64,
) -> Option<Json> {
    let headers: Vec<(&str, &str)> = spec
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let (body, _) = core_net::get_cached_id(
        dir,
        cache_id,
        &spec.url,
        &headers,
        max_age_secs,
        TIMEOUT_SECS,
    )
    .ok()?;
    Json::parse(&body).ok()
}

/// بطاقة عمل خام قبل تركيب صورتها من دفعات images.
#[derive(Clone)]
struct WorkCard {
    id: String,
    title: String,
    rating: String,
    year: String,
    poster_url: Option<String>,
}

fn card_of(title: &tmdb::Title, fallback_kind: MediaKind) -> WorkCard {
    let segment = match title.kind.unwrap_or(fallback_kind) {
        MediaKind::Movie => "movie",
        MediaKind::Series | MediaKind::Anime => "tv",
    };
    WorkCard {
        id: format!("tmdb:{segment}:{}", title.tmdb_id),
        title: title.title.clone(),
        rating: title
            .vote_average
            .filter(|v| *v > 0.0)
            .map(|v| format!("{v:.1}"))
            .unwrap_or_default(),
        year: title.year.map(|y| y.to_string()).unwrap_or_default(),
        poster_url: title
            .poster_path
            .clone()
            .map(|p| tmdb::image_url(&p, "w500")),
    }
}

fn poster_items(
    cards: &[WorkCard],
    buffers: &HashMap<String, PixelBuffer>,
) -> Vec<PosterItem> {
    cards
        .iter()
        .map(|card| PosterItem {
            id: card.id.clone().into(),
            title: card.title.clone().into(),
            poster: card
                .poster_url
                .as_ref()
                .and_then(|url| {
                    buffers.get(&ImageRequest::poster(url.clone()).key())
                })
                .map(|buffer| slint::Image::from_rgba8(buffer.clone()))
                .unwrap_or_default(),
            rating_text: card.rating.clone().into(),
            year_text: card.year.clone().into(),
            rank: 0,
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum PosterTarget {
    PersonKnownFor,
    CompanyIcons,
}

/// طلب بوسترات بطاقات وإعادة بناء نموذج الهدف مرة لكل دفعة
/// صور (كاش قرص ثم شبكة)، إن بقي فتح الصفحة نفسه جارياً.
fn spawn_card_images(
    dir: PathBuf,
    weak: slint::Weak<MainWindow>,
    generation: u64,
    target: PosterTarget,
    cards: Vec<WorkCard>,
) {
    let requests: Vec<ImageRequest> = cards
        .iter()
        .filter_map(|card| card.poster_url.clone())
        .map(ImageRequest::poster)
        .collect();
    if requests.is_empty() {
        return;
    }
    load_images(dir, requests, move |batch| {
        let weak = weak.clone();
        let cards = cards.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let current = match target {
                PosterTarget::PersonKnownFor => {
                    PERSON_GEN.load(Ordering::SeqCst)
                }
                PosterTarget::CompanyIcons => {
                    COMPANY_GEN.load(Ordering::SeqCst)
                }
            };
            if current != generation {
                return;
            }
            if let Some(ui) = weak.upgrade() {
                let items = poster_items(&cards, &batch);
                match target {
                    PosterTarget::PersonKnownFor => ui
                        .global::<PersonState>()
                        .set_known_for(ModelRc::new(VecModel::from(items))),
                    PosterTarget::CompanyIcons => ui
                        .global::<CompanyState>()
                        .set_icons(ModelRc::new(VecModel::from(items))),
                }
            }
        });
    });
}

fn ask_companion(ui: &MainWindow, question: String) {
    let title = ui.global::<DetailsState>().get_title().to_string();
    let state = ui.global::<CompanionState>();
    if question.trim().is_empty() {
        return;
    }
    let Some(key) = crate::secrets::gemini_key() else {
        state.set_answer(
            "رفيق موج يحتاج مفتاح Gemini. يُدخل المفتاح من الإعدادات ثم يُعاد السؤال."
                .into(),
        );
        return;
    };
    state.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let config = core_services::gemini::GeminiConfig {
            enabled: true,
            ..core_services::gemini::GeminiConfig::default()
        };
        let prompt = format!(
            "أنت رفيق موج، مساعد داخل صفحة العمل «{title}». أجب بالعربية الفصحى بصيغة المجهول، باختصار، ودون حرق للأحداث إلا إذا طُلب شرح النهاية صراحة. السؤال: {question}"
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
            .and_then(|text| core_addons::json::Json::parse(&text).ok())
            .and_then(|root| core_services::gemini::parse_text(&root))
            .unwrap_or_else(|| {
                "تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح."
                    .to_owned()
            });
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<CompanionState>();
                state.set_busy(false);
                state.set_answer(answer.into());
            }
        });
    });
}

// ------------------------------------------------------ صوت الرفيق

/// كلاس MainActivity المخزّن من nativeVoiceAttach على خيط
/// Java؛ بلا FindClass من خيط أصلي (فخ classloader).
static VOICE_CLASS: Mutex<Option<GlobalRef>> = Mutex::new(None);

fn jstring_to_string(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s)
        .map(|v| -> String { v.into() })
        .unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_MainActivity_nativeVoiceAttach(
    mut env: JNIEnv,
    class: JClass,
) {
    if let Ok(global) = env.new_global_ref(&*class) {
        *VOICE_CLASS.lock().unwrap() = Some(global);
    }
    let _ = env.exception_clear();
}

/// نتيجة التعرف من MainActivity: نص يمرّ لسؤال الرفيق، أو
/// رمز خطأ يُترجم لتصريح صادق داخل الورقة.
#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_MainActivity_nativeVoiceResult(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
    error: JString,
) {
    let text = jstring_to_string(&mut env, &text);
    let error = jstring_to_string(&mut env, &error);
    let _ = env.exception_clear();
    let _ = slint::invoke_from_event_loop(move || {
        let weak = UI_WEAK.lock().unwrap().clone();
        let Some(ui) = weak.and_then(|w| w.upgrade()) else {
            return;
        };
        if !text.trim().is_empty() {
            ui.global::<CompanionState>()
                .set_question(text.clone().into());
            ask_companion(&ui, text);
            return;
        }
        let message = match error.as_str() {
            "cancelled" => "أُلغي السؤال بالصوت؛ يُكتب السؤال في الحقل.",
            "empty" => "لم يُسمع سؤال واضح؛ يُعاد المحاولة أو يُكتب السؤال.",
            "no-recognizer" => {
                "لا توجد خدمة تعرف صوتي على هذا الجهاز؛ يُكتب السؤال في الحقل."
            }
            _ => "السؤال بالصوت غير متاح الآن؛ يُكتب السؤال في الحقل.",
        };
        ui.global::<CompanionState>().set_answer(message.into());
    });
}

/// بدء التعرف الصوتي من Java؛ false إن غاب الكلاس المخزّن
/// (سطح مكتب أو مكتبة لم تُرفق بعد).
fn start_voice() -> bool {
    let Some(global) = VOICE_CLASS.lock().unwrap().clone() else {
        return false;
    };
    let Some(vm) = crate::jni_player::java_vm() else {
        return false;
    };
    let Ok(mut env) = vm.attach_current_thread_as_daemon() else {
        return false;
    };
    let Ok(local) = env.new_local_ref(&*global) else {
        return false;
    };
    let result = env.call_static_method(
        JClass::from(local),
        "startVoiceRecognition",
        "()V",
        &[],
    );
    let _ = env.exception_clear();
    result.is_ok()
}

// --------------------------------------------------- صفحة الممثل 1.6

/// جلب الممثل من TMDB (خيط خلفي): بحث بالاسم لحلّ المعرّف
/// (طاقم العمل يصل بالاسم فقط)، ثم person مع
/// combined_credits بالعربية، وسيرة إنجليزية احتياطاً إن
/// غابت العربية. اختيار نتيجة البحث: تطابق اسم تام أولاً
/// (الأشهر بين المتطابقين)، وإلا أول نتيجة بترتيب TMDB.
fn fetch_person(
    dir: &PathBuf,
    name: &str,
    key: &core_services::Secret,
) -> Option<tmdb::PersonDetails> {
    let spec = tmdb::search_person(name, key, "en");
    let root = fetch_cached(
        dir,
        &format!("tmdb-person-search-{}", name.trim().to_lowercase()),
        &spec,
        SEARCH_CACHE_SECS,
    )?;
    let hits = tmdb::parse_person_search(&root);
    let exact: Vec<&tmdb::PersonHit> = hits
        .iter()
        .filter(|hit| hit.name.trim().eq_ignore_ascii_case(name.trim()))
        .collect();
    let hit = if exact.is_empty() {
        hits.first()?
    } else {
        exact
            .into_iter()
            .max_by(|a, b| {
                a.popularity
                    .unwrap_or(0.0)
                    .partial_cmp(&b.popularity.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?
    };
    let person_id = hit.tmdb_id;
    let spec = tmdb::person(person_id, key, TMDB_LANGUAGE);
    let root = fetch_cached(
        dir,
        &format!("tmdb-person-{person_id}-{TMDB_LANGUAGE}"),
        &spec,
        CACHE_SECS,
    )?;
    let mut details = tmdb::parse_person(&root)?;
    if details.biography.is_none() {
        let spec = tmdb::person(person_id, key, "en");
        if let Some(root) = fetch_cached(
            dir,
            &format!("tmdb-person-{person_id}-en"),
            &spec,
            CACHE_SECS,
        ) {
            if let Some(english) = tmdb::parse_person(&root) {
                details.biography = english.biography;
                if details.place_of_birth.is_none() {
                    details.place_of_birth = english.place_of_birth;
                }
            }
        }
    }
    Some(details)
}

fn department_chip(department: Option<&str>) -> String {
    match department {
        Some("Acting") | None => "🎭 ممثل".to_owned(),
        Some("Directing") => "🎬 إخراج".to_owned(),
        Some("Writing") => "✍️ كتابة".to_owned(),
        Some("Production") => "🎥 إنتاج".to_owned(),
        Some(other) => other.to_owned(),
    }
}

/// تطبيق بيانات TMDB على صفحة الممثل (خيط الواجهة).
fn apply_person(
    ui: &MainWindow,
    generation: u64,
    opened_name: &str,
    role: &str,
    had_photo: bool,
    details: tmdb::PersonDetails,
) {
    if PERSON_GEN.load(Ordering::SeqCst) != generation {
        return;
    }
    let person = ui.global::<PersonState>();
    if person.get_name().as_str() != opened_name {
        return;
    }
    if !details.name.is_empty() && details.name != opened_name {
        person.set_latin_name(details.name.clone().into());
    } else if let Some(alias) = details
        .also_known_as
        .iter()
        .find(|alias| {
            alias.chars().any(|c| c.is_ascii_alphabetic())
                && alias.as_str() != opened_name
        })
    {
        person.set_latin_name(alias.clone().into());
    }
    let mut chips = vec![department_chip(
        details.known_for_department.as_deref(),
    )];
    if !role.is_empty() {
        chips.push(format!("بدور {role}"));
    }
    if let Some(birthday) = &details.birthday {
        chips.push(format!("🎂 {birthday}"));
    }
    if let Some(place) = &details.place_of_birth {
        chips.push(format!("📍 {place}"));
    }
    if let Some(deathday) = &details.deathday {
        chips.push(format!("🕊️ {deathday}"));
    }
    person.set_chips(ModelRc::new(VecModel::from(
        chips.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    )));
    match &details.biography {
        Some(bio) => {
            person.set_bio(bio.clone().into());
            person.set_state_text("".into());
        }
        None => {
            person.set_bio("".into());
            person.set_state_text(
                "لا سيرة متاحة في TMDB لهذا الممثل بعد.".into(),
            );
        }
    }
    // «اشتهر بـ»: الأعمال بشعبية TMDB تنازلياً ثم عدد الأصوات.
    let mut credits = details.credits;
    credits.sort_by(|a, b| {
        b.title
            .popularity
            .unwrap_or(0.0)
            .partial_cmp(&a.title.popularity.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.title
                    .vote_count
                    .unwrap_or(0)
                    .cmp(&a.title.vote_count.unwrap_or(0))
            })
    });
    let cards: Vec<WorkCard> = credits
        .iter()
        .take(24)
        .map(|credit| card_of(&credit.title, MediaKind::Series))
        .collect();
    if !cards.is_empty() {
        person.set_known_for(ModelRc::new(VecModel::from(poster_items(
            &cards,
            &HashMap::new(),
        ))));
        spawn_card_images(
            data_dir(),
            ui.as_weak(),
            generation,
            PosterTarget::PersonKnownFor,
            cards,
        );
    }
    // صورة الممثل إن لم تصل من طاقم العمل.
    if !had_photo {
        if let Some(path) = &details.profile_path {
            let url = tmdb::image_url(path, "w500");
            let request = ImageRequest::poster(url);
            let weak = ui.as_weak();
            load_images(data_dir(), vec![request.clone()], move |batch| {
                let weak = weak.clone();
                let request = request.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if PERSON_GEN.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    if let (Some(ui), Some(buffer)) =
                        (weak.upgrade(), batch.get(&request.key()))
                    {
                        let person = ui.global::<PersonState>();
                        person.set_photo(slint::Image::from_rgba8(
                            buffer.clone(),
                        ));
                        person.set_has_photo(true);
                    }
                });
            });
        }
    }
    // أفضل المتعاونين ومزاج كل شهر لا يُشتقان من
    // combined_credits وحده بلا اختراع؛ يبقيان فارغين
    // (مخفيين) حتى يتوفر مصدر حقيقي لهما.
}

// ---------------------------------------------- صفحة القناة/الشركة 1.7

#[derive(Clone, Copy, PartialEq)]
enum OrgKind {
    Network,
    Company,
}

/// عمل من تجميعة الأشهر للشركة/الشبكة؛ يُحفظ لتصفية الحقب
/// بلا جلب جديد.
#[derive(Clone)]
struct PoolWork {
    card: WorkCard,
    year: Option<i64>,
}

static COMPANY_POOL: Mutex<Vec<PoolWork>> = Mutex::new(Vec::new());

struct CompanyData {
    org: tmdb::OrgDetails,
    pool: Vec<(tmdb::Title, MediaKind)>,
    icons: Vec<(tmdb::Title, MediaKind)>,
}

/// جلب الشركة/الشبكة من TMDB (خيط خلفي): بياناتها، وأشهر
/// أعمالها (للحامض النووي والحقب وتقدّم المشاهدة)،
/// والأعلى تقييماً بحد أصوات (الأيقونات العشر) — discover
/// منفصل لكل ترتيب حتى لا تُدّعى الأيقونات من صفحة الأشهر.
fn fetch_company(
    dir: &PathBuf,
    kind: OrgKind,
    org_id: i64,
    key: &core_services::Secret,
) -> Option<CompanyData> {
    let (org_spec, org_cache) = match kind {
        OrgKind::Network => (
            tmdb::network(org_id, key, TMDB_LANGUAGE),
            format!("tmdb-network-{org_id}-{TMDB_LANGUAGE}"),
        ),
        OrgKind::Company => (
            tmdb::company(org_id, key, TMDB_LANGUAGE),
            format!("tmdb-company-{org_id}-{TMDB_LANGUAGE}"),
        ),
    };
    let org_root = fetch_cached(dir, &org_cache, &org_spec, CACHE_SECS)?;
    let org = match kind {
        OrgKind::Network => tmdb::parse_network(&org_root)?,
        OrgKind::Company => tmdb::parse_company(&org_root)?,
    };
    let kinds: &[MediaKind] = match kind {
        OrgKind::Network => &[MediaKind::Series],
        OrgKind::Company => &[MediaKind::Movie, MediaKind::Series],
    };
    let mut pool: Vec<(tmdb::Title, MediaKind)> = Vec::new();
    let mut icons: Vec<(tmdb::Title, MediaKind)> = Vec::new();
    for &media_kind in kinds {
        let segment = if media_kind == MediaKind::Movie {
            "movie"
        } else {
            "tv"
        };
        for (sort_by, min_votes, target) in [
            ("popularity.desc", 0, &mut pool),
            ("vote_average.desc", 100, &mut icons),
        ] {
            let spec = match kind {
                OrgKind::Network => tmdb::discover_network(
                    org_id,
                    sort_by,
                    min_votes,
                    key,
                    TMDB_LANGUAGE,
                ),
                OrgKind::Company => tmdb::discover_company(
                    media_kind,
                    org_id,
                    sort_by,
                    min_votes,
                    key,
                    TMDB_LANGUAGE,
                ),
            };
            let cache_id = format!(
                "tmdb-discover-{}-{org_id}-{segment}-{sort_by}-{TMDB_LANGUAGE}",
                if kind == OrgKind::Network {
                    "network"
                } else {
                    "company"
                }
            );
            if let Some(root) = fetch_cached(dir, &cache_id, &spec, CACHE_SECS)
            {
                target.extend(
                    tmdb::parse_results(&root)
                        .into_iter()
                        .filter(|t| !t.title.is_empty())
                        .map(|t| (t, media_kind)),
                );
            }
        }
    }
    pool.sort_by(|a, b| {
        b.0.popularity
            .unwrap_or(0.0)
            .partial_cmp(&a.0.popularity.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut seen = std::collections::HashSet::new();
    pool.retain(|(title, kind)| {
        seen.insert((title.tmdb_id, *kind == MediaKind::Movie))
    });
    pool.truncate(40);
    icons.sort_by(|a, b| {
        b.0.vote_average
            .unwrap_or(0.0)
            .partial_cmp(&a.0.vote_average.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.0.vote_count.unwrap_or(0).cmp(&a.0.vote_count.unwrap_or(0))
            })
    });
    let mut seen = std::collections::HashSet::new();
    icons.retain(|(title, kind)| {
        seen.insert((title.tmdb_id, *kind == MediaKind::Movie))
    });
    icons.truncate(10);
    Some(CompanyData { org, pool, icons })
}

/// اسم تصنيف TMDB بالعربية لشرائح الحمض النووي؛ المجهول
/// يُحذف من التجميع بدل عرض رقم خام.
fn genre_name_ar(id: i64) -> Option<&'static str> {
    Some(match id {
        28 => "أكشن",
        12 => "مغامرات",
        16 => "رسوم متحركة",
        35 => "كوميديا",
        80 => "جريمة",
        99 => "وثائقي",
        18 => "دراما",
        10751 => "عائلي",
        14 => "خيال",
        36 => "تاريخ",
        27 => "رعب",
        10402 => "موسيقى",
        9648 => "غموض",
        10749 => "رومانسي",
        878 => "خيال علمي",
        10770 => "فيلم تلفزيوني",
        53 => "إثارة",
        10752 => "حرب",
        37 => "غربي",
        10759 => "أكشن ومغامرات",
        10762 => "أطفال",
        10763 => "أخبار",
        10764 => "واقعي",
        10765 => "خيال علمي وخيالي",
        10766 => "مسلسل يومي",
        10767 => "حوار",
        10768 => "حرب وسياسة",
        _ => return None,
    })
}

/// الحمض النووي: توزيع تصنيفات أشهر الأعمال (حصة كل
/// تصنيف من مجموع مرات ظهور التصنيفات)، الأعلى ستة.
fn dna_items(pool: &[(tmdb::Title, MediaKind)]) -> Vec<DnaItem> {
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    let mut total = 0usize;
    for (title, _) in pool {
        for genre_id in &title.genre_ids {
            if let Some(name) = genre_name_ar(*genre_id) {
                *counts.entry(name).or_default() += 1;
                total += 1;
            }
        }
    }
    if total == 0 {
        return Vec::new();
    }
    let mut ranked: Vec<(&'static str, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(6)
        .map(|(label, count)| {
            let ratio = count as f32 / total as f32;
            DnaItem {
                label: label.into(),
                pct_text: format!("{}٪", (ratio * 100.0).round() as i64)
                    .into(),
                ratio,
            }
        })
        .collect()
}

/// الحقب: عقود سنوات أشهر الأعمال تصاعدياً مع عددها.
fn era_items(pool: &[(tmdb::Title, MediaKind)]) -> Vec<EraItem> {
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for (title, _) in pool {
        if let Some(year) = title.year.filter(|y| *y > 0) {
            *counts.entry(year / 10 * 10).or_default() += 1;
        }
    }
    let mut decades: Vec<i64> = counts.keys().copied().collect();
    decades.sort_unstable();
    decades
        .into_iter()
        .map(|decade| EraItem {
            id: decade.to_string().into(),
            label: format!("{decade}–{}", decade + 9).into(),
            sub_text: format!("{} من أشهر أعمالها", counts[&decade]).into(),
        })
        .collect()
}

/// تطبيق بيانات TMDB على صفحة الشركة/الشبكة (خيط الواجهة).
fn apply_company(
    ui: &MainWindow,
    generation: u64,
    opened_name: &str,
    kind_text: &str,
    data: CompanyData,
) {
    if COMPANY_GEN.load(Ordering::SeqCst) != generation {
        return;
    }
    let company = ui.global::<CompanyState>();
    if company.get_name().as_str() != opened_name {
        return;
    }
    let org = &data.org;
    let mut chips = vec![kind_text.to_owned()];
    if let Some(headquarters) = &org.headquarters {
        chips.push(format!("📍 {headquarters}"));
    } else if let Some(country) = &org.origin_country {
        chips.push(format!("📍 {country}"));
    }
    if let Some(parent) = &org.parent_company {
        chips.push(format!("تابعة لـ {parent}"));
    }
    company.set_chips(ModelRc::new(VecModel::from(
        chips.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    )));
    company.set_description(
        org.description.clone().unwrap_or_default().into(),
    );
    company.set_state_text("".into());
    company.set_progress(0.0);
    company.set_progress_text(
        format!(
            "من أشهر {} عملاً لها في TMDB — تقدّم المشاهدة يظهر مع سجل الحساب",
            data.pool.len()
        )
        .into(),
    );
    company.set_dna(ModelRc::new(VecModel::from(dna_items(&data.pool))));
    company.set_eras(ModelRc::new(VecModel::from(era_items(&data.pool))));
    *COMPANY_POOL.lock().unwrap() = data
        .pool
        .iter()
        .map(|(title, kind)| PoolWork {
            card: card_of(title, *kind),
            year: title.year,
        })
        .collect();
    let icon_cards: Vec<WorkCard> = data
        .icons
        .iter()
        .map(|(title, kind)| card_of(title, *kind))
        .collect();
    company.set_icons(ModelRc::new(VecModel::from(poster_items(
        &icon_cards,
        &HashMap::new(),
    ))));
    spawn_card_images(
        data_dir(),
        ui.as_weak(),
        generation,
        PosterTarget::CompanyIcons,
        icon_cards,
    );
    if let Some(path) = &org.logo_path {
        let url = tmdb::image_url(path, "w500");
        let request = ImageRequest::logo(url);
        let weak = ui.as_weak();
        load_images(data_dir(), vec![request.clone()], move |batch| {
            let weak = weak.clone();
            let request = request.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if COMPANY_GEN.load(Ordering::SeqCst) != generation {
                    return;
                }
                if let (Some(ui), Some(buffer)) =
                    (weak.upgrade(), batch.get(&request.key()))
                {
                    let company = ui.global::<CompanyState>();
                    company.set_logo(slint::Image::from_rgba8(buffer.clone()));
                    company.set_has_logo(true);
                }
            });
        });
    }
}

pub fn bind(ui: &MainWindow) {
    *UI_WEAK.lock().unwrap() = Some(ui.as_weak());
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_companion(move || {
            if let Some(ui) = weak.upgrade() {
                let title = ui.global::<DetailsState>().get_title();
                let state = ui.global::<CompanionState>();
                state.set_work_title(title);
                state.set_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_close(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanionState>().set_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_chip(move |label: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_companion(&ui, label.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_submit(move |q: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_companion(&ui, q.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_voice(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<CompanionState>();
                if start_voice() {
                    state.set_answer("يُستمَع… يُتكلَّم الآن 🎙️".into());
                } else {
                    state.set_answer(
                        "السؤال بالصوت غير متاح على هذا الجهاز؛ يُكتب السؤال في الحقل."
                            .into(),
                    );
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_change_key(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanionState>().set_open(false);
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Settings);
            }
        });
    }
    // صفحة الممثل من طاقم العمل.
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_cast_opened(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let details = ui.global::<DetailsState>();
            let cast = details.get_cast();
            let mut found = None;
            for i in 0..cast.row_count() {
                if let Some(item) = cast.row_data(i) {
                    if item.id == id {
                        found = Some(item);
                        break;
                    }
                }
            }
            let Some(item) = found else { return };
            let generation =
                PERSON_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            let person = ui.global::<PersonState>();
            person.set_name(item.name.clone());
            person.set_latin_name("".into());
            person.set_photo(item.avatar);
            person.set_has_photo(item.has_avatar);
            person.set_initial(item.initial);
            let mut chips = vec!["🎭 ممثل".to_owned()];
            if !item.role.is_empty() {
                chips.push(format!("بدور {}", item.role));
            }
            person.set_chips(ModelRc::new(VecModel::from(
                chips.into_iter().map(SharedString::from).collect::<Vec<_>>(),
            )));
            person.set_bio("".into());
            person.set_following(false);
            let known = if details.get_has_poster() {
                vec![PosterItem {
                    id: details.get_work_id(),
                    title: details.get_title(),
                    poster: details.get_poster(),
                    rating_text: "".into(),
                    year_text: "".into(),
                    rank: 0,
                }]
            } else {
                Vec::new()
            };
            person.set_known_for(ModelRc::new(VecModel::from(known)));
            person.set_collaborators(ModelRc::new(VecModel::from(
                Vec::<SharedString>::new(),
            )));
            person.set_moods(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Person);
            // بيانات TMDB الحقيقية إن حُفظ مفتاح المستخدم؛
            // بلا مفتاح التصريح الصادق ولا أي طلب.
            let Some(key) =
                crate::secrets::tmdb_key().filter(|k| !k.is_empty())
            else {
                person.set_state_text(
                    "السيرة والأعمال الكاملة تصل من TMDB عند حفظ مفتاحه في الإعدادات."
                        .into(),
                );
                return;
            };
            if !tmdb_enabled() {
                person.set_state_text("TMDB مطفأ في الإعدادات.".into());
                return;
            }
            person.set_state_text("تُجلب السيرة والأعمال من TMDB…".into());
            let name = item.name.to_string();
            let role = item.role.to_string();
            let had_photo = item.has_avatar;
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let dir = data_dir();
                let fetched = fetch_person(&dir, &name, &key);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else { return };
                    match fetched {
                        Some(details) => apply_person(
                            &ui, generation, &name, &role, had_photo, details,
                        ),
                        None => {
                            if PERSON_GEN.load(Ordering::SeqCst)
                                == generation
                            {
                                ui.global::<PersonState>().set_state_text(
                                    "تعذّر جلب بيانات TMDB الآن؛ يُتحقق من الإنترنت ومن صحة المفتاح."
                                        .into(),
                                );
                            }
                        }
                    }
                });
            });
        });
    }
    // صفحة القناة/الشركة.
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_company_opened(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let details = ui.global::<DetailsState>();
            let mut found = None;
            let mut is_network = false;
            for (model, network) in
                [(details.get_channels(), true), (details.get_production(), false)]
            {
                for i in 0..model.row_count() {
                    if let Some(item) = model.row_data(i) {
                        if item.id == id {
                            found = Some(item);
                            is_network = network;
                        }
                    }
                }
            }
            let Some(item) = found else { return };
            let generation =
                COMPANY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
            let company = ui.global::<CompanyState>();
            company.set_name(item.name.clone());
            company.set_logo(item.logo);
            company.set_has_logo(item.has_logo);
            company.set_description("".into());
            company.set_chips(ModelRc::new(VecModel::from(vec![SharedString::from(
                item.kind_text.clone(),
            )])));
            company.set_progress(0.0);
            company.set_progress_text(
                "من بين أشهر 60 عملاً لها — يُضغط لعرض ما شوهد وما لم يُشاهَد".into(),
            );
            company.set_dna(ModelRc::new(VecModel::from(Vec::<DnaItem>::new())));
            company.set_eras(ModelRc::new(VecModel::from(Vec::<EraItem>::new())));
            company.set_icons(ModelRc::new(VecModel::from(
                Vec::<PosterItem>::new(),
            )));
            *COMPANY_POOL.lock().unwrap() = Vec::new();
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Company);
            let org_id: Option<i64> = id.trim().parse().ok();
            let key = crate::secrets::tmdb_key().filter(|k| !k.is_empty());
            let (Some(org_id), Some(key)) = (org_id, key) else {
                company.set_state_text(
                    "الحمض النووي والحقب والأيقونات تصل من TMDB عند حفظ مفتاحه في الإعدادات."
                        .into(),
                );
                return;
            };
            if !tmdb_enabled() {
                company.set_state_text("TMDB مطفأ في الإعدادات.".into());
                return;
            }
            company.set_state_text("تُجلب بياناتها وأعمالها من TMDB…".into());
            let kind = if is_network {
                OrgKind::Network
            } else {
                OrgKind::Company
            };
            let name = item.name.to_string();
            let kind_text = item.kind_text.to_string();
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let dir = data_dir();
                let fetched = fetch_company(&dir, kind, org_id, &key);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else { return };
                    match fetched {
                        Some(data) => apply_company(
                            &ui, generation, &name, &kind_text, data,
                        ),
                        None => {
                            if COMPANY_GEN.load(Ordering::SeqCst)
                                == generation
                            {
                                ui.global::<CompanyState>().set_state_text(
                                    "تعذّر جلب بيانات TMDB الآن؛ يُتحقق من الإنترنت ومن صحة المفتاح."
                                        .into(),
                                );
                            }
                        }
                    }
                });
            });
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_follow(move || {
            if let Some(ui) = weak.upgrade() {
                let person = ui.global::<PersonState>();
                person.set_following(!person.get_following());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_poster_opened(move |_id: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_twin(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<PersonState>().set_state_text(
                    "توأم الذوق يحتاج سجل مشاهدة مكتملاً من الحساب.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_era_opened(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let Ok(decade) = id.trim().parse::<i64>() else {
                return;
            };
            // تصفية أشهر الأعمال المحفوظة على الحقبة المضغوطة
            // بلا جلب جديد؛ الأيقونات تعود بفتح الصفحة من جديد.
            let cards: Vec<WorkCard> = COMPANY_POOL
                .lock()
                .unwrap()
                .iter()
                .filter(|work| {
                    work.year.map(|y| y / 10 * 10) == Some(decade)
                })
                .map(|work| work.card.clone())
                .collect();
            if cards.is_empty() {
                ui.global::<CompanyState>()
                    .set_state_text("لا أعمال من الأشهر في هذه الحقبة.".into());
                return;
            }
            let company = ui.global::<CompanyState>();
            company.set_state_text(
                format!("أشهر أعمالها في حقبة {decade}–{}", decade + 9).into(),
            );
            company.set_icons(ModelRc::new(VecModel::from(poster_items(
                &cards,
                &HashMap::new(),
            ))));
            spawn_card_images(
                data_dir(),
                ui.as_weak(),
                COMPANY_GEN.load(Ordering::SeqCst),
                PosterTarget::CompanyIcons,
                cards,
            );
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_poster_opened(move |_id: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
}
