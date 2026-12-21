//! ربط الواجهات بالبيانات الحية: إضافات وكتالوجات رئيسية.
//!
//! الجلب على خيوط خلفية محدودة، والكاش على القرص يُعرض أولاً،
//! والنتائج تعود لخيط الواجهة بـinvoke_from_event_loop. روابط
//! الإضافات قد تحمل سراً في query: تُحفظ في مجلد التطبيق الخاص
//! فقط ولا تُسجَّل أبداً.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core_addons::{
    parse_catalog_response, parse_meta_response, parse_stream_response,
    AddonEndpoint, CatalogDef, InstalledAddon, Manifest, ManifestHints, Resource,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::images::{load_images, ImageRequest, PixelBuffer};
use crate::{
    AddonItem, AddonsState, AuthState, CatalogRow, CastItem, ChannelItem,
    ContinueItem, DetailsState, EpisodeItem, ExtraRow, HeroItem, HomeState,
    HubEntryItem, InputDialogState,
    LibraryState, LiveTvState, MainWindow, ModeItem, Phase1Nav,
    Phase1Screen,
    PosterItem, SearchState, SettingRowItem, SettingsState, SourceGroup, SourceItem,
    StreamsState, SwitchItem,
};

/// عنصر صف رئيسية ببياناته الخام؛ الصورة تُطلب برابطها وتُركَّب
/// من كاش الذاكرة عند كل إعادة بناء نموذج.
#[derive(Clone)]
struct HomeItemData {
    id: String,
    type_: String,
    title: String,
    rating: String,
    year: String,
    poster_url: Option<String>,
    /// خلفية Hero لهذا العمل: background وإلا poster.
    backdrop_url: Option<String>,
}

#[derive(Clone)]
struct HomeRowData {
    id: String,
    title: String,
    items: Vec<HomeItemData>,
}

/// عنصر Hero ببياناته الخام (نصوصه كما كانت تُبنى قبل الصور).
struct HeroData {
    id: String,
    title: String,
    rating: String,
    year: String,
    backdrop_url: Option<String>,
}

/// إثراء عنصر متابعة واحد؛ الحقل الفارغ يعني غير معروف بعد.
#[derive(Clone, Default)]
struct ContinueEnrich {
    title: String,
    poster: String,
    backdrop: String,
    logo: String,
    episode_thumbnail: String,
}

impl ContinueEnrich {
    fn has_card_image(&self) -> bool {
        !self.episode_thumbnail.is_empty() || !self.backdrop.is_empty()
    }
}

/// الافتراضيتان كما في موج: Cinemeta تُزرع أول تشغيل و
/// OpenSubtitles العربية مضمّنة دائماً (بطاقة verify-mawj §3).
const DEFAULT_CINEMETA: &str = "https://v3-cinemeta.strem.io/manifest.json";
const DEFAULT_OPENSUBTITLES: &str = "https://opensubtitlesv3-pro.dexter21767.com/eyJsYW5ncyI6WyJhcmFiaWMiXSwic291cmNlIjoiYWxsIiwiYWlUcmFuc2xhdGVkIjp0cnVlLCJhdXRvQWRqdXN0bWVudCI6ZmFsc2V9/manifest.json";

/// خانة إضافة بترتيبها في القائمة (sort_order الحساب أو
/// ترتيب المحلي): المانيفست يملأ خانته عند وصوله فلا يضيع
/// الترتيب بترتيب الوصول، وفشل المانيفست يُبقي الخانة ظاهرة
/// بخطئها بدل اختفائها الصامت كما كان.
#[derive(Clone)]
struct AddonSlot {
    enabled: bool,
    /// رابط المانيفست المطبّع (أو الخام إن تعذّر تطبيعه).
    url: String,
    endpoint: Option<AddonEndpoint>,
    manifest: Option<Manifest>,
    /// اسم من الحساب يظهر قبل وصول المانيفست.
    name: Option<String>,
    error: Option<String>,
}

impl AddonSlot {
    fn new(enabled: bool, raw_url: &str, name: Option<String>) -> AddonSlot {
        match AddonEndpoint::normalize(raw_url) {
            Ok(endpoint) => AddonSlot {
                enabled,
                url: endpoint.manifest_url(),
                endpoint: Some(endpoint),
                manifest: None,
                name,
                error: None,
            },
            Err(_) => AddonSlot {
                enabled,
                url: raw_url.to_owned(),
                endpoint: None,
                manifest: None,
                name,
                error: Some("رابط إضافة غير صالح".to_owned()),
            },
        }
    }

    fn id(&self) -> String {
        self.manifest
            .as_ref()
            .map(|m| m.id.clone())
            .unwrap_or_else(|| self.url.clone())
    }

    fn installed(&self) -> Option<InstalledAddon> {
        Some(InstalledAddon {
            endpoint: self.endpoint.clone()?,
            manifest: self.manifest.clone()?,
            enabled: self.enabled,
        })
    }
}

/// تطبيع قائمة (تفعيل، رابط، اسم) وإزالة تكرارها بالرابط
/// المطبّع لا بمعرّف المانيفست: نسخة الحساب المهيأة برابطها
/// لا تُرمى لأن إضافة أخرى تشاركها المعرّف. الترتيب محفوظ.
fn normalize_addon_list(
    list: Vec<(bool, String, Option<String>)>,
) -> Vec<(bool, String, Option<String>)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (enabled, url, name) in list {
        let key = AddonEndpoint::normalize(&url)
            .map(|e| e.manifest_url())
            .unwrap_or_else(|_| url.clone());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        out.push((enabled, key, name));
    }
    out
}

enum AccountMerge {
    /// قائمة الحساب تستبدل المحلية بترتيبها + الافتراضيتان.
    Replace(Vec<(bool, String, Option<String>)>),
    /// خادم فارغ أول مرة ومحلي موجود: ترحيل المحلي دفعاً.
    MigrateLocal,
    /// خادم فارغ بعد مزامنة سابقة: إبقاء المحلي كما هو.
    KeepLocal,
}

/// قرار دمج نتيجة سحب ناجحة كما في موج (بطاقة §2-3).
fn merge_account_list(
    account: Vec<(bool, String, Option<String>)>,
    local: &[(bool, String, Option<String>)],
    synced_before: bool,
) -> AccountMerge {
    if account.is_empty() {
        if !synced_before && !local.is_empty() {
            return AccountMerge::MigrateLocal;
        }
        return AccountMerge::KeepLocal;
    }
    let mut merged = normalize_addon_list(account);
    for default in [DEFAULT_CINEMETA, DEFAULT_OPENSUBTITLES] {
        if !merged.iter().any(|(_, url, _)| url == default) {
            merged.push((true, default.to_owned(), None));
        }
    }
    AccountMerge::Replace(merged)
}

#[derive(Default)]
struct Store {
    addons: Vec<AddonSlot>,
    home_rows: Vec<HomeRowData>,
    hero: Vec<HeroData>,
    /// كاش ذاكرة للصور المفكوكة بمفتاح ImageRequest::key.
    images: HashMap<String, PixelBuffer>,
    /// مفاتيح صور قيد الجلب/الفكّ الآن: طلبها من مسار ثانٍ
    /// (لقطة ثم صف ثم طلب شامل) كان يفكّها مرتين وثلاثاً وكل
    /// تسليم مكرر يعيد بناء النموذج كاملاً (تجربة 159).
    images_inflight: HashSet<String>,
    /// ترتيب إدخال الصور للإخلاء الأقدم أولاً بدل ترتيب
    /// HashMap الاعتباطي الذي طرد صور متابعة مرئية.
    image_order: std::collections::VecDeque<String>,
    /// أعمال متابعة جُرّب استكمال meta لها هذه الجلسة، بعدد
    /// إضافات Meta المؤهلة وقت التجربة: وصول مانيفست جديد
    /// يزيد العدد فيُعاد الطلب، وغياب أي إضافة مؤهلة لا
    /// يعلّم العمل «مجرَّباً» أبداً (تسميم 164: الاستدعاء عند
    /// الربط قبل تحميل أي إضافة كان يمنع الجلب طوال الجلسة).
    continue_meta_tried: HashMap<String, usize>,
    /// سجل إثراء متابعة المشاهدة الدائم بمفتاح id التقدم
    /// الكامل (أو الأساسي للقديم): عنوان وبوستر وخلفية وشعار
    /// وصورة حلقة في سجل واحد كما كاش إثراء موج، لا ملف
    /// روابط جانبي يُعاد كتابته فيسقط مجهول الرابط.
    continue_enrich: HashMap<String, ContinueEnrich>,
    /// id العمل -> (النوع، العنوان) كما ظهر في الكتالوجات.
    work_types: std::collections::HashMap<String, (String, String)>,
    /// العمل المفتوح حالياً (النوع، id، العنوان).
    current_work: Option<(String, String, String)>,
    /// مصادر قابلة للتشغيل: id المعروض -> رابط مباشر.
    stream_urls: std::collections::HashMap<String, String>,
    /// المكتبة المحلية: (النوع، id، العنوان) بترتيب الإضافة.
    library: Vec<(String, String, String)>,
    /// id العمل -> رابط بوستره كما شوهد في رئيسية/بحث/تفاصيل/
    /// مشابهة؛ به تُركَّب بوسترات المكتبة (التي لا تحفظ رابطاً
    /// في library.txt) وبوستر التفاصيل الفوري. روابط عناصر
    /// المكتبة تُحفظ أيضاً في library-posters.txt للإقلاع.
    poster_urls: HashMap<String, String>,
    /// id العمل -> رابط خلفيته؛ بطاقة متابعة المشاهدة عريضة
    /// فتحتاج خلفية لا بوستراً ممدوداً.
    backdrop_urls: HashMap<String, String>,
    /// صفوف نتائج البحث الأخيرة ببياناتها الخام، لإعادة بناء
    /// النموذج عند وصول دفعات صورها (كما صفوف الرئيسية).
    search_rows: Vec<HomeRowData>,
    /// قنوات البث: id المعروض -> رابط القناة.
    channel_urls: std::collections::HashMap<String, String>,
    /// إثراء الخدمات لصفحة العمل المفتوحة (صور/طاقم/مشابهة).
    details_enrich: Option<DetailsEnrich>,
    /// سياق المصادر الحالي (النوع، id العمل/الحلقة، العنوان)
    /// لربط scrobble بالحلقة لا بالعمل وحده.
    stream_context: Option<(String, String, String)>,
}

impl Store {
    /// الإضافات المفعّلة التي وصل مانيفستها، بترتيب القائمة.
    fn enabled_addons(&self) -> Vec<InstalledAddon> {
        self.addons
            .iter()
            .filter(|a| a.enabled)
            .filter_map(|a| a.installed())
            .collect()
    }

    fn image(&self, request: &ImageRequest) -> slint::Image {
        self.images
            .get(&request.key())
            .map(|buffer| slint::Image::from_rgba8(buffer.clone()))
            .unwrap_or_default()
    }

    /// تذكّر رابط بوستر عمل؛ روابط بفراغات/تحكم تُرفض (لا تصلح
    /// لحفظ سطري ولا لجلب). لا يُسجَّل الرابط أبداً.
    fn remember_poster(&mut self, id: &str, url: Option<&String>) {
        if let Some(url) = url {
            if !url.is_empty()
                && !url.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                self.poster_urls.insert(id.to_owned(), url.clone());
            }
        }
    }

    fn remember_backdrop(&mut self, id: &str, url: Option<&String>) {
        if let Some(url) = url {
            if !url.is_empty()
                && !url.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                self.backdrop_urls.insert(id.to_owned(), url.clone());
            }
        }
    }

    fn insert_images(&mut self, batch: HashMap<String, PixelBuffer>) {
        // سقف ذاكرة بالبايتات (160MB) وإخلاء أقدم-إدخالاً أولاً
        // حتى 128MB، مع حماية دفعة الوصول وصور متابعة المشاهدة
        // وخلفيات Hero المعروفة الرابط: الإخلاء الاعتباطي السابق
        // طرد صور متابعة طُلبت مبكراً فعادت البطاقات فارغة بلا
        // إعادة طلب (تجربة 159). حساب البايتات مرة واحدة لا
        // داخل حلقة الإخلاء على خيط الواجهة.
        let new_keys: HashSet<String> = batch.keys().cloned().collect();
        for key in batch.keys() {
            self.images_inflight.remove(key);
            if !self.images.contains_key(key) {
                self.image_order.push_back(key.clone());
            }
        }
        self.images.extend(batch);
        let size_of = |b: &PixelBuffer| (b.width() * b.height() * 4) as usize;
        let mut total: usize = self.images.values().map(size_of).sum();
        if total <= 160 * 1024 * 1024 {
            return;
        }
        let mut protected: HashSet<String> = new_keys;
        for url in self.backdrop_urls.values() {
            protected.insert(ImageRequest::backdrop(url.clone()).key());
        }
        for h in &self.hero {
            if let Some(url) = &h.backdrop_url {
                protected.insert(ImageRequest::backdrop(url.clone()).key());
            }
        }
        let mut kept: std::collections::VecDeque<String> = Default::default();
        while let Some(key) = self.image_order.pop_front() {
            if total <= 128 * 1024 * 1024 || protected.contains(&key) {
                kept.push_back(key);
                continue;
            }
            if let Some(buf) = self.images.remove(&key) {
                total -= size_of(&buf);
            }
        }
        self.image_order = kept;
    }
}

type Shared = Arc<Mutex<Store>>;

/// خريطة متوازية محدودة (6 عمال) تحفظ ترتيب الإدخال؛ كانت
/// المانيفستات والكتالوجات تُجلب واحداً واحداً فينتظر الكل
/// أبطأ إضافة — «بطء قاتل» بشهادة abonoura. الآن الزمن زمن
/// أبطأ طلب واحد لا مجموعها.
fn parallel_map<T, R, F>(items: Vec<T>, job: F) -> Vec<R>
where
    T: Send + 'static,
    R: Send + 'static,
    F: Fn(T) -> R + Send + Sync + 'static,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    let n = items.len();
    if n == 0 { return Vec::new(); }
    let items = Arc::new(Mutex::new(items.into_iter().enumerate().collect::<Vec<_>>()));
    let results: Arc<Mutex<Vec<Option<R>>>> = Arc::new(Mutex::new((0..n).map(|_| None).collect()));
    let next = Arc::new(AtomicUsize::new(0));
    let job = Arc::new(job);
    let workers = n.min(6);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let items = items.clone(); let results = results.clone();
        let next = next.clone(); let job = job.clone();
        handles.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n { break; }
            let item = { let mut guard = items.lock().unwrap();
                guard.iter().position(|(idx, _)| *idx == i).map(|pos| guard.remove(pos).1) };
            let Some(item) = item else { continue };
            let out = job(item);
            results.lock().unwrap()[i] = Some(out);
        }));
    }
    for h in handles { let _ = h.join(); }
    Arc::try_unwrap(results).ok()
        .map(|m| m.into_inner().unwrap().into_iter().filter_map(|r| r).collect())
        .unwrap_or_default()
}

/// خريطة متوازية متدفقة: كل نتيجة تُسلَّم لـ`on_result` فور
/// وصولها بترتيب الوصول لا بانتظار الكل؛ إضافة بطيئة واحدة
/// لا تحجب ظهور الباقي (أصل «الكل أو لا شيء» في التدقيق).
fn parallel_stream<T, R, F, C>(items: Vec<T>, job: F, mut on_result: C)
where
    T: Send + 'static,
    R: Send + 'static,
    F: Fn(T) -> R + Send + Sync + 'static,
    C: FnMut(usize, R),
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    let n = items.len();
    if n == 0 { return; }
    let items = Arc::new(Mutex::new(
        items.into_iter().enumerate().collect::<Vec<_>>(),
    ));
    let next = Arc::new(AtomicUsize::new(0));
    let job = Arc::new(job);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, R)>();
    let workers = n.min(6);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let items = items.clone();
        let next = next.clone();
        let job = job.clone();
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n { break; }
            let item = {
                let mut guard = items.lock().unwrap();
                guard
                    .iter()
                    .position(|(idx, _)| *idx == i)
                    .map(|pos| guard.remove(pos).1)
            };
            let Some(item) = item else { continue };
            let out = job(item);
            if tx.send((i, out)).is_err() { break; }
        }));
    }
    drop(tx);
    for (i, out) in rx {
        on_result(i, out);
    }
    for h in handles { let _ = h.join(); }
}

/// سطر قياس أداء يُلحق بـperf.txt في مجلد البيانات ويُطبع؛
/// به يُقارن زمن قراءة الملفات/الإضافات قبل/بعد وعلى التابلت.
fn perf_log(dir: &PathBuf, label: &str, started: std::time::Instant) {
    let _ = dir;
    crate::perf::note(&format!(
        "{label}: {}ms | {}",
        started.elapsed().as_millis(),
        core_net::perf_snapshot()
    ));
}


/// سطر تشخيص بلا أسرار يُلحق بـperf.txt (فشل مزامنة الإضافات
/// مثلاً) حتى يُقرأ سبب الفشل على التابلت بلا adb.
fn perf_note(dir: &PathBuf, line: &str) {
    let _ = dir;
    crate::perf::note(line);
}

/// علامة «سبق أن زامنا إضافات هذا الملف»: بها يُميَّز خادم
/// فارغ أول مرة (ترحيل المحلي) عن فارغ بعد مزامنة (إبقاء
/// المحلي) كما في موج.
fn addons_synced_before(dir: &PathBuf, profile_id: i64) -> bool {
    std::fs::read_to_string(dir.join("addons-synced.txt"))
        .map(|text| text.lines().any(|line| line.trim() == profile_id.to_string()))
        .unwrap_or(false)
}

fn mark_addons_synced(dir: &PathBuf, profile_id: i64) {
    let path = dir.join("addons-synced.txt");
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .map(|text| text.lines().map(|l| l.trim().to_owned()).collect())
        .unwrap_or_default();
    if !lines.iter().any(|l| l == &profile_id.to_string()) {
        lines.push(profile_id.to_string());
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(path, lines.join("\n"));
}

/// قائمة الخانات الحالية بصيغة المزامنة (تفعيل، رابط، اسم).
fn slot_list(store: &Store) -> Vec<(bool, String, Option<String>)> {
    store
        .addons
        .iter()
        .map(|a| {
            (
                a.enabled,
                a.url.clone(),
                a.manifest
                    .as_ref()
                    .map(|m| m.name.clone())
                    .or_else(|| a.name.clone()),
            )
        })
        .collect()
}

/// تثبيت قائمة خانات جديدة مع إبقاء مانيفستات الروابط نفسها
/// من القائمة السابقة، وحفظها مشفرة فوراً قبل جلب أي
/// مانيفست: نتيجة سحب ناجحة لا تضيع بإغلاق التطبيق.
fn install_slots(
    dir: &PathBuf,
    shared: &Shared,
    weak: &slint::Weak<MainWindow>,
    list: Vec<(bool, String, Option<String>)>,
) {
    let urls: Vec<String> = {
        let mut store = shared.lock().unwrap();
        let previous: Vec<AddonSlot> = std::mem::take(&mut store.addons);
        store.addons = list
            .into_iter()
            .map(|(enabled, url, name)| {
                let mut slot = AddonSlot::new(enabled, &url, name);
                if let Some(old) = previous.iter().find(|a| a.url == slot.url) {
                    slot.manifest = old.manifest.clone();
                    if slot.name.is_none() {
                        slot.name = old.name.clone();
                    }
                }
                slot
            })
            .collect();
        save(dir, &store);
        store
            .addons
            .iter()
            .filter(|a| a.manifest.is_none() && a.endpoint.is_some())
            .map(|a| a.url.clone())
            .collect()
    };
    let weak2 = weak.clone();
    let shared2 = shared.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            refresh_addons_ui(&ui, &shared2.lock().unwrap());
        }
    });
    if !urls.is_empty() {
        // كل وصول مانيفست يجدول جولة رئيسية مدموجة بنفسه؛
        // أبطأ إضافة لا تحجب صفوف ما وصل قبلها.
        load_manifests(dir, shared, weak, urls);
    } else {
        // كل المانيفستات معروفة: الرئيسية تُحدَّث لأن الترتيب
        // أو التفعيل قد تغيّرا في قائمة الحساب.
        schedule_home_fetch(dir.clone(), shared.clone(), weak.clone());
    }
    request_addon_logos(dir.clone(), shared.clone(), weak.clone());
}

/// دفع تغييرات يدوية (تثبيت/تفعيل/حذف/ترتيب) إلى الحساب
/// بـdebounce 500ms كما في موج: تغييرات متتالية سريعة تصبح
/// دفعاً واحداً بآخر قائمة. بلا جلسة لا دفع ولا تشخيص.
fn schedule_addon_push(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static GENERATION: AtomicU64 = AtomicU64::new(0);
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        // ملف ثانوي يستخدم إضافات الرئيسي لا يدفع لها كما في موج.
        if crate::auth_ui::effective_addon_profile_id()
            != crate::auth_ui::active_profile_id()
        {
            return;
        }
        let profile_id = crate::auth_ui::active_profile_id();
        let items = slot_list(&shared.lock().unwrap());
        match crate::auth_ui::push_addon_urls(profile_id, &items) {
            Ok(()) => {
                mark_addons_synced(&dir, profile_id);
                perf_note(&dir, &format!("دُفعت إضافات الحساب: {}", items.len()));
            }
            Err(crate::auth_ui::SyncError::NoSession) => {}
            Err(error) => {
                let diag = error.diag();
                perf_note(&dir, &diag);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        ui.global::<AddonsState>().set_sync_text(diag.into());
                    }
                });
            }
        }
    });
}

/// سحب إضافات الحساب عند كل جاهزية جلسة (استعادة/دخول جديد/
/// ربط جهاز) لا عند الإقلاع فقط كما كان في 164. الإطلاقات
/// المتزامنة تندمج في سحب واحد + إعادة واحدة إن وصل إطلاق
/// أثناء السحب. النجاح يُحفظ مشفراً فوراً ويستبدل القائمة
/// بترتيب sort_order؛ الفشل يُبقي المحفوظة معروضة ويظهر
/// تشخيصاً عربياً في صفحة الإضافات وفي perf.txt.
fn pull_account_addons(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static PENDING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        PENDING.store(true, Ordering::SeqCst);
        return;
    }
    loop {
        PENDING.store(false, Ordering::SeqCst);
        // الملفات أولاً حتى يُحسم الملف الفعّال للإضافات
        // (ثانوي يستخدم إضافات الرئيسي) قبل السحب.
        if let Err(error) = crate::auth_ui::pull_profiles() {
            if error != crate::auth_ui::SyncError::NoSession {
                perf_note(&dir, &format!("سحب الملفات الشخصية: {}", error.diag()));
            }
        }
        let profile_id = crate::auth_ui::effective_addon_profile_id();
        match crate::auth_ui::pull_addon_urls(profile_id) {
            Ok(account) => {
                perf_note(&dir, &format!("مزامنة إضافات الحساب: وصلت {} إضافة", account.len()));
                let weak_clear = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak_clear.upgrade() {
                        ui.global::<AddonsState>().set_sync_text("".into());
                    }
                });
                // المحلي الحالي: الخانات إن بُنيت، وإلا المحفوظ.
                let local = {
                    let current = slot_list(&shared.lock().unwrap());
                    if current.is_empty() {
                        load_saved(&dir)
                            .into_iter()
                            .map(|(enabled, url)| (enabled, url, None))
                            .collect()
                    } else {
                        current
                    }
                };
                match merge_account_list(account, &local, addons_synced_before(&dir, profile_id)) {
                    AccountMerge::Replace(list) => {
                        install_slots(&dir, &shared, &weak, list);
                        mark_addons_synced(&dir, profile_id);
                    }
                    AccountMerge::MigrateLocal => {
                        // خادم فارغ أول مرة: المحلي يُرحَّل دفعاً
                        // ويبقى معروضاً كما هو.
                        perf_note(&dir, "مزامنة إضافات الحساب: خادم فارغ أول مرة، ترحيل المحلي");
                        if shared.lock().unwrap().addons.is_empty() {
                            install_slots(&dir, &shared, &weak, normalize_addon_list(local.clone()));
                        }
                        match crate::auth_ui::push_addon_urls(profile_id, &normalize_addon_list(local)) {
                            Ok(()) => mark_addons_synced(&dir, 1),
                            Err(error) => perf_note(&dir, &error.diag()),
                        }
                    }
                    AccountMerge::KeepLocal => {
                        perf_note(&dir, "مزامنة إضافات الحساب: خادم فارغ بعد مزامنة، إبقاء المحلي");
                        mark_addons_synced(&dir, profile_id);
                        if shared.lock().unwrap().addons.is_empty() && !local.is_empty() {
                            install_slots(&dir, &shared, &weak, normalize_addon_list(local));
                        }
                    }
                }
            }
            Err(crate::auth_ui::SyncError::NoSession) => {}
            Err(error) => {
                let diag = error.diag();
                perf_note(&dir, &diag);
                let weak_diag = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak_diag.upgrade() {
                        ui.global::<AddonsState>().set_sync_text(diag.into());
                    }
                });
            }
        }
        if !PENDING.load(Ordering::SeqCst) {
            RUNNING.store(false, Ordering::SeqCst);
            break;
        }
    }
}

fn store_path(dir: &PathBuf) -> PathBuf {
    dir.join("addons-store.txt")
}

/// كاتب قرص واحد مرتب: كل كتابات الملفات الصغيرة والحفظ
/// المشفر تمر بقناة واحدة بترتيبها فلا يلمس خيط الواجهة
/// قرصاً ولا Keystore عند تبديل/حذف/ترتيب إضافة أو حفظ
/// إعداد، ولا تتسابق كتابتان فتكتب القديمة فوق الجديدة.
enum DiskWrite {
    File(PathBuf, String),
    AddonsBlob(String, PathBuf),
}

fn enqueue_disk(write: DiskWrite) {
    use std::sync::OnceLock;
    static WRITER: OnceLock<std::sync::mpsc::Sender<DiskWrite>> = OnceLock::new();
    let tx = WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<DiskWrite>();
        std::thread::spawn(move || {
            for write in rx {
                match write {
                    DiskWrite::File(path, text) => {
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(path, text);
                    }
                    DiskWrite::AddonsBlob(text, legacy) => {
                        crate::secrets::save_blob_with_fallback(
                            crate::secrets::names::ADDONS_STORE,
                            &text,
                            &legacy,
                        );
                    }
                }
            }
        });
        tx
    });
    let _ = tx.send(write);
}

fn enqueue_file(path: PathBuf, text: String) {
    enqueue_disk(DiskWrite::File(path, text));
}

/// صيغة الحفظ: سطر لكل إضافة `enabled\tmanifest_url`.
fn save(dir: &PathBuf, store: &Store) {
    let mut text = String::new();
    for addon in &store.addons {
        text.push_str(if addon.enabled { "1\t" } else { "0\t" });
        text.push_str(&addon.url);
        text.push('\n');
    }
    // روابط الإضافات قد تحمل مفاتيح: تُحفظ مشفرة بـKeystore
    // على كاتب القرص المرتب، والملف الصريح احتياط عند تعذره
    // فقط (بطاقة inputs-secrets).
    enqueue_disk(DiskWrite::AddonsBlob(text, store_path(dir)));
}

/// تُستدعى على خيط خلفي فقط: غياب الصريح ينتظر جاهزية Keystore.
fn load_saved(dir: &PathBuf) -> Vec<(bool, String)> {
    crate::secrets::load_blob_migrating(
        crate::secrets::names::ADDONS_STORE,
        &store_path(dir),
        std::time::Duration::from_secs(15),
    )
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let (flag, url) = line.split_once('\t')?;
                    Some((flag == "1", url.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn addon_items(store: &Store) -> Vec<AddonItem> {
    store
        .addons
        .iter()
        .map(|a| {
            // خانة بلا مانيفست بعد (جارٍ التحميل أو فشل): ظاهرة
            // باسمها من الحساب أو مضيفها وبخطئها، لا مختفية.
            let Some(manifest) = &a.manifest else {
                let host = a
                    .endpoint
                    .as_ref()
                    .and_then(|e| e.base.split("://").nth(1))
                    .and_then(|rest| rest.split('/').next())
                    .unwrap_or_default()
                    .to_owned();
                return AddonItem {
                    id: a.id().into(),
                    name: a.name.clone().unwrap_or(host).into(),
                    description: a
                        .error
                        .clone()
                        .unwrap_or_else(|| "جارٍ تحميل Manifest…".to_owned())
                        .into(),
                    version: "".into(),
                    logo: Default::default(),
                    has_logo: false,
                    enabled: a.enabled,
                    configurable: false,
                    resources_count: 0,
                    catalogs_count: 0,
                };
            };
            // has_logo فقط إن فُكّ اللوجو فعلاً؛ وإلا حرف بديل في
            // الواجهة (لوجو SVG مثلاً لا يفكّه image فيبقى حرفاً).
            let logo_request = manifest.logo.clone().map(ImageRequest::logo);
            let has_logo = logo_request
                .as_ref()
                .is_some_and(|r| store.images.contains_key(&r.key()));
            AddonItem {
                id: manifest.id.clone().into(),
                name: manifest.name.clone().into(),
                description: manifest.description.clone().unwrap_or_default().into(),
                version: manifest.version.clone().into(),
                logo: logo_request
                    .as_ref()
                    .map(|r| store.image(r))
                    .unwrap_or_default(),
                has_logo,
                enabled: a.enabled,
                configurable: manifest.behavior_hints.configurable,
                resources_count: manifest.resources.len() as i32,
                catalogs_count: manifest.catalogs.len() as i32,
            }
        })
        .collect()
}

fn refresh_addons_ui(ui: &MainWindow, store: &Store) {
    let state = ui.global::<AddonsState>();
    state.set_active_count(store.addons.iter().filter(|a| a.enabled).count() as i32);
    state.set_addons(ModelRc::new(VecModel::from(addon_items(store))));
}

// روابط الصور المطبقة فعلاً على نماذج الواجهة بمفتاح
// (موضع+id): بها يعرف التحديث الموضعي أن صورة تغيّرت
// ولو بقيت أبعادها نفسها. خيط الواجهة فقط.
thread_local! {
    static APPLIED_IMAGE_URLS: std::cell::RefCell<HashMap<String, String>> =
        std::cell::RefCell::new(HashMap::new());
}

fn applied_url_changed(key: &str, url: Option<&str>) -> bool {
    APPLIED_IMAGE_URLS.with(|map| {
        map.borrow().get(key).map(|u| u.as_str()) != url
    })
}

fn mark_applied_url(key: &str, url: Option<&str>) {
    APPLIED_IMAGE_URLS.with(|map| {
        let mut map = map.borrow_mut();
        match url {
            Some(url) => {
                map.insert(key.to_owned(), url.to_owned());
            }
            None => {
                map.remove(key);
            }
        }
    });
}

fn poster_item(store: &Store, item: &HomeItemData) -> PosterItem {
    PosterItem {
        id: item.id.clone().into(),
        title: item.title.clone().into(),
        poster: item
            .poster_url
            .clone()
            .map(|url| store.image(&ImageRequest::poster(url)))
            .unwrap_or_default(),
        rating_text: item.rating.clone().into(),
        year_text: item.year.clone().into(),
        rank: 0,
    }
}

/// تحديث نماذج الرئيسية بمواضعها: بنية ثابتة (نفس الصفوف
/// والعناصر بالترتيب) تُحدَّث بـset_row_data للمتغيّر فقط
/// (صورة وصلت/عنوان) فلا تُهدم ~192 بطاقة عند كل دفعة
/// صور؛ تغيّر البنية وحده يعيد بناء النموذج كاملاً.
fn refresh_home_ui(ui: &MainWindow, store: &Store) {
    let rebuild_started = std::time::Instant::now();
    let home = ui.global::<HomeState>();
    home.set_loading(false);
    home.set_show_hero(!store.hero.is_empty());
    // Hero بمواضعه إن ثبتت بنيته.
    let hero_model = home.get_hero_items();
    let hero_same = hero_model.row_count() == store.hero.len()
        && store.hero.iter().enumerate().all(|(i, h)| {
            hero_model
                .row_data(i)
                .map(|old| old.id.as_str() == h.id && old.title.as_str() == h.title)
                .unwrap_or(false)
        });
    if hero_same {
        for (i, h) in store.hero.iter().enumerate() {
            let key = format!("hero:{}", h.id);
            let has_image = h
                .backdrop_url
                .as_ref()
                .map(|url| {
                    store
                        .images
                        .contains_key(&ImageRequest::backdrop(url.clone()).key())
                })
                .unwrap_or(false);
            let old = hero_model.row_data(i).unwrap();
            if applied_url_changed(&key, h.backdrop_url.as_deref())
                || (has_image && old.backdrop.size().width == 0)
                || old.rating_text.as_str() != h.rating
                || old.year_text.as_str() != h.year
            {
                hero_model.set_row_data(
                    i,
                    HeroItem {
                        id: h.id.clone().into(),
                        title: h.title.clone().into(),
                        kicker_text: "".into(),
                        rating_text: h.rating.clone().into(),
                        year_text: h.year.clone().into(),
                        meta_text: "".into(),
                        overview: "".into(),
                        backdrop: h
                            .backdrop_url
                            .clone()
                            .map(|url| store.image(&ImageRequest::backdrop(url)))
                            .unwrap_or_default(),
                    },
                );
                mark_applied_url(&key, h.backdrop_url.as_deref());
            }
        }
    } else {
        let hero: Vec<HeroItem> = store
            .hero
            .iter()
            .map(|h| {
                mark_applied_url(&format!("hero:{}", h.id), h.backdrop_url.as_deref());
                HeroItem {
                    id: h.id.clone().into(),
                    title: h.title.clone().into(),
                    kicker_text: "".into(),
                    rating_text: h.rating.clone().into(),
                    year_text: h.year.clone().into(),
                    meta_text: "".into(),
                    overview: "".into(),
                    backdrop: h
                        .backdrop_url
                        .clone()
                        .map(|url| store.image(&ImageRequest::backdrop(url)))
                        .unwrap_or_default(),
                }
            })
            .collect();
        home.set_hero_items(ModelRc::new(VecModel::from(hero)));
    }
    // صفوف الكتالوج بمواضعها إن ثبتت بنيتها.
    let rows_model = home.get_catalog_rows();
    let rows_same = rows_model.row_count() == store.home_rows.len()
        && store.home_rows.iter().enumerate().all(|(i, row)| {
            rows_model
                .row_data(i)
                .map(|old| {
                    old.id.as_str() == row.id
                        && old.title.as_str() == row.title
                        && old.items.row_count() == row.items.len()
                        && row.items.iter().enumerate().all(|(j, item)| {
                            old.items
                                .row_data(j)
                                .map(|old_item| old_item.id.as_str() == item.id)
                                .unwrap_or(false)
                        })
                })
                .unwrap_or(false)
        });
    if rows_same {
        for (i, row) in store.home_rows.iter().enumerate() {
            let old_row = rows_model.row_data(i).unwrap();
            for (j, item) in row.items.iter().enumerate() {
                let key = format!("home:{}:{}", row.id, item.id);
                let has_image = item
                    .poster_url
                    .as_ref()
                    .map(|url| {
                        store
                            .images
                            .contains_key(&ImageRequest::poster(url.clone()).key())
                    })
                    .unwrap_or(false);
                let old = old_row.items.row_data(j).unwrap();
                if applied_url_changed(&key, item.poster_url.as_deref())
                    || (has_image && old.poster.size().width == 0)
                    || old.title.as_str() != item.title
                    || old.rating_text.as_str() != item.rating
                    || old.year_text.as_str() != item.year
                {
                    old_row.items.set_row_data(j, poster_item(store, item));
                    mark_applied_url(&key, item.poster_url.as_deref());
                }
            }
        }
    } else {
        let rows: Vec<CatalogRow> = store
            .home_rows
            .iter()
            .map(|row| CatalogRow {
                id: row.id.clone().into(),
                title: row.title.clone().into(),
                show_view_all: true,
                items: ModelRc::new(VecModel::from(
                    row.items
                        .iter()
                        .map(|item| {
                            mark_applied_url(
                                &format!("home:{}:{}", row.id, item.id),
                                item.poster_url.as_deref(),
                            );
                            poster_item(store, item)
                        })
                        .collect::<Vec<_>>(),
                )),
            })
            .collect();
        home.set_catalog_rows(ModelRc::new(VecModel::from(rows)));
    }
    crate::perf::rebuild("الرئيسية", rebuild_started);
}

/// طلب صور غير موجودة في كاش الذاكرة؛ كل دفعة (كاش قرص ثم شبكة)
/// تصل مرة واحدة فتُدخل وتعيد بناء النموذج مرة واحدة.
/// دمج إعادة بناء النموذج: دفعات الصور المتتابعة (كل 12) كانت
/// تعيد بناء الرئيسية كلها (~240 بطاقة) عشرات المرات عند
/// الإقلاع. الآن إعادة بناء واحدة مجدولة بعد 40ms كحد أقصى
/// لكل دالة إعادة بناء، والدفعات اللاحقة تنضم إليها.
fn schedule_rebuild(
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    rebuild: fn(&MainWindow, &Store),
) {
    use std::sync::OnceLock;
    static PENDING: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();
    let pending = PENDING.get_or_init(|| Mutex::new(HashSet::new()));
    let key = rebuild as usize;
    {
        let mut set = pending.lock().unwrap();
        if !set.insert(key) {
            return;
        }
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        {
            let pending = PENDING.get().unwrap();
            pending.lock().unwrap().remove(&key);
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let store = shared.lock().unwrap();
                rebuild(&ui, &store);
            }
        });
    });
}

fn request_images(
    dir: PathBuf,
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    requests: Vec<ImageRequest>,
    rebuild: fn(&MainWindow, &Store),
) {
    // ترشيح الموجود وقيد الطيران وتسجيل الجديد ذرّياً تحت القفل
    // نفسه: مسارات الإقلاع المتداخلة (لقطة/صف/شامل/متابعة)
    // كانت تطلب الصورة نفسها وتفكّها مراراً.
    let requests: Vec<ImageRequest> = {
        let mut store = shared.lock().unwrap();
        let mut seen: HashSet<String> = HashSet::new();
        let filtered: Vec<ImageRequest> = requests
            .into_iter()
            .filter(|r| {
                let key = r.key();
                seen.insert(key.clone())
                    && !store.images.contains_key(&key)
                    && !store.images_inflight.contains(&key)
                    && !crate::images::is_negative(&key)
            })
            .collect();
        for r in &filtered {
            store.images_inflight.insert(r.key());
        }
        filtered
    };
    if requests.is_empty() {
        return;
    }
    let pending: Arc<Mutex<HashSet<String>>> =
        Arc::new(Mutex::new(requests.iter().map(|r| r.key()).collect()));
    load_images(dir, requests, move |batch| {
        if !batch.is_empty() {
            crate::perf::first("أول صورة");
        }
        // دفعة فارغة = إشارة اكتمال من load_images: حرّر مفاتيح
        // الفشل من قيد الطيران حتى يمكن إعادة طلبها لاحقاً.
        if batch.is_empty() {
            let rest: Vec<String> =
                pending.lock().unwrap().drain().collect();
            if !rest.is_empty() {
                let shared = shared.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let mut store = shared.lock().unwrap();
                    for key in rest {
                        store.images_inflight.remove(&key);
                    }
                });
            }
            return;
        }
        {
            let mut p = pending.lock().unwrap();
            for key in batch.keys() {
                p.remove(key);
            }
        }
        let shared = shared.clone();
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let mut store = shared.lock().unwrap();
                store.insert_images(batch);
                drop(store);
                schedule_rebuild(shared.clone(), weak.clone(), rebuild);
            }
        });
    });
}
/// لوجوهات الإضافات الحالية (كاش أولاً عبر request_images).
fn request_addon_logos(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let requests: Vec<ImageRequest> = {
        let store = shared.lock().unwrap();
        store
            .addons
            .iter()
            .filter_map(|a| a.manifest.as_ref().and_then(|m| m.logo.clone()))
            .map(ImageRequest::logo)
            .collect()
    };
    request_images(dir, shared, weak, requests, refresh_addons_ui);
}

/// جلب صفوف كتالوج الرئيسية من الإضافات المفعّلة (كاش أولاً).
/// النصوص تُعرض أولاً، ثم تُطلب الصور (خلفيات Hero ثم بوسترات
/// الصفوف): كاش قرص فوراً ثم تحديث خلفي، وكل دفعة تعيد بناء
/// النموذج مرة واحدة.

/// لقطة الرئيسية (كما HomeSnapshot في موج): تُحفظ الصفوف وHero
/// نصياً وتُعرض عند الإقلاع قبل أي شبكة، ثم تُستبدل بالطازج.
/// بلا انتهاء صلاحية للعرض؛ الطزاجة من إعادة الجلب الخلفية.
fn snapshot_path(dir: &PathBuf) -> PathBuf { dir.join("home-snapshot.txt") }
fn clean_field(t: &str) -> String { t.replace(['\t', '\n', '\r'], " ") }
fn save_home_snapshot(dir: &PathBuf, store: &Store) {
    let mut out = String::new();
    for h in &store.hero {
        out.push_str(&format!("H\t{}\t{}\t{}\t{}\n", clean_field(&h.id), clean_field(&h.title), clean_field(&format!("{}|{}", h.rating, h.year)), h.backdrop_url.as_deref().unwrap_or("")));
    }
    for row in &store.home_rows {
        out.push_str(&format!("R\t{}\t{}\n", clean_field(&row.id), clean_field(&row.title)));
        for it in &row.items {
            out.push_str(&format!("I\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                clean_field(&it.id), clean_field(&it.type_), clean_field(&it.title),
                clean_field(&it.rating), clean_field(&it.year),
                it.poster_url.as_deref().unwrap_or(""), it.backdrop_url.as_deref().unwrap_or("")));
        }
    }
    enqueue_file(snapshot_path(dir), out);
}
fn load_home_snapshot(dir: &PathBuf, shared: &Shared, weak: &slint::Weak<MainWindow>) -> bool {
    let Ok(text) = std::fs::read_to_string(snapshot_path(dir)) else { return false };
    let mut hero: Vec<HeroData> = Vec::new();
    let mut rows: Vec<HomeRowData> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied() {
            Some("H") if f.len() >= 5 => {
                let (rating, year) = match f[3].split_once('|') {
                    Some((r, y)) => (r.to_owned(), y.to_owned()),
                    None => match f[3].split_once(" · ") {
                        Some((r, y)) => (r.to_owned(), y.to_owned()),
                        None => (f[3].to_owned(), String::new()),
                    },
                };
                hero.push(HeroData {
                    id: f[1].into(), title: f[2].into(), rating, year,
                    backdrop_url: if f[4].is_empty() { None } else { Some(f[4].into()) },
                });
            }
            Some("R") if f.len() >= 3 => rows.push(HomeRowData { id: f[1].into(), title: f[2].into(), items: Vec::new() }),
            Some("I") if f.len() >= 8 => {
                if let Some(row) = rows.last_mut() {
                    row.items.push(HomeItemData {
                        id: f[1].into(), type_: f[2].into(), title: f[3].into(),
                        rating: f[4].into(), year: f[5].into(),
                        poster_url: if f[6].is_empty() { None } else { Some(f[6].into()) },
                        backdrop_url: if f[7].is_empty() { None } else { Some(f[7].into()) },
                    });
                }
            }
            _ => {}
        }
    }
    if rows.is_empty() { return false; }
    let mut requests: Vec<ImageRequest> = hero.iter().filter_map(|h| h.backdrop_url.clone()).map(ImageRequest::backdrop).collect();
    for row in &rows { for it in &row.items { if let Some(u) = &it.poster_url { requests.push(ImageRequest::poster(u.clone())); } } }
    {
        let mut store = shared.lock().unwrap();
        if !store.home_rows.is_empty() { return false; }
        for row in &rows { for it in &row.items {
            store.work_types.insert(it.id.clone(), (it.type_.clone(), it.title.clone()));
            store.remember_poster(&it.id, it.poster_url.as_ref());
            store.remember_backdrop(&it.id, it.backdrop_url.as_ref());
        } }
        store.home_rows = rows;
        store.hero = hero;
    }
    let weak2 = weak.clone(); let shared2 = shared.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            let store = shared2.lock().unwrap();
            refresh_home_ui(&ui, &store);
        }
    });
    request_images(dir.clone(), shared.clone(), weak.clone(), requests, refresh_home_and_continue);
    true
}

/// خطط كتالوجات الرئيسية كما في موج: كل كتالوج بلا extra
/// إلزامي من كل إضافة مفعّلة بترتيب الإضافات ثم ترتيب
/// المانيفست، وتكرار يُزال بمفتاح النوع+اسم الكتالوج. لا
/// سقف 8 ولا 4 لكل إضافة كما كان يحجب صفوف إضافات لاحقة؛
/// التوازي المحدود (6) والكاش يحكمان الحمل لا الحذف.
fn home_catalog_plans(addons: &[InstalledAddon]) -> Vec<(String, String, String, String)> {
    let mut seen: Vec<String> = Vec::new();
    let mut plans = Vec::new();
    for addon in addons {
        for catalog in addon.manifest.catalogs.iter().filter(|c| !c.is_search_only()) {
            let title = if catalog.name.is_empty() {
                addon.manifest.name.clone()
            } else {
                catalog.name.clone()
            };
            let key = format!("{}:{}", catalog.type_, title);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            plans.push((
                addon.endpoint.catalog_url(&catalog.type_, &catalog.id, &[]),
                title,
                format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                catalog.type_.clone(),
            ));
        }
    }
    plans
}

/// جدولة جولة رئيسية واحدة: طلبات متقاربة (مانيفستات محلي،
/// إضافات حساب، تثبيت) تندمج في جولة واحدة بعد 300ms، وطلب
/// أثناء جولة جارية يعيد جولة واحدة بعدها لا ثلاثاً متوازية
/// تتسابق على النموذج كما كان.
/// جيل جولة الرئيسية الحالي؛ جولة أقدم لا تطبّق صفوفها فوق
/// طلب أحدث (مانيفست وصل أثناء الجلب مثلاً) بل تنسحب
/// للجولة المعلّقة التي ستجلب بالحالة الأحدث.
static HOME_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn schedule_home_fetch(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static PENDING: AtomicBool = AtomicBool::new(false);
    let generation = HOME_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if HOME_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if RUNNING.swap(true, Ordering::SeqCst) {
            PENDING.store(true, Ordering::SeqCst);
            return;
        }
        loop {
            PENDING.store(false, Ordering::SeqCst);
            let current = HOME_GENERATION.load(Ordering::SeqCst);
            fetch_home_rows(dir.clone(), shared.clone(), weak.clone(), current);
            if !PENDING.load(Ordering::SeqCst) {
                RUNNING.store(false, Ordering::SeqCst);
                break;
            }
        }
    });
}

fn fetch_home_rows(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>, generation: u64) {
    let started = std::time::Instant::now();
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.enabled_addons()
    };
    let plans = home_catalog_plans(&addons);
    let dir2 = dir.clone();
    let shared_swr = shared.clone();
    let weak_swr = weak.clone();
    let dir_swr = dir.clone();
    // تدريجي: كل صف يظهر ويطلب صوره فور وصوله بترتيب خطته،
    // لا بعد أبطأ كتالوج ولا بعد TMDB.
    let mut arrived: Vec<(usize, HomeRowData)> = Vec::new();
    let mut first_row_logged = false;
    parallel_stream(plans, move |(url, title, row_id, type_)| {
        // SWR: كاش قديم يُعرض الآن، وإن وصل تحديث مختلف
        // تُجدول جولة رئيسية واحدة مدموجة فتراه الواجهة
        // في الجلسة نفسها لا عند الإقلاع التالي.
        let (dir_c, shared_c, weak_c) =
            (dir_swr.clone(), shared_swr.clone(), weak_swr.clone());
        let on_refresh: core_net::RefreshCallback = std::sync::Arc::new(move || {
            schedule_home_fetch(dir_c.clone(), shared_c.clone(), weak_c.clone());
        });
        let (body, _) =
            core_net::get_cached_notify(&dir2, &url, 6 * 3600, Some(on_refresh)).ok()?;
        let metas = parse_catalog_response(&body).ok()?;
        if metas.is_empty() { return None; }
        let items = metas.iter().take(24).map(|m| HomeItemData {
            id: m.id.clone(),
            type_: if m.type_.is_empty() { type_.clone() } else { m.type_.clone() },
            title: m.name.clone(),
            rating: m.imdb_rating.map(|r| format!("{r:.1}")).unwrap_or_default(),
            year: m.year.map(|y| y.to_string()).unwrap_or_default(),
            poster_url: m.poster.clone(),
            backdrop_url: m.background.clone().or_else(|| m.poster.clone()),
        }).collect();
        Some(HomeRowData { id: row_id, title, items })
    }, |index, fetched| {
        // جيل أقدم من طلب أحدث: لا تطبيق فوق الحالة الأحدث.
        if HOME_GENERATION.load(std::sync::atomic::Ordering::SeqCst) != generation {
            return;
        }
        let Some(row) = fetched else { return };
        if !first_row_logged {
            first_row_logged = true;
            crate::perf::first("أول صف رئيسية ظاهر");
        }
        arrived.push((index, row));
        arrived.sort_by_key(|(i, _)| *i);
        let rows_now: Vec<HomeRowData> =
            arrived.iter().map(|(_, r)| r.clone()).collect();
        let mut requests: Vec<ImageRequest> = Vec::new();
        {
            let mut store = shared.lock().unwrap();
            for row in &rows_now {
                for item in &row.items {
                    store.work_types.insert(
                        item.id.clone(),
                        (item.type_.clone(), item.title.clone()),
                    );
                    store.remember_poster(&item.id, item.poster_url.as_ref());
                    store.remember_backdrop(&item.id, item.backdrop_url.as_ref());
                }
            }
            store.home_rows = rows_now;
        }
        if let Some((_, row)) = arrived.iter().find(|(i, _)| *i == index) {
            for item in &row.items {
                if let Some(url) = &item.poster_url {
                    requests.push(ImageRequest::poster(url.clone()));
                }
            }
        }
        let weak2 = weak.clone();
        let shared2 = shared.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak2.upgrade() {
                let store = shared2.lock().unwrap();
                refresh_home_ui(&ui, &store);
            }
        });
        request_images(dir.clone(), shared.clone(), weak.clone(), requests, refresh_home_and_continue);
    });
    if HOME_GENERATION.load(std::sync::atomic::Ordering::SeqCst) != generation {
        return;
    }
    let mut rows: Vec<HomeRowData> =
        arrived.into_iter().map(|(_, r)| r).collect();
    perf_log(&dir, &format!("كتالوجات الرئيسية ({} صف)", rows.len()), started);
    crate::perf::rebuild_summary();
    // صفا TMDB الرائج بمفتاح المستخدم إن وُجد (كاش قرص؛ بلا
    // مفتاح لا صفوف ولا طلبات). بعد صفوف الإضافات.
    for (row_id, label, items) in crate::services_ui::fetch_trending_rows(&dir) {
        rows.push(HomeRowData {
            id: row_id,
            title: label,
            items: items
                .into_iter()
                .map(|item| HomeItemData {
                    id: item.id,
                    type_: item.type_,
                    title: item.title,
                    rating: item.rating,
                    year: item.year,
                    poster_url: item.poster_url,
                    backdrop_url: item.backdrop_url,
                })
                .collect(),
        });
    }
    // Hero: حتى 8 عناصر من صفوف الكتالوج بلا تكرار (كما كان).
    let mut seen: Vec<String> = Vec::new();
    let mut hero: Vec<HeroData> = Vec::new();
    for row in &rows {
        for item in &row.items {
            if hero.len() >= 8 || seen.contains(&item.id) {
                continue;
            }
            seen.push(item.id.clone());
            hero.push(HeroData {
                id: item.id.clone(),
                title: item.title.clone(),
                rating: item.rating.clone(),
                year: item.year.clone(),
                backdrop_url: item.backdrop_url.clone(),
            });
        }
    }
    // طلبات الصور: Hero أولاً (أولوية العرض)، ثم بوسترات الصفوف.
    let mut requests: Vec<ImageRequest> = hero
        .iter()
        .filter_map(|h| h.backdrop_url.clone())
        .map(ImageRequest::backdrop)
        .collect();
    for row in &rows {
        for item in &row.items {
            if let Some(url) = &item.poster_url {
                requests.push(ImageRequest::poster(url.clone()));
            }
        }
    }
    {
        let mut store = shared.lock().unwrap();
        for row in &rows {
            for item in &row.items {
                store
                    .work_types
                    .insert(item.id.clone(), (item.type_.clone(), item.title.clone()));
                store.remember_poster(&item.id, item.poster_url.as_ref());
                    store.remember_backdrop(&item.id, item.backdrop_url.as_ref());
            }
        }
        store.home_rows = rows;
        store.hero = hero;
    }
    let weak2 = weak.clone();
    let shared2 = shared.clone();
    let dir_home = dir.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            let store = shared2.lock().unwrap();
            refresh_home_ui(&ui, &store);
            refresh_continue_ui_store(&ui, &dir_home, Some(&store));
        }
    });
    save_home_snapshot(&dir, &shared.lock().unwrap());
    request_images(dir.clone(), shared.clone(), weak.clone(), requests, refresh_home_and_continue);
    // بوسترات أعمال المكتبة قد تكون عُرفت الآن من الصفوف:
    // تُحفظ روابطها للإقلاع وتُطلب صورها (كاش أولاً كالعادة).
    save_library_posters(&dir, &shared.lock().unwrap());
    save_continue_enrich(&dir, &mut shared.lock().unwrap());
    request_continue_images(dir.clone(), shared.clone(), weak.clone());
    request_library_images(dir, shared, weak);
}

/// بيانات إثراء صفحة العمل وصورها؛ تُحفظ في Store حتى تعيد
/// دفعات الصور بناء النماذج من كاش الذاكرة (كما الرئيسية).
#[derive(Default)]
struct DetailsEnrich {
    work_id: String,
    backdrop_url: Option<String>,
    poster_url: Option<String>,
    logo_url: Option<String>,
    /// (الاسم، الدور، رابط الصورة)
    cast: Vec<(String, String, Option<String>)>,
    /// (id، الاسم، رابط الشعار)
    channels: Vec<(String, String, Option<String>)>,
    production: Vec<(String, String, Option<String>)>,
    similar: Vec<HomeItemData>,
    /// (id الحلقة، رابط صورتها still) من videos في meta؛
    /// كانت thumbnail محللة وغير مستعملة وبطاقة الحلقة فارغة.
    episode_stills: Vec<(String, String)>,
}

/// إعادة بناء صور/نماذج الإثراء من كاش الذاكرة؛ تُستدعى عند
/// تطبيق الإثراء ومرة لكل دفعة صور تصل.
fn apply_details_images(ui: &MainWindow, store: &Store) {
    let Some(enrich) = &store.details_enrich else {
        return;
    };
    let d = ui.global::<DetailsState>();
    if d.get_work_id().as_str() != enrich.work_id {
        return;
    }
    if let Some(url) = &enrich.backdrop_url {
        d.set_backdrop(store.image(&ImageRequest::backdrop(url.clone())));
    }
    if let Some(url) = &enrich.poster_url {
        let request = ImageRequest::poster(url.clone());
        if store.images.contains_key(&request.key()) {
            d.set_poster(store.image(&request));
            d.set_has_poster(true);
        }
    }
    if let Some(url) = &enrich.logo_url {
        let request = ImageRequest::logo(url.clone());
        if store.images.contains_key(&request.key()) {
            d.set_logo(store.image(&request));
            d.set_has_logo(true);
        }
    }
    if !enrich.episode_stills.is_empty() {
        let episodes = d.get_episodes();
        for (episode_id, url) in &enrich.episode_stills {
            let request = ImageRequest::still(url.clone());
            if !store.images.contains_key(&request.key()) {
                continue;
            }
            for i in 0..episodes.row_count() {
                if let Some(mut episode) = episodes.row_data(i) {
                    if episode.id.as_str() == episode_id
                        && episode.still.size().width == 0
                    {
                        episode.still = store.image(&request);
                        episodes.set_row_data(i, episode);
                    }
                }
            }
        }
    }
    if !enrich.cast.is_empty() {
        let cast: Vec<CastItem> = enrich
            .cast
            .iter()
            .map(|(name, role, avatar_url)| {
                let request = avatar_url.clone().map(ImageRequest::poster);
                let has_avatar = request
                    .as_ref()
                    .is_some_and(|r| store.images.contains_key(&r.key()));
                CastItem {
                    id: name.clone().into(),
                    name: name.clone().into(),
                    role: role.clone().into(),
                    avatar: request
                        .as_ref()
                        .map(|r| store.image(r))
                        .unwrap_or_default(),
                    has_avatar,
                    initial: name.chars().next().unwrap_or('؟').to_string().into(),
                }
            })
            .collect();
        d.set_show_cast(true);
        d.set_cast(ModelRc::new(VecModel::from(cast)));
    }
    let companies = |items: &Vec<(String, String, Option<String>)>, kind: &str| {
        items
            .iter()
            .map(|(id, name, logo_url)| {
                let request = logo_url.clone().map(ImageRequest::logo);
                let has_logo = request
                    .as_ref()
                    .is_some_and(|r| store.images.contains_key(&r.key()));
                crate::CompanyItem {
                    id: id.clone().into(),
                    name: name.clone().into(),
                    kind_text: kind.into(),
                    logo: request
                        .as_ref()
                        .map(|r| store.image(r))
                        .unwrap_or_default(),
                    has_logo,
                }
            })
            .collect::<Vec<_>>()
    };
    if !enrich.channels.is_empty() {
        d.set_show_companies(true);
        d.set_channels(ModelRc::new(VecModel::from(companies(
            &enrich.channels,
            "قناة / منصة",
        ))));
    }
    if !enrich.production.is_empty() {
        d.set_show_companies(true);
        d.set_production(ModelRc::new(VecModel::from(companies(
            &enrich.production,
            "شركة إنتاج",
        ))));
    }
    if !enrich.similar.is_empty() {
        let similar: Vec<PosterItem> = enrich
            .similar
            .iter()
            .map(|item| PosterItem {
                id: item.id.clone().into(),
                title: item.title.clone().into(),
                poster: item
                    .poster_url
                    .clone()
                    .map(|url| store.image(&ImageRequest::poster(url)))
                    .unwrap_or_default(),
                rating_text: item.rating.clone().into(),
                year_text: item.year.clone().into(),
                rank: 0,
            })
            .collect();
        d.set_show_similar(true);
        d.set_similar(ModelRc::new(VecModel::from(similar)));
    }
}

fn details_image_requests(enrich: &DetailsEnrich) -> Vec<ImageRequest> {
    let mut requests = Vec::new();
    for (_, url) in &enrich.episode_stills {
        requests.push(ImageRequest::still(url.clone()));
    }
    if let Some(url) = &enrich.backdrop_url {
        requests.push(ImageRequest::backdrop(url.clone()));
    }
    if let Some(url) = &enrich.poster_url {
        requests.push(ImageRequest::poster(url.clone()));
    }
    if let Some(url) = &enrich.logo_url {
        requests.push(ImageRequest::logo(url.clone()));
    }
    for (_, _, avatar) in &enrich.cast {
        if let Some(url) = avatar {
            requests.push(ImageRequest::poster(url.clone()));
        }
    }
    for (_, _, logo) in enrich.channels.iter().chain(enrich.production.iter()) {
        if let Some(url) = logo {
            requests.push(ImageRequest::logo(url.clone()));
        }
    }
    for item in &enrich.similar {
        if let Some(url) = &item.poster_url {
            requests.push(ImageRequest::poster(url.clone()));
        }
    }
    requests
}

/// إثراء صفحة العمل بالخدمات (خيط خلفي): TMDB تفاصيل/خلفية/
/// شعار/طاقم/شركات/مشابهة، MDBList تقييمات، AniList للأنمي.
/// بلا مفاتيح لا يتغير شيء؛ والفشل صامت. يُطبَّق فقط إن بقي
/// العمل نفسه مفتوحاً.
fn enrich_work(
    dir: PathBuf,
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    type_: String,
    id: String,
    title: String,
) -> bool {
    let work = crate::services_ui::parse_work_ref(&type_, &id);
    let tmdb_details = crate::services_ui::fetch_tmdb_details(&dir, &work, &title);
    let tmdb_id = tmdb_details.as_ref().map(|d| d.tmdb_id);
    let mut work_with_imdb = work.clone();
    if work_with_imdb.ids.imdb.is_none() {
        if let Some(details) = &tmdb_details {
            work_with_imdb.ids.imdb = details.imdb_id.clone();
        }
    }
    let ratings = crate::services_ui::fetch_mdblist_ratings(&dir, &work_with_imdb, tmdb_id);
    let anilist = if work.kind == core_services::MediaKind::Anime
        || work.ids.anilist.is_some()
    {
        crate::services_ui::fetch_anilist_details(&dir, &work, &title)
    } else {
        None
    };
    if tmdb_details.is_none() && ratings.is_none() && anilist.is_none() {
        return false;
    }
    // بناء بيانات الإثراء والصور المطلوبة.
    let mut enrich = DetailsEnrich {
        work_id: id.clone(),
        ..DetailsEnrich::default()
    };
    let mut overview_fill = String::new();
    let mut meta_suffix = String::new();
    let mut extra_append: Vec<(String, String)> = Vec::new();
    if let Some(details) = &tmdb_details {
        enrich.backdrop_url = details
            .backdrop_path
            .clone()
            .map(|p| core_services::tmdb::image_url(&p, "w1280"));
        enrich.poster_url = details
            .poster_path
            .clone()
            .map(|p| core_services::tmdb::image_url(&p, "w500"));
        enrich.logo_url = details
            .logo_path
            .clone()
            .map(|p| core_services::tmdb::image_url(&p, "w500"));
        enrich.cast = details
            .cast
            .iter()
            .take(30)
            .map(|member| {
                (
                    member.name.clone(),
                    member.character.clone().unwrap_or_default(),
                    member
                        .profile_path
                        .clone()
                        .map(|p| core_services::tmdb::image_url(&p, "w185")),
                )
            })
            .collect();
        enrich.channels = details
            .networks
            .iter()
            .take(12)
            .map(|company| {
                (
                    company.tmdb_id.to_string(),
                    company.name.clone(),
                    company
                        .logo_path
                        .clone()
                        .map(|p| core_services::tmdb::image_url(&p, "w185")),
                )
            })
            .collect();
        enrich.production = details
            .companies
            .iter()
            .take(12)
            .map(|company| {
                (
                    company.tmdb_id.to_string(),
                    company.name.clone(),
                    company
                        .logo_path
                        .clone()
                        .map(|p| core_services::tmdb::image_url(&p, "w185")),
                )
            })
            .collect();
        enrich.similar = details
            .similar
            .iter()
            .take(20)
            .filter(|t| !t.title.is_empty())
            .map(|t| HomeItemData {
                id: format!(
                    "tmdb:{}:{}",
                    if work.kind == core_services::MediaKind::Movie {
                        "movie"
                    } else {
                        "tv"
                    },
                    t.tmdb_id
                ),
                type_: if work.kind == core_services::MediaKind::Movie {
                    "movie".to_owned()
                } else {
                    "series".to_owned()
                },
                title: t.title.clone(),
                rating: t
                    .vote_average
                    .filter(|v| *v > 0.0)
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_default(),
                year: t.year.map(|y| y.to_string()).unwrap_or_default(),
                poster_url: t
                    .poster_path
                    .clone()
                    .map(|p| core_services::tmdb::image_url(&p, "w500")),
                backdrop_url: t
                    .backdrop_path
                    .clone()
                    .map(|p| core_services::tmdb::image_url(&p, "w1280")),
            })
            .collect();
        if let Some(overview) = &details.overview {
            overview_fill = overview.clone();
        }
        if let Some(vote) = details.vote_average.filter(|v| *v > 0.0) {
            meta_suffix = format!("TMDB {vote:.1}");
        }
        if !details.genres.is_empty() {
            extra_append.push(("التصنيفات".to_owned(), details.genres.join(" · ")));
        }
        if let Some(runtime) = details.runtime_minutes {
            extra_append.push(("المدة".to_owned(), format!("{runtime} دقيقة")));
        }
        if !details.directors.is_empty() {
            extra_append.push(("الإخراج".to_owned(), details.directors.join("، ")));
        }
        if !details.writers.is_empty() {
            extra_append.push(("الكتابة".to_owned(), details.writers.join("، ")));
        }
    }
    if let Some(ratings) = &ratings {
        extra_append.extend(crate::services_ui::mdblist_lines(ratings));
    }
    if let Some(anime) = &anilist {
        if enrich.backdrop_url.is_none() {
            enrich.backdrop_url = anime.banner_url.clone().or_else(|| anime.cover_url.clone());
        }
        if enrich.poster_url.is_none() {
            enrich.poster_url = anime.cover_url.clone();
        }
        if overview_fill.is_empty() {
            if let Some(description) = &anime.description {
                overview_fill = crate::services_ui::strip_html(description);
            }
        }
        if let Some(score) = anime.average_score.filter(|s| *s > 0) {
            extra_append.push((
                "تقييم AniList".to_owned(),
                format!("{:.1}", score as f64 / 10.0),
            ));
        }
        if !anime.genres.is_empty()
            && !extra_append.iter().any(|(label, _)| label == "التصنيفات")
        {
            extra_append.push(("التصنيفات".to_owned(), anime.genres.join(" · ")));
        }
        if let Some(episodes) = anime.episodes.filter(|e| *e > 0) {
            extra_append.push(("عدد الحلقات".to_owned(), episodes.to_string()));
        }
    }
    let requests = details_image_requests(&enrich);
    {
        let mut store = shared.lock().unwrap();
        // العمل تغيّر أثناء الجلب: لا نلوّث صفحة عمل آخر.
        if store.current_work.as_ref().map(|c| c.1.as_str()) != Some(id.as_str()) {
            return false;
        }
        for item in &enrich.similar {
            store
                .work_types
                .insert(item.id.clone(), (item.type_.clone(), item.title.clone()));
            store.remember_poster(&item.id, item.poster_url.as_ref());
                    store.remember_backdrop(&item.id, item.backdrop_url.as_ref());
        }
        store.remember_poster(&id, enrich.poster_url.as_ref());
        // خلفية/بوستر/شعار meta إن سبقوا ولم يعطِ الإثراء بديلاً.
        if let Some(previous) = &store.details_enrich {
            if previous.work_id == id {
                if enrich.backdrop_url.is_none() {
                    enrich.backdrop_url = previous.backdrop_url.clone();
                }
                if enrich.poster_url.is_none() {
                    enrich.poster_url = previous.poster_url.clone();
                }
                if enrich.logo_url.is_none() {
                    enrich.logo_url = previous.logo_url.clone();
                }
                if enrich.episode_stills.is_empty() {
                    enrich.episode_stills = previous.episode_stills.clone();
                }
            }
        }
        store.details_enrich = Some(enrich);
    }
    let weak2 = weak.clone();
    let shared2 = shared.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            let d = ui.global::<DetailsState>();
            if d.get_work_id().as_str() != id.as_str() {
                return;
            }
            if d.get_overview().is_empty() && !overview_fill.is_empty() {
                d.set_overview(overview_fill.into());
            }
            if !meta_suffix.is_empty() && !d.get_meta_text().contains("TMDB") {
                let current = d.get_meta_text().to_string();
                d.set_meta_text(
                    if current.is_empty() {
                        meta_suffix
                    } else {
                        format!("{current} · {meta_suffix}")
                    }
                    .into(),
                );
            }
            if !extra_append.is_empty() {
                let model = d.get_extra_rows();
                let mut rows: Vec<ExtraRow> = (0..model.row_count())
                    .filter_map(|i| model.row_data(i))
                    .collect();
                for (label, value) in extra_append {
                    if !rows.iter().any(|row| row.label.as_str() == label.as_str()) {
                        rows.push(ExtraRow {
                            label: label.into(),
                            value: value.into(),
                        });
                    }
                }
                d.set_show_extra(!rows.is_empty());
                d.set_extra_rows(ModelRc::new(VecModel::from(rows)));
            }
            let store = shared2.lock().unwrap();
            apply_details_images(&ui, &store);
        }
    });
    request_images(dir, shared, weak, requests, apply_details_images);
    true
}

/// فتح صفحة العمل: جلب meta حي من أول إضافة مفعّلة تدعم meta،
/// كاش أولاً، ثم ملء المسرح والحلقات والطاقم، ثم إثراء
/// الخدمات بالخلفية على الخيط نفسه (meta يُعرض أولاً).
fn open_work(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>, id: String) {
    let (type_, title, addons, known_poster) = {
        let mut store = shared.lock().unwrap();
        let (type_, title) = store
            .work_types
            .get(&id)
            .cloned()
            .unwrap_or_else(|| ("movie".into(), String::new()));
        store.current_work = Some((type_.clone(), id.clone(), title.clone()));
        // بوستر معروف من بطاقة الفتح (رئيسية/بحث/مكتبة) يُعرض
        // فوراً قبل وصول meta؛ meta/الإثراء يحدّثانه لاحقاً.
        let known_poster = store.poster_urls.get(&id).cloned();
        store.details_enrich = known_poster.clone().map(|poster_url| DetailsEnrich {
            work_id: id.clone(),
            poster_url: Some(poster_url),
            ..DetailsEnrich::default()
        });
        let addons: Vec<InstalledAddon> = store
            .enabled_addons()
            .into_iter()
            .filter(|a| a.manifest.has_resource(&Resource::Meta))
            .collect();
        (type_, title, addons, known_poster)
    };
    if let Some(ui) = weak.upgrade() {
        let d = ui.global::<DetailsState>();
        d.set_work_id(id.clone().into());
        d.set_title(title.clone().into());
        d.set_loading(true);
        d.set_state_text("".into());
        // تصفير حقول العمل السابق حتى لا تتسرب لعمل جديد.
        d.set_overview("".into());
        d.set_meta_text("".into());
        d.set_kicker_text("".into());
        d.set_backdrop(Default::default());
        d.set_poster(Default::default());
        d.set_has_poster(false);
        d.set_logo(Default::default());
        d.set_has_logo(false);
        d.set_episodes(ModelRc::new(VecModel::from(Vec::<EpisodeItem>::new())));
        d.set_cast(ModelRc::new(VecModel::from(Vec::<CastItem>::new())));
        d.set_extra_rows(ModelRc::new(VecModel::from(Vec::<ExtraRow>::new())));
        d.set_similar(ModelRc::new(VecModel::from(Vec::<PosterItem>::new())));
        d.set_channels(ModelRc::new(VecModel::from(Vec::<crate::CompanyItem>::new())));
        d.set_production(ModelRc::new(VecModel::from(Vec::<crate::CompanyItem>::new())));
        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
        // بوستر معروف مفكوك في الذاكرة يُركَّب الآن؛ وإلا تصل
        // دفعته من الطلب أدناه فتعيد التركيب.
        let store = shared.lock().unwrap();
        apply_details_images(&ui, &store);
    }
    if let Some(url) = known_poster {
        request_images(
            dir.clone(),
            shared.clone(),
            weak.clone(),
            vec![ImageRequest::poster(url)],
            apply_details_images,
        );
    }
    std::thread::spawn(move || {
        let mut found = None;
        for addon in &addons {
            let url = addon.endpoint.meta_url(&type_, &id);
            if let Ok((body, _)) = core_net::get_cached(&dir, &url, 6 * 3600) {
                if let Ok(meta) = parse_meta_response(&body) {
                    found = Some(meta);
                    break;
                }
            }
        }
        let meta_found = found.is_some();
        let meta_title = found
            .as_ref()
            .map(|meta| meta.preview.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| title.clone());
        // خلفية/بوستر/شعار meta نفسها (قبل أي إثراء خدمة).
        if let Some(meta) = &found {
            let backdrop = meta.preview.background.clone().or_else(|| meta.preview.poster.clone());
            let poster = meta.preview.poster.clone();
            let logo = meta.preview.logo.clone();
            let episode_stills: Vec<(String, String)> = meta
                .videos
                .iter()
                .filter_map(|v| {
                    v.thumbnail
                        .clone()
                        .map(|url| (v.id.clone(), url))
                })
                .take(200)
                .collect();
            if backdrop.is_some()
                || poster.is_some()
                || logo.is_some()
                || !episode_stills.is_empty()
            {
                let mut enrich = DetailsEnrich {
                    work_id: id.clone(),
                    backdrop_url: backdrop,
                    poster_url: poster,
                    logo_url: logo,
                    episode_stills,
                    ..DetailsEnrich::default()
                };
                {
                    let mut store = shared.lock().unwrap();
                    store.remember_poster(&id, enrich.poster_url.as_ref());
                    store.remember_backdrop(&id, enrich.backdrop_url.as_ref());
                    // بوستر البطاقة المعروف يبقى إن غاب عن meta.
                    if enrich.poster_url.is_none() {
                        if let Some(previous) = &store.details_enrich {
                            if previous.work_id == id {
                                enrich.poster_url = previous.poster_url.clone();
                            }
                        }
                    }
                }
                let requests = details_image_requests(&enrich);
                {
                    let mut store = shared.lock().unwrap();
                    if store.current_work.as_ref().map(|c| c.1.as_str()) == Some(id.as_str()) {
                        store.details_enrich = Some(enrich);
                    }
                }
                request_images(
                    dir.clone(),
                    shared.clone(),
                    weak.clone(),
                    requests,
                    apply_details_images,
                );
            }
        }
        let weak_meta = weak.clone();
        let shared_meta = shared.clone();
        let id_meta = id.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak_meta.upgrade() {
                let d = ui.global::<DetailsState>();
                if d.get_work_id().as_str() != id_meta.as_str() {
                    return;
                }
                d.set_loading(false);
                match found {
                    Some(meta) => {
                        let p = &meta.preview;
                        d.set_title(p.name.clone().into());
                        if d.get_overview().is_empty() {
                            d.set_overview(p.description.clone().unwrap_or_default().into());
                        }
                        let mut meta_text = String::new();
                        if let Some(r) = p.imdb_rating {
                            meta_text.push_str(&format!("IMDb {r:.1}"));
                        }
                        if !p.genres.is_empty() {
                            if !meta_text.is_empty() { meta_text.push_str(" · "); }
                            meta_text.push_str(&p.genres.join(" · "));
                        }
                        if !meta_text.is_empty() {
                            d.set_meta_text(meta_text.into());
                        }
                        d.set_kicker_text(
                            p.release_info.clone().unwrap_or_default().into(),
                        );
                        let episodes: Vec<EpisodeItem> = meta
                            .videos
                            .iter()
                            .take(200)
                            .map(|v| EpisodeItem {
                                id: v.id.clone().into(),
                                title: if v.title.is_empty() {
                                    match (v.season, v.episode) {
                                        (Some(s), Some(e)) => format!("S{s} E{e}"),
                                        _ => v.id.clone(),
                                    }
                                } else {
                                    v.title.clone()
                                }
                                .into(),
                                overview: v.overview.clone().unwrap_or_default().into(),
                                meta_text: match (v.season, v.episode) {
                                    (Some(s), Some(e)) => format!("S{s} E{e}"),
                                    _ => String::new(),
                                }
                                .into(),
                                date_text: v.released.clone().unwrap_or_default().into(),
                                still: Default::default(),
                                watched: false,
                                dimmed: !v.available,
                                badge_text: "".into(),
                            })
                            .collect();
                        d.set_show_episodes(!episodes.is_empty());
                        d.set_episodes(ModelRc::new(VecModel::from(episodes)));
                        // طاقم TMDB بأدواره وصوره يسبق أسماء meta
                        // إن وصل الإثراء قبل meta (كاش سريع).
                        let has_enrich_cast = shared_meta
                            .lock()
                            .unwrap()
                            .details_enrich
                            .as_ref()
                            .is_some_and(|e| e.work_id == id_meta && !e.cast.is_empty());
                        if !has_enrich_cast {
                            let cast: Vec<CastItem> = meta
                                .cast
                                .iter()
                                .take(30)
                                .map(|name| CastItem {
                                    id: name.clone().into(),
                                    name: name.clone().into(),
                                    role: "".into(),
                                    avatar: Default::default(),
                                    has_avatar: false,
                                    initial: name.chars().next().unwrap_or('؟').to_string().into(),
                                })
                                .collect();
                            d.set_show_cast(!cast.is_empty());
                            d.set_cast(ModelRc::new(VecModel::from(cast)));
                        }
                        let mut extra = Vec::new();
                        if !meta.director.is_empty() {
                            extra.push(ExtraRow {
                                label: "الإخراج".into(),
                                value: meta.director.join("، ").into(),
                            });
                        }
                        if !meta.writer.is_empty() {
                            extra.push(ExtraRow {
                                label: "الكتابة".into(),
                                value: meta.writer.join("، ").into(),
                            });
                        }
                        if let Some(runtime) = &p.runtime {
                            extra.push(ExtraRow {
                                label: "المدة".into(),
                                value: runtime.clone().into(),
                            });
                        }
                        // إثراء سبق meta: لا نمسح أسطره، نضيف الناقص.
                        let model = d.get_extra_rows();
                        let mut rows: Vec<ExtraRow> = (0..model.row_count())
                            .filter_map(|i| model.row_data(i))
                            .collect();
                        for row in extra {
                            if !rows.iter().any(|r| r.label == row.label) {
                                rows.push(row);
                            }
                        }
                        d.set_show_extra(!rows.is_empty());
                        d.set_extra_rows(ModelRc::new(VecModel::from(rows)));
                    }
                    None => {
                        // بلا meta قد يملأ الإثراء الصفحة؛ لا خطأ
                        // إلا إن بقيت فارغة فعلاً بعد الإثراء،
                        // فيُترك النص فارغاً هنا ويُحسم لاحقاً.
                        d.set_state_text("".into());
                    }
                }
            }
        });
        let enriched = enrich_work(dir, shared, weak.clone(), type_, id.clone(), meta_title);
        if !enriched && !meta_found {
            // لا meta ولا إثراء: رسالة الخطأ كما كانت قبل الربط.
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    let d = ui.global::<DetailsState>();
                    if d.get_work_id().as_str() == id.as_str()
                        && d.get_overview().is_empty()
                    {
                        d.set_state_text(
                            "تعذّر تحميل بيانات العمل من الإضافات المفعّلة.".into(),
                        );
                    }
                }
            });
        }
    });
}

/// فتح المصادر لعمل/حلقة: جلب stream من كل إضافة مفعّلة تدعمه،
/// مجمّعة باسم الإضافة، والروابط المباشرة قابلة للتشغيل.
fn open_streams(
    dir: PathBuf,
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    type_: String,
    id: String,
    title: String,
) {
    let addons: Vec<InstalledAddon> = {
        let mut store = shared.lock().unwrap();
        store.stream_context = Some((type_.clone(), id.clone(), title.clone()));
        store.stream_urls.clear();
        store
            .enabled_addons()
            .into_iter()
            .filter(|a| a.manifest.has_resource(&Resource::Stream))
            .collect()
    };
    if let Some(ui) = weak.upgrade() {
        let s = ui.global::<StreamsState>();
        s.set_title(title.into());
        s.set_loading(true);
        s.set_state_text("".into());
        s.set_groups(ModelRc::new(VecModel::from(Vec::<SourceGroup>::new())));
        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Streams);
    }
    std::thread::spawn(move || {
        // متوازٍ وتدريجي: مجموعة كل إضافة تظهر فور وصولها؛ كان
        // التسلسل يجمع أزمنة كل الإضافات قبل أول مصدر.
        type Group = (String, String, Vec<(String, String, Vec<String>, bool)>);
        let mut arrived: Vec<(usize, Group)> = Vec::new();
        parallel_stream(
            addons,
            move |addon| {
                let url = addon.endpoint.stream_url(&type_, &id);
                let items = core_net::get_text(&url)
                    .ok()
                    .and_then(|body| parse_stream_response(&body).ok())
                    .unwrap_or_default();
                let mut urls: Vec<(String, String)> = Vec::new();
                let mut source_items: Vec<(String, String, Vec<String>, bool)> =
                    Vec::new();
                for (i, stream) in items.iter().enumerate() {
                    let item_id = format!("{}:{i}", addon.manifest.id);
                    if let Some(direct) = &stream.url {
                        urls.push((item_id.clone(), direct.clone()));
                    }
                    let text = stream
                        .title
                        .clone()
                        .or_else(|| stream.description.clone())
                        .or_else(|| stream.name.clone())
                        .unwrap_or_default();
                    source_items.push((
                        item_id,
                        stream.name.clone().unwrap_or_default(),
                        text.lines().take(4).map(str::to_owned).collect(),
                        stream.url.is_some(),
                    ));
                }
                let group = if source_items.is_empty() {
                    None
                } else {
                    Some((addon.manifest.id.clone(), addon.manifest.name.clone(), source_items))
                };
                (group, urls)
            },
            |index, (group, urls)| {
                {
                    let mut store = shared.lock().unwrap();
                    for (k, v) in urls {
                        store.stream_urls.insert(k, v);
                    }
                }
                let Some(group) = group else { return };
                arrived.push((index, group));
                arrived.sort_by_key(|(i, _)| *i);
                let groups: Vec<Group> =
                    arrived.iter().map(|(_, g)| g.clone()).collect();
                let weak2 = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak2.upgrade() {
                        let s = ui.global::<StreamsState>();
                        s.set_groups(ModelRc::new(VecModel::from(
                            groups
                                .into_iter()
                                .map(|(id, title, items)| SourceGroup {
                                    id: id.into(),
                                    title: title.into(),
                                    loading: false,
                                    state_text: "".into(),
                                    items: ModelRc::new(VecModel::from(
                                        items
                                            .into_iter()
                                            .map(|(id, badge, lines, ready)| {
                                                SourceItem {
                                                    id: id.into(),
                                                    badge_text: badge.into(),
                                                    resolution_text: "".into(),
                                                    lines: ModelRc::new(
                                                        VecModel::from(
                                                            lines
                                                                .into_iter()
                                                                .map(SharedString::from)
                                                                .collect::<Vec<_>>(),
                                                        ),
                                                    ),
                                                    ready,
                                                }
                                            })
                                            .collect::<Vec<_>>(),
                                    )),
                                })
                                .collect::<Vec<_>>(),
                        )));
                    }
                });
            },
        );
        let empty = arrived.is_empty();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let s = ui.global::<StreamsState>();
                s.set_loading(false);
                if empty {
                    s.set_state_text("لا توجد مصادر متاحة من الإضافات المفعّلة.".into());
                }
            }
        });
    });
}
fn library_path(dir: &PathBuf) -> PathBuf { dir.join("library.txt") }

fn save_library(dir: &PathBuf, store: &Store) {
    let text: String = store.library.iter()
        .map(|(t, id, title)| format!("{t}\t{id}\t{title}\n")).collect();
    enqueue_file(library_path(dir), text);
}

fn load_library(dir: &PathBuf) -> Vec<(String, String, String)> {
    std::fs::read_to_string(library_path(dir)).map(|text| {
        text.lines().filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            Some((parts.next()?.to_owned(), parts.next()?.to_owned(),
                  parts.next().unwrap_or_default().to_owned()))
        }).collect()
    }).unwrap_or_default()
}

/// روابط بوسترات عناصر المكتبة فقط، سطر `id\turl` لكل عنصر،
/// في مجلد التطبيق الخاص (لا تُسجَّل أبداً). library.txt نفسه
/// يبقى بصيغته (نوع/id/عنوان) حتى لا تنكسر مزامنة الحساب؛
/// عنصر بلا رابط معروف يبقى placeholder حتى يُشاهد في رئيسية/
/// بحث/تفاصيل فيُحفظ رابطه من هناك.
fn library_posters_path(dir: &PathBuf) -> PathBuf {
    dir.join("library-posters.txt")
}

fn save_library_posters(dir: &PathBuf, store: &Store) {
    let text: String = store
        .library
        .iter()
        .filter_map(|(_, id, _)| {
            store.poster_urls.get(id).map(|url| format!("{id}\t{url}\n"))
        })
        .collect();
    enqueue_file(library_posters_path(dir), text);
}

fn load_library_posters(dir: &PathBuf, store: &mut Store) {
    if let Ok(text) = std::fs::read_to_string(library_posters_path(dir)) {
        for line in text.lines() {
            if let Some((id, url)) = line.split_once('\t') {
                store.remember_poster(id, Some(&url.to_owned()));
            }
        }
    }
}

/// عنصر بوستر مكتبة: الصورة من كاش الذاكرة برابطه المعروف أو
/// فارغة (placeholder بحر في PosterCard) حتى تصل دفعتها.
fn library_poster_item(store: &Store, id: &str, title: &str) -> PosterItem {
    PosterItem {
        id: id.to_owned().into(),
        title: title.to_owned().into(),
        poster: store
            .poster_urls
            .get(id)
            .map(|url| store.image(&ImageRequest::poster(url.clone())))
            .unwrap_or_default(),
        rating_text: "".into(),
        year_text: "".into(),
        rank: 0,
    }
}

fn refresh_library_ui(ui: &MainWindow, store: &Store) {
    let state = ui.global::<LibraryState>();
    state.set_title("المكتبة".into());
    state.set_empty(store.library.is_empty());
    state.set_in_library_text(store.library.len().to_string().into());
    // العرض النشط فقط يُبنى: رفوف وشبكة معاً كانتا مضاعفة
    // لكل بطاقة وكل صورة في النموذجين.
    if state.get_grid_view() {
        let grid: Vec<PosterItem> = store.library.iter()
            .map(|(_, id, title)| library_poster_item(store, id, title))
            .collect();
        state.set_grid_items(ModelRc::new(VecModel::from(grid)));
        state.set_shelves(ModelRc::new(VecModel::from(Vec::<CatalogRow>::new())));
    } else {
        let mut shelves: Vec<CatalogRow> = Vec::new();
        for (type_, label) in [("series", "مسلسلات"), ("movie", "أفلام")] {
            let items: Vec<PosterItem> = store.library.iter()
                .filter(|(t, _, _)| t == type_)
                .map(|(_, id, title)| library_poster_item(store, id, title))
                .collect();
            if !items.is_empty() {
                shelves.push(CatalogRow {
                    id: type_.into(),
                    title: format!("{label} · {}", items.len()).into(),
                    show_view_all: false,
                    items: ModelRc::new(VecModel::from(items)),
                });
            }
        }
        state.set_shelves(ModelRc::new(VecModel::from(shelves)));
        state.set_grid_items(ModelRc::new(VecModel::from(Vec::<PosterItem>::new())));
    }
}

/// طلب بوسترات عناصر المكتبة ذات الروابط المعروفة بنظام الصور
/// نفسه (كاش قرص ثم شبكة، مجمّع 4 عمال)؛ كل دفعة تعيد بناء
/// نموذج المكتبة مرة. إعادة بناء فورية أيضاً لما هو مفكوك في
/// الذاكرة أصلاً (request_images لا يبني إن لم يبقَ طلب).
fn request_library_images(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let requests: Vec<ImageRequest> = {
        let store = shared.lock().unwrap();
        store
            .library
            .iter()
            .filter_map(|(_, id, _)| store.poster_urls.get(id).cloned())
            .map(ImageRequest::poster)
            .collect()
    };
    if requests.is_empty() {
        return;
    }
    let weak2 = weak.clone();
    let shared2 = shared.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            refresh_library_ui(&ui, &shared2.lock().unwrap());
        }
    });
    request_images(dir, shared, weak, requests, refresh_library_ui);
}

/// إعادة بناء صفوف نتائج البحث من بياناتها الخام وكاش الذاكرة؛
/// تُستدعى عند وصول النتائج ومرة لكل دفعة بوسترات تصل.
fn refresh_search_ui(ui: &MainWindow, store: &Store) {
    let s = ui.global::<SearchState>();
    s.set_loading(false);
    let rows: Vec<CatalogRow> = store
        .search_rows
        .iter()
        .map(|row| CatalogRow {
            id: row.id.clone().into(),
            title: row.title.clone().into(),
            show_view_all: false,
            items: ModelRc::new(VecModel::from(
                row.items
                    .iter()
                    .map(|item| PosterItem {
                        id: item.id.clone().into(),
                        title: item.title.clone().into(),
                        poster: item
                            .poster_url
                            .clone()
                            .map(|url| store.image(&ImageRequest::poster(url)))
                            .unwrap_or_default(),
                        rating_text: item.rating.clone().into(),
                        year_text: item.year.clone().into(),
                        rank: 0,
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    s.set_result_rows(ModelRc::new(VecModel::from(rows)));
}

/// بحث حي: كتالوجات الإضافات ذات extra بحث، صف لكل كتالوج.
/// النصوص تُعرض أولاً ثم تُطلب بوسترات النتائج بنظام الصور
/// نفسه (كاش قرص ثم شبكة، مجمّع 4 عمال).
fn run_search(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>, query: String) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.enabled_addons()
    };
    if let Some(ui) = weak.upgrade() {
        let s = ui.global::<SearchState>();
        s.set_loading(true);
        s.set_state_text("".into());
    }
    std::thread::spawn(move || {
        // AniList بالتوازي مع بحث الإضافات (GraphQL عام، كاش).
        let anilist_dir = dir.clone();
        let anilist_query = query.clone();
        let anilist_handle = std::thread::spawn(move || {
            crate::services_ui::anilist_search(&anilist_dir, &anilist_query)
        });
        let mut rows: Vec<HomeRowData> = Vec::new();
        let mut types: Vec<(String, String, String)> = Vec::new();
        for addon in &addons {
            for catalog in addon.manifest.catalogs.iter()
                .filter(|c| c.extra_named("search").is_some()).take(4) {
                let url = addon.endpoint.catalog_url(
                    &catalog.type_, &catalog.id,
                    &[("search".to_owned(), query.clone())]);
                let Ok(body) = core_net::get_text(&url) else { continue };
                let Ok(metas) = parse_catalog_response(&body) else { continue };
                if metas.is_empty() { continue; }
                let items: Vec<HomeItemData> =
                    metas.iter().take(24).map(|m| {
                        let type_ = if m.type_.is_empty() {
                            catalog.type_.clone()
                        } else {
                            m.type_.clone()
                        };
                        types.push((m.id.clone(), type_.clone(), m.name.clone()));
                        HomeItemData {
                            id: m.id.clone(),
                            type_,
                            title: m.name.clone(),
                            rating: m.imdb_rating
                                .map(|r| format!("{r:.1}"))
                                .unwrap_or_default(),
                            year: m.year.map(|y| y.to_string()).unwrap_or_default(),
                            poster_url: m.poster.clone(),
                            backdrop_url: m.background.clone()
                                .or_else(|| m.poster.clone()),
                        }
                    }).collect();
                rows.push(HomeRowData {
                    id: format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                    title: format!("{} - {}", addon.manifest.name, catalog.name),
                    items,
                });
            }
        }
        // صف AniList أنمي إن وُجدت نتائج؛ فشله لا يمس بقية البحث.
        if let Ok(anime) = anilist_handle.join() {
            if !anime.is_empty() {
                let items: Vec<HomeItemData> = anime
                    .iter()
                    .take(24)
                    .map(|item| {
                        let id = format!("anilist:{}", item.anilist_id);
                        let title = item.display_title().to_owned();
                        types.push((id.clone(), "anime".to_owned(), title.clone()));
                        HomeItemData {
                            id,
                            type_: "anime".to_owned(),
                            title,
                            rating: item.average_score
                                .filter(|score| *score > 0)
                                .map(|score| format!("{:.1}", score as f64 / 10.0))
                                .unwrap_or_default(),
                            year: item.year.map(|y| y.to_string()).unwrap_or_default(),
                            poster_url: item.cover_url.clone(),
                            backdrop_url: item.banner_url.clone()
                                .or_else(|| item.cover_url.clone()),
                        }
                    })
                    .collect();
                rows.push(HomeRowData {
                    id: "anilist-search".to_owned(),
                    title: "AniList — أنمي".to_owned(),
                    items,
                });
            }
        }
        let requests: Vec<ImageRequest> = rows
            .iter()
            .flat_map(|row| row.items.iter())
            .filter_map(|item| item.poster_url.clone())
            .map(ImageRequest::poster)
            .collect();
        let empty = rows.is_empty();
        {
            let mut store = shared.lock().unwrap();
            for (id, type_, title) in types {
                store.work_types.insert(id, (type_, title));
            }
            for row in &rows {
                for item in &row.items {
                    store.remember_poster(&item.id, item.poster_url.as_ref());
                    store.remember_backdrop(&item.id, item.backdrop_url.as_ref());
                }
            }
            store.search_rows = rows;
            // سجل البحث محلياً.
            let path = dir.join("recent-search.txt");
            let mut recent: Vec<String> = std::fs::read_to_string(&path)
                .map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default();
            recent.retain(|q| q != &query);
            recent.insert(0, query.clone());
            recent.truncate(10);
            let _ = std::fs::write(&path, recent.join("\n"));
        }
        save_library_posters(&dir, &shared.lock().unwrap());
        let weak2 = weak.clone();
        let shared2 = shared.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak2.upgrade() {
                if empty {
                    ui.global::<SearchState>()
                        .set_state_text("لا توجد نتائج من الإضافات المفعّلة.".into());
                }
                refresh_search_ui(&ui, &shared2.lock().unwrap());
            }
        });
        request_images(dir.clone(), shared.clone(), weak.clone(), requests, refresh_search_ui);
        // نتيجة بحث قد تكون عنصر مكتبة عُرف بوستره الآن.
        request_library_images(dir, shared, weak);
    });
}

/// رابط صالح للإدخال: http أو https فقط، بلا مسافات داخلية.
fn valid_http_url(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && url.len() > "https://".len()
}

/// فك ترميز مئوي لقيمة استعلام (بيانات Xtream)؛ `+` يبقى كما
/// هو لأن كلمات المرور قد تحمله حرفياً.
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

/// قاعدة الخادم (مخطط + مضيف + منفذ) من رابط كامل.
fn url_base(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split('/').next()?;
    if authority.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

/// رابط الجلب الفعلي من المدخل: M3U كما هو، وXtream بصيغة
/// player_api أو قاعدة مع بيانات اعتماد يُحوَّل إلى get.php
/// (m3u_plus) عبر core-livetv. لا يُسجَّل الرابط أبداً.
fn livetv_fetch_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.contains("get.php") {
        return url.to_owned();
    }
    if let (Some(username), Some(password), Some(base)) = (
        query_param(url, "username"),
        query_param(url, "password"),
        url_base(url),
    ) {
        if !username.is_empty() && !password.is_empty() {
            return core_livetv::XtreamCredentials::new(&base, &username, &password)
                .full_m3u_url("ts");
        }
    }
    url.to_owned()
}

/// بث مباشر: قائمة M3U/Xtream من رابط محفوظ آمناً
/// (secrets.rs ← AndroidKeyStore)؛ القنوات تُفتح بالمشغّل
/// نفسه. ملف livetv-url.txt القديم يُرحَّل إلى الحفظ الآمن
/// ثم يُحذف، وإن تعذّر الترحيل يُستخدم هذه المرة ويبقى.
/// الجلب بلا كاش قرص عمداً: جسم القائمة قد يحمل بيانات
/// اعتماد في روابط القنوات فلا يُكتب نصاً صريحاً.
fn load_livetv(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let weak_loading = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak_loading.upgrade() {
            ui.global::<LiveTvState>().set_loading(true);
        }
    });
    std::thread::spawn(move || {
        let legacy_path = dir.join("livetv-url.txt");
        // تهيئة المشغّل (ومعها JavaVM) غير متزامنة بعد حزمة
        // CA؛ الانتظار هنا على خيط خلفي لا على خيط الواجهة.
        let mut url = crate::secrets::get_blocking(
            crate::secrets::names::LIVETV_URL,
            std::time::Duration::from_secs(15),
        )
        .unwrap_or_default();
        if url.is_empty() {
            if let Ok(text) = std::fs::read_to_string(&legacy_path) {
                let legacy = text.trim().to_owned();
                if !legacy.is_empty() {
                    if crate::secrets::set(crate::secrets::names::LIVETV_URL, &legacy)
                        .is_ok()
                    {
                        let _ = std::fs::remove_file(&legacy_path);
                    }
                    url = legacy;
                }
            }
        } else {
            // نسخة صريحة قديمة بجانب محفوظة آمنة: تُحذف.
            let _ = std::fs::remove_file(&legacy_path);
        }
        let mut channels: Vec<(String, String, String)> = Vec::new();
        let mut urls: Vec<(String, String)> = Vec::new();
        let mut state_text = String::new();
        if url.is_empty() {
            state_text = "لا توجد قائمة بث محفوظة بعد.".into();
        } else {
            match core_net::get_text(&livetv_fetch_url(&url)) {
                Ok(body) => {
                    let playlist = core_livetv::parse_m3u(&body);
                    for (i, ch) in playlist.channels.iter().take(500).enumerate() {
                        let id = format!("ch{i}");
                        urls.push((id.clone(), ch.url.clone()));
                        channels.push((id, ch.name.clone(),
                            ch.group.clone().unwrap_or_default()));
                    }
                    if channels.is_empty() {
                        state_text = "القائمة فارغة أو غير صالحة.".into();
                    }
                }
                // لا تفاصيل خطأ الشبكة: قد تحمل الرابط باعتماده.
                Err(_) => state_text = "تعذّر تحميل قائمة البث.".into(),
            }
        }
        {
            let mut store = shared.lock().unwrap();
            store.channel_urls = urls.into_iter().collect();
        }
        let has_saved = !url.is_empty();
        let masked = if has_saved {
            crate::secrets::mask_value(&url)
        } else {
            String::new()
        };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let s = ui.global::<LiveTvState>();
                s.set_loading(false);
                s.set_has_playlist(!channels.is_empty());
                s.set_has_saved_url(has_saved);
                s.set_saved_url_masked(masked.into());
                s.set_state_text(state_text.into());
                let channels: Vec<ChannelItem> = channels.into_iter()
                    .map(|(id, name, category)| ChannelItem {
                        logo_text: name.chars().take(4).collect::<String>().into(),
                        id: id.into(), name: name.into(), category: category.into(),
                        logo: Default::default(), has_logo: false,
                        now_text: "".into(), now_time_text: "".into(),
                        next_text: "".into(), next_time_text: "".into(),
                        progress: 0.0, favorite: false,
                    }).collect();
                s.set_channels(ModelRc::new(VecModel::from(channels)));
            }
        });
    });
}

/// تحديث حالة الرابط المحفوظ في شاشة البث (تقنيع فقط).
fn refresh_livetv_saved_ui(ui: &MainWindow) {
    let masked = crate::secrets::masked(crate::secrets::names::LIVETV_URL);
    let state = ui.global::<LiveTvState>();
    state.set_has_saved_url(masked.is_some());
    state.set_saved_url_masked(masked.unwrap_or_default().into());
}

/// إفراغ قنوات البث من الواجهة والذاكرة بعد حذف الرابط.
fn clear_livetv_ui(ui: &MainWindow, shared: &Shared) {
    shared.lock().unwrap().channel_urls.clear();
    let state = ui.global::<LiveTvState>();
    state.set_channels(ModelRc::new(VecModel::from(Vec::<ChannelItem>::new())));
    state.set_has_playlist(false);
    state.set_has_saved_url(false);
    state.set_saved_url_masked("".into());
    state.set_url_input("".into());
}

/// ملء مدخل الإعدادات ومفاتيح موج من core-settings، والحفظ
/// المحلي في settings.json.
/// كاش إعدادات بالذاكرة: يُحمَّل مرة على خيط خلفي عند الربط
/// وتقرأه الواجهة بلا لمس قرص عند كل فتح صفحة/تبديل مفتاح.
/// الكتابة تحدّثه وتحفظ على خيط خلفي (انظر save_settings).
static SETTINGS_CACHE: Mutex<Option<core_settings::SettingsStore>> =
    Mutex::new(None);

fn settings_store(dir: &PathBuf) -> core_settings::SettingsStore {
    if let Some(store) = SETTINGS_CACHE.lock().unwrap().clone() {
        return store;
    }
    let store = core_settings::SettingsStore::load_from(&dir.join("settings.json"))
        .unwrap_or_default();
    *SETTINGS_CACHE.lock().unwrap() = Some(store.clone());
    store
}

/// حفظ إعدادات: تحديث كاش الذاكرة فوراً والكتابة على كاتب
/// القرص المرتب؛ تبديل مفتاح لا يفتح ملفاً على خيط الواجهة.
fn save_settings(dir: &PathBuf, store: core_settings::SettingsStore) {
    *SETTINGS_CACHE.lock().unwrap() = Some(store.clone());
    enqueue_file(dir.join("settings.json"), store.to_json());
}

fn refresh_settings_ui(ui: &MainWindow, dir: &PathBuf) {
    let store = settings_store(dir);
    let state = ui.global::<SettingsState>();
    let hub = |layer: core_settings::Layer, n: i32| -> Vec<HubEntryItem> {
        core_settings::hub_entries(layer).into_iter().map(|e| HubEntryItem {
            title: e.title.into(), subtitle: e.subtitle.into(),
            target: format!("{:?}", e.target).into(), layer: n,
            icon: e.icon.into(),
        }).collect()
    };
    state.set_hub_surface(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Surface, 0))));
    state.set_hub_depth(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Depth, 1))));
    state.set_hub_bottom(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Bottom, 2))));
    state.set_modes(ModelRc::new(VecModel::from(
        core_settings::MODES.iter().map(|m| ModeItem {
            id: m.id.into(), title: m.title.into(),
            subtitle: m.subtitle.into(), active: false,
        }).collect::<Vec<_>>())));
    state.set_poster_sizes(ModelRc::new(VecModel::from(
        core_settings::POSTER_SIZES.iter()
            .map(|s| SharedString::from(*s)).collect::<Vec<_>>())));
    state.set_tools(ModelRc::new(VecModel::from(
        core_settings::TOOLS.iter()
            .map(|s| SharedString::from(*s)).collect::<Vec<_>>())));
    state.set_switches(ModelRc::new(VecModel::from(
        core_settings::SWITCHES.iter().map(|def| {
            let on = store.effective_switch(def);
            SwitchItem {
                id: def.id.into(), name: def.name.into(),
                description: def.description.into(),
                on: on.unwrap_or(false), known: on.is_some(),
            }
        }).collect::<Vec<_>>())));
    refresh_nav_flags(ui, &store);
}

/// علَما الشريط من الإعدادات المحفوظة: «أيقونات متحركة»
/// (luxo-051، افتراضي المرجع مفعّل) و«إظهار البث المباشر
/// في التنقل» (livetv.show_in_nav، الشريط في المرجع بلا بث).
fn refresh_nav_flags(ui: &MainWindow, store: &core_settings::SettingsStore) {
    let nav = ui.global::<Phase1Nav>();
    if let Some(def) = core_settings::switch_by_id("luxo-051") {
        nav.set_animated_icons(store.effective_switch(def).unwrap_or(true));
    }
    nav.set_show_livetv(
        store.effective_bool("livetv.show_in_nav").unwrap_or(false),
    );
}


// ---------- صفحات الإعدادات وحوار الإدخال الآمن ----------

/// الصفحة الفرعية المفتوحة حالياً لتحديث صفوفها بعد حفظ.
static CURRENT_SETTINGS_PAGE: Mutex<Option<core_settings::PageId>> = Mutex::new(None);

fn page_id_from_name(name: &str) -> Option<core_settings::PageId> {
    use core_settings::PageId::*;
    Some(match name {
        "Appearance" => Appearance,
        "Homescreen" => Homescreen,
        "Meta" => Meta,
        "ContinueWatching" => ContinueWatching,
        "PosterStyle" => PosterStyle,
        "Streams" => Streams,
        "ContentDiscovery" => ContentDiscovery,
        "Addons" => Addons,
        "Plugins" => Plugins,
        "Playback" => Playback,
        "Integrations" => Integrations,
        "Debrid" => Debrid,
        "LiveTv" => LiveTv,
        "Tmdb" => Tmdb,
        "MdbList" => MdbList,
        "Omdb" => Omdb,
        "Tracking" => Tracking,
        "Switches" => Switches,
        "Fonts" => Fonts,
        "Splash" => Splash,
        "Notifications" => Notifications,
        "Downloads" => Downloads,
        "Account" => Account,
        "Advanced" => Advanced,
        "Updates" => Updates,
        "About" => About,
        "Taste" => Taste,
        _ => return None,
    })
}

/// أيقونة صف إعداد من معرّفه؛ "" إن لا أيقونة مناسبة
/// (المفاتيح بلا أيقونة كما المرجع).
fn setting_row_icon(id: &str) -> &'static str {
    let has = |keys: &[&str]| keys.iter().any(|k| id.contains(k));
    if has(&["font"]) { "pencil" }
    else if has(&["splash", "theme", "poster_colors", "dynamic_bg"]) { "palette" }
    else if has(&["notif", "alert"]) { "bell" }
    else if has(&["download"]) { "download" }
    else if has(&["account", "profile", "user"]) { "user" }
    else if has(&["update"]) { "refresh" }
    else if has(&["about", "license"]) { "info" }
    else if has(&["language", "locale"]) { "globe" }
    else if has(&["subtitle", "caption"]) { "subtitles" }
    else if has(&["audio", "sound", "volume"]) { "audio-lines" }
    else if has(&["lock", "biometric", "pin", "security"]) { "lock" }
    else if has(&["backup", "export", "import"]) { "copy" }
    else if has(&["addon", "plugin"]) { "puzzle" }
    else if has(&["livetv", "live_tv", "xtream", "m3u"]) { "tv" }
    else if has(&["trakt", "simkl", "sync", "tracking"]) { "sync" }
    else if has(&["search"]) { "search" }
    else if has(&["library", "list"]) { "book" }
    else if has(&["poster", "grid", "layout"]) { "grid" }
    else if has(&["stream", "source", "debrid", "torrent"]) { "clapper" }
    else if has(&["play", "player", "playback", "speed"]) { "play" }
    else if has(&["home", "hero", "catalog"]) { "home" }
    else if has(&["calendar", "tide", "schedule"]) { "chart" }
    else if has(&["api_key", "token", "key"]) { "link" }
    else { "" }
}

/// بناء صفوف صفحة إعدادات: أقسام (kind=0) ثم صفوفها. قيم
/// الإدخال النصي تُعرض مقنّعة من الحفظ الآمن أو «غير مضبوط»؛
/// القيمة نفسها لا تصل الواجهة.
fn build_setting_rows(
    dir: &PathBuf,
    def: &core_settings::PageDef,
) -> Vec<SettingRowItem> {
    use core_settings::{SettingKind, Value};
    let store = settings_store(dir);
    let mut rows: Vec<SettingRowItem> = Vec::new();
    let mut last_section = "";
    for row in def.rows {
        if row.section != last_section {
            last_section = row.section;
            rows.push(SettingRowItem {
                id: format!("section:{}", row.section).into(),
                title: row.section.into(),
                description: "".into(),
                kind: 0,
                value_text: "".into(),
                icon: "".into(),
                options: ModelRc::default(),
                option_index: -1,
                first_in_section: false,
                last_in_section: false,
                on: false,
                known: true,
                enabled: true,
            });
        }
        let (kind, value_text, on, known) = match row.kind {
            SettingKind::Toggle => {
                let effective = store.effective_bool(row.id);
                (1, String::new(), effective.unwrap_or(false), effective.is_some())
            }
            SettingKind::Choice => {
                let value = match store.effective(row.id) {
                    Some(Value::Text(text)) => text,
                    _ => row.example.unwrap_or_default().to_owned(),
                };
                (2, value, false, true)
            }
            SettingKind::Navigation => {
                (3, row.example.unwrap_or_default().to_owned(), false, true)
            }
            SettingKind::Action => {
                (4, row.example.unwrap_or_default().to_owned(), false, true)
            }
            SettingKind::TextInput => {
                // قبل جاهزية Keystore لا يُدّعى الغياب.
                let value = if !crate::secrets::available() {
                    "جارٍ التهيئة".to_owned()
                } else {
                    crate::secrets::masked(row.id)
                        .unwrap_or_else(|| "غير مضبوط".to_owned())
                };
                (5, value, false, true)
            }
            SettingKind::Info => {
                (6, row.example.unwrap_or_default().to_owned(), false, true)
            }
            SettingKind::Number => {
                let value = match store.effective(row.id) {
                    Some(Value::Int(number)) => number.to_string(),
                    _ => row.example.unwrap_or_default().to_owned(),
                };
                (7, value, false, true)
            }
        };
        let options: Vec<SharedString> =
            row.options.iter().map(|o| SharedString::from(*o)).collect();
        let option_index = row
            .options
            .iter()
            .position(|option| *option == value_text)
            .map(|index| index as i32)
            .unwrap_or(-1);
        rows.push(SettingRowItem {
            id: row.id.into(),
            title: row.title.into(),
            description: row.description.into(),
            kind,
            value_text: value_text.into(),
            icon: setting_row_icon(row.id).into(),
            options: ModelRc::new(VecModel::from(options)),
            option_index,
            first_in_section: false,
            last_in_section: false,
            on,
            known,
            enabled: true,
        });
    }
    // أول/آخر صف في كل قسم لزوايا بطاقة القسم وفواصلها.
    for index in 0..rows.len() {
        if rows[index].kind == 0 {
            continue;
        }
        rows[index].first_in_section =
            index == 0 || rows[index - 1].kind == 0;
        rows[index].last_in_section = index + 1 == rows.len()
            || rows[index + 1].kind == 0;
    }
    rows
}

/// فتح صفحة إعدادات فرعية فوق المدخل وملء صفوفها.
fn open_settings_page(ui: &MainWindow, dir: &PathBuf, page: core_settings::PageId) {
    let state = ui.global::<SettingsState>();
    state.set_error_text("".into());
    if page == core_settings::PageId::Switches {
        *CURRENT_SETTINGS_PAGE.lock().unwrap() = None;
        state.set_subpage_open(false);
        state.set_switches_open(true);
        state.set_addons_open(false);
        refresh_settings_ui(ui, dir);
        return;
    }
    if page == core_settings::PageId::Addons {
        // الصفحة الغنية نفسها داخل العمق/المحتوى كما في موج،
        // لا صفحة الصفوف العامة بحقل رابط وحيد.
        *CURRENT_SETTINGS_PAGE.lock().unwrap() = None;
        state.set_subpage_open(false);
        state.set_switches_open(false);
        state.set_addons_open(true);
        return;
    }
    let Some(def) = core_settings::page(page) else {
        // «ذوقي» بلا صفحة في الكتالوج بعد؛ يُصرَّح ولا يُخترع.
        *CURRENT_SETTINGS_PAGE.lock().unwrap() = None;
        state.set_page_title("ذوقي".into());
        state.set_rows(ModelRc::new(VecModel::from(Vec::<SettingRowItem>::new())));
        state.set_error_text("لم تُبنَ هذه الصفحة بعد.".into());
        state.set_switches_open(false);
        state.set_addons_open(false);
        state.set_subpage_open(true);
        return;
    };
    *CURRENT_SETTINGS_PAGE.lock().unwrap() = Some(page);
    state.set_page_title(def.title.into());
    state.set_rows(ModelRc::new(VecModel::from(build_setting_rows(dir, def))));
    state.set_switches_open(false);
    state.set_addons_open(false);
    state.set_subpage_open(true);
}

/// إعادة بناء صفوف الصفحة المفتوحة بعد حفظ/حذف/تبديل.
fn refresh_current_settings_page(ui: &MainWindow, dir: &PathBuf) {
    let current = *CURRENT_SETTINGS_PAGE.lock().unwrap();
    if let Some(page) = current {
        if let Some(def) = core_settings::page(page) {
            ui.global::<SettingsState>()
                .set_rows(ModelRc::new(VecModel::from(build_setting_rows(dir, def))));
        }
    }
}

/// هدف حوار الإدخال المفتوح؛ القيمة نفسها لا تُحفظ هنا.
/// العنوان والوصف محفوظان لإعادة فتح الحوار عند الحاجة.
#[derive(Clone)]
#[allow(dead_code)]
enum InputTarget {
    /// سر بالاسم (مفتاح خدمة أو رابط بث أو نص حساس).
    Secret {
        name: &'static str,
        title: String,
        description: String,
        placeholder: &'static str,
        can_test: bool,
    },
    /// رقم عادي في settings.json (ليس سراً).
    Number { row_id: &'static str, title: String },
}

static INPUT_TARGET: Mutex<Option<InputTarget>> = Mutex::new(None);

fn input_placeholder(name: &str) -> &'static str {
    match name {
        "livetv.url" => "https://…/get.php?username=…&password=…",
        "livetv.epg_urls" => "https://…/guide.xml",
        "gemini.api_key" => "الصق المفتاح هنا",
        "poster.custom_source" => "https://example.com/poster?id={id}",
        "addons.install_url" => "https://…/manifest.json",
        _ => "الصق القيمة هنا",
    }
}

/// فتح حوار إدخال لسر: تقنيع المحفوظ فقط وحقل فارغ لقيمة
/// جديدة؛ لا تُعاد القيمة المحفوظة إلى الواجهة أبداً.
fn open_secret_dialog(
    ui: &MainWindow,
    name: &'static str,
    title: String,
    description: String,
    can_test: bool,
) {
    *INPUT_TARGET.lock().unwrap() = Some(InputTarget::Secret {
        name,
        title: title.clone(),
        description: description.clone(),
        placeholder: input_placeholder(name),
        can_test,
    });
    let masked = crate::secrets::masked(name);
    let state = ui.global::<InputDialogState>();
    state.set_title(title.into());
    state.set_description(description.into());
    state.set_placeholder(input_placeholder(name).into());
    state.set_has_value(masked.is_some());
    state.set_masked_text(masked.unwrap_or_default().into());
    state.set_can_test(can_test);
    state.set_password(true);
    state.set_busy(false);
    state.set_status_text(
        if crate::secrets::available() {
            "".into()
        } else {
            "لم تُهيأ طبقة الحفظ الآمن بعد؛ يُعاد المحاولة بعد لحظات.".into()
        },
    );
    state.set_input_text("".into());
    state.set_open(true);
}

/// فتح حوار رابط البث المباشر (تغيير/اختبار/حذف).
fn open_livetv_dialog(ui: &MainWindow) {
    open_secret_dialog(
        ui,
        crate::secrets::names::LIVETV_URL,
        "رابط قائمة البث المباشر".to_owned(),
        "يُدخل رابط M3U أو رابط Xtream؛ قد يحمل اسم مستخدم وكلمة مرور فيُحفظ مشفّراً على هذا الجهاز فقط.".to_owned(),
        true,
    );
}

/// فتح حوار رقم عادي؛ القيمة الحالية تُعرض لأنها ليست سراً.
fn open_number_dialog(ui: &MainWindow, dir: &PathBuf, row: &core_settings::RowDef) {
    *INPUT_TARGET.lock().unwrap() = Some(InputTarget::Number {
        row_id: row.id,
        title: row.title.to_owned(),
    });
    let store = settings_store(dir);
    let current = match store.effective(row.id) {
        Some(core_settings::Value::Int(number)) => Some(number.to_string()),
        _ => None,
    };
    let state = ui.global::<InputDialogState>();
    state.set_title(row.title.into());
    state.set_description(row.description.into());
    state.set_placeholder(row.example.unwrap_or_default().into());
    state.set_has_value(current.is_some());
    state.set_masked_text(current.clone().unwrap_or_default().into());
    state.set_can_test(false);
    state.set_password(false);
    state.set_busy(false);
    state.set_status_text("".into());
    state.set_input_text(current.unwrap_or_default().into());
    state.set_open(true);
}

/// اختبار قيمة مدخلة أو محفوظة؛ يعيد نص حالة عربياً بلا أي
/// تفاصيل خطأ شبكة قد تحمل المفتاح أو الرابط باعتماده.
fn test_secret_value(name: &str, value: &str) -> String {
    match name {
        "gemini.api_key" => {
            // اختبار موج حرفياً: «أجب بكلمة واحدة: تمام» (§6).
            let config = core_services::gemini::GeminiConfig {
                enabled: true,
                ..core_services::gemini::GeminiConfig::default()
            };
            let key = core_services::Secret::new(value);
            let Some(spec) = core_services::gemini::generate(
                &config,
                &key,
                "أجب بكلمة واحدة: تمام",
            ) else {
                return "تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح."
                    .to_owned();
            };
            let headers: Vec<(&str, &str)> = spec
                .headers
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let body = spec.body.clone().unwrap_or_default();
            match core_net::post_json(&spec.url, &body, &headers) {
                Ok(text) => {
                    let parsed = core_addons::json::Json::parse(&text).ok();
                    let answer = parsed
                        .as_ref()
                        .and_then(core_services::gemini::parse_text)
                        .unwrap_or_default();
                    if answer.contains("تمام") {
                        "المفتاح يعمل ✓".to_owned()
                    } else {
                        "تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح."
                            .to_owned()
                    }
                }
                Err(_) => {
                    "تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح."
                        .to_owned()
                }
            }
        }
        "tmdb.api_key" => {
            let key = core_services::Secret::new(value);
            let spec = core_services::tmdb::trending(
                core_services::MediaKind::Series,
                &key,
                "ar",
            );
            match core_net::get_text(&spec.url) {
                Ok(_) => "يعمل المفتاح.".to_owned(),
                Err(_) => "تعذّر التحقق من المفتاح.".to_owned(),
            }
        }
        "mdblist.api_key" => {
            let key = core_services::Secret::new(value);
            // عمل معروف ثابت لاختبار التقييمات فقط.
            let spec = core_services::mdblist::ratings_by_imdb("tt0133093", &key);
            match core_net::send_text(false, &spec.url, None, &[], 8) {
                Ok(body) => {
                    let ok = core_addons::json::Json::parse(&body)
                        .map(|root| {
                            !core_services::mdblist::parse_ratings(&root)
                                .ratings
                                .is_empty()
                        })
                        .unwrap_or(false);
                    if ok {
                        "يعمل المفتاح.".to_owned()
                    } else {
                        "تعذّر التحقق من المفتاح.".to_owned()
                    }
                }
                Err(_) => "تعذّر التحقق من المفتاح.".to_owned(),
            }
        }
        "trakt.access_token" => {
            let Some(client) = crate::secrets::service_secret(
                crate::secrets::names::TRAKT_CLIENT_ID,
            ) else {
                return "يُحفظ معرّف عميل Trakt أولاً ثم يُختبر الرمز.".to_owned();
            };
            let token = core_services::Secret::new(value);
            let spec = core_services::trakt::sync_watchlist(
                core_services::MediaKind::Movie,
                &client,
                &token,
            );
            let headers: Vec<(&str, &str)> = spec
                .headers
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            match core_net::send_text(false, &spec.url, None, &headers, 8) {
                Ok(_) => "يعمل الرمز.".to_owned(),
                Err(_) => "تعذّر التحقق من الرمز.".to_owned(),
            }
        }
        "simkl.access_token" => {
            let Some(client) = crate::secrets::service_secret(
                crate::secrets::names::SIMKL_CLIENT_ID,
            ) else {
                return "يُحفظ معرّف عميل Simkl أولاً ثم يُختبر الرمز.".to_owned();
            };
            let token = core_services::Secret::new(value);
            let spec = core_services::simkl::sync_all_items(&client, &token);
            let headers: Vec<(&str, &str)> = spec
                .headers
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            match core_net::send_text(false, &spec.url, None, &headers, 8) {
                Ok(_) => "يعمل الرمز.".to_owned(),
                Err(_) => "تعذّر التحقق من الرمز.".to_owned(),
            }
        }
        "anilist.access_token" => {
            let token = core_services::Secret::new(value);
            let spec = core_services::anilist::media_with_token(1, Some(&token));
            let headers: Vec<(&str, &str)> = spec
                .headers
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let body = spec.body.clone().unwrap_or_default();
            match core_net::send_text(true, &spec.url, Some(&body), &headers, 8) {
                Ok(text) => {
                    let ok = core_addons::json::Json::parse(&text)
                        .map(|root| {
                            core_services::anilist::parse_media_root(&root).is_some()
                        })
                        .unwrap_or(false);
                    if ok {
                        "يعمل الرمز.".to_owned()
                    } else {
                        "تعذّر التحقق من الرمز.".to_owned()
                    }
                }
                Err(_) => "تعذّر التحقق من الرمز.".to_owned(),
            }
        }
        "livetv.url" => {
            if !valid_http_url(value) {
                return "يُدخل رابط يبدأ بـ http:// أو https://.".to_owned();
            }
            match core_net::get_text(&livetv_fetch_url(value)) {
                Ok(body) => {
                    let count = core_livetv::parse_m3u(&body).channels.len();
                    if count > 0 {
                        format!("وُجدت {count} قناة في القائمة.")
                    } else {
                        "لم توجد قنوات في القائمة.".to_owned()
                    }
                }
                Err(_) => "تعذّر تحميل قائمة البث.".to_owned(),
            }
        }
        _ => "لا اختبار متاحاً لهذه القيمة بعد.".to_owned(),
    }
}

/// تقدم محلي: سطور `type\tid\ttitle\tposition_s\tduration_s`.
static PROGRESS_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static PLAYING: Mutex<Option<(String, String, String)>> = Mutex::new(None);
/// id الحلقة/العمل كما فُتحت مصادره (tt…:موسم:حلقة) للـscrobble.
static PLAYING_EPISODE: Mutex<Option<String>> = Mutex::new(None);

fn progress_path(dir: &PathBuf) -> PathBuf { dir.join("progress.txt") }

type ProgressEntry = (String, String, String, f64, f64);

/// تقدم المشاهدة بالذاكرة: كان progress.txt يُقرأ ويُحلَّل
/// عند كل إعادة بناء متابعة (كل 40ms مع دفعات الصور).
/// يُقرأ مرة، وكل كتابة تحدّث الكاش والقرص معاً.
static PROGRESS_CACHE: Mutex<Option<Vec<ProgressEntry>>> = Mutex::new(None);

fn progress_entries(dir: &PathBuf) -> Vec<ProgressEntry> {
    if let Some(entries) = PROGRESS_CACHE.lock().unwrap().clone() {
        return entries;
    }
    let entries = load_progress(dir);
    *PROGRESS_CACHE.lock().unwrap() = Some(entries.clone());
    entries
}

fn write_progress(dir: &PathBuf, entries: &[ProgressEntry]) {
    *PROGRESS_CACHE.lock().unwrap() = Some(entries.to_vec());
    let text: String = entries
        .iter()
        .map(|(t, i, title, pos, dur)| format!("{t}\t{i}\t{title}\t{pos}\t{dur}\n"))
        .collect();
    enqueue_file(progress_path(dir), text);
}

fn load_progress(dir: &PathBuf) -> Vec<(String, String, String, f64, f64)> {
    std::fs::read_to_string(progress_path(dir)).map(|text| {
        text.lines().filter_map(|line| {
            let mut p = line.split('\t');
            Some((p.next()?.to_owned(), p.next()?.to_owned(),
                  p.next().unwrap_or_default().to_owned(),
                  p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        }).collect()
    }).unwrap_or_default()
}

fn refresh_continue_ui(ui: &MainWindow, dir: &PathBuf) {
    refresh_continue_ui_store(ui, dir, None)
}

/// سجل إثراء المتابعة الدائم: سطر لكل عنصر
/// `id\tالنوع\tالعنوان\tposter\tbackdrop\tlogo\tthumbnail`.
/// النوع محفوظ لإعادة طلب meta بعد إقلاع بلا تقدم حسابي.
fn continue_enrich_path(dir: &PathBuf) -> PathBuf {
    dir.join("continue-enrich.txt")
}

fn clean_url_field(url: &str) -> &str {
    if url.is_empty()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        ""
    } else {
        url
    }
}

fn serialize_continue_enrich(
    map: &HashMap<String, ContinueEnrich>,
    types: &HashMap<String, String>,
) -> String {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    let mut out = String::new();
    for key in keys {
        let e = &map[key];
        if e.title.is_empty()
            && e.poster.is_empty()
            && e.backdrop.is_empty()
            && e.logo.is_empty()
            && e.episode_thumbnail.is_empty()
        {
            continue;
        }
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            clean_field(key),
            clean_field(types.get(key).map(|t| t.as_str()).unwrap_or("")),
            clean_field(&e.title),
            clean_url_field(&e.poster),
            clean_url_field(&e.backdrop),
            clean_url_field(&e.logo),
            clean_url_field(&e.episode_thumbnail),
        ));
    }
    out
}

fn parse_continue_enrich(
    text: &str,
) -> (HashMap<String, ContinueEnrich>, HashMap<String, String>) {
    let mut map = HashMap::new();
    let mut types = HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 || f[0].is_empty() {
            continue;
        }
        if !f[1].is_empty() {
            types.insert(f[0].to_owned(), f[1].to_owned());
        }
        map.insert(
            f[0].to_owned(),
            ContinueEnrich {
                title: f[2].to_owned(),
                poster: clean_url_field(f[3]).to_owned(),
                backdrop: clean_url_field(f[4]).to_owned(),
                logo: clean_url_field(f[5]).to_owned(),
                episode_thumbnail: clean_url_field(f[6]).to_owned(),
            },
        );
    }
    (map, types)
}

/// تحميل سجل الإثراء وترحيل ملف الروابط الجانبي القديم
/// (`continue-posters.txt`) إليه مرة واحدة، وملء خرائط
/// البوستر/الخلفية منه حتى تعمل بقية المسارات كما كانت.
fn load_continue_enrich(dir: &PathBuf, store: &mut Store) {
    if let Ok(text) = std::fs::read_to_string(continue_enrich_path(dir)) {
        let (map, _types) = parse_continue_enrich(&text);
        store.continue_enrich = map;
    }
    if let Ok(text) = std::fs::read_to_string(dir.join("continue-posters.txt")) {
        for line in text.lines() {
            let mut parts = line.split('\t');
            if let (Some(id), Some(poster), Some(backdrop)) =
                (parts.next(), parts.next(), parts.next())
            {
                let entry = store.continue_enrich.entry(id.to_owned()).or_default();
                if entry.poster.is_empty() {
                    entry.poster = clean_url_field(poster).to_owned();
                }
                if entry.backdrop.is_empty() {
                    entry.backdrop = clean_url_field(backdrop).to_owned();
                }
            }
        }
    }
    let entries: Vec<(String, ContinueEnrich)> = store
        .continue_enrich
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (id, entry) in entries {
        let base = base_work_id(&id).to_owned();
        if !entry.poster.is_empty() {
            store.remember_poster(&base, Some(&entry.poster));
        }
        if !entry.backdrop.is_empty() {
            store.remember_backdrop(&base, Some(&entry.backdrop));
        }
        if !entry.title.is_empty() {
            store
                .work_types
                .entry(base)
                .or_insert_with(|| (String::new(), entry.title.clone()));
        }
    }
}

/// حفظ سجل الإثراء كاملاً: يدمج ما عُرف من صفوف اليوم
/// (poster/backdrop/title) في سجلات عناصر التقدم الحالية
/// ولا يسقط سجلاً قديماً لم يظهر اليوم — إعادة الكتابة
/// السابقة كانت تحذف مجهول الرابط نهائياً.
fn save_continue_enrich(dir: &PathBuf, store: &mut Store) {
    let mut types: HashMap<String, String> = HashMap::new();
    for (type_, id, title, _, _) in progress_entries(dir) {
        types.insert(id.clone(), type_);
        let base = base_work_id(&id).to_owned();
        let poster = store.poster_urls.get(&base).cloned().unwrap_or_default();
        let backdrop = store.backdrop_urls.get(&base).cloned().unwrap_or_default();
        let known_title = store
            .work_types
            .get(&base)
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        let entry = store.continue_enrich.entry(id).or_default();
        if entry.poster.is_empty() {
            entry.poster = poster;
        }
        if entry.backdrop.is_empty() {
            entry.backdrop = backdrop;
        }
        if entry.title.is_empty() {
            entry.title = if title.is_empty() { known_title } else { title };
        }
    }
    // سجلات قديمة بلا تقدم حالي: تُملأ من الخرائط إن عُرفت.
    let keys: Vec<String> = store.continue_enrich.keys().cloned().collect();
    for key in keys {
        let base = base_work_id(&key).to_owned();
        let poster = store.poster_urls.get(&base).cloned().unwrap_or_default();
        let backdrop = store.backdrop_urls.get(&base).cloned().unwrap_or_default();
        if let Some(entry) = store.continue_enrich.get_mut(&key) {
            if entry.poster.is_empty() {
                entry.poster = poster;
            }
            if entry.backdrop.is_empty() {
                entry.backdrop = backdrop;
            }
        }
    }
    let text = serialize_continue_enrich(&store.continue_enrich, &types);
    enqueue_file(continue_enrich_path(dir), text);
}

/// إعادة بناء الرئيسية والمتابعة معاً عند وصول دفعات الصور؛
/// كانت الدفعات تعيد الرئيسية فقط فتبقى بطاقات المتابعة فارغة.
fn refresh_home_and_continue(ui: &MainWindow, store: &Store) {
    refresh_home_ui(ui, store);
    if let Some(dir) = PROGRESS_DIR.lock().unwrap().clone() {
        refresh_continue_ui_store(ui, &dir, Some(store));
    }
}

/// id العمل الأساسي: تقدم Trakt/Simkl يلصق `:موسم:حلقة` بالid
/// فلا يطابق خرائط الصور المفهرسة بالعمل وحده.
fn base_work_id(id: &str) -> &str {
    let mut parts = id.rsplitn(3, ':');
    let (Some(e), Some(s), Some(base)) = (parts.next(), parts.next(), parts.next()) else {
        return id;
    };
    if !base.is_empty()
        && s.chars().all(|c| c.is_ascii_digit())
        && e.chars().all(|c| c.is_ascii_digit())
    {
        base
    } else {
        id
    }
}

fn episode_text_of(id: &str) -> String {
    let mut parts = id.rsplitn(3, ':');
    let (Some(e), Some(s), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    if s.chars().all(|c| c.is_ascii_digit()) && e.chars().all(|c| c.is_ascii_digit()) {
        format!("S{s} E{e}")
    } else {
        String::new()
    }
}

/// هل تخدم إضافة Meta هذا العمل؟ ترشيح بالنوع وبادئة id من
/// تعريف المورد نفسه، وإلا من المانيفست؛ الفراغ يعني الكل
/// كما في بروتوكول Stremio. بلا ترشيح كانت كل إضافة تُسأل
/// عن كل عمل فترد أخطاء/فراغات تُقبل وتُنهي البحث.
fn meta_addon_matches(manifest: &Manifest, type_: &str, id: &str) -> bool {
    let Some(def) = manifest
        .resources
        .iter()
        .find(|r| r.resource == Resource::Meta)
    else {
        return false;
    };
    let types = if def.types.is_empty() { &manifest.types } else { &def.types };
    let prefixes = if def.id_prefixes.is_empty() {
        &manifest.id_prefixes
    } else {
        &def.id_prefixes
    };
    (types.is_empty() || types.iter().any(|t| t == type_))
        && (prefixes.is_empty() || prefixes.iter().any(|p| id.starts_with(p.as_str())))
}

/// صورة الحلقة من videos: مطابقة id الكامل، وإلا الموسم/الحلقة
/// المستخرجان من id التقدم `base:موسم:حلقة`.
fn episode_thumbnail_of(
    meta: &core_addons::MetaDetail,
    full_id: &str,
) -> Option<String> {
    if let Some(video) = meta.videos.iter().find(|v| v.id == full_id) {
        if video.thumbnail.is_some() {
            return video.thumbnail.clone();
        }
    }
    let mut parts = full_id.rsplitn(3, ':');
    let (Some(e), Some(s), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    let (Ok(season), Ok(episode)) = (s.parse::<i32>(), e.parse::<i32>()) else {
        return None;
    };
    meta.videos
        .iter()
        .find(|v| v.season == Some(season) && v.episode == Some(episode))
        .and_then(|v| v.thumbnail.clone())
}

/// meta يستحق القبول لإثراء البطاقة فقط إن حمل صورة بطاقة
/// (خلفية/صورة حلقة) أو بوستراً؛ أول رد بلا صورة كان يُقبل
/// ويوقف البحث عند إضافة لا تملك الصورة.
fn meta_has_image(meta: &core_addons::MetaDetail, full_id: &str) -> bool {
    meta.preview.background.is_some()
        || meta.preview.poster.is_some()
        || episode_thumbnail_of(meta, full_id).is_some()
}

/// استكمال meta لأعمال متابعة ناقصة الإثراء: يُطلب من كل
/// إضافة Meta مؤهلة بالنوع/البادئة بالتوازي، ويُقبل أول رد
/// بصورة بترتيب الإضافات، ويُحفظ في سجل الإثراء الدائم.
/// لا تعليم «مجرَّب» قبل وجود إضافة مؤهلة، ووصول مانيفستات
/// جديدة يعيد الطلب (عدد المؤهلات تغيّر).
fn backfill_continue_meta(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    // (النوع، id الكامل، الأساسي، روابط meta المؤهلة بترتيبها)
    let jobs: Vec<(String, String, String, Vec<String>)> = {
        let mut store = shared.lock().unwrap();
        let addons = store.enabled_addons();
        let mut out = Vec::new();
        for (type_, id, title, pos, dur) in progress_entries(&dir)
            .into_iter()
            .filter(|(_, _, _, pos, dur)| *dur > 0.0 && *pos > 10.0 && *pos < dur * 0.95)
            .take(20)
        {
            let base = base_work_id(&id).to_owned();
            let entry = store
                .continue_enrich
                .get(&id)
                .or_else(|| store.continue_enrich.get(&base));
            let has_card = entry.map(|e| e.has_card_image()).unwrap_or(false)
                || store.backdrop_urls.contains_key(&base);
            let has_title = !title.is_empty()
                || entry.map(|e| !e.title.is_empty()).unwrap_or(false)
                || store
                    .work_types
                    .get(&base)
                    .map(|(_, t)| !t.is_empty())
                    .unwrap_or(false);
            if has_card && has_title {
                continue;
            }
            let urls: Vec<String> = addons
                .iter()
                .filter(|a| meta_addon_matches(&a.manifest, &type_, &base))
                .map(|a| a.endpoint.meta_url(&type_, &base))
                .collect();
            if urls.is_empty() {
                // لا إضافة مؤهلة بعد: لا تعليم، فالمانيفستات
                // القادمة ستعيد الاستدعاء.
                continue;
            }
            if store.continue_meta_tried.get(&base) == Some(&urls.len()) {
                continue;
            }
            store.continue_meta_tried.insert(base.clone(), urls.len());
            out.push((type_, id, base, urls));
        }
        out
    };
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        // كل (عمل، إضافة) مهمة مستقلة بالتوازي المحدود بدل
        // تجربة الإضافات تسلسلياً لكل عمل.
        let flat: Vec<(usize, usize, String)> = jobs
            .iter()
            .enumerate()
            .flat_map(|(item, (_, _, _, urls))| {
                urls.iter()
                    .enumerate()
                    .map(move |(addon, url)| (item, addon, url.clone()))
            })
            .collect();
        let dir2 = dir.clone();
        let (dir_swr, shared_swr, weak_swr) =
            (dir.clone(), shared.clone(), weak.clone());
        let results = parallel_map(flat, move |(item, addon, url)| {
            let (dir_c, shared_c, weak_c) =
                (dir_swr.clone(), shared_swr.clone(), weak_swr.clone());
            let on_refresh: core_net::RefreshCallback =
                std::sync::Arc::new(move || {
                    request_continue_images(
                        dir_c.clone(),
                        shared_c.clone(),
                        weak_c.clone(),
                    );
                });
            let meta = core_net::get_cached_notify(&dir2, &url, 6 * 3600, Some(on_refresh))
                .ok()
                .and_then(|(body, _)| parse_meta_response(&body).ok());
            (item, addon, meta)
        });
        let mut found_images = 0usize;
        {
            let mut store = shared.lock().unwrap();
            for (item, (type_, id, base, _)) in jobs.iter().enumerate() {
                let mut candidates: Vec<(usize, &core_addons::MetaDetail)> = results
                    .iter()
                    .filter(|(i, _, _)| *i == item)
                    .filter_map(|(_, addon, meta)| meta.as_ref().map(|m| (*addon, m)))
                    .collect();
                candidates.sort_by_key(|(addon, _)| *addon);
                // أول رد بصورة بترتيب الإضافات؛ وإلا أول رد
                // بعنوان حتى لا تبقى البطاقة بلا اسم.
                let chosen = candidates
                    .iter()
                    .find(|(_, meta)| meta_has_image(meta, id))
                    .or_else(|| {
                        candidates
                            .iter()
                            .find(|(_, meta)| !meta.preview.name.is_empty())
                    })
                    .map(|(_, meta)| *meta);
                let Some(meta) = chosen else { continue };
                if meta_has_image(meta, id) {
                    found_images += 1;
                }
                let thumbnail = episode_thumbnail_of(meta, id);
                {
                    let entry = store.continue_enrich.entry(id.clone()).or_default();
                    if entry.title.is_empty() {
                        entry.title = meta.preview.name.clone();
                    }
                    if let Some(poster) = &meta.preview.poster {
                        entry.poster = clean_url_field(poster).to_owned();
                    }
                    if let Some(backdrop) =
                        meta.preview.background.as_ref().or(meta.preview.poster.as_ref())
                    {
                        entry.backdrop = clean_url_field(backdrop).to_owned();
                    }
                    if let Some(logo) = &meta.preview.logo {
                        entry.logo = clean_url_field(logo).to_owned();
                    }
                    if let Some(thumb) = &thumbnail {
                        entry.episode_thumbnail = clean_url_field(thumb).to_owned();
                    }
                }
                store.remember_poster(base, meta.preview.poster.as_ref());
                store.remember_backdrop(
                    base,
                    meta.preview.background.as_ref().or(meta.preview.poster.as_ref()),
                );
                if !meta.preview.name.is_empty() {
                    store.work_types.insert(
                        base.clone(),
                        (type_.clone(), meta.preview.name.clone()),
                    );
                }
            }
            save_continue_enrich(&dir, &mut store);
        }
        crate::perf::note(&format!(
            "استكمال meta للمتابعة: {} عمل، {} بصورة",
            jobs.len(),
            found_images
        ));
        request_continue_images(dir, shared, weak);
    });
}

/// طلب صور بطاقات المتابعة من سجل الإثراء وخرائط الروابط،
/// بمقاس البطاقة، مع سطر حالة في perf.txt عند تغيّر الأعداد.
fn request_continue_images(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let (requests, total, with_url) = {
        let store = shared.lock().unwrap();
        let mut out = Vec::new();
        let mut total = 0usize;
        let mut with_url = 0usize;
        for (_, id, _, _pos, _dur) in progress_entries(&dir)
            .into_iter()
            .filter(|(_, _, _, pos, dur)| *dur > 0.0 && *pos > 10.0 && *pos < dur * 0.95)
            .take(20)
        {
            total += 1;
            let base = base_work_id(&id);
            let entry = store
                .continue_enrich
                .get(&id)
                .or_else(|| store.continue_enrich.get(base));
            let thumb = entry.map(|e| e.episode_thumbnail.clone()).unwrap_or_default();
            let backdrop = entry
                .map(|e| e.backdrop.clone())
                .filter(|u| !u.is_empty())
                .or_else(|| store.backdrop_urls.get(base).cloned())
                .unwrap_or_default();
            let poster = entry
                .map(|e| e.poster.clone())
                .filter(|u| !u.is_empty())
                .or_else(|| store.poster_urls.get(base).cloned())
                .unwrap_or_default();
            if !thumb.is_empty() || !backdrop.is_empty() || !poster.is_empty() {
                with_url += 1;
            }
            if !thumb.is_empty() {
                out.push(ImageRequest::continue_card(thumb));
            }
            if !backdrop.is_empty() {
                out.push(ImageRequest::continue_card(backdrop));
            }
            if !poster.is_empty() {
                out.push(ImageRequest::poster(poster));
            }
        }
        (out, total, with_url)
    };
    // سطر الحالة مرة عند كل تغيّر فقط حتى لا يتكرر مع كل دفعة.
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);
        let packed = total * 1000 + with_url;
        if LAST.swap(packed, Ordering::Relaxed) != packed {
            crate::perf::note(&format!(
                "بطاقات متابعة: {total}، برابط صورة {with_url}، بلا رابط {}",
                total - with_url
            ));
        }
    }
    if !requests.is_empty() {
        request_images(
            dir.clone(),
            shared.clone(),
            weak.clone(),
            requests,
            refresh_home_and_continue,
        );
    }
    backfill_continue_meta(dir, shared, weak);
}

/// بطاقات المتابعة: صورة الحلقة أولاً ثم الخلفية ثم البوستر،
/// والعنوان من التقدم أو سجل الإثراء أو أسماء الكتالوجات.
fn refresh_continue_ui_store(ui: &MainWindow, dir: &PathBuf, store: Option<&Store>) {
    let rebuild_started = std::time::Instant::now();
    let mut any_imaged = false;
    let items: Vec<ContinueItem> = progress_entries(dir).into_iter()
        .filter(|(_, _, _, pos, dur)| *dur > 0.0 && *pos > 10.0 && *pos < dur * 0.95)
        .take(20)
        .map(|(_, id, title, pos, dur)| {
            let base = base_work_id(&id).to_owned();
            let entry = store.and_then(|st| {
                st.continue_enrich
                    .get(&id)
                    .or_else(|| st.continue_enrich.get(&base))
            });
            let title = if !title.is_empty() {
                title
            } else if let Some(entry) = entry.filter(|e| !e.title.is_empty()) {
                entry.title.clone()
            } else {
                store.and_then(|st| st.work_types.get(&base)).map(|(_, t)| t.clone()).unwrap_or_default()
            };
            let backdrop = match store {
                Some(st) => {
                    let thumb = entry
                        .map(|e| e.episode_thumbnail.clone())
                        .filter(|u| !u.is_empty())
                        .map(|url| st.image(&ImageRequest::continue_card(url)));
                    let bg = entry
                        .map(|e| e.backdrop.clone())
                        .filter(|u| !u.is_empty())
                        .or_else(|| st.backdrop_urls.get(&base).cloned())
                        .map(|url| st.image(&ImageRequest::continue_card(url)));
                    let poster = entry
                        .map(|e| e.poster.clone())
                        .filter(|u| !u.is_empty())
                        .or_else(|| st.poster_urls.get(&base).cloned())
                        .map(|url| st.image(&ImageRequest::poster(url)));
                    [thumb, bg, poster]
                        .into_iter()
                        .flatten()
                        .find(|img| img.size().width > 0)
                        .unwrap_or_default()
                }
                None => Default::default(),
            };
            if backdrop.size().width > 0 {
                any_imaged = true;
            }
            ContinueItem {
                episode_text: episode_text_of(&id).into(),
                id: id.into(), title: title.into(),
                badge_text: format!("متبقي {} د", ((dur - pos) / 60.0).ceil() as i64).into(),
                progress: (pos / dur) as f32, backdrop,
            }
        }).collect();
    // بمواضعها إن ثبتت البنية: دفعة صور لا تهدم البطاقات.
    let model = ui.global::<HomeState>().get_continue_items();
    let same = model.row_count() == items.len()
        && items.iter().enumerate().all(|(i, item)| {
            model
                .row_data(i)
                .map(|old| old.id == item.id)
                .unwrap_or(false)
        });
    if same {
        for (i, item) in items.into_iter().enumerate() {
            let old = model.row_data(i).unwrap();
            if old.title != item.title
                || old.badge_text != item.badge_text
                || old.episode_text != item.episode_text
                || (old.progress - item.progress).abs() > f32::EPSILON
                || old.backdrop.size() != item.backdrop.size()
            {
                model.set_row_data(i, item);
            }
        }
    } else {
        ui.global::<HomeState>()
            .set_continue_items(ModelRc::new(VecModel::from(items)));
    }
    if any_imaged {
        crate::perf::first("أول بطاقة متابعة مصوّرة");
    }
    crate::perf::rebuild("متابعة المشاهدة", rebuild_started);
}

/// العمل قيد التشغيل (النوع، id، العنوان) لبناء p_media في
/// المشاهدة الجماعية؛ None قبل اختيار مصدر.
pub fn playing_work() -> Option<(String, String, String)> {
    PLAYING.lock().unwrap().clone()
}

/// scrobble إيقاف مؤقت/استئناف من زر المشغّل؛ صامت بلا مفاتيح.
pub fn scrobble_pause_resume(was_paused: bool, position: f64, duration: f64) {
    let Some((type_, id, _)) = PLAYING.lock().unwrap().clone() else {
        return;
    };
    let episode = PLAYING_EPISODE.lock().unwrap().clone();
    let progress = if duration > 0.0 {
        position / duration * 100.0
    } else {
        0.0
    };
    crate::services_ui::scrobble_async(
        if was_paused {
            crate::services_ui::ScrobbleAction::Start
        } else {
            crate::services_ui::ScrobbleAction::Pause
        },
        &type_,
        &id,
        episode.as_deref(),
        progress,
    );
}

/// scrobble إيقاف عند زر الإيقاف أو انتهاء طبيعي (نسبة صريحة).
pub fn scrobble_stop(progress_percent: f64) {
    let Some((type_, id, _)) = PLAYING.lock().unwrap().clone() else {
        return;
    };
    let episode = PLAYING_EPISODE.lock().unwrap().clone();
    crate::services_ui::scrobble_async(
        crate::services_ui::ScrobbleAction::Stop,
        &type_,
        &id,
        episode.as_deref(),
        progress_percent,
    );
}

/// يُستدعى عند إغلاق المشغّل: حفظ التقدم محلياً ودفعه مزامنةً.
pub fn save_progress() {
    let (Some(dir), Some((type_, id, title))) = (
        PROGRESS_DIR.lock().unwrap().clone(),
        PLAYING.lock().unwrap().clone(),
    ) else { return };
    let Some(state) = crate::jni_player::last_state() else { return };
    if state.duration > 0.0 {
        // إغلاق المشغّل = scrobble stop إلى Trakt/Simkl إن
        // وُجدت مفاتيح؛ فشله صامت ولا يؤخر الإغلاق.
        scrobble_stop(state.position / state.duration * 100.0);
    }
    if state.duration <= 0.0 || state.position < 10.0 {
        return;
    }
    let mut entries = progress_entries(&dir);
    entries.retain(|(_, i, _, _, _)| i != &id);
    entries.insert(0, (type_.clone(), id.clone(), title, state.position, state.duration));
    entries.truncate(50);
    write_progress(&dir, &entries);
    std::thread::spawn(move || {
        crate::auth_ui::push_progress(
            &type_, &id,
            (state.position * 1000.0) as i64,
            (state.duration * 1000.0) as i64,
        );
    });
}


pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    let shared: Shared = Arc::new(Mutex::new(Store::default()));

    // تنقّل الشريط الجانبي والدخول كضيف.
    let weak = ui.as_weak();
    ui.global::<Phase1Nav>().on_nav_selected(move |id| {
        if let Some(ui) = weak.upgrade() {
            let nav = ui.global::<Phase1Nav>();
            nav.set_nav_id(id.clone());
            nav.set_screen(match id.as_str() {
                "library" | "lists" => Phase1Screen::Library,
                "search" => Phase1Screen::Search,
                "livetv" => Phase1Screen::Livetv,
                "settings" => Phase1Screen::Settings,
                "party" => Phase1Screen::Party,
                _ => Phase1Screen::Home,
            });
        }
    });
    let weak = ui.as_weak();
    ui.global::<AuthState>().on_continue_guest(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
        }
    });


    // فتح عمل من الرئيسية والمصادر والتشغيل الفعلي.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        let open = move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        };
        let open2 = open.clone();
        let open3 = open.clone();
        ui.global::<HomeState>().on_poster_opened(open);
        ui.global::<HomeState>().on_hero_opened(open2);
        // نقر بطاقة المتابعة كان ميتاً: لا معالج Rust أصلاً.
        ui.global::<HomeState>().on_continue_opened(move |id: SharedString| {
            open3(base_work_id(id.as_str()).to_owned().into());
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_poster_opened(move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_back(move || {
            if let Some(ui) = weak2.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_play(move || {
            let current = shared2.lock().unwrap().current_work.clone();
            if let Some((type_, id, title)) = current {
                open_streams(dir2.clone(), shared2.clone(), weak2.clone(), type_, id, title);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_episode_opened(move |episode_id: SharedString| {
            let current = shared2.lock().unwrap().current_work.clone();
            if let Some((_, _, title)) = current {
                open_streams(
                    dir2.clone(),
                    shared2.clone(),
                    weak2.clone(),
                    "series".into(),
                    episode_id.to_string(),
                    title,
                );
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<StreamsState>().on_refresh(move || {
            let context = shared2.lock().unwrap().stream_context.clone();
            if let Some((type_, id, title)) = context {
                open_streams(dir2.clone(), shared2.clone(), weak2.clone(), type_, id, title);
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<StreamsState>().on_back(move || {
            if let Some(ui) = weak2.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let weak2 = ui.as_weak();
        ui.global::<StreamsState>().on_source_opened(move |id: SharedString| {
            let url = shared2.lock().unwrap().stream_urls.get(id.as_str()).cloned();
            if let Some(url) = url {
                let (current, context) = {
                    let store = shared2.lock().unwrap();
                    (store.current_work.clone(), store.stream_context.clone())
                };
                *PLAYING.lock().unwrap() = current.clone();
                *PLAYING_EPISODE.lock().unwrap() =
                    context.as_ref().map(|c| c.1.clone());
                // بدء التشغيل = scrobble start (بالتقدم المحفوظ
                // إن وُجد) إلى Trakt/Simkl؛ صامت بلا مفاتيح.
                if let Some((type_, work_id, _)) = &current {
                    let episode_id = context.as_ref().map(|c| c.1.as_str());
                    let progress = PROGRESS_DIR
                        .lock()
                        .unwrap()
                        .clone()
                        .and_then(|dir| {
                            progress_entries(&dir).into_iter().find(|(_, i, _, _, _)| {
                                Some(i.as_str()) == episode_id || i == work_id
                            })
                        })
                        .map(|(_, _, _, pos, dur)| {
                            if dur > 0.0 { pos / dur * 100.0 } else { 0.0 }
                        })
                        .unwrap_or(0.0);
                    crate::services_ui::scrobble_async(
                        crate::services_ui::ScrobbleAction::Start,
                        type_,
                        work_id,
                        episode_id,
                        progress,
                    );
                }
                crate::jni_player::set_video_visible(true);
                crate::jni_player::play_source(
                    &url,
                    0.0,
                    feat_player::EngineSetting::Auto,
                    feat_player::ImageEnhancements::default(),
                );
                if let Some(ui) = weak2.upgrade() {
                    ui.set_show_player(true);
                }
            }
        });
    }


    // المكتبة والبحث والبث والإعدادات.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_toggle_library(move || {
            let mut store = shared2.lock().unwrap();
            if let Some((type_, id, title)) = store.current_work.clone() {
                if store.library.iter().any(|(_, i, _)| i == &id) {
                    store.library.retain(|(_, i, _)| i != &id);
                } else {
                    store.library.push((type_, id, title));
                }
                save_library(&dir2, &store);
                save_library_posters(&dir2, &store);
                let items = store.library.clone();
                std::thread::spawn(move || crate::auth_ui::push_library(&items));
                if let Some(ui) = weak2.upgrade() {
                    refresh_library_ui(&ui, &store);
                    let in_lib = store.library.iter()
                        .any(|(_, i, _)| Some(i) == store.current_work.as_ref().map(|c| &c.1));
                    ui.global::<DetailsState>().set_in_library(in_lib);
                }
                drop(store);
                // بوستر العنصر المضاف (معروف من التفاصيل/البطاقة).
                request_library_images(dir2.clone(), shared2.clone(), weak2.clone());
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LibraryState>().on_poster_opened(move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        });
        // تبديل رفوف/شبكة لم يكن مربوطاً أصلاً؛ يقلب العرض
        // ويعيد بناء النشط فقط.
        let shared3 = shared.clone();
        let weak3 = ui.as_weak();
        ui.global::<LibraryState>().on_toggle_view(move || {
            if let Some(ui) = weak3.upgrade() {
                let state = ui.global::<LibraryState>();
                state.set_grid_view(!state.get_grid_view());
                refresh_library_ui(&ui, &shared3.lock().unwrap());
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LibraryState>().on_remove_confirmed(move |id: SharedString| {
            let mut store = shared2.lock().unwrap();
            store.library.retain(|(_, i, _)| i != id.as_str());
            save_library(&dir2, &store);
            save_library_posters(&dir2, &store);
            if let Some(ui) = weak2.upgrade() {
                refresh_library_ui(&ui, &store);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SearchState>().on_query_accepted(move |q: SharedString| {
            let q = q.trim().to_owned();
            if !q.is_empty() {
                run_search(dir2.clone(), shared2.clone(), weak2.clone(), q);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SearchState>().on_poster_opened(move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        });
    }
    {
        let shared2 = shared.clone();
        let weak2 = ui.as_weak();
        ui.global::<LiveTvState>().on_channel_opened(move |id: SharedString| {
            let url = shared2.lock().unwrap().channel_urls.get(id.as_str()).cloned();
            if let Some(url) = url {
                crate::jni_player::set_video_visible(true);
                crate::jni_player::play_source(
                    &url, 0.0,
                    feat_player::EngineSetting::Auto,
                    feat_player::ImageEnhancements::default(),
                );
                if let Some(ui) = weak2.upgrade() {
                    ui.set_show_player(true);
                }
            }
        });
    }
    {
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_switch_toggled(move |id: SharedString| {
            let mut store = settings_store(&dir2);
            if let Some(def) = core_settings::switch_by_id(id.as_str()) {
                store.toggle_switch(def);
                save_settings(&dir2, store);
            }
            if let Some(ui) = weak2.upgrade() {
                refresh_settings_ui(&ui, &dir2);
            }
        });
    }
    // شرائح «أدوات موج» (3.1): الجماعية والتحكم بالشاشة
    // مدخلاهما هنا كما في موج، لا في الشريط الجانبي.
    {
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_tool_selected(move |label: SharedString| {
            if let Some(ui) = weak2.upgrade() {
                let nav = ui.global::<Phase1Nav>();
                if label.contains("سهرة جماعية") {
                    nav.set_nav_id("party".into());
                    nav.set_screen(Phase1Screen::Party);
                } else if label.contains("التحكم بالشاشة") {
                    nav.set_screen(Phase1Screen::Remote);
                }
            }
        });
    }
    // صفحات الإعدادات الفرعية وصفوفها: تنقّل وتبديل واختيار
    // وإدخال نصي (مفاتيح وروابط حساسة عبر حوار آمن).
    {
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_open_page(move |target: SharedString| {
            if let Some(ui) = weak2.upgrade() {
                if target.as_str() == "Taste" {
                    ui.global::<Phase1Nav>().set_screen(Phase1Screen::Taste);
                } else if target.as_str() == "lists" {
                    ui.global::<Phase1Nav>().set_screen(Phase1Screen::Library);
                } else if let Some(page) = page_id_from_name(target.as_str()) {
                    open_settings_page(&ui, &dir2, page);
                }
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        let dir_back = data_dir.clone();
        ui.global::<SettingsState>().on_back(move || {
            *CURRENT_SETTINGS_PAGE.lock().unwrap() = None;
            if let Some(ui) = weak2.upgrade() {
                let state = ui.global::<SettingsState>();
                if state.get_addons_open() {
                    // رجوع الإضافات إلى صفحة المحتوى لا المدخل.
                    open_settings_page(
                        &ui,
                        &dir_back,
                        core_settings::PageId::ContentDiscovery,
                    );
                    return;
                }
                state.set_subpage_open(false);
                state.set_switches_open(false);
                state.set_addons_open(false);
                state.set_error_text("".into());
            }
        });
    }
    {
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_row_option_selected(
            move |id: SharedString, index: i32| {
                let Some(row) = core_settings::row_def(id.as_str()) else {
                    return;
                };
                let Some(option) = row.options.get(index as usize) else {
                    return;
                };
                let mut store = settings_store(&dir2);
                store.set(
                    row.id,
                    core_settings::Value::Text((*option).to_owned()),
                );
                save_settings(&dir2, store);
                if let Some(ui) = weak2.upgrade() {
                    refresh_current_settings_page(&ui, &dir2);
                }
            },
        );
    }
    {
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_row_toggled(move |id: SharedString| {
            let mut store = settings_store(&dir2);
            let next = !store.effective_bool(id.as_str()).unwrap_or(false);
            store.set(id.as_str(), core_settings::Value::Bool(next));
            save_settings(&dir2, store.clone());
            if let Some(ui) = weak2.upgrade() {
                refresh_nav_flags(&ui, &store);
                refresh_current_settings_page(&ui, &dir2);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_row_selected(move |id: SharedString| {
            let Some(ui) = weak2.upgrade() else { return };
            let Some(row) = core_settings::row_def(id.as_str()) else { return };
            let state = ui.global::<SettingsState>();
            match row.kind {
                core_settings::SettingKind::TextInput => {
                    // كل إدخال نصي يُحفظ مشفّراً: مفاتيح وروابط
                    // قد تحمل اعتماداً في الاستعلام.
                    let can_test = matches!(
                        row.id,
                        "tmdb.api_key"
                            | "gemini.api_key"
                            | "mdblist.api_key"
                            | "trakt.access_token"
                            | "simkl.access_token"
                            | "anilist.access_token"
                    );
                    open_secret_dialog(
                        &ui,
                        row.id,
                        row.title.to_owned(),
                        row.description.to_owned(),
                        can_test,
                    );
                }
                core_settings::SettingKind::Number => {
                    open_number_dialog(&ui, &dir2, row);
                }
                core_settings::SettingKind::Choice => {
                    if row.options.is_empty() {
                        state.set_error_text("لم تُربط خيارات هذا الصف بعد.".into());
                    } else {
                        let mut store = settings_store(&dir2);
                        let current = match store.effective(row.id) {
                            Some(core_settings::Value::Text(text)) => Some(text),
                            _ => None,
                        };
                        let next_index = current
                            .as_deref()
                            .and_then(|text| {
                                row.options.iter().position(|option| *option == text)
                            })
                            .map(|index| (index + 1) % row.options.len())
                            .unwrap_or(0);
                        store.set(
                            row.id,
                            core_settings::Value::Text(
                                row.options[next_index].to_owned(),
                            ),
                        );
                        save_settings(&dir2, store);
                        state.set_error_text("".into());
                        refresh_current_settings_page(&ui, &dir2);
                    }
                }
                core_settings::SettingKind::Navigation => {
                    use core_settings::PageId::*;
                    let page = match row.id {
                        "integrations.debrid" => Some(Debrid),
                        "integrations.tmdb" => Some(Tmdb),
                        "integrations.mdblist" => Some(MdbList),
                        "integrations.omdb" => Some(Omdb),
                        "integrations.livetv" => Some(LiveTv),
                        "appearance.fonts" => Some(Fonts),
                        "appearance.splash" => Some(Splash),
                        "appearance.switches" => Some(Switches),
                        "appearance.homescreen" => Some(Homescreen),
                        "appearance.continue_watching" => Some(ContinueWatching),
                        "appearance.poster_style" => Some(PosterStyle),
                        "appearance.streams" => Some(Streams),
                        "appearance.meta" => Some(Meta),
                        "content.addons" => Some(Addons),
                        "content.plugins" => Some(Plugins),
                        _ => None,
                    };
                    if let Some(page) = page {
                        open_settings_page(&ui, &dir2, page);
                    } else if matches!(row.id, "livetv.xtream" | "livetv.m3u_lists") {
                        open_livetv_dialog(&ui);
                    } else {
                        state.set_error_text("لم تُربط وجهة هذا الصف بعد.".into());
                    }
                }
                core_settings::SettingKind::Action => {
                    if matches!(
                        row.id,
                        "livetv.channels_refresh"
                            | "livetv.guide_refresh"
                            | "livetv.epg_refresh"
                    ) {
                        state.set_error_text("يُعاد تحميل القنوات.".into());
                        load_livetv(dir2.clone(), shared2.clone(), weak2.clone());
                    } else {
                        state.set_error_text("لم يُربط هذا الإجراء بعد.".into());
                    }
                }
                _ => {}
            }
        });
    }

    // حوار الإدخال الآمن: حفظ/حذف/اختبار/إغلاق. الحقل يُفرَّغ
    // بعد الحفظ والإغلاق فلا تبقى قيمة في حالة الواجهة.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<InputDialogState>().on_save(move || {
            let Some(ui) = weak2.upgrade() else { return };
            let Some(target) = INPUT_TARGET.lock().unwrap().clone() else { return };
            let state = ui.global::<InputDialogState>();
            let input = state.get_input_text().to_string();
            match target {
                InputTarget::Secret { name, .. } => {
                    let value = input.trim();
                    if name == crate::secrets::names::LIVETV_URL
                        && !valid_http_url(value)
                    {
                        state.set_status_text(
                            "يُدخل رابط يبدأ بـ http:// أو https://.".into(),
                        );
                        return;
                    }
                    // الحفظ المشفر على خيط خلفي لا خيط الواجهة؛
                    // النتيجة تعود للواجهة عند اكتماله.
                    let value = value.to_owned();
                    let (dir3, shared3, weak3) =
                        (dir2.clone(), shared2.clone(), weak2.clone());
                    state.set_status_text("يُحفظ…".into());
                    std::thread::spawn(move || {
                        let result = crate::secrets::set(name, &value)
                            .map(|()| crate::secrets::masked(name));
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(ui) = weak3.upgrade() else { return };
                            let state = ui.global::<InputDialogState>();
                            match result {
                                Ok(masked) => {
                                    state.set_input_text("".into());
                                    state.set_has_value(masked.is_some());
                                    state.set_masked_text(
                                        masked.unwrap_or_default().into(),
                                    );
                                    state.set_status_text(
                                        if name == crate::secrets::names::GEMINI_API_KEY {
                                            "حُفظ المفتاح ✓".into()
                                        } else {
                                            "حُفظ.".into()
                                        },
                                    );
                                    refresh_current_settings_page(&ui, &dir3);
                                    if name == crate::secrets::names::LIVETV_URL {
                                        refresh_livetv_saved_ui(&ui);
                                        load_livetv(
                                            dir3.clone(),
                                            shared3.clone(),
                                            weak3.clone(),
                                        );
                                    }
                                    if name == crate::secrets::names::TMDB_API_KEY {
                                        schedule_home_fetch(
                                            dir3.clone(),
                                            shared3.clone(),
                                            weak3.clone(),
                                        );
                                    }
                                }
                                Err(message) => {
                                    state.set_status_text(message.into())
                                }
                            }
                        });
                    });
                }
                InputTarget::Number { row_id, .. } => {
                    match input.trim().parse::<i64>() {
                        Ok(number) => {
                            let mut store = settings_store(&dir2);
                            store.set(row_id, core_settings::Value::Int(number));
                            save_settings(&dir2, store);
                            state.set_has_value(true);
                            state.set_masked_text(number.to_string().into());
                            state.set_status_text("حُفظ.".into());
                            refresh_current_settings_page(&ui, &dir2);
                        }
                        Err(_) => state
                            .set_status_text("يُدخل رقم صحيح.".into()),
                    }
                }
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<InputDialogState>().on_delete_value(move || {
            let Some(ui) = weak2.upgrade() else { return };
            let Some(target) = INPUT_TARGET.lock().unwrap().clone() else { return };
            let state = ui.global::<InputDialogState>();
            match target {
                InputTarget::Secret { name, .. } => {
                    let (dir3, shared3, weak3) =
                        (dir2.clone(), shared2.clone(), weak2.clone());
                    state.set_status_text("يُحذف…".into());
                    std::thread::spawn(move || {
                        let result = crate::secrets::delete(name);
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(ui) = weak3.upgrade() else { return };
                            let state = ui.global::<InputDialogState>();
                            match result {
                                Ok(()) => {
                                    state.set_input_text("".into());
                                    state.set_has_value(false);
                                    state.set_masked_text("".into());
                                    state.set_status_text(
                                        if name == crate::secrets::names::GEMINI_API_KEY {
                                            "حُذف المفتاح".into()
                                        } else {
                                            "حُذف.".into()
                                        },
                                    );
                                    refresh_current_settings_page(&ui, &dir3);
                                    if name == crate::secrets::names::LIVETV_URL {
                                        let _ = std::fs::remove_file(
                                            dir3.join("livetv-url.txt"),
                                        );
                                        clear_livetv_ui(&ui, &shared3);
                                        ui.global::<LiveTvState>().set_state_text(
                                            "لا توجد قائمة بث محفوظة بعد.".into(),
                                        );
                                    }
                                }
                                Err(message) => {
                                    state.set_status_text(message.into())
                                }
                            }
                        });
                    });
                }
                InputTarget::Number { row_id, .. } => {
                    let mut store = settings_store(&dir2);
                    store.clear(row_id);
                    save_settings(&dir2, store);
                    state.set_input_text("".into());
                    state.set_has_value(false);
                    state.set_masked_text("".into());
                    state.set_status_text("حُذف.".into());
                    refresh_current_settings_page(&ui, &dir2);
                }
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<InputDialogState>().on_test_value(move || {
            let Some(ui) = weak2.upgrade() else { return };
            let Some(target) = INPUT_TARGET.lock().unwrap().clone() else { return };
            let InputTarget::Secret { name, .. } = target else { return };
            let state = ui.global::<InputDialogState>();
            let input = state.get_input_text().to_string();
            let value = if input.trim().is_empty() {
                crate::secrets::get(name).unwrap_or_default()
            } else {
                input.trim().to_owned()
            };
            if value.is_empty() {
                state.set_status_text("لم يُدخل شيء للاختبار بعد.".into());
                return;
            }
            state.set_busy(true);
            state.set_status_text("يُختبر…".into());
            let weak3 = weak2.clone();
            std::thread::spawn(move || {
                let status = test_secret_value(name, &value);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak3.upgrade() {
                        let state = ui.global::<InputDialogState>();
                        state.set_busy(false);
                        state.set_status_text(status.into());
                    }
                });
            });
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<InputDialogState>().on_close(move || {
            *INPUT_TARGET.lock().unwrap() = None;
            if let Some(ui) = weak2.upgrade() {
                let state = ui.global::<InputDialogState>();
                state.set_input_text("".into());
                state.set_busy(false);
                state.set_open(false);
            }
        });
    }

    // إدخال رابط البث من شاشته: حفظ مباشر أو حوار تغيير أو حذف.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LiveTvState>().on_url_save(move |input: SharedString| {
            let Some(ui) = weak2.upgrade() else { return };
            let value = input.trim();
            let state = ui.global::<LiveTvState>();
            if !valid_http_url(value) {
                state.set_state_text(
                    "يُدخل رابط يبدأ بـ http:// أو https://.".into(),
                );
                return;
            }
            let value = value.to_owned();
            let (dir3, shared3, weak3) =
                (dir2.clone(), shared2.clone(), weak2.clone());
            std::thread::spawn(move || {
                let result =
                    crate::secrets::set(crate::secrets::names::LIVETV_URL, &value);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak3.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            ui.global::<LiveTvState>().set_url_input("".into());
                            refresh_livetv_saved_ui(&ui);
                            load_livetv(dir3.clone(), shared3.clone(), weak3.clone());
                        }
                        Err(message) => ui
                            .global::<LiveTvState>()
                            .set_state_text(message.into()),
                    }
                });
            });
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<LiveTvState>().on_url_change(move || {
            if let Some(ui) = weak2.upgrade() {
                open_livetv_dialog(&ui);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LiveTvState>().on_url_delete(move || {
            let (dir3, shared3, weak3) =
                (dir2.clone(), shared2.clone(), weak2.clone());
            std::thread::spawn(move || {
                let result =
                    crate::secrets::delete(crate::secrets::names::LIVETV_URL);
                if result.is_ok() {
                    let _ = std::fs::remove_file(dir3.join("livetv-url.txt"));
                }
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak3.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            clear_livetv_ui(&ui, &shared3);
                            ui.global::<LiveTvState>()
                                .set_state_text("حُذف رابط قائمة البث.".into());
                        }
                        Err(message) => ui
                            .global::<LiveTvState>()
                            .set_state_text(message.into()),
                    }
                });
            });
        });
    }

    // هيكل تحميل حتى أول صفوف/لقطة: فراغ صامت كان يبدو عطلاً.
    ui.global::<HomeState>().set_loading(true);
    *PROGRESS_DIR.lock().unwrap() = Some(data_dir.clone());
    // عمل الربط الثقيل (إعدادات 136 مفتاحاً ومكتبة وروابط
    // صور وإثراء متابعة) على خيط خلفي لا خيط الواجهة قبل
    // أول إطار؛ النماذج تُركَّب عند العودة للواجهة.
    {
        let dir_bg = data_dir.clone();
        let shared_bg = shared.clone();
        let weak_bg = ui.as_weak();
        std::thread::spawn(move || {
            let _ = settings_store(&dir_bg);
            // تسخين كاش الأسرار خلفياً: فك تشفير مفاتيح صفوف
            // الإعدادات مرة واحدة هنا لا عند فتح كل صفحة.
            for page in core_settings::PAGES {
                for row in page.rows {
                    if row.kind == core_settings::SettingKind::TextInput {
                        let _ = crate::secrets::get(row.id);
                    }
                }
            }
            let _ = crate::secrets::get(crate::secrets::names::LIVETV_URL);
            {
                let mut store = shared_bg.lock().unwrap();
                store.library = load_library(&dir_bg);
                load_library_posters(&dir_bg, &mut store);
                load_continue_enrich(&dir_bg, &mut store);
                for (type_, id, title) in store.library.clone() {
                    store.work_types.insert(id, (type_, title));
                }
            }
            let (dir_ui, shared_ui, weak_ui) =
                (dir_bg.clone(), shared_bg.clone(), weak_bg.clone());
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak_ui.upgrade() {
                    refresh_settings_ui(&ui, &dir_ui);
                    let store = shared_ui.lock().unwrap();
                    refresh_library_ui(&ui, &store);
                    refresh_continue_ui_store(&ui, &dir_ui, Some(&store));
                }
            });
            request_library_images(dir_bg.clone(), shared_bg.clone(), weak_bg.clone());
            request_continue_images(dir_bg, shared_bg, weak_bg);
        });
    }
    // البث المباشر وEPG لا ينافسان الإقلاع: تأجيل 6 ثوانٍ أو
    // حتى دخول صفحته (زر التحديث/حفظ الرابط يجلب فوراً).
    {
        let dir_l = data_dir.clone();
        let shared_l = shared.clone();
        let weak_l = ui.as_weak();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(6));
            load_livetv(dir_l, shared_l, weak_l);
        });
    }
    // مكتبة وتقدم الحساب عند كل جاهزية جلسة (استعادة/دخول
    // جديد) لا مرة عند الربط تسابق الاستعادة كما كان.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        crate::auth_ui::on_session_ready(move || {
            let shared2 = shared.clone();
            let dir2 = dir.clone();
            let weak2 = weak.clone();
            std::thread::spawn(move || {
            use std::sync::atomic::{AtomicBool, Ordering};
            static RUNNING: AtomicBool = AtomicBool::new(false);
            if RUNNING.swap(true, Ordering::SeqCst) {
                return;
            }
            // مزامنة: مكتبة وتقدم الحساب يندمجان مع المحلي.
            let remote = crate::auth_ui::pull_library();
            if !remote.is_empty() {
                let mut store = shared2.lock().unwrap();
                for item in remote {
                    if !store.library.iter().any(|(_, i, _)| i == &item.1) {
                        store.work_types.insert(
                            item.1.clone(), (item.0.clone(), item.2.clone()));
                        store.library.push(item);
                    }
                }
                save_library(&dir2, &store);
                save_library_posters(&dir2, &store);
                drop(store);
                let weak3 = weak2.clone();
                let shared3 = shared2.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak3.upgrade() {
                        refresh_library_ui(&ui, &shared3.lock().unwrap());
                    }
                });
                request_library_images(dir2.clone(), shared2.clone(), weak2.clone());
            }
            let remote_progress = crate::auth_ui::pull_progress();
            if !remote_progress.is_empty() {
                let mut entries = progress_entries(&dir2);
                for (type_, id, _video, pos, dur) in remote_progress {
                    if dur > 0 && !entries.iter().any(|(_, i, _, _, _)| i == &id) {
                        entries.push((type_, id, String::new(),
                            pos as f64 / 1000.0, dur as f64 / 1000.0));
                    }
                }
                write_progress(&dir2, &entries);
                let weak3 = weak2.clone();
                let dir3 = dir2.clone();
                let shared3 = shared2.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak3.upgrade() {
                        refresh_continue_ui_store(
                            &ui,
                            &dir3,
                            Some(&shared3.lock().unwrap()),
                        );
                    }
                });
                request_continue_images(dir2.clone(), shared2.clone(), weak2.clone());
            }
            // تقدم Trakt/Simkl المحفوظ يندمج مع المحلي (لا
            // يستبدله)؛ بلا مفاتيح لا طلبات.
            let remote_playback = crate::services_ui::pull_playback_progress(&dir2);
            if !remote_playback.is_empty() {
                let mut entries = progress_entries(&dir2);
                let mut changed = false;
                for (type_, id, title, pos, dur) in remote_playback {
                    if !entries.iter().any(|(_, i, _, _, _)| i == &id) {
                        shared2
                            .lock()
                            .unwrap()
                            .work_types
                            .insert(id.clone(), (type_.clone(), title.clone()));
                        entries.push((type_, id, title, pos, dur));
                        changed = true;
                    }
                }
                if changed {
                    entries.truncate(50);
                    write_progress(&dir2, &entries);
                    let weak3 = weak2.clone();
                    let dir3 = dir2.clone();
                    let shared3 = shared2.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak3.upgrade() {
                            refresh_continue_ui_store(
                                &ui,
                                &dir3,
                                Some(&shared3.lock().unwrap()),
                            );
                        }
                    });
                    request_continue_images(
                        dir2.clone(),
                        shared2.clone(),
                        weak2.clone(),
                    );
                }
            }
            RUNNING.store(false, Ordering::SeqCst);
            });
        });
    }

    // المشاهدة الجماعية الحقيقية (RPC + Realtime) في party_ui.

    // تثبيت إضافة: جلب مانيفست حي ثم حفظ وتحديث رئيسية.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        {
            let weak_back = ui.as_weak();
            let dir_back = data_dir.clone();
            ui.global::<AddonsState>().on_back(move || {
                if let Some(ui) = weak_back.upgrade() {
                    open_settings_page(
                        &ui,
                        &dir_back,
                        core_settings::PageId::ContentDiscovery,
                    );
                }
            });
        }
        ui.global::<AddonsState>().on_install(move |url: SharedString| {
            let shared = shared.clone();
            let dir = dir.clone();
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = (|| -> Result<InstalledAddon, String> {
                    let endpoint = AddonEndpoint::normalize(url.as_str())
                        .map_err(|e| e.to_string())?;
                    let body = core_net::get_text(&endpoint.manifest_url())
                        .map_err(|e| e.to_string())?;
                    let manifest = Manifest::parse(&body).map_err(|e| e.to_string())?;
                    Ok(InstalledAddon {
                        endpoint,
                        manifest,
                        enabled: true,
                    })
                })();
                let weak2 = weak.clone();
                let shared2 = shared.clone();
                let dir2 = dir.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak2.upgrade() {
                        let state = ui.global::<AddonsState>();
                        state.set_installing(false);
                        match result {
                            Ok(addon) => {
                                let duplicate = {
                                    let mut store = shared2.lock().unwrap();
                                    let url = addon.endpoint.manifest_url();
                                    if store.addons.iter().any(|a| a.url == url) {
                                        true
                                    } else {
                                        let mut slot = AddonSlot::new(true, &url, None);
                                        slot.manifest = Some(addon.manifest.clone());
                                        store.addons.push(slot);
                                        save(&dir2, &store);
                                        refresh_addons_ui(&ui, &store);
                                        false
                                    }
                                };
                                if duplicate {
                                    state.set_error_text("هذه الإضافة مثبتة بالفعل.".into());
                                    return;
                                }
                                schedule_addon_push(
                                    dir2.clone(),
                                    shared2.clone(),
                                    ui.as_weak(),
                                );
                                state.set_error_text("".into());
                                state.set_install_url("".into());
                                request_addon_logos(
                                    dir2.clone(),
                                    shared2.clone(),
                                    ui.as_weak(),
                                );
                                let shared3 = shared2.clone();
                                let dir3 = dir2.clone();
                                let weak3 = ui.as_weak();
                                schedule_home_fetch(dir3, shared3, weak3);
                            }
                            Err(msg) => state.set_error_text(msg.into()),
                        }
                    }
                });
            });
        });
    }

    // تفعيل/تعطيل وحذف.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>()
            .on_toggle_addon(move |id: SharedString, enabled: bool| {
                {
                    let mut store = shared.lock().unwrap();
                    for addon in store.addons.iter_mut() {
                        if addon.id() == id.as_str() {
                            addon.enabled = enabled;
                        }
                    }
                    save(&dir, &store);
                    if let Some(ui) = weak.upgrade() {
                        refresh_addons_ui(&ui, &store);
                    }
                }
                schedule_addon_push(dir.clone(), shared.clone(), weak.clone());
            });
    }
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>()
            .on_delete_addon(move |id: SharedString| {
                {
                    let mut store = shared.lock().unwrap();
                    store.addons.retain(|a| a.id() != id.as_str());
                    save(&dir, &store);
                    if let Some(ui) = weak.upgrade() {
                        refresh_addons_ui(&ui, &store);
                    }
                }
                schedule_addon_push(dir.clone(), shared.clone(), weak.clone());
            });
    }

    // ترتيب الإضافات (أزرار أعلى/أسفل في البطاقة): كان
    // معروضاً بلا ربط؛ الترتيب هنا ترتيب صفوف الرئيسية.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>()
            .on_move_addon(move |id: SharedString, delta: i32| {
                {
                    let mut store = shared.lock().unwrap();
                    if let Some(pos) = store.addons.iter().position(|a| a.id() == id.as_str()) {
                        let target = pos as i32 + delta;
                        if target >= 0 && (target as usize) < store.addons.len() {
                            store.addons.swap(pos, target as usize);
                        }
                    }
                    save(&dir, &store);
                    if let Some(ui) = weak.upgrade() {
                        refresh_addons_ui(&ui, &store);
                    }
                }
                schedule_addon_push(dir.clone(), shared.clone(), weak.clone());
            });
    }

    // سحب إضافات الحساب عند كل جاهزية جلسة؛ التسجيل بعد
    // الجاهزية يُطلق فوراً فلا يضيع سحب الاستعادة المبكرة.
    {
        let dir = data_dir.clone();
        let shared = shared.clone();
        let weak = ui.as_weak();
        crate::auth_ui::on_session_ready(move || {
            let dir = dir.clone();
            let shared = shared.clone();
            let weak = weak.clone();
            std::thread::spawn(move || pull_account_addons(dir, shared, weak));
        });
    }

    // إقلاع: استعادة الإضافات المحفوظة. الإصلاح بعد شكوى
    // «قراءة الملفات والاضافات بطيء جدا لدرجة قاتلة»: المانيفستات
    // متوازية (6) وتظهر تدريجياً، وسحب إضافات الحساب بالتوازي
    // لا قبلها، والكاش القديم يُعرض فوراً ويُحدَّث بالخلفية.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            // لقطة الرئيسية أولاً: عرض فوري قبل Keystore والشبكة.
            if load_home_snapshot(&dir, &shared, &weak) {
                perf_log(&dir, "عرض لقطة الرئيسية من القرص", started);
            }
            let saved = load_saved(&dir);
            perf_log(&dir, "قراءة قائمة الإضافات المحفوظة", started);
            // زرع الافتراضيتين مرة واحدة فقط: حذف المستخدم لهما
            // بعدها يبقى محذوفاً (علامة default_catalog_seeded_v1
            // في موج) ولا تعودان كل إقلاع.
            let seeded_path = dir.join("default-catalog-seeded.txt");
            let list: Vec<(bool, String, Option<String>)> = if saved.is_empty()
                && !seeded_path.exists()
            {
                let _ = std::fs::write(&seeded_path, "1");
                vec![
                    (true, DEFAULT_CINEMETA.to_owned(), None),
                    (true, DEFAULT_OPENSUBTITLES.to_owned(), None),
                ]
            } else {
                saved.into_iter().map(|(enabled, url)| (enabled, url, None)).collect()
            };
            // الخانات تظهر فوراً بترتيبها قبل أي مانيفست، إلا إن
            // سبق سحب الحساب وثبّت قائمته فلا نكتب فوقها.
            let urls: Vec<String> = {
                let mut store = shared.lock().unwrap();
                if store.addons.is_empty() {
                    store.addons = normalize_addon_list(list)
                        .into_iter()
                        .map(|(enabled, url, name)| AddonSlot::new(enabled, &url, name))
                        .collect();
                    save(&dir, &store);
                }
                store
                    .addons
                    .iter()
                    .filter(|a| a.manifest.is_none() && a.endpoint.is_some())
                    .map(|a| a.url.clone())
                    .collect()
            };
            {
                let weak2 = weak.clone();
                let shared2 = shared.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak2.upgrade() {
                        refresh_addons_ui(&ui, &shared2.lock().unwrap());
                    }
                });
            }
            // سحب الحساب يطلقه إشعار جاهزية الجلسة بالتوازي
            // ويدمج نتيجته فور وصولها؛ جولة الرئيسية مجدولة
            // واحدة تندمج فيها طلبات المحلي والحساب.
            if urls.is_empty() {
                schedule_home_fetch(dir.clone(), shared.clone(), weak.clone());
            }
            load_manifests(&dir, &shared, &weak, urls);
            perf_log(&dir, "مانيفستات الإضافات المحلية", started);
            request_addon_logos(dir.clone(), shared.clone(), weak.clone());
        });
    }
}

/// جلب مانيفستات متوازٍ محدود؛ كل نتيجة تملأ خانة رابطها
/// في موضعها فلا يضيع ترتيب القائمة، والفشل يُكتب خطأً على
/// الخانة الظاهرة بدل اختفائها. إضافة بطيئة لا تحجب الباقي.
fn load_manifests(dir: &PathBuf, shared: &Shared, weak: &slint::Weak<MainWindow>, urls: Vec<String>) {
    let dir2 = dir.clone();
    let dir_arrive = dir.clone();
    let shared_arrive = shared.clone();
    let weak_arrive = weak.clone();
    let (dir_swr, shared_swr, weak_swr) =
        (dir.clone(), shared.clone(), weak.clone());
    parallel_stream(
        urls,
        move |url| {
            let result = (|| -> Result<Manifest, String> {
                let endpoint = AddonEndpoint::normalize(&url)
                    .map_err(|_| "رابط إضافة غير صالح".to_owned())?;
                // SWR: مانيفست قديم يعمل الآن، ووصول تحديثه
                // يعيد تحميل خانته ويجدول رئيسية مدموجة.
                let (dir_c, shared_c, weak_c, url_c) = (
                    dir_swr.clone(),
                    shared_swr.clone(),
                    weak_swr.clone(),
                    url.clone(),
                );
                let on_refresh: core_net::RefreshCallback =
                    std::sync::Arc::new(move || {
                        load_manifests(&dir_c, &shared_c, &weak_c, vec![url_c.clone()]);
                    });
                let (body, _) = core_net::get_cached_notify(
                    &dir2,
                    &endpoint.manifest_url(),
                    24 * 3600,
                    Some(on_refresh),
                )
                .map_err(|_| "تعذر تحميل Manifest".to_owned())?;
                Manifest::parse(&body).map_err(|_| "تعذر تحميل Manifest".to_owned())
            })();
            match result {
                Ok(manifest) => Ok((url, manifest)),
                Err(error) => Err((url, error)),
            }
        },
        |_, loaded| {
            let (url, manifest, error) = match loaded {
                Ok((url, manifest)) => (url, Some(manifest), None),
                Err((url, error)) => (url, None, Some(error)),
            };
            {
                let mut store = shared.lock().unwrap();
                if let Some(slot) = store.addons.iter_mut().find(|a| a.url == url) {
                    if manifest.is_some() {
                        slot.manifest = manifest;
                        slot.error = None;
                    } else {
                        slot.error = error;
                    }
                }
            }
            let weak2 = weak.clone();
            let shared2 = shared.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak2.upgrade() {
                    let store = shared2.lock().unwrap();
                    refresh_addons_ui(&ui, &store);
                }
            });
            // وصول مانيفست يبدأ صفوف الرئيسية بما وصل حتى
            // الآن (جولة مدموجة 300ms) لا بعد أبطأ إضافة،
            // وقد يجعل إضافة Meta مؤهلة لعمل متابعة ناقص
            // الإثراء فيُعاد طلبه (حارس المؤهلات يمنع التكرار).
            schedule_home_fetch(
                dir_arrive.clone(),
                shared_arrive.clone(),
                weak_arrive.clone(),
            );
            request_continue_images(
                dir_arrive.clone(),
                shared_arrive.clone(),
                weak_arrive.clone(),
            );
        },
    );
}

#[cfg(test)]
mod addon_merge_tests {
    use super::*;

    fn item(enabled: bool, url: &str) -> (bool, String, Option<String>) {
        (enabled, url.to_owned(), None)
    }

    #[test]
    fn dedup_by_normalized_url_not_manifest_id() {
        // نفس الإضافة بصيغتين: stremio:// وhttps بلا manifest.
        let list = normalize_addon_list(vec![
            item(true, "stremio://example.com/addon/manifest.json"),
            item(false, "example.com/addon"),
            item(true, "https://other.example.com/manifest.json"),
        ]);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].1, "https://example.com/addon/manifest.json");
        assert!(list[0].0); // الأولى (نسخة الحساب) تبقى
    }

    #[test]
    fn account_replace_keeps_sort_order_and_adds_defaults() {
        let account = vec![
            item(true, "https://b.example.com/manifest.json"),
            item(false, "https://a.example.com/manifest.json"),
        ];
        match merge_account_list(account, &[], false) {
            AccountMerge::Replace(list) => {
                assert_eq!(list[0].1, "https://b.example.com/manifest.json");
                assert_eq!(list[1].1, "https://a.example.com/manifest.json");
                assert!(!list[1].0);
                assert!(list.iter().any(|(_, u, _)| u == DEFAULT_CINEMETA));
                assert!(list.iter().any(|(_, u, _)| u == DEFAULT_OPENSUBTITLES));
            }
            _ => panic!("expected Replace"),
        }
    }

    #[test]
    fn empty_server_first_time_migrates_local() {
        let local = vec![item(true, "https://a.example.com/manifest.json")];
        assert!(matches!(
            merge_account_list(vec![], &local, false),
            AccountMerge::MigrateLocal
        ));
    }

    #[test]
    fn empty_server_after_sync_keeps_local() {
        let local = vec![item(true, "https://a.example.com/manifest.json")];
        assert!(matches!(
            merge_account_list(vec![], &local, true),
            AccountMerge::KeepLocal
        ));
        // وفارغ بلا محلي: لا ترحيل ولا مسح.
        assert!(matches!(
            merge_account_list(vec![], &[], false),
            AccountMerge::KeepLocal
        ));
    }

    #[test]
    fn failed_manifest_slot_stays_visible_with_error() {
        let mut slot = AddonSlot::new(true, "https://a.example.com/manifest.json", None);
        slot.error = Some("تعذر تحميل Manifest".to_owned());
        let mut store = Store::default();
        store.addons.push(slot);
        let items = addon_items(&store);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].description.as_str(), "تعذر تحميل Manifest");
        assert_eq!(items[0].name.as_str(), "a.example.com");
        // ولا تدخل الرئيسية بلا مانيفست.
        assert!(store.enabled_addons().is_empty());
    }
    #[test]
    fn home_plans_have_no_cap_and_keep_order() {
        // 3 إضافات × 5 كتالوجات = 15 خطة بترتيبها، لا سقف 8
        // ولا 4 لكل إضافة يحجبان إضافات لاحقة كما كان.
        let make = |addon_index: usize| InstalledAddon {
            endpoint: AddonEndpoint::normalize(&format!(
                "https://a{addon_index}.example.com/manifest.json"
            ))
            .unwrap(),
            manifest: Manifest {
                id: format!("addon{addon_index}"),
                name: format!("إضافة {addon_index}"),
                version: "1".to_owned(),
                description: None,
                logo: None,
                background: None,
                resources: Vec::new(),
                types: Vec::new(),
                id_prefixes: Vec::new(),
                catalogs: (0..5)
                    .map(|i| CatalogDef {
                        type_: "movie".to_owned(),
                        id: format!("cat{i}"),
                        name: format!("كتالوج {addon_index}-{i}"),
                        extra: Vec::new(),
                    })
                    .collect(),
                behavior_hints: ManifestHints {
                    configurable: false,
                    configuration_required: false,
                },
            },
            enabled: true,
        };
        let plans = home_catalog_plans(&[make(0), make(1), make(2)]);
        assert_eq!(plans.len(), 15);
        assert_eq!(plans[0].2, "addon0:movie:cat0");
        assert_eq!(plans[14].2, "addon2:movie:cat4");
    }
    fn manifest_with_meta(types: Vec<String>, prefixes: Vec<String>) -> Manifest {
        Manifest {
            id: "a".to_owned(),
            name: "إضافة".to_owned(),
            version: "1".to_owned(),
            description: None,
            logo: None,
            background: None,
            resources: vec![core_addons::ResourceDef {
                resource: Resource::Meta,
                types,
                id_prefixes: prefixes,
            }],
            types: Vec::new(),
            id_prefixes: Vec::new(),
            catalogs: Vec::new(),
            behavior_hints: ManifestHints {
                configurable: false,
                configuration_required: false,
            },
        }
    }

    #[test]
    fn meta_matching_filters_type_and_prefix() {
        let m = manifest_with_meta(
            vec!["series".to_owned()],
            vec!["tt".to_owned()],
        );
        assert!(meta_addon_matches(&m, "series", "tt123"));
        assert!(!meta_addon_matches(&m, "movie", "tt123"));
        assert!(!meta_addon_matches(&m, "series", "tmdb:5"));
        // فراغ النوع/البادئة يعني الكل.
        let all = manifest_with_meta(Vec::new(), Vec::new());
        assert!(meta_addon_matches(&all, "movie", "anything"));
    }

    #[test]
    fn continue_enrich_roundtrip_keeps_all_fields() {
        let mut map = HashMap::new();
        map.insert(
            "tt123:1:2".to_owned(),
            ContinueEnrich {
                title: "عمل".to_owned(),
                poster: "https://x/p.jpg".to_owned(),
                backdrop: "https://x/b.jpg".to_owned(),
                logo: "https://x/l.png".to_owned(),
                episode_thumbnail: "https://x/t.jpg".to_owned(),
            },
        );
        let types = HashMap::from([("tt123:1:2".to_owned(), "series".to_owned())]);
        let text = serialize_continue_enrich(&map, &types);
        let (parsed, parsed_types) = parse_continue_enrich(&text);
        let entry = &parsed["tt123:1:2"];
        assert_eq!(entry.title, "عمل");
        assert_eq!(entry.episode_thumbnail, "https://x/t.jpg");
        assert!(entry.has_card_image());
        assert_eq!(parsed_types["tt123:1:2"], "series");
    }

    #[test]
    fn episode_thumbnail_matches_season_episode() {
        let meta = parse_meta_response(
            r#"{"meta":{"id":"tt123","type":"series","name":"عمل","videos":[
                {"id":"tt123:1:1","title":"أ","season":1,"episode":1,"thumbnail":"https://x/1.jpg"},
                {"id":"other","title":"ب","season":1,"episode":2,"thumbnail":"https://x/2.jpg"}
            ]}}"#,
        )
        .unwrap();
        assert_eq!(
            episode_thumbnail_of(&meta, "tt123:1:2").as_deref(),
            Some("https://x/2.jpg")
        );
        assert!(meta_has_image(&meta, "tt123:1:2"));
    }
}
