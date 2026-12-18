//! خيارات تهيئة mpv، تُضبط بين `mpv_create` و`mpv_initialize`.
//!
//! الترتيب مقصود: `profile=fast` أولاً ثم `vo`/`hwdec` بعده حتى
//! لا يطغى الملف الشخصي على المسار الآمن. قيمتا المسار حرفيتان
//! وغير قابلتين للتفاوض على هذا التابلت (بطاقة mpv-safe-player)؛
//! فشل ضبط أيٍّ منهما يُفشل التهيئة كلها بدل تشغيل مسار آخر بصمت.
//! بقية الخيارات غير قاتلة: تُسجَّل تحذيرات ليراها التشخيص، لأن
//! اسم خيار قد يختلف بين إصدارات mpv.

use crate::ffi::{LibMpv, MpvHandlePtr};

#[derive(Debug, Clone)]
pub struct PlayerConfig {
    /// `filesDir` من Java (لأي ملفات داخلية لاحقة).
    pub files_dir: String,
    /// `cacheDir` من Java.
    pub cache_dir: String,
    /// مسار حزمة CA بصيغة PEM يولّدها Java من AndroidCAStore.
    /// `None` يعني لا خيار `tls-ca-file` (يبقى `tls-verify=yes`).
    pub ca_file: Option<String>,
    pub user_agent: String,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            files_dir: String::new(),
            cache_dir: String::new(),
            ca_file: None,
            user_agent: format!("MawjRust/{}", env!("CARGO_PKG_VERSION")),
        }
    }
}

/// يعيد قائمة تحذيرات الخيارات غير القاتلة التي رفضها mpv، أو
/// خطأً إن رفض خياراً قاتلاً (المسار الآمن).
pub(crate) fn apply(lib: &LibMpv, h: MpvHandlePtr, cfg: &PlayerConfig) -> Result<Vec<String>, String> {
    // (الاسم، القيمة، قاتل عند الفشل؟)
    let mut opts: Vec<(&str, String, bool)> = vec![
        ("config", "no".into(), false),
        ("load-scripts", "no".into(), false),
        ("ytdl", "no".into(), false),
        ("profile", "fast".into(), false),
        // المسار الآمن المفروض — حرفياً، وبعد profile.
        ("vo", "mediacodec_embed".into(), true),
        ("hwdec", "mediacodec".into(), true),
        ("hwdec-codecs", "all".into(), false),
        // لا واجهة mpv الداخلية: التحكّم والترجمة في Slint.
        ("osc", "no".into(), false),
        ("osd-level", "0".into(), false),
        ("input-default-bindings", "no".into(), false),
        ("terminal", "no".into(), false),
        ("idle", "yes".into(), false),
        ("force-window", "no".into(), false),
        ("keep-open", "yes".into(), false),
        ("audio-fallback-to-null", "yes".into(), false),
        ("audio-display", "no".into(), false),
        // الترجمة تُرسم في Slint من خاصية sub-text؛ هذا المسار
        // لا يرسمها أصلاً، وإطفاء الرؤية يمنع أي محاولة رسم.
        ("sub-visibility", "no".into(), false),
        // كاش VOD من بطاقة موج.
        ("cache", "yes".into(), false),
        ("cache-secs", "60".into(), false),
        ("demuxer-max-bytes", "150MiB".into(), false),
        ("demuxer-max-back-bytes", "50MiB".into(), false),
        ("network-timeout", "30".into(), false),
        ("tls-verify", "yes".into(), false),
        ("user-agent", cfg.user_agent.clone(), false),
        ("slang", "ar,ara,en,eng".into(), false),
        ("alang", "ar,ara,en,eng".into(), false),
        // ترجمات عربية غير UTF-8 (من موج).
        ("sub-codepage", "cp1256".into(), false),
        ("vd-lavc-film-grain", "cpu".into(), false),
        ("msg-level", "all=warn".into(), false),
        // قائمة بروتوكولات demuxer من موج. اسم الخيار الدقيق
        // يُطابَق مع دليل إصدار mpv المثبّت قبل الاعتماد؛ لذلك
        // غير قاتل ويظهر في التحذيرات إن رُفض.
        (
            "demuxer-lavf-protocol-whitelist",
            "file,crypto,data,http,https,tcp,tls".into(),
            false,
        ),
    ];
    if let Some(ca) = &cfg.ca_file {
        if !ca.is_empty() {
            opts.push(("tls-ca-file", ca.clone(), false));
        }
    }
    if !cfg.cache_dir.is_empty() {
        opts.push(("cache-dir", cfg.cache_dir.clone(), false));
    }

    let mut warnings = Vec::new();
    for (name, value, fatal) in &opts {
        let rc = lib.set_option(h, name, value);
        if rc < 0 {
            let msg = format!("option {name}={value} rejected: {}", lib.error_string(rc));
            if *fatal {
                return Err(msg);
            }
            warnings.push(msg);
        }
    }
    Ok(warnings)
}
