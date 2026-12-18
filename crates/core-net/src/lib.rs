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
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
}

/// GET نصي بحد حجم؛ للمانيفستات والكتالوجات والترجمات.
pub fn get_text(url: &str) -> Result<String, NetError> {
    get_text_headers(url, &[])
}

pub fn get_text_headers(url: &str, headers: &[(&str, &str)]) -> Result<String, NetError> {
    let mut req = agent().get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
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
    match agent().get(url).call() {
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
pub fn get_cached(dir: &Path, url: &str, max_age_secs: u64) -> Result<(String, bool), NetError> {
    if let Some(body) = cache_read(dir, url, max_age_secs) {
        return Ok((body, true));
    }
    match get_text(url) {
        Ok(body) => {
            cache_write(dir, url, &body);
            Ok((body, false))
        }
        Err(e) => match cache_read(dir, url, u64::MAX) {
            Some(body) => Ok((body, true)),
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
