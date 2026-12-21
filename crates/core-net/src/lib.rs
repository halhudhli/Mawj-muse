//! شبكة HTTP وكاش قرص بإصدار.
//!
//! قواعد الخطة: لا حجب لخيط الواجهة (الاستدعاء من عمال خلفيين
//! فقط)، كاش على القرص بإصدار يُعرض أولاً ثم يُحدَّث بالخلفية،
//! ولا بريد في user-agent، ولا تسجيل لرابط كامل قد يحمل سراً.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CACHE_VERSION: u32 = 1;
const USER_AGENT: &str = "MawjRust/0.1 (Android)";

#[derive(Debug)]
pub enum NetError {
    Http(u16),
    Transport(String),
    TooLarge,
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::Http(code) => write!(f, "HTTP {code}"),
            NetError::Transport(msg) => write!(f, "{msg}"),
            NetError::TooLarge => write!(f, "response too large"),
        }
    }
}

fn agent() -> ureq::Agent {
    agent_with(5, 15)
}

/// وكلاء مشتركون بمجمّع اتصالات واحد لكل زوج مهلات: كان وكيل
/// جديد يُبنى لكل طلب فيضيع keep-alive ويُعاد DNS+TCP+TLS في
/// كل مانيفست وكتالوج وصورة — أصل بطء القراءة مقارنة بـOkHttp
/// في موج Kotlin الذي يجمع الاتصالات. الآن الاتصال يُعاد
/// استخدامه ما دام المضيف نفسه.
fn agent_with(connect_secs: u64, read_secs: u64) -> ureq::Agent {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static AGENTS: OnceLock<Mutex<HashMap<(u64, u64), ureq::Agent>>> = OnceLock::new();
    let key = (connect_secs.max(1), read_secs.max(1));
    let mut map = AGENTS.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    map.entry(key)
        .or_insert_with(|| {
            ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(key.0))
                .timeout_read(Duration::from_secs(key.1))
                .timeout_write(Duration::from_secs(key.1))
                // مهلة كلية للطلب كله: بلا هذا كان خادم يرسل
                // بايتاً كل 14 ثانية يبقي الطلب حياً أبداً
                // (مهلة القراءة لكل قراءة لا للمجموع).
                .timeout(Duration::from_secs(key.0 + key.1))
                .max_idle_connections(24)
                .max_idle_connections_per_host(8)
                .user_agent(USER_AGENT)
                .build()
        })
        .clone()
}

// ---------- قياسات أداء الشبكة/الكاش للتشخيص ----------
use std::sync::atomic::{AtomicU64, Ordering};
static PERF_REQUESTS: AtomicU64 = AtomicU64::new(0);
static PERF_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static PERF_NET_MS: AtomicU64 = AtomicU64::new(0);
static PERF_NET_MAX_MS: AtomicU64 = AtomicU64::new(0);

fn perf_net(started: std::time::Instant) {
    let ms = started.elapsed().as_millis() as u64;
    PERF_REQUESTS.fetch_add(1, Ordering::Relaxed);
    PERF_NET_MS.fetch_add(ms, Ordering::Relaxed);
    PERF_NET_MAX_MS.fetch_max(ms, Ordering::Relaxed);
}

/// سطر تشخيص أداء: طلبات شبكة، ضربات كاش، متوسط/أقصى زمن طلب.
/// الهدف المعلن: Rust أسرع من Kotlin، ويُقاس لا يُدّعى.
pub fn perf_snapshot() -> String {
    let n = PERF_REQUESTS.load(Ordering::Relaxed);
    let avg = if n > 0 { PERF_NET_MS.load(Ordering::Relaxed) / n } else { 0 };
    format!(
        "شبكة: {n} طلب، كاش: {}، متوسط الطلب {avg}ms، أقصاه {}ms",
        PERF_CACHE_HITS.load(Ordering::Relaxed),
        PERF_NET_MAX_MS.load(Ordering::Relaxed)
    )
}

/// تنفيذ طلب نصي (GET/POST) بمهلة كلية تقريبية وترويسات؛
/// الخطأ رمز HTTP فقط — جسم خطأ الخدمة لا يُعاد ولا يُسجَّل
/// (قد يعكس مدخلات تحمل سراً).
pub fn send_text(
    is_post: bool,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<String, NetError> {
    let agent = agent_with(timeout_secs.min(10), timeout_secs);
    let mut req = if is_post { agent.post(url) } else { agent.get(url) };
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let started = std::time::Instant::now();
    let result = match (is_post, body) {
        (true, Some(text)) => req.send_string(text),
        (true, None) => req.send_string(""),
        _ => req.call(),
    };
    perf_net(started);
    match result {
        Ok(resp) => read_limited(resp, 4 * 1024 * 1024),
        Err(ureq::Error::Status(code, _)) => Err(NetError::Http(code)),
        Err(_) => Err(NetError::Transport("transport".to_owned())),
    }
}

/// GET نصي بحد حجم؛ للمانيفستات والكتالوجات والترجمات.
pub fn get_text(url: &str) -> Result<String, NetError> {
    get_text_headers(url, &[])
}

pub fn get_text_headers(url: &str, headers: &[(&str, &str)]) -> Result<String, NetError> {
    let started = std::time::Instant::now();
    let mut req = agent().get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let result = req.call();
    perf_net(started);
    match result {
        Ok(resp) => read_limited(resp, 16 * 1024 * 1024),
        Err(ureq::Error::Status(code, _)) => Err(NetError::Http(code)),
        Err(e) => Err(NetError::Transport(e.to_string())),
    }
}

/// POST JSON وإرجاع نص الرد (حساب/خدمات/Gemini).
pub fn post_json(url: &str, body: &str, headers: &[(&str, &str)]) -> Result<String, NetError> {
    let mut req = agent().post(url).set("Content-Type", "application/json");
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.send_string(body) {
        Ok(resp) => read_limited(resp, 16 * 1024 * 1024),
        Err(ureq::Error::Status(code, resp)) => {
            let text = read_limited(resp, 64 * 1024).unwrap_or_default();
            Err(NetError::Transport(format!("HTTP {code}: {text}")))
        }
        Err(e) => Err(NetError::Transport(e.to_string())),
    }
}

fn read_limited(resp: ureq::Response, max: u64) -> Result<String, NetError> {
    let buf = read_limited_bytes(resp, max)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn read_limited_bytes(resp: ureq::Response, max: u64) -> Result<Vec<u8>, NetError> {
    use std::io::Read;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|e| NetError::Transport(e.to_string()))?;
    if buf.len() as u64 > max {
        return Err(NetError::TooLarge);
    }
    Ok(buf)
}

/// GET ثنائي بحد حجم صارم؛ للصور (بوستر/خلفية/لوجو).
pub fn get_bytes(url: &str, max_bytes: u64) -> Result<Vec<u8>, NetError> {
    let started = std::time::Instant::now();
    let result = agent().get(url).call();
    perf_net(started);
    match result {
        Ok(resp) => read_limited_bytes(resp, max_bytes),
        Err(ureq::Error::Status(code, _)) => Err(NetError::Http(code)),
        Err(e) => Err(NetError::Transport(e.to_string())),
    }
}

fn fnv1a(url: &str) -> u64 {
    // FNV-1a 64: مفتاح ملف لا يحتاج تشفيراً، ولا يكشف الرابط.
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn cache_key(url: &str) -> String {
    format!("v{CACHE_VERSION}-{:016x}.txt", fnv1a(url))
}

fn cache_path(dir: &Path, url: &str) -> PathBuf {
    dir.join("http-cache").join(cache_key(url))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// قراءة كاش إن وُجد ولم يتجاوز العمر؛ الصيغة: سطر زمن ثم الجسم.
pub fn cache_read(dir: &Path, url: &str, max_age_secs: u64) -> Option<String> {
    let text = std::fs::read_to_string(cache_path(dir, url)).ok()?;
    let (stamp, body) = text.split_once('\n')?;
    let stamp: u64 = stamp.trim().parse().ok()?;
    if now_secs().saturating_sub(stamp) <= max_age_secs {
        Some(body.to_owned())
    } else {
        None
    }
}

pub fn cache_write(dir: &Path, url: &str, body: &str) {
    let path = cache_path(dir, url);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{}\n{}", now_secs(), body));
}

/// كاش أولاً: يعيد (الجسم، من_الكاش). عند غياب/قدم الكاش يجلب
/// ويكتب؛ وعند فشل الجلب يعيد كاشاً قديماً إن وُجد بدل فراغ.
/// إشعار اكتمال تحديث SWR بجسم مختلف عن المعروض؛ يُستدعى
/// من خيط التحديث الخلفي فعلى المستدعي القفز لخيط الواجهة.
pub type RefreshCallback = std::sync::Arc<dyn Fn() + Send + Sync>;

pub fn get_cached(dir: &Path, url: &str, max_age_secs: u64) -> Result<(String, bool), NetError> {
    get_cached_notify(dir, url, max_age_secs, None)
}

/// كاش أولاً مع إعلام الواجهة عند وصول تحديث خلفي مختلف:
/// كان SWR يحدّث القرص صامتاً فلا ترى الواجهة الجديد إلا
/// عند الإقلاع التالي.
pub fn get_cached_notify(
    dir: &Path,
    url: &str,
    max_age_secs: u64,
    on_refresh: Option<RefreshCallback>,
) -> Result<(String, bool), NetError> {
    if let Some(body) = cache_read(dir, url, max_age_secs) {
        PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        return Ok((body, true));
    }
    // كاش قديم موجود: يُعرض فوراً ويُحدَّث بالخلفية مرة واحدة
    // لكل رابط (stale-while-revalidate) بدل حجب القراءة على
    // الشبكة كما كان؛ هكذا تفتح الملفات والإضافات من القرص
    // مباشرة مهما قدم الكاش، والتحديث يصل للمرة التالية.
    if let Some(body) = cache_read(dir, url, u64::MAX) {
        PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        refresh_in_background(dir.to_path_buf(), url.to_owned(), body.clone(), on_refresh);
        return Ok((body, true));
    }
    match get_text(url) {
        Ok(body) => {
            cache_write(dir, url, &body);
            Ok((body, false))
        }
        Err(e) => Err(e),
    }
}

fn refresh_in_background(
    dir: PathBuf,
    url: String,
    stale_body: String,
    on_refresh: Option<RefreshCallback>,
) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static IN_FLIGHT: OnceLock<Mutex<HashMap<u64, Vec<RefreshCallback>>>> =
        OnceLock::new();
    let key = fnv1a(&url);
    {
        let mut map = IN_FLIGHT
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        if let Some(callbacks) = map.get_mut(&key) {
            // تحديث جارٍ: الإشعار ينضم إليه ولا طلب ثانٍ.
            if let Some(callback) = on_refresh {
                callbacks.push(callback);
            }
            return;
        }
        map.insert(key, on_refresh.into_iter().collect());
    }
    std::thread::spawn(move || {
        let changed = match get_text(&url) {
            Ok(body) if body != stale_body => {
                cache_write(&dir, &url, &body);
                true
            }
            Ok(body) => {
                // نفس الجسم: تجديد الختم فقط بلا إشعار حتى
                // لا تدور الواجهة في إعادة جلب بلا جديد.
                cache_write(&dir, &url, &body);
                false
            }
            Err(_) => false,
        };
        let callbacks = IN_FLIGHT
            .get()
            .and_then(|map| map.lock().unwrap().remove(&key))
            .unwrap_or_default();
        if changed {
            for callback in callbacks {
                callback();
            }
        }
    });
}

// ---------- كاش بمعرّف صريح (خدمات بمفاتيح) ----------
//
// طلبات الخدمات تحمل المفتاح في الرابط/الترويسة؛ مفتاح الكاش
// هنا معرّف دلالي بلا سر (مثل tmdb-details-tv-123-ar) يُهشَّم
// كالعادة، فلا يرتبط الكاش بالمفتاح ولا يبطله تدويره.

pub fn cache_read_id(dir: &Path, cache_id: &str, max_age_secs: u64) -> Option<String> {
    cache_read(dir, cache_id, max_age_secs)
}

pub fn cache_write_id(dir: &Path, cache_id: &str, body: &str) {
    cache_write(dir, cache_id, body)
}

/// GET بمهلة مع كاش قرص بمعرّف صريح: طازج يُعاد بلا شبكة،
/// وفشل الجلب يعيد كاشاً قديماً إن وُجد.
pub fn get_cached_id(
    dir: &Path,
    cache_id: &str,
    url: &str,
    headers: &[(&str, &str)],
    max_age_secs: u64,
    timeout_secs: u64,
) -> Result<(String, bool), NetError> {
    if let Some(body) = cache_read_id(dir, cache_id, max_age_secs) {
        return Ok((body, true));
    }
    match send_text(false, url, None, headers, timeout_secs) {
        Ok(body) => {
            cache_write_id(dir, cache_id, &body);
            Ok((body, false))
        }
        Err(e) => match cache_read_id(dir, cache_id, u64::MAX) {
            Some(body) => Ok((body, true)),
            None => Err(e),
        },
    }
}

/// POST بمهلة مع كاش قرص بمعرّف صريح (GraphQL AniList مثلاً:
/// الجسم يحمل الاستعلام، والمعرّف الدلالي يلخّصه بلا سر).
pub fn post_cached_id(
    dir: &Path,
    cache_id: &str,
    url: &str,
    body: &str,
    headers: &[(&str, &str)],
    max_age_secs: u64,
    timeout_secs: u64,
) -> Result<(String, bool), NetError> {
    if let Some(cached) = cache_read_id(dir, cache_id, max_age_secs) {
        return Ok((cached, true));
    }
    match send_text(true, url, Some(body), headers, timeout_secs) {
        Ok(text) => {
            cache_write_id(dir, cache_id, &text);
            Ok((text, false))
        }
        Err(e) => match cache_read_id(dir, cache_id, u64::MAX) {
            Some(cached) => Ok((cached, true)),
            None => Err(e),
        },
    }
}

// ---------- كاش بايتات (صور): ملفات منفصلة عن كاش النص ----------

fn bytes_cache_path(dir: &Path, url: &str) -> PathBuf {
    dir.join("image-cache")
        .join(format!("v{CACHE_VERSION}-{:016x}.bin", fnv1a(url)))
}

/// قراءة كاش بايتات مع عمره بالثواني؛ الصيغة: سطر زمن ثم الجسم
/// الخام (قد يحوي `\n` و`\0`). يتجاوز `max_bytes` يُعامل غائباً.
pub fn bytes_cache_read_age(
    dir: &Path,
    url: &str,
    max_bytes: u64,
) -> Option<(Vec<u8>, u64)> {
    let raw = std::fs::read(bytes_cache_path(dir, url)).ok()?;
    let split = raw.iter().position(|b| *b == b'\n')?;
    let stamp: u64 = std::str::from_utf8(&raw[..split])
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let body = raw[split + 1..].to_vec();
    if body.len() as u64 > max_bytes {
        return None;
    }
    Some((body, now_secs().saturating_sub(stamp)))
}

/// قراءة كاش بايتات إن لم يتجاوز العمر؛ للعرض الفوري قبل الشبكة
/// مرّر `u64::MAX` لقراءة أي كاش مهما قدم.
pub fn bytes_cache_read(
    dir: &Path,
    url: &str,
    max_age_secs: u64,
    max_bytes: u64,
) -> Option<Vec<u8>> {
    let (body, age) = bytes_cache_read_age(dir, url, max_bytes)?;
    if age <= max_age_secs {
        Some(body)
    } else {
        None
    }
}

pub fn bytes_cache_write(dir: &Path, url: &str, body: &[u8]) {
    let path = bytes_cache_path(dir, url);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // كتابة ذرية: ملف مؤقت فريد ثم rename، حتى لا يقرأ عامل آخر
    // صورة نصف مكتوبة أثناء تحديث الخلفية.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp{}-{n}", std::process::id()));
    let mut raw = format!("{}\n", now_secs()).into_bytes();
    raw.extend_from_slice(body);
    if std::fs::write(&tmp, raw).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// كاش أولاً للبايتات: يعيد (الجسم، من_الكاش). كاش طازج يُعاد
/// فوراً بلا شبكة؛ عند غيابه/قدمه يجلب بحد `max_bytes` ويكتب؛
/// وعند فشل الجلب (أو تجاوز الحجم) يعيد كاشاً قديماً إن وُجد.
pub fn get_bytes_cached(
    dir: &Path,
    url: &str,
    max_age_secs: u64,
    max_bytes: u64,
) -> Result<(Vec<u8>, bool), NetError> {
    if let Some(body) = bytes_cache_read(dir, url, max_age_secs, max_bytes) {
        return Ok((body, true));
    }
    match get_bytes(url, max_bytes) {
        Ok(body) => {
            bytes_cache_write(dir, url, &body);
            Ok((body, false))
        }
        Err(e) => match bytes_cache_read(dir, url, u64::MAX, max_bytes) {
            Some(body) => Ok((body, true)),
            None => Err(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_roundtrip_and_expiry() {
        let dir = std::env::temp_dir().join(format!("mawj-net-test-{}", std::process::id()));
        let url = "https://example.com/manifest.json?cfg=secret";
        cache_write(&dir, url, "{\"id\":\"x\"}");
        assert_eq!(cache_read(&dir, url, 60).as_deref(), Some("{\"id\":\"x\"}"));
        // مفتاح الملف لا يكشف الرابط ولا السر.
        assert!(!cache_key(url).contains("secret"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_by_id_roundtrip() {
        let dir = test_dir("by-id");
        cache_write_id(&dir, "tmdb-details-tv-123-ar", "{\"id\":123}");
        assert_eq!(
            cache_read_id(&dir, "tmdb-details-tv-123-ar", 60).as_deref(),
            Some("{\"id\":123}")
        );
        assert_eq!(cache_read_id(&dir, "tmdb-details-tv-999-ar", 60), None);
        // اسم الملف مهشوم: لا يحمل المعرّف نفسه.
        assert!(!cache_key("tmdb-details-tv-123-ar").contains("tmdb"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn test_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mawj-net-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn bytes_cache_roundtrip_binary() {
        let dir = test_dir("bytes");
        let url = "https://example.com/poster.jpg?token=secret";
        // جسم ثنائي فيه سطر جديد وصفر: لا يفسده فصل سطر الزمن.
        let body: &[u8] = b"\xff\xd8\n\x00\x01\nend";
        bytes_cache_write(&dir, url, body);
        assert_eq!(
            bytes_cache_read(&dir, url, 60, 1024).as_deref(),
            Some(body)
        );
        let (read, age) = bytes_cache_read_age(&dir, url, 1024).unwrap();
        assert_eq!(read, body);
        assert!(age <= 5);
        // اسم الملف لا يكشف الرابط ولا السر، ومجلده منفصل عن النص.
        let path = bytes_cache_path(&dir, url);
        assert!(path.to_string_lossy().contains("image-cache"));
        assert!(!path.to_string_lossy().contains("secret"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bytes_cache_expiry_and_size_limit() {
        let dir = test_dir("bytes-exp");
        let url = "https://example.com/backdrop.jpg";
        bytes_cache_write(&dir, url, b"12345678");
        // حد حجم أصغر من الجسم: يُعامل غائباً حتى بعمر لا نهائي.
        assert_eq!(bytes_cache_read(&dir, url, u64::MAX, 4), None);
        // قدم الكاش: نعيد كتابة الختم بزمن قديم يدوياً.
        let path = bytes_cache_path(&dir, url);
        std::fs::write(&path, b"1000000000\n12345678").unwrap();
        assert_eq!(bytes_cache_read(&dir, url, 60, 1024), None);
        assert_eq!(
            bytes_cache_read(&dir, url, u64::MAX, 1024).as_deref(),
            Some(&b"12345678"[..])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn get_bytes_cached_serves_fresh_without_network() {
        let dir = test_dir("bytes-fresh");
        // رابط غير قابل للوصول: النجاح يثبت أن الكاش الطازج كفى.
        let url = "https://invalid.example/poster.png";
        bytes_cache_write(&dir, url, b"PNGDATA");
        let (body, from_cache) = get_bytes_cached(&dir, url, 3600, 1024).unwrap();
        assert_eq!(body, b"PNGDATA");
        assert!(from_cache);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn get_bytes_cached_falls_back_to_stale_on_fetch_failure() {
        let dir = test_dir("bytes-stale");
        let url = "https://invalid.example/poster.png";
        bytes_cache_write(&dir, url, b"OLDDATA");
        // ختم قديم يجعل الكاش منتهياً فيحاول الجلب ويفشل
        // (نطاق .example محجوز لا يُحلّ) ثم يعود للكاش القديم.
        std::fs::write(bytes_cache_path(&dir, url), b"1000000000\nOLDDATA").unwrap();
        let (body, from_cache) = get_bytes_cached(&dir, url, 60, 1024).unwrap();
        assert_eq!(body, b"OLDDATA");
        assert!(from_cache);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
