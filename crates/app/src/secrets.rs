//! واجهة الأسرار الموحدة: مفاتيح الخدمات ورابط البث المباشر.
//!
//! على أندرويد الحفظ الحقيقي في `SecureStore.java`: مفتاح
//! AES-256 داخل AndroidKeyStore وتشفير AES-GCM لكل قيمة،
//! والوصول من هنا عبر JNI بالاسم فقط. لا قيمة في الكود ولا
//! في السجلات؛ التشخيص طول فقط، والعرض مقنّع أول 4 وآخر 4
//! كما في بلوك مفتاح Gemini في موج (بطاقة verify-mawj §6).
//!
//! دفعات الخدمات اللاحقة تقرأ من هنا فقط (`service_secret`
//! أو الدوال المسماة) ولا تعرف Keystore ولا JNI. خارج أندرويد
//! (معاينة سطح مكتب فقط) بديل ملف خاص بصلاحيات 0600؛ ليس
//! مسار التابلت ولا يُدّعى أنه آمن بمستوى Keystore.
//!
//! TODO(تحقق): مواضع إدخال Trakt/Simkl/AniList/MDBList في
//! موج (OAuth أم إدخال يدوي) لم تُتحقق من الكود؛ الإدخال
//! اليدوي هنا بطلب الدفعة، ومكان Gemini مؤكد (§6).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use jni::objects::{JObject, JString, JValue};

/// أسماء الأسرار الثابتة؛ هي نفسها معرّفات صفوف الإعدادات
/// حيث وُجد صف، حتى لا تتفرع التسميات.
pub mod names {
    pub const LIVETV_URL: &str = "livetv.url";
    pub const LIVETV_EPG_URL: &str = "livetv.epg_urls";
    pub const TMDB_API_KEY: &str = "tmdb.api_key";
    pub const MDBLIST_API_KEY: &str = "mdblist.api_key";
    pub const OMDB_API_KEY: &str = "omdb.api_key";
    pub const TRAKT_CLIENT_ID: &str = "trakt.client_id";
    pub const TRAKT_ACCESS_TOKEN: &str = "trakt.access_token";
    pub const SIMKL_CLIENT_ID: &str = "simkl.client_id";
    pub const SIMKL_ACCESS_TOKEN: &str = "simkl.access_token";
    pub const ANILIST_ACCESS_TOKEN: &str = "anilist.access_token";
    pub const GEMINI_API_KEY: &str = "gemini.api_key";
    /// مفتاح ديبريد عام واحد مؤقتاً؛ موج يحفظ لكل مزوّد على
    /// حدة (`debrid:<id>` في مزامنة بيانات الاعتماد، §2).
    /// TODO(تحقق): قائمة المزوّدين وصفوفهم قبل التفصيل.
    pub const DEBRID_API_KEY: &str = "debrid.api_key";
}

/// مجلد البيانات لبديل سطح المكتب فقط؛ على أندرويد لا يُستخدم.
static DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
/// تسلسل قراءة/تعديل/كتابة ملف البديل.
static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn init(data_dir: PathBuf) {
    *DATA_DIR.lock().unwrap() = Some(data_dir);
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

/// قيمة صالحة للحفظ: غير فارغة بعد التشذيب وبلا أحرف تحكم
/// (سطر جديد/جدولة يكسر صيغة البديل ولا معنى له في مفتاح).
fn clean_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(trimmed.to_owned())
}

/// تقنيع العرض: أول 4 وآخر 4 كما موج Gemini؛ القصير (8 أو
/// أقل) يُخفى كله حتى لا يكشف التقنيع القيمة كاملة.
pub fn mask_value(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// هل طبقة الحفظ جاهزة؟ على أندرويد يعني JavaVM وصلت من
/// تهيئة المشغّل وسياق SecureStore مضبوطاً؛ خارجها يعني
/// مجلد البديل معروفاً.
pub fn available() -> bool {
    if cfg!(target_os = "android") {
        crate::jni_player::java_vm().is_some()
            && call_java_bool("available", "()Z", &[]).unwrap_or(false)
    } else {
        DATA_DIR.lock().unwrap().is_some()
    }
}

/// قراءة سر بالاسم؛ الغائب أو المتعذر فكّه `None`.
pub fn get(name: &str) -> Option<String> {
    if !valid_name(name) {
        return None;
    }
    if cfg!(target_os = "android") {
        call_java_get(name)
    } else {
        file_get(name)
    }
}

/// قراءة تنتظر جاهزية طبقة أندرويد حتى مهلة؛ لخيوط خلفية
/// عند الإقلاع (تهيئة المشغّل غير متزامنة بعد حزمة CA) فقط،
/// لا لخيط الواجهة.
pub fn get_blocking(name: &str, timeout: Duration) -> Option<String> {
    if !cfg!(target_os = "android") {
        return get(name);
    }
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if available() {
            return get(name);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// حفظ سر بالاسم. الخطأ نص عربي عام بلا أي جزء من القيمة.
pub fn set(name: &str, value: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err("اسم الحفظ غير صالح.".to_owned());
    }
    let Some(clean) = clean_value(value) else {
        return Err("لم يُدخل شيء صالح للحفظ.".to_owned());
    };
    let ok = if cfg!(target_os = "android") {
        call_java_bool(
            "set",
            "(Ljava/lang/String;Ljava/lang/String;)Z",
            &[name, &clean],
        )
        .unwrap_or(false)
    } else {
        file_set(name, &clean)
    };
    if ok {
        Ok(())
    } else {
        Err("تعذّر الحفظ الآمن على هذا الجهاز.".to_owned())
    }
}

/// حذف سر بالاسم؛ غيابه نجاح.
pub fn delete(name: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err("اسم الحفظ غير صالح.".to_owned());
    }
    let ok = if cfg!(target_os = "android") {
        call_java_bool("delete", "(Ljava/lang/String;)Z", &[name]).unwrap_or(false)
    } else {
        file_delete(name)
    };
    if ok {
        Ok(())
    } else {
        Err("تعذّر حذف القيمة المحفوظة.".to_owned())
    }
}

/// العرض المقنّع للمحفوظ إن وُجد.
pub fn masked(name: &str) -> Option<String> {
    get(name).map(|value| mask_value(&value))
}

/// سطر تشخيص آمن: الاسم والطول فقط، أبداً القيمة.
pub fn diagnostic(name: &str) -> String {
    match get(name) {
        Some(value) => format!("{name}: محفوظ، الطول {}", value.chars().count()),
        None => format!("{name}: غير محفوظ"),
    }
}

/// سر خدمة جاهز لبناة طلبات core-services (Debug مقنّع هناك).
pub fn service_secret(name: &str) -> Option<core_services::Secret> {
    get(name).map(|value| core_services::Secret::new(&value))
}

pub fn livetv_url() -> Option<String> {
    get(names::LIVETV_URL)
}

pub fn gemini_key() -> Option<core_services::Secret> {
    service_secret(names::GEMINI_API_KEY)
}

pub fn tmdb_key() -> Option<core_services::Secret> {
    service_secret(names::TMDB_API_KEY)
}

// ---------- JNI إلى SecureStore.java ----------

const SECURE_STORE_CLASS: &str = "com/luxo/stream/rust/SecureStore";

fn call_java_get(name: &str) -> Option<String> {
    let vm = crate::jni_player::java_vm()?;
    let mut env = vm.attach_current_thread_as_daemon().ok()?;
    let jname = env.new_string(name).ok()?;
    let result = env.call_static_method(
        SECURE_STORE_CLASS,
        "get",
        "(Ljava/lang/String;)Ljava/lang/String;",
        &[JValue::Object(&JObject::from(jname))],
    );
    let _ = env.exception_clear();
    let object = result.ok()?.l().ok()?;
    if object.is_null() {
        return None;
    }
    let jstring = JString::from(object);
    env.get_string(&jstring)
        .map(|value| -> String { value.into() })
        .ok()
        .filter(|value| !value.is_empty())
}

/// استدعاء دالة Java ثابتة تعيد boolean ووسائطها نصوص.
fn call_java_bool(method: &str, signature: &str, args: &[&str]) -> Option<bool> {
    let vm = crate::jni_player::java_vm()?;
    let mut env = vm.attach_current_thread_as_daemon().ok()?;
    let mut jstrings = Vec::with_capacity(args.len());
    for arg in args {
        jstrings.push(env.new_string(arg).ok()?);
    }
    let jobjects: Vec<JObject> = jstrings.into_iter().map(JObject::from).collect();
    let jvalues: Vec<JValue> = jobjects.iter().map(JValue::Object).collect();
    let result = env.call_static_method(SECURE_STORE_CLASS, method, signature, &jvalues);
    let _ = env.exception_clear();
    result.ok()?.z().ok()
}

// ---------- بديل سطح المكتب (ليس مسار التابلت) ----------

fn fallback_path() -> Option<PathBuf> {
    DATA_DIR
        .lock()
        .unwrap()
        .as_ref()
        .map(|dir| dir.join("secrets-dev.txt"))
}

fn file_read_all() -> Vec<(String, String)> {
    let Some(path) = fallback_path() else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let (name, value) = line.split_once('\t')?;
                    Some((name.to_owned(), value.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn file_write_all(entries: &[(String, String)]) -> bool {
    let Some(path) = fallback_path() else {
        return false;
    };
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let text: String = entries
        .iter()
        .map(|(name, value)| format!("{name}\t{value}\n"))
        .collect();
    // كتابة بصلاحيات مالك فقط حيث يدعمها النظام؛ ملف قائم
    // بصلاحيات أوسع يُضيَّق بعد الكتابة أيضاً.
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()));
        if written.is_err() {
            return false;
        }
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        true
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&path, text).is_ok()
    }
}

fn file_get(name: &str) -> Option<String> {
    let _guard = FILE_LOCK.lock().unwrap();
    file_read_all()
        .into_iter()
        .find(|(entry_name, _)| entry_name == name)
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
}

fn file_set(name: &str, value: &str) -> bool {
    let _guard = FILE_LOCK.lock().unwrap();
    let mut entries = file_read_all();
    entries.retain(|(entry_name, _)| entry_name != name);
    entries.push((name.to_owned(), value.to_owned()));
    file_write_all(&entries)
}

fn file_delete(name: &str) -> bool {
    let _guard = FILE_LOCK.lock().unwrap();
    let mut entries = file_read_all();
    entries.retain(|(entry_name, _)| entry_name != name);
    file_write_all(&entries)
}
