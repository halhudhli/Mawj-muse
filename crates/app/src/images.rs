//! صور البوسترات والخلفيات واللوجو: كاش قرص أولاً ثم تحديث خلفي.
//!
//! التصميم (بطاقة parity/images-cache.md):
//! - الجلب وفك الترميز على مجمّع محدود: 4 عمال بقناة، لا خيط لكل
//!   صورة، ولا حجب لخيط الواجهة أبداً.
//! - مرحلتان: (1) ما في كاش القرص مهما قدم يُفكّ ويُسلَّم دفعة
//!   واحدة للعرض الفوري؛ (2) الناقص/القديم يُجلب عبر
//!   core_net::get_bytes_cached ويُسلَّم دفعة واحدة ثانية. المستدعي
//!   يعيد بناء النموذج مرة لكل دفعة، لا مرة لكل صورة.
//! - `slint::Image` ليست Send: العمال ينتجون SharedPixelBuffer
//!   فقط، والتحويل إلى Image يحدث على خيط الواجهة عند بناء النموذج.
//! - لا تُسجَّل الروابط أبداً (قد تحمل سراً في query).
//! - كاش القرص محدود 256MB بإخلاء LRU (انظر الثوابت أدناه)؛
//!   النظام نفسه يخدم الرئيسية والتفاصيل والبحث والمكتبة.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use slint::{Rgba8Pixel, SharedPixelBuffer};

pub type PixelBuffer = SharedPixelBuffer<Rgba8Pixel>;

/// عمر كاش الصور قبل إعادة الجلب: البوسترات ثابتة عملياً.
const MAX_AGE_SECS: u64 = 7 * 24 * 3600;
const WORKERS: usize = 8;

/// حد كاش الصور على القرص (بطاقة images-cache): عند تجاوز
/// 256MB يُخلى الأقدم استعمالاً (LRU بزمن تعديل الملف، ويُلمس
/// الملف عند كل إصابة كاش) حتى 192MB (75٪) دفعة واحدة حتى لا
/// يتكرر الإخلاء مع كل صورة جديدة. 256MB تكفي مئات البوسترات
/// والخلفيات المضغوطة وتبقى صغيرة على تابلت.
const DISK_CACHE_MAX_BYTES: u64 = 256 * 1024 * 1024;
const DISK_CACHE_TARGET_BYTES: u64 = 192 * 1024 * 1024;
/// لا مسح لمجلد الكاش أكثر من مرة كل دقيقة مهما كثرت الدفعات.
const EVICT_MIN_INTERVAL_SECS: u64 = 60;

/// طلب صورة واحدة بمقاس عرضها الأقصى وحد حجم جلبها.
#[derive(Clone)]
pub struct ImageRequest {
    pub url: String,
    pub max_bytes: u64,
    pub max_w: u32,
    pub max_h: u32,
}

impl ImageRequest {
    /// بوستر بطاقة صف: حد 4MB ومقاس قريب من بطاقة التابلت ×2.
    pub fn poster(url: String) -> Self {
        Self { url, max_bytes: 4 * 1024 * 1024, max_w: 342, max_h: 513 }
    }

    /// خلفية Hero/تفاصيل: أكبر حجماً ومقاساً.
    pub fn backdrop(url: String) -> Self {
        Self { url, max_bytes: 6 * 1024 * 1024, max_w: 1280, max_h: 720 }
    }

    /// بطاقة متابعة مشاهدة 440x250: فكّ على قد البطاقة ×2
    /// لا خلفية Hero كاملة 1280x720 لبطاقة صغيرة.
    pub fn continue_card(url: String) -> Self {
        Self { url, max_bytes: 4 * 1024 * 1024, max_w: 880, max_h: 500 }
    }

    /// لوجو إضافة.
    pub fn logo(url: String) -> Self {
        Self { url, max_bytes: 2 * 1024 * 1024, max_w: 256, max_h: 256 }
    }

    /// مفتاح كاش الذاكرة: الرابط + مقاس الفكّ، حتى لا يخدم بوستر
    /// صغير مكان خلفية كبيرة لنفس الرابط.
    pub fn key(&self) -> String {
        format!("{}@{}x{}", self.url, self.max_w, self.max_h)
    }
}

/// فك JPEG/PNG/WebP وتصغير لمقاس العرض. حدود أبعاد/تخصيص صارمة
/// ضد صورة صغيرة مضغوطة بأبعاد مفخخة. الفشل = None (placeholder).
fn decode(bytes: &[u8], max_w: u32, max_h: u32) -> Option<PixelBuffer> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let img = if img.width() > max_w || img.height() > max_h {
        img.thumbnail(max_w, max_h)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 {
        return None;
    }
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        w,
        h,
    ))
}

/// تشغيل دفعة طلبات على المجمّع المحدود وجمع النتائج.
/// `job` يعيد (مفتاح، صورة اختيارية، معلومة إضافية للمتصل).
fn run_pool<T, F>(requests: Vec<ImageRequest>, job: F) -> Vec<(String, Option<PixelBuffer>, T)>
where
    T: Send + 'static,
    F: Fn(&ImageRequest) -> (Option<PixelBuffer>, T) + Send + Sync + 'static,
{
    let mut results = Vec::new();
    run_pool_stream(requests, job, |r| results.push(r));
    results
}

/// نفس المجمّع لكن كل نتيجة تُسلَّم فور جاهزيتها؛ أول بوستر لا
/// ينتظر فكّ/جلب أبطأ صورة في الدفعة كلها.
fn run_pool_stream<T, F, C>(requests: Vec<ImageRequest>, job: F, mut on_result: C)
where
    T: Send + 'static,
    F: Fn(&ImageRequest) -> (Option<PixelBuffer>, T) + Send + Sync + 'static,
    C: FnMut((String, Option<PixelBuffer>, T)),
{
    if requests.is_empty() {
        return;
    }
    let job = Arc::new(job);
    let (task_tx, task_rx) = mpsc::channel::<ImageRequest>();
    let task_rx = Arc::new(Mutex::new(task_rx));
    let (done_tx, done_rx) = mpsc::channel::<(String, Option<PixelBuffer>, T)>();
    let mut handles = Vec::new();
    for _ in 0..WORKERS.min(requests.len()) {
        let task_rx = task_rx.clone();
        let done_tx = done_tx.clone();
        let job = job.clone();
        handles.push(std::thread::spawn(move || loop {
            let request = {
                let rx = task_rx.lock().unwrap();
                rx.recv()
            };
            let Ok(request) = request else { break };
            let key = request.key();
            let (buffer, extra) = job(&request);
            if done_tx.send((key, buffer, extra)).is_err() {
                break;
            }
        }));
    }
    for request in requests {
        if task_tx.send(request).is_err() {
            break;
        }
    }
    drop(task_tx);
    drop(done_tx);
    for result in done_rx {
        on_result(result);
    }
    for handle in handles {
        let _ = handle.join();
    }
}

/// FNV-1a 64 كما في core_net حرفياً: اسم ملف كاش الصورة
/// `image-cache/v{version}-{hash:016x}.bin`. تكرار صغير هنا حتى
/// نلمس/نحمي ملفات الدفعة الحالية دون تعديل core-net؛ إن تغيّر
/// هناك يجب أن يتغيّر هنا (اختبار القيم المعروفة أدناه يثبّته).
fn fnv1a(url: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn cache_file_path(dir: &Path, url: &str) -> PathBuf {
    dir.join("image-cache").join(format!(
        "v{}-{:016x}.bin",
        core_net::CACHE_VERSION,
        fnv1a(url)
    ))
}

/// تحديث زمن تعديل ملف الكاش = «استُعمل الآن» لترتيب LRU.
/// الفتح للكتابة بلا truncate لا يمس الجسم. الفشل صامت: أسوأه
/// إخلاء أبكر لصورة تُجلب من جديد.
fn touch_cache_file(dir: &Path, url: &str) {
    if let Ok(file) = std::fs::OpenOptions::new()
        .write(true)
        .open(cache_file_path(dir, url))
    {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// ملف كاش واحد كما يراه مخطط الإخلاء (منطق نقي قابل للاختبار
/// بلا قرص ولا شبكة).
struct CacheEntry {
    path: PathBuf,
    size: u64,
    /// زمن آخر استعمال (mtime بالثواني؛ الأصغر أقدم).
    last_used: u64,
}

/// خطة إخلاء LRU نقية: إن لم يتجاوز المجموع `max_bytes` لا شيء؛
/// وإلا تُحذف الأقدم استعمالاً أولاً (وعند التساوي الأكبر حجماً
/// ثم الأصغر مساراً لثبات النتيجة) حتى يهبط المجموع إلى
/// `target_bytes` أو تنفد المرشحات. `protected` (ملفات الدفعة
/// الجارية) لا تُحذف أبداً في هذه الجولة ولو بقي المجموع فوق
/// الحد — تُخلى في جولة لاحقة إن بقيت قديمة.
fn plan_eviction(
    mut entries: Vec<CacheEntry>,
    max_bytes: u64,
    target_bytes: u64,
    protected: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let mut total: u64 = entries.iter().map(|e| e.size).sum();
    if total <= max_bytes {
        return Vec::new();
    }
    entries.sort_by(|a, b| {
        a.last_used
            .cmp(&b.last_used)
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut plan = Vec::new();
    for entry in entries {
        if total <= target_bytes {
            break;
        }
        if protected.contains(&entry.path) {
            continue;
        }
        total = total.saturating_sub(entry.size);
        plan.push(entry.path);
    }
    plan
}

/// مسح `image-cache/` وإخلاء LRU بحدّي إنتاج/اختبار معطيين.
/// ملفات `.bin` فقط تُحسب وتُحذف؛ المؤقتة (`.tmp…` من كتابة
/// core-net الذرية) لا تُلمس. يعيد (عدد المحذوف، بايتات محررة).
/// حذف ملف تقرأه دفعة متزامنة أخرى آمن على أندرويد/لينكس
/// (المقبض المفتوح يكمل) وأسوأه إعادة جلب لاحقة.
fn evict_disk_cache_with_limits(
    dir: &Path,
    max_bytes: u64,
    target_bytes: u64,
    protected: &HashSet<PathBuf>,
) -> (usize, u64) {
    let cache_dir = dir.join("image-cache");
    let Ok(read_dir) = std::fs::read_dir(&cache_dir) else {
        return (0, 0);
    };
    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().map_or(true, |ext| ext != "bin") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let last_used = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        entries.push(CacheEntry { path, size: meta.len(), last_used });
    }
    let sizes: HashMap<PathBuf, u64> =
        entries.iter().map(|e| (e.path.clone(), e.size)).collect();
    let plan = plan_eviction(entries, max_bytes, target_bytes, protected);
    let mut removed = 0;
    let mut freed = 0;
    for path in plan {
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
            freed += sizes.get(&path).copied().unwrap_or(0);
        }
    }
    (removed, freed)
}

/// إخلاء مجدول: مرة كل دقيقة كحد أقصى، وجولة واحدة في كل مرة
/// (قفل)، على خيط منسّق الدفعة نفسه بعد التسليم — لا خيط جديد
/// ولا حجب واجهة. `batch_urls` ملفات الدفعة الجارية محمية.
fn maybe_evict_disk_cache(dir: &Path, batch_urls: &[String]) {
    static LAST_EVICT_SECS: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);
    static EVICT_LOCK: Mutex<()> = Mutex::new(());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let last = LAST_EVICT_SECS.load(std::sync::atomic::Ordering::Relaxed);
    if now.saturating_sub(last) < EVICT_MIN_INTERVAL_SECS && last != 0 {
        return;
    }
    let Ok(_guard) = EVICT_LOCK.try_lock() else {
        return;
    };
    LAST_EVICT_SECS.store(now, std::sync::atomic::Ordering::Relaxed);
    let protected: HashSet<PathBuf> =
        batch_urls.iter().map(|url| cache_file_path(dir, url)).collect();
    let _ = evict_disk_cache_with_limits(
        dir,
        DISK_CACHE_MAX_BYTES,
        DISK_CACHE_TARGET_BYTES,
        &protected,
    );
}

/// تحميل صور كاشاً أولاً: `deliver` تُستدعى مرة بدفعة الكاش (إن
/// وُجدت) ومرة بدفعة الشبكة (إن وُجدت)، من خيط منسّق خلفي —
/// على المستدعي القفز لخيط الواجهة بـinvoke_from_event_loop.
pub fn load_images<F>(dir: PathBuf, requests: Vec<ImageRequest>, deliver: F)
where
    F: Fn(HashMap<String, PixelBuffer>) + Send + 'static,
{
    // إزالة المكرر بمفتاح الذاكرة مع حفظ الترتيب (الأولوية للأول:
    // المستدعي يضع Hero قبل البوسترات).
    let mut seen = HashSet::new();
    let requests: Vec<ImageRequest> = requests
        .into_iter()
        .filter(|r| !r.url.is_empty() && seen.insert(r.key()))
        .collect();
    if requests.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        // روابط الدفعة لحمايتها من إخلاء LRU في نهاية الدفعة.
        let batch_urls: Vec<String> =
            requests.iter().map(|r| r.url.clone()).collect();
        // مرحلة 1: كاش القرص مهما قدم، بلا شبكة.
        let dir1 = dir.clone();
        let mut delivered: HashSet<String> = HashSet::new();
        let mut fresh: HashSet<String> = HashSet::new();
        let mut batch: HashMap<String, PixelBuffer> = HashMap::new();
        run_pool_stream(requests.clone(), move |req| {
            match core_net::bytes_cache_read_age(&dir1, &req.url, req.max_bytes) {
                Some((bytes, age)) => {
                    // إصابة كاش = استعمال: لمس الملف لترتيب LRU
                    // حتى لو كان قديماً وسيُحدَّث بالخلفية.
                    touch_cache_file(&dir1, &req.url);
                    (
                        decode(&bytes, req.max_w, req.max_h),
                        age <= MAX_AGE_SECS,
                    )
                }
                None => (None, false),
            }
        }, |(key, buffer, is_fresh)| {
            if is_fresh {
                fresh.insert(key.clone());
            }
            if let Some(buffer) = buffer {
                delivered.insert(key.clone());
                batch.insert(key, buffer);
                if batch.len() >= 12 {
                    deliver(std::mem::take(&mut batch));
                }
            }
        });
        if !batch.is_empty() {
            deliver(std::mem::take(&mut batch));
        }
        // مرحلة 2: الناقص أو القديم فقط؛ الطازج لا يُجلب ولا يُفكّ ثانية.
        let pending: Vec<ImageRequest> = requests
            .into_iter()
            .filter(|r| !fresh.contains(&r.key()))
            .collect();
        if pending.is_empty() {
            maybe_evict_disk_cache(&dir, &batch_urls);
            deliver(HashMap::new());
            return;
        }
        let dir2 = dir.clone();
        let mut batch: HashMap<String, PixelBuffer> = HashMap::new();
        run_pool_stream(pending, move |req| {
            match core_net::get_bytes_cached(&dir2, &req.url, MAX_AGE_SECS, req.max_bytes) {
                // من الكاش القديم بعد فشل الجلب: سبق عرضه في مرحلة 1
                // إن فُكّ بنجاح، فلا إعادة فكّ ولا إعادة بناء نموذج.
                Ok((bytes, from_cache)) => {
                    if from_cache && delivered.contains(&req.key()) {
                        (None, ())
                    } else {
                        (decode(&bytes, req.max_w, req.max_h), ())
                    }
                }
                Err(_) => (None, ()),
            }
        }, |(key, buffer, ())| {
            if let Some(buffer) = buffer {
                batch.insert(key, buffer);
                if batch.len() >= 12 {
                    deliver(std::mem::take(&mut batch));
                }
            }
        });
        if !batch.is_empty() {
            deliver(batch);
        }
        // إشارة اكتمال: دفعة فارغة تحرّر مفاتيح الفشل عند المستدعي.
        deliver(HashMap::new());
        // بعد التسليم: إخلاء LRU إن تجاوز الكاش حدّه (مخنوق
        // بدقيقة، وملفات هذه الدفعة محمية في هذه الجولة).
        maybe_evict_disk_cache(&dir, &batch_urls);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn entry(name: &str, size: u64, last_used: u64) -> CacheEntry {
        CacheEntry { path: PathBuf::from(name), size, last_used }
    }

    #[test]
    fn fnv1a_matches_core_net_values() {
        // قيم FNV-1a 64 المعروفة؛ تثبّت تطابق اسم ملف الكاش.
        assert_eq!(fnv1a(""), 0xcbf29ce484222325);
        assert_eq!(fnv1a("a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn eviction_plan_empty_under_limit() {
        let plan = plan_eviction(
            vec![entry("a.bin", 40, 1), entry("b.bin", 40, 2)],
            100,
            75,
            &HashSet::new(),
        );
        assert!(plan.is_empty());
    }

    #[test]
    fn eviction_plan_removes_oldest_until_target() {
        // المجموع 160 > 100: يُحذف الأقدم (60) فيبقى 100، وهو
        // فوق الهدف 75 فيُحذف التالي (50) فيبقى 50.
        let plan = plan_eviction(
            vec![
                entry("new.bin", 50, 30),
                entry("old.bin", 60, 10),
                entry("mid.bin", 50, 20),
            ],
            100,
            75,
            &HashSet::new(),
        );
        assert_eq!(
            plan,
            vec![PathBuf::from("old.bin"), PathBuf::from("mid.bin")]
        );
    }

    #[test]
    fn eviction_plan_stops_at_target() {
        // حذف الأقدم وحده يهبط بالمجموع إلى الهدف تماماً.
        let plan = plan_eviction(
            vec![entry("old.bin", 25, 1), entry("new.bin", 75, 2)],
            90,
            75,
            &HashSet::new(),
        );
        assert_eq!(plan, vec![PathBuf::from("old.bin")]);
    }

    #[test]
    fn eviction_plan_never_removes_protected() {
        // الأقدم محمي (دفعة جارية): يُحذف التالي ولو بقي المجموع
        // فوق الهدف، ولا يُمس المحمي.
        let protected: HashSet<PathBuf> =
            [PathBuf::from("old.bin")].into_iter().collect();
        let plan = plan_eviction(
            vec![
                entry("old.bin", 80, 1),
                entry("mid.bin", 80, 2),
                entry("new.bin", 80, 3),
            ],
            100,
            75,
            &protected,
        );
        assert_eq!(
            plan,
            vec![PathBuf::from("mid.bin"), PathBuf::from("new.bin")]
        );
    }

    #[test]
    fn evict_disk_cache_removes_oldest_bin_only() {
        let dir = std::env::temp_dir()
            .join(format!("mawj-images-lru-test-{}", std::process::id()));
        let cache = dir.join("image-cache");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&cache).unwrap();
        let write_at = |name: &str, size: usize, secs: u64| {
            let path = cache.join(name);
            std::fs::write(&path, vec![7u8; size]).unwrap();
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .unwrap();
            file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
            path
        };
        let old = write_at("v1-0000000000000001.bin", 60, 1_000);
        let mid = write_at("v1-0000000000000002.bin", 50, 2_000);
        let new = write_at("v1-0000000000000003.bin", 50, 3_000);
        // مؤقت كتابة ذرية: لا يُحسب ولا يُحذف.
        let tmp = write_at("v1-0000000000000004.tmp1-1", 500, 500);
        let (removed, freed) =
            evict_disk_cache_with_limits(&dir, 100, 75, &HashSet::new());
        assert_eq!(removed, 2);
        assert_eq!(freed, 110);
        assert!(!old.exists() && !mid.exists());
        assert!(new.exists() && tmp.exists());
        // لمس ملف الكاش يحدّث زمنه (أساس ترتيب LRU).
        let url = "https://example.com/poster.jpg";
        let touched = cache_file_path(&dir, url);
        std::fs::write(&touched, b"x").unwrap();
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&touched)
            .unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000))
            .unwrap();
        drop(file);
        touch_cache_file(&dir, url);
        let mtime = std::fs::metadata(&touched)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(mtime > 1_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
