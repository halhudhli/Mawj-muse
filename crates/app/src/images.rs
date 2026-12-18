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

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};

use slint::{Rgba8Pixel, SharedPixelBuffer};

pub type PixelBuffer = SharedPixelBuffer<Rgba8Pixel>;

/// عمر كاش الصور قبل إعادة الجلب: البوسترات ثابتة عملياً.
const MAX_AGE_SECS: u64 = 7 * 24 * 3600;
const WORKERS: usize = 4;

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
    if requests.is_empty() {
        return Vec::new();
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
    let results: Vec<_> = done_rx.into_iter().collect();
    for handle in handles {
        let _ = handle.join();
    }
    results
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
        // مرحلة 1: كاش القرص مهما قدم، بلا شبكة.
        let dir1 = dir.clone();
        let cached = run_pool(requests.clone(), move |req| {
            match core_net::bytes_cache_read_age(&dir1, &req.url, req.max_bytes) {
                Some((bytes, age)) => (
                    decode(&bytes, req.max_w, req.max_h),
                    age <= MAX_AGE_SECS,
                ),
                None => (None, false),
            }
        });
        let mut delivered: HashSet<String> = HashSet::new();
        let mut fresh: HashSet<String> = HashSet::new();
        let mut batch: HashMap<String, PixelBuffer> = HashMap::new();
        for (key, buffer, is_fresh) in cached {
            if is_fresh {
                fresh.insert(key.clone());
            }
            if let Some(buffer) = buffer {
                delivered.insert(key.clone());
                batch.insert(key, buffer);
            }
        }
        if !batch.is_empty() {
            deliver(batch);
        }
        // مرحلة 2: الناقص أو القديم فقط؛ الطازج لا يُجلب ولا يُفكّ ثانية.
        let pending: Vec<ImageRequest> = requests
            .into_iter()
            .filter(|r| !fresh.contains(&r.key()))
            .collect();
        if pending.is_empty() {
            return;
        }
        let fetched = run_pool(pending, move |req| {
            match core_net::get_bytes_cached(&dir, &req.url, MAX_AGE_SECS, req.max_bytes) {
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
        });
        let batch: HashMap<String, PixelBuffer> = fetched
            .into_iter()
            .filter_map(|(key, buffer, ())| buffer.map(|b| (key, b)))
            .collect();
        if !batch.is_empty() {
            deliver(batch);
        }
    });
}
