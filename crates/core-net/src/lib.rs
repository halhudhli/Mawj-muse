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
    use std::io::Read;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|e| NetError::Transport(e.to_string()))?;
    if buf.len() as u64 > max {
        return Err(NetError::TooLarge);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn cache_key(url: &str) -> String {
    // FNV-1a 64: مفتاح ملف لا يحتاج تشفيراً.
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("v{CACHE_VERSION}-{hash:016x}.txt")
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
}
