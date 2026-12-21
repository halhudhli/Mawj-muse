//! واجهة الأسرار الموحدة: مفاتيح الخدمات ورابط البث المباشر
//! وجلسة الحساب وروابط الإضافات المحفوظة محلياً (الأخيرتان
//! blob مشفر واحد لكل منهما مع ترحيل من ملفيهما الصريحين
//! واحتياط صريح موثّق عند تعذر Keystore، انظر أسفل).
//!
//! على أندرويد الحفظ الحقيقي في `SecureStore.java`: مفتاح
//! AES-256 داخل AndroidKeyStore وتشفير AES-GCM لكل قيمة،
//! والوصول من هنا عبر JNI بالكلاس المخزّن في nativeAttach
//! (لا FindClass بالاسم من خيط أصلي؛ انظر jni_player.rs).
//! لا قيمة في الكود ولا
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

use std::path::{Path, PathBuf};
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
    /// جلسة الحساب كاملة (access ثم refresh بسطرين) قيمة
    /// مشفرة واحدة عبر `save_blob_with_fallback`؛ كانت
    /// `session.txt` نصاً صريحاً وتُرحَّل منه مرة واحدة.
    pub const ACCOUNT_SESSION: &str = "account.session";
    /// قائمة الإضافات المحفوظة محلياً بصيغتها الحالية
    /// (`enabled\tmanifest_url` لكل سطر) قيمة مشفرة واحدة؛
    /// روابطها قد تحمل مفاتيح في query فتُعامل سراً. كانت
    /// `addons-store.txt` نصاً صريحاً وتُرحَّل منه مرة واحدة.
    pub const ADDONS_STORE: &str = "addons.store";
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

/// هل طبقة الحفظ جاهزة؟ على أندرويد يعني JavaVM والكلاس
/// المخزّن وصلا من nativeAttach وسياق SecureStore مضبوطاً؛
/// خارجها يعني مجلد البديل معروفاً.
pub fn available() -> bool {
    if cfg!(target_os = "android") {
        crate::jni_player::java_vm().is_some()
            && call_java_bool("available", "()Z", &[]).unwrap_or(false)
    } else {
        DATA_DIR.lock().unwrap().is_some()
    }
}

/// كاش ذاكرة للأسرار المفكوكة: كل get كان يفك تشفير
/// Keystore من جديد (صفوف إعدادات مقنّعة عند كل فتح صفحة).
/// الغياب لا يُكاش قبل جاهزية الطبقة حتى لا يتسمم الكاش
/// بقراءة مبكرة قبل وصول JavaVM.
static CACHE: Mutex<Option<std::collections::HashMap<String, Option<String>>>> =
    Mutex::new(None);

fn cache_get(name: &str) -> Option<Option<String>> {
    CACHE
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|map| map.get(name).cloned())
}

fn cache_put(name: &str, value: Option<String>) {
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(std::collections::HashMap::new)
        .insert(name.to_owned(), value);
}

/// قراءة سر بالاسم؛ الغائب أو المتعذر فكّه `None`.
pub fn get(name: &str) -> Option<String> {
    if !valid_name(name) {
        return None;
    }
    if let Some(cached) = cache_get(name) {
        return cached;
    }
    let value = if cfg!(target_os = "android") {
        call_java_get(name)
    } else {
        file_get(name)
    };
    if value.is_some() || available() {
        cache_put(name, value.clone());
    }
    value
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
        cache_put(name, Some(clean));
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
        cache_put(name, None);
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

// ---------- قيم متعددة الأسطر (blob) مع ترحيل من ملف صريح ----------
//
// الجلسة وقائمة الإضافات نص متعدد الأسطر/الجدولة، و`set`
// يرفض أحرف التحكم حمايةً لصيغة بديل سطح المكتب. الحل:
// ترميز hex للنص كاملاً قبل `set` وفكّه بعد `get`، فيبقى
// التشفير نفسه (AES-GCM بمفتاح Keystore وAAD هو الاسم) وقيمة
// واحدة ذرية لا نصفَي جلسة من زمنين مختلفين. الحجم يتضاعف
// فقط، وهو صغير (رمزان أو روابط إضافات).

/// تسلسل الحفظ والترحيل حتى لا يكتب ترحيلٌ قديم فوق حفظ أحدث
/// ولا يحذف ملفاً صريحاً كتبه حفظٌ احتياطي للتو.
static BLOB_LOCK: Mutex<()> = Mutex::new(());
/// أسماء لها خيط ترحيل جارٍ، حتى لا تتكدس خيوط منتظرة عند
/// تكرار التحميل وKeystore غير جاهز.
static MIGRATING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// انتظار جاهزية طبقة الحفظ حتى مهلة؛ لخيوط خلفية فقط.
pub fn wait_available(timeout: Duration) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if available() {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn hex_encode(text: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let nibble = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        }
    };
    let mut raw = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        raw.push((nibble(pair[0])? << 4) | nibble(pair[1])?);
    }
    String::from_utf8(raw).ok()
}

/// حفظ نص متعدد الأسطر مشفراً. النص الفارغ يعني الحذف
/// (قائمة إضافات فارغة لا قيمة لها تُحفظ).
pub fn set_blob(name: &str, text: &str) -> Result<(), String> {
    if text.is_empty() {
        return delete(name);
    }
    set(name, &hex_encode(text))
}

/// قراءة نص محفوظ بـ`set_blob`؛ الغائب أو التالف `None`.
pub fn get_blob(name: &str) -> Option<String> {
    hex_decode(&get(name)?)
}

fn legacy_tmp_path(legacy: &Path) -> PathBuf {
    let mut name = legacy
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    legacy.with_file_name(name)
}

fn remove_legacy(legacy: &Path) {
    let _ = std::fs::remove_file(legacy);
    let _ = std::fs::remove_file(legacy_tmp_path(legacy));
}

/// كتابة الملف الصريح الاحتياطي ذرياً (مؤقت ثم إعادة تسمية)
/// وبصلاحيات مالك فقط حيث يدعمها النظام؛ لا نصف ملف عند
/// انقطاع أثناء الكتابة.
fn write_legacy_atomic(legacy: &Path, text: &str) -> bool {
    if let Some(parent) = legacy.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let tmp = legacy_tmp_path(legacy);
    if std::fs::write(&tmp, text).is_err() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&tmp, legacy).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// حفظ blob مشفراً مع احتياط موثّق: إن تعذّر التشفير (Keystore
/// غير جاهز بعد أو فشل الحفظ/التحقق بالقراءة الراجعة) يُكتب
/// النص في الملف الصريح القديم نفسه حتى لا ينكسر تسجيل
/// الدخول أو تضيع الإضافات، ويُرحَّل عند أول تحميل لاحق
/// تنجح فيه الطبقة. عند نجاح التشفير يُحذف الصريح. يعيد
/// `true` إن حُفظ مشفراً، و`false` إن وقع الاحتياط الصريح
/// (أو فشل حتى هو، فتبقى القيمة في ذاكرة العملية فقط).
pub fn save_blob_with_fallback(name: &str, text: &str, legacy: &Path) -> bool {
    let _guard = BLOB_LOCK.lock().unwrap();
    if text.is_empty() {
        if delete(name).is_ok() {
            remove_legacy(legacy);
            return true;
        }
        // ملف صريح فارغ علامة «لا شيء» تتقدم على مشفر قديم
        // عند التحميل حتى ينجح حذف المشفر في الترحيل.
        let _ = write_legacy_atomic(legacy, "");
        return false;
    }
    if set_blob(name, text).is_ok() && get_blob(name).as_deref() == Some(text) {
        remove_legacy(legacy);
        true
    } else {
        let _ = write_legacy_atomic(legacy, text);
        false
    }
}

/// ترحيل الملف الصريح إلى المشفر؛ يُستدعى وBLOB_LOCK ممسوك
/// ويعيد قراءة الملف لحظتها فلا يرحّل نسخة قديمة التقطها
/// خيط التحميل قبل حفظ أحدث.
fn migrate_legacy_locked(name: &str, legacy: &Path) {
    let Ok(text) = std::fs::read_to_string(legacy) else {
        return; // حُذف أو استُبدل بمشفر أثناء الانتظار.
    };
    if text.is_empty() {
        if delete(name).is_ok() {
            remove_legacy(legacy);
        }
        return;
    }
    if set_blob(name, &text).is_ok() && get_blob(name).as_deref() == Some(text.as_str()) {
        remove_legacy(legacy);
    }
    // الفشل يبقي الصريح كما هو؛ التحميل القادم يعيد المحاولة.
}

/// تحميل blob مع ترحيل سلس من الملف الصريح القديم:
///
/// - وُجد الصريح: يُعاد فوراً كما هو (تسجيل الدخول والإضافات
///   يعملان من أول لحظة) ويُرحَّل على خيط خلفي ينتظر جاهزية
///   Keystore حتى `wait` ثم يعيد حفظه مشفراً ويحذف الصريح.
///   وجود الصريح مع مشفر يعني الصريح أحدث (كتبه احتياط
///   `save_blob_with_fallback` بعد تعذر التشفير) أو نسخة
///   مطابقة لم يُحذف ملفها، فتقديمه آمن في الحالين.
/// - غاب الصريح: تُنتظر الجاهزية حتى `wait` ثم يُقرأ المشفر؛
///   لذلك هذا المسار لخيط خلفي فقط لا لخيط الواجهة (كما
///   `load_livetv` مع رابط البث).
///
/// غياب الاثنين أو تعذر فك المشفر يعيد `None` فيُعامل غياباً
/// (إعادة تسجيل دخول / قائمة فارغة) كما بقية الأسرار.
pub fn load_blob_migrating(name: &str, legacy: &Path, wait: Duration) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(legacy) {
        let spawn = {
            let mut migrating = MIGRATING.lock().unwrap();
            if migrating.iter().any(|n| n == name) {
                false
            } else {
                migrating.push(name.to_owned());
                true
            }
        };
        if spawn {
            let name = name.to_owned();
            let legacy = legacy.to_path_buf();
            std::thread::spawn(move || {
                if wait_available(wait) {
                    let _guard = BLOB_LOCK.lock().unwrap();
                    migrate_legacy_locked(&name, &legacy);
                }
                MIGRATING.lock().unwrap().retain(|n| n != &name);
            });
        }
        return Some(text);
    }
    let _ = wait_available(wait);
    get_blob(name)
}

// ---------- JNI إلى SecureStore.java ----------
//
// عبر الكلاس المخزّن في nativeAttach حصراً: FindClass بالاسم
// من خيط أصلي لا يجد كلاسات التطبيق فيموت الحفظ صامتاً.

fn call_java_get(name: &str) -> Option<String> {
    crate::jni_player::with_stored_class(
        crate::jni_player::JavaClass::SecureStore,
        |env, class| {
            let jname = env.new_string(name).ok()?;
            let result = env.call_static_method(
                class,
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
        },
    )?
}

/// استدعاء دالة Java ثابتة تعيد boolean ووسائطها نصوص.
fn call_java_bool(method: &str, signature: &str, args: &[&str]) -> Option<bool> {
    crate::jni_player::with_stored_class(
        crate::jni_player::JavaClass::SecureStore,
        |env, class| {
            let mut jstrings = Vec::with_capacity(args.len());
            for arg in args {
                jstrings.push(env.new_string(arg).ok()?);
            }
            let jobjects: Vec<JObject> = jstrings.into_iter().map(JObject::from).collect();
            let jvalues: Vec<JValue> = jobjects.iter().map(JValue::Object).collect();
            let result = env.call_static_method(class, method, signature, &jvalues);
            let _ = env.exception_clear();
            result.ok()?.z().ok()
        },
    )?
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
