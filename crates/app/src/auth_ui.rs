//! الحساب والمزامنة (بطاقة تحقق موج 28fa0ca).
//!
//! الخادم Supabase على api.nuvio.tv بمفتاح منشور (publishable)
//! كما في موج؛ مسارات REST القياسية لـSupabase (غير حرفية في
//! كود موج، موثقة في بطاقة التحقق). الجلسة (access+refresh)
//! تُحفظ مشفرة بـKeystore عبر `secrets` قيمة واحدة
//! (`account.session`)؛ ملف `session.txt` الصريح القديم
//! يُرحَّل إليها مرة واحدة ثم يُحذف، ولا يعود إلا احتياطاً
//! موثّقاً عند تعذر التشفير حتى لا ينكسر تسجيل الدخول.
//! «المتابعة بدون حساب» محلية كما في موج.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use core_addons::json::Json;
use slint::ComponentHandle;

use crate::{AuthState, MainWindow, Phase1Nav, Phase1Screen};

pub(crate) const BASE: &str = "https://api.nuvio.tv";
// الخادم الاحتياطي كما في موج عند فشل الأصل (لا عند رفض
// بيانات الدخول، فالرفض جواب صحيح من الخادم).
const FALLBACK_BASE: &str = "https://api-two.nuvioapp.space";
// المفتاح المنشور الافتراضي من موج (publishable، ليس سراً).
// الملف يحمل المفتاح كاملاً ببادئته sb_publishable_ كما في
// موج حرفياً؛ إضافة البادئة هنا مرة ثانية كانت تفسده فيرفض
// الخادم كل دخول بـ401 (سبب «مشكلة الدخول» المؤكد عملياً).
pub(crate) const PUBLISHABLE: &str = include_str!("publishable_key.txt");

static SESSION: Mutex<Option<(String, String)>> = Mutex::new(None);
/// آخر تشخيص فشل دخول (خادم + رمز HTTP + أول 120 حرفاً من
/// رسالة الخادم بعد حذف الرموز) — بلا بريد ولا كلمة مرور.
static LAST_AUTH_DIAG: Mutex<String> = Mutex::new(String::new());

fn record_auth_diag(base: &str, raw: &str) {
    let server = if base == BASE { "الأساسي" } else { "البديل" };
    let mut clean: String = raw.chars().take(120).collect();
    for marker in ["access_token", "refresh_token", "Bearer "] {
        if let Some(i) = clean.find(marker) {
            clean.truncate(i);
        }
    }
    *LAST_AUTH_DIAG.lock().unwrap() = format!("تشخيص الدخول: الخادم {server} — {clean}");
}

fn session_path(dir: &PathBuf) -> PathBuf {
    dir.join("session.txt")
}

/// صيغة الجلسة المحفوظة كما كانت في `session.txt` تماماً:
/// سطر access ثم سطر refresh (قد يكون فارغاً).
fn parse_session(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    let access = lines.next()?;
    if access.is_empty() {
        return None;
    }
    Some((
        access.to_owned(),
        lines.next().unwrap_or_default().to_owned(),
    ))
}

fn save_session(dir: &PathBuf, access: &str, refresh: &str) {
    *SESSION.lock().unwrap() = Some((access.to_owned(), refresh.to_owned()));
    // مشفراً عبر Keystore، والتحقق بالقراءة الراجعة وحذف
    // الصريح داخل secrets؛ عند تعذر التشفير يقع احتياطها
    // الموثّق (session.txt صريح مؤقتاً يُرحَّل لاحقاً) فلا
    // يضيع تسجيل الدخول، والجلسة في الذاكرة تعمل في الحالين.
    let _ = crate::secrets::save_blob_with_fallback(
        crate::secrets::names::ACCOUNT_SESSION,
        &format!("{access}\n{refresh}"),
        &session_path(dir),
    );
}

pub fn access_token() -> Option<String> {
    SESSION.lock().unwrap().as_ref().map(|s| s.0.clone())
}

/// ترجمة خطأ الخادم إلى عربية مفهومة؛ النص الخام لا يظهر
/// للمستخدم (قد يحمل تفاصيل لا تفيده).
fn arabic_auth_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("invalid_credentials") || lower.contains("invalid login credentials") {
        "البريد الإلكتروني أو كلمة المرور غير صحيحة".to_owned()
    } else if lower.contains("email_not_confirmed") || lower.contains("email not confirmed") {
        "لم يُؤكَّد البريد الإلكتروني بعد؛ افتح رسالة التأكيد ثم حاول مجدداً".to_owned()
    } else if lower.contains("user_already_exists")
        || lower.contains("already registered")
        || lower.contains("already exists")
    {
        "يوجد حساب بهذا البريد الإلكتروني؛ سجّل الدخول بدل إنشاء حساب".to_owned()
    } else if lower.contains("weak_password") || lower.contains("password should be") {
        "كلمة المرور قصيرة؛ اختر كلمة مرور أطول".to_owned()
    } else if lower.contains("over_request_rate_limit")
        || lower.contains("rate limit")
        || lower.contains("too many")
    {
        "محاولات كثيرة؛ انتظر قليلاً ثم حاول مجدداً".to_owned()
    } else if lower.contains("invalid email") || lower.contains("unable to validate email") {
        "صيغة البريد الإلكتروني غير صحيحة".to_owned()
    } else if lower.contains("session:confirm-email") {
        "أُنشئ الحساب؛ افتح رسالة التأكيد في بريدك ثم سجّل الدخول".to_owned()
    } else if lower.contains("http 401") || lower.contains("unauthorized") {
        "رفض الخادم طلب الدخول؛ حدّث التطبيق وحاول مجدداً".to_owned()
    } else if lower.contains("http 5") {
        "الخادم لا يستجيب الآن؛ حاول بعد قليل".to_owned()
    } else {
        "تعذّر الاتصال بالخادم؛ تحقق من الإنترنت وحاول مجدداً".to_owned()
    }
}

/// هل يستحق الخطأ تجربة الخادم الاحتياطي؟ أخطاء الشبكة
/// و5xx نعم؛ رفض البيانات (400/401/422) جواب نهائي فلا.
fn worth_fallback(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    !lower.starts_with("session:")
        && !(lower.contains("http 400")
        || lower.contains("http 401")
        || lower.contains("http 403")
        || lower.contains("http 422"))
}

fn post_auth(base: &str, path: &str, body: &str) -> Result<(String, String), String> {
    let url = format!("{base}{path}");
    let text = core_net::post_json(
        &url,
        body,
        &[
            ("apikey", PUBLISHABLE),
            ("Authorization", &format!("Bearer {PUBLISHABLE}")),
        ],
    )
    .map_err(|e| {
        let raw = e.to_string();
        record_auth_diag(base, &raw);
        raw
    })?;
    parse_session_response(&text)
}

fn parse_session_response(text: &str) -> Result<(String, String), String> {
    let root = Json::parse(text).map_err(|e| e.to_string())?;
    let access = root
        .get("access_token")
        .and_then(Json::as_str)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            // إنشاء حساب مع تأكيد بريد يرجع مستخدماً بلا جلسة.
            if root.get("id").is_some() || root.get("email").is_some() {
                "SESSION:confirm-email".to_owned()
            } else {
                "SESSION:no-token".to_owned()
            }
        })?
        .to_owned();
    let refresh = root
        .get("refresh_token")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok((access, refresh))
}

fn auth_request(path: &str, email: &str, password: &str) -> Result<(String, String), String> {
    // مسافة زائدة من لوحة المفاتيح حول البريد كانت تُفشل
    // الدخول؛ كلمة المرور لا تُمسّ.
    let email = email.trim();
    let body = format!(
        "{{\"email\":\"{}\",\"password\":\"{}\"}}",
        core_services::json_escape(email),
        core_services::json_escape(password)
    );
    match post_auth(BASE, path, &body) {
        Ok(session) => Ok(session),
        Err(raw) if worth_fallback(&raw) => {
            post_auth(FALLBACK_BASE, path, &body).map_err(|_| arabic_auth_error(&raw))
        }
        Err(raw) => Err(arabic_auth_error(&raw)),
    }
}

/// تجديد جلسة محفوظة برمز التجديد؛ access ينتهي بعد نحو ساعة
/// فبدون هذا تموت المزامنة بصمت بعد أول دخول. فشل الشبكة
/// يُبقي الجلسة كما هي، ورفض الخادم الصريح يمسحها.
fn refresh_session(dir: &PathBuf) {
    let Some((_, refresh)) = SESSION.lock().unwrap().clone() else {
        return;
    };
    if refresh.is_empty() {
        return;
    }
    let body = format!(
        "{{\"refresh_token\":\"{}\"}}",
        core_services::json_escape(&refresh)
    );
    let path = "/auth/v1/token?grant_type=refresh_token";
    let result = match post_auth(BASE, path, &body) {
        Ok(session) => Ok(session),
        Err(raw) if worth_fallback(&raw) => post_auth(FALLBACK_BASE, path, &body),
        Err(raw) => Err(raw),
    };
    match result {
        Ok((access, new_refresh)) => {
            let refresh = if new_refresh.is_empty() { refresh } else { new_refresh };
            save_session(dir, &access, &refresh);
        }
        Err(raw) => {
            let lower = raw.to_ascii_lowercase();
            if lower.contains("http 400") || lower.contains("http 401") {
                *SESSION.lock().unwrap() = None;
                let _ = crate::secrets::delete(crate::secrets::names::ACCOUNT_SESSION);
                let _ = std::fs::remove_file(session_path(dir));
            }
        }
    }
}

/// سحب إضافات الحساب مع انتظار قصير لاستعادة الجلسة (كانت
/// الاستعادة والجلب يتسابقان فتضيع إضافات الحساب أحياناً،
/// وكان السحب يحجب مانيفستات المحلي تسلسلياً). يُستدعى على
/// خيط موازٍ فلا يحجب شيئاً؛ بلا حساب يرجع فارغاً بعد المهلة.
pub fn pull_addon_urls_wait() -> Vec<(bool, String)> {
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    while access_token().is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    pull_addon_urls()
}

/// سحب إضافات الملف 1 من المزامنة (جدول addons) وإرجاع روابطها.
pub fn pull_addon_urls() -> Vec<(bool, String)> {
    let Some(access) = access_token() else {
        return Vec::new();
    };
    let url = format!("{BASE}/rest/v1/addons?profile_id=eq.1&order=sort_order.asc&select=url,enabled");
    let Ok(text) = core_net::get_text_headers(
        &url,
        &[
            ("apikey", PUBLISHABLE),
            ("Authorization", &format!("Bearer {access}")),
        ],
    ) else {
        return Vec::new();
    };
    let Ok(root) = Json::parse(&text) else {
        return Vec::new();
    };
    root.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let url = item.get("url").and_then(Json::as_str)?.to_owned();
                    let enabled = item
                        .get("enabled")
                        .and_then(Json::as_bool)
                        .unwrap_or(true);
                    Some((enabled, url))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    // استعادة جلسة محفوظة: الصريح القديم إن وُجد يُقرأ فوراً
    // على خيط الواجهة كما كان (لا انتظار Keystore)، ثم خيط
    // خلفي يرحّله مشفراً ويحذفه؛ وإن غاب ينتظر الخيط جاهزية
    // طبقة الحفظ (JavaVM تصل غير متزامنة) حتى 15 ثانية كما
    // رابط البث ثم يقرأ المشفر. لا يُكتب فوق جلسة أحدث سجّلها
    // المستخدم أثناء الانتظار.
    if let Ok(text) = std::fs::read_to_string(session_path(&data_dir)) {
        if let Some(session) = parse_session(&text) {
            *SESSION.lock().unwrap() = Some(session);
        }
    }
    // جلسة صريحة قديمة موجودة: دخول مباشر بلا انتظار.
    if access_token().is_some() {
        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
    }
    let restore_dir = data_dir.clone();
    let weak_restore = ui.as_weak();
    std::thread::spawn(move || {
        let text = crate::secrets::load_blob_migrating(
            crate::secrets::names::ACCOUNT_SESSION,
            &session_path(&restore_dir),
            Duration::from_secs(15),
        );
        if let Some(session) = text.as_deref().and_then(parse_session) {
            let mut current = SESSION.lock().unwrap();
            if current.is_none() {
                *current = Some(session);
            }
        }
        // أصل شكوى «كلما أغلق التطبيق لزم تسجيل الدخول»: الجلسة
        // كانت تُستعاد في الذاكرة ولا يُنتقل من شاشة الدخول أبداً.
        if access_token().is_some() {
            let weak2 = weak_restore.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak2.upgrade() {
                    if ui.global::<Phase1Nav>().get_screen() == Phase1Screen::Auth {
                        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
                    }
                }
            });
        }
        // تجديد الجلسة المستعادة حتى لا تموت المزامنة بعد
        // انتهاء access (نحو ساعة) بصمت.
        refresh_session(&restore_dir);
    });

    let weak = ui.as_weak();
    let dir = data_dir.clone();
    ui.global::<AuthState>()
        .on_sign_in(move |email, password| {
            run_auth(weak.clone(), dir.clone(), email.to_string(), password.to_string(), false);
        });

    let weak = ui.as_weak();
    let dir = data_dir.clone();
    ui.global::<AuthState>()
        .on_create_account(move |email, password| {
            run_auth(weak.clone(), dir.clone(), email.to_string(), password.to_string(), true);
        });

    let weak = ui.as_weak();
    ui.global::<AuthState>().on_toggle_sign_up_mode(move || {
        if let Some(ui) = weak.upgrade() {
            let state = ui.global::<AuthState>();
            state.set_sign_up_mode(!state.get_sign_up_mode());
            state.set_error_text("".into());
        }
    });

    let weak = ui.as_weak();
    let dir = data_dir.clone();
    ui.global::<AuthState>().on_device_link(move || {
        run_device_link(weak.clone(), dir.clone());
    });
    ui.global::<AuthState>().on_cancel_device_link(move || {
        DEVICE_LINK_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
    });
}

fn run_auth(
    weak: slint::Weak<MainWindow>,
    dir: PathBuf,
    email: String,
    password: String,
    sign_up: bool,
) {
    if let Some(ui) = weak.upgrade() {
        ui.global::<AuthState>().set_busy(true);
    }
    std::thread::spawn(move || {
        let path = if sign_up {
            "/auth/v1/signup"
        } else {
            "/auth/v1/token?grant_type=password"
        };
        let result = auth_request(path, &email, &password);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<AuthState>();
                state.set_busy(false);
                match result {
                    Ok((access, refresh)) => {
                        save_session(&dir, &access, &refresh);
                        state.set_error_text("".into());
                        state.set_password("".into());
                        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
                    }
                    Err(msg) => {
                        // نص موج الحرفي عند الفشل، والتفاصيل للتشخيص.
                        let label = if sign_up {
                            "فشل إنشاء الحساب"
                        } else {
                            "فشل تسجيل الدخول"
                        };
                        let diag = LAST_AUTH_DIAG.lock().unwrap().clone();
                        state.set_error_text(
                            if diag.is_empty() {
                                format!("{label}: {msg}")
                            } else {
                                format!("{label}: {msg}\n{diag}")
                            }
                            .into(),
                        );
                    }
                }
            }
        });
    });
}

/// RPC على PostgREST بجلسة الحساب؛ الخطأ نصاً كما ورد ليُميَّز
/// رمز الخادم (مثل PGRST202 وأخطاء المشاهدة الجماعية).
pub(crate) fn rpc_result(name: &str, body: &str) -> Result<Json, String> {
    let access = access_token().ok_or_else(|| "لا جلسة حساب".to_owned())?;
    let url = format!("{BASE}/rest/v1/rpc/{name}");
    let text = core_net::post_json(
        &url,
        body,
        &[
            ("apikey", PUBLISHABLE),
            ("Authorization", &format!("Bearer {access}")),
        ],
    )
    .map_err(|e| e.to_string())?;
    Json::parse(&text).map_err(|e| e.to_string())
}

fn rpc(name: &str, body: &str) -> Option<Json> {
    rpc_result(name, body).ok()
}

fn esc(s: &str) -> String {
    core_services::json_escape(s)
}

/// سحب مكتبة الملف 1: (النوع، id، العنوان).
pub fn pull_library() -> Vec<(String, String, String)> {
    let Some(root) = rpc(
        "sync_pull_library",
        "{\"p_profile_id\":1,\"p_limit\":500,\"p_offset\":0}",
    ) else {
        return Vec::new();
    };
    root.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some((
                        item.get("content_type").and_then(Json::as_str)?.to_owned(),
                        item.get("content_id").and_then(Json::as_str)?.to_owned(),
                        item.get("name").and_then(Json::as_str).unwrap_or_default().to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// دفع المكتبة المحلية كاملة إلى المزامنة.
pub fn push_library(items: &[(String, String, String)]) {
    if access_token().is_none() {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let entries: Vec<String> = items
        .iter()
        .map(|(type_, id, title)| {
            format!(
                "{{\"content_id\":\"{}\",\"content_type\":\"{}\",\"name\":\"{}\",\"added_at\":{now}}}",
                esc(id),
                esc(type_),
                esc(title)
            )
        })
        .collect();
    let body = format!(
        "{{\"p_profile_id\":1,\"p_items\":[{}]}}",
        entries.join(",")
    );
    let _ = rpc("sync_push_library_items", &body);
}

/// سحب تقدم المشاهدة: (النوع، id، video_id، الموضع ms، المدة ms).
pub fn pull_progress() -> Vec<(String, String, String, i64, i64)> {
    let Some(root) = rpc(
        "sync_pull_watch_progress",
        "{\"p_profile_id\":1,\"p_limit\":200}",
    ) else {
        return Vec::new();
    };
    root.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some((
                        item.get("content_type").and_then(Json::as_str)?.to_owned(),
                        item.get("content_id").and_then(Json::as_str)?.to_owned(),
                        item.get("video_id").and_then(Json::as_str).unwrap_or_default().to_owned(),
                        item.get("position").and_then(Json::as_i64).unwrap_or(0),
                        item.get("duration").and_then(Json::as_i64).unwrap_or(0),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// دفع تقدم عمل واحد.
pub fn push_progress(type_: &str, id: &str, position_ms: i64, duration_ms: i64) {
    if access_token().is_none() || duration_ms <= 0 {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let body = format!(
        "{{\"p_profile_id\":1,\"p_entries\":[{{\"content_id\":\"{}\",\"content_type\":\"{}\",\"video_id\":\"{}\",\"position\":{position_ms},\"duration\":{duration_ms},\"last_watched\":{now},\"progress_key\":\"{}:{}\"}}]}}",
        esc(id),
        esc(type_),
        esc(id),
        esc(type_),
        esc(id)
    );
    let _ = rpc("sync_push_watch_progress", &body);
}

// ---------- الدخول عبر رابط الجهاز (بطاقة verify-mawj §1) ----------
// الزر كان معروضاً بلا ربط في Rust فلا يحدث شيء عند ضغطه.

static DEVICE_LINK_CANCEL: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut bytes);
    } else {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        bytes = seed.to_le_bytes().repeat(2)[..16].try_into().unwrap();
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

/// الرمز المعروض كما في موج: أول 6 أبجدي/رقمي كبيراً XXX-XXX.
fn display_code(user_code: &str) -> String {
    let clean: String = user_code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.len() == 6 {
        format!("{}-{}", &clean[..3], &clean[3..])
    } else {
        clean
    }
}

fn anon_post(path: &str, body: &str) -> Result<String, String> {
    core_net::post_json(
        &format!("{BASE}{path}"),
        body,
        &[
            ("apikey", PUBLISHABLE),
            ("Authorization", &format!("Bearer {PUBLISHABLE}")),
        ],
    )
    .map_err(|e| e.to_string())
}

fn run_device_link(weak: slint::Weak<MainWindow>, dir: PathBuf) {
    DEVICE_LINK_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Some(ui) = weak.upgrade() {
        let state = ui.global::<AuthState>();
        state.set_busy(true);
        state.set_error_text("".into());
        state.set_show_device_link(true);
        state.set_device_link_text("جارٍ إنشاء رمز الدخول…".into());
    }
    std::thread::spawn(move || {
        let outcome = device_link_flow(&weak);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<AuthState>();
                state.set_busy(false);
                match outcome {
                    Ok((access, refresh)) => {
                        save_session(&dir, &access, &refresh);
                        state.set_show_device_link(false);
                        state.set_error_text("".into());
                        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
                    }
                    Err(msg) => {
                        state.set_show_device_link(false);
                        state.set_error_text(msg.into());
                    }
                }
            }
        });
    });
}

fn device_link_flow(weak: &slint::Weak<MainWindow>) -> Result<(String, String), String> {
    let nonce = random_uuid();
    let body = format!(
        "{{\"p_device_nonce\":\"{nonce}\",\"p_redirect_base_url\":\"https://nuvio.tv/link\",\"p_device_name\":\"Mawj Rust\",\"p_device_type\":\"mobile\"}}"
    );
    let text = anon_post("/rest/v1/rpc/start_device_login_session", &body)
        .map_err(|raw| arabic_auth_error(&raw))?;
    let root = Json::parse(&text).map_err(|e| e.to_string())?;
    let first = root
        .as_array()
        .and_then(|items| items.first().cloned())
        .ok_or_else(|| "تعذّر الدخول عبر الرابط.".to_owned())?;
    let device_code = first
        .get("device_code")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    let user_code = first
        .get("user_code")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    let interval = first
        .get("poll_interval_seconds")
        .and_then(Json::as_i64)
        .unwrap_or(3)
        .clamp(2, 10) as u64;
    if device_code.is_empty() || user_code.is_empty() {
        return Err("تعذّر الدخول عبر الرابط.".to_owned());
    }
    let shown = format!(
        "افتح nuvio.tv/link وأدخل الرمز: {}\nبانتظار الموافقة…",
        display_code(&user_code)
    );
    let weak_ui = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak_ui.upgrade() {
            ui.global::<AuthState>().set_device_link_text(shown.into());
        }
    });
    // استطلاع حتى 120 محاولة ويتحمل 3 فشلات متتالية كما في موج.
    let mut failures = 0;
    for _ in 0..120 {
        if DEVICE_LINK_CANCEL.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("أُلغي الدخول عبر الرابط.".to_owned());
        }
        std::thread::sleep(Duration::from_secs(interval));
        let poll_body = format!(
            "{{\"p_code\":\"{}\",\"p_device_nonce\":\"{nonce}\"}}",
            esc(&device_code)
        );
        let poll = anon_post("/rest/v1/rpc/poll_tv_login_session", &poll_body)
            .and_then(|t| Json::parse(&t).map_err(|e| e.to_string()));
        let status = match poll {
            Ok(value) => {
                failures = 0;
                let item = value
                    .as_array()
                    .and_then(|items| items.first().cloned())
                    .unwrap_or(value);
                item.get("status")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_owned()
            }
            Err(_) => {
                failures += 1;
                if failures >= 3 {
                    return Err("تعذّر الدخول عبر الرابط.".to_owned());
                }
                continue;
            }
        };
        match status.as_str() {
            "pending" => continue,
            "approved" => {
                let exchange_body = format!(
                    "{{\"code\":\"{}\",\"device_nonce\":\"{nonce}\"}}",
                    esc(&device_code)
                );
                let text = anon_post("/functions/v1/tv-logins-exchange", &exchange_body)
                    .map_err(|raw| arabic_auth_error(&raw))?;
                return parse_session_response(&text)
                    .map_err(|_| "تعذّر الدخول عبر الرابط.".to_owned());
            }
            _ => return Err("انتهت صلاحية هذا الرمز.".to_owned()),
        }
    }
    Err("انتهت صلاحية هذا الرمز.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishable_key_has_single_prefix() {
        // انحدار: البادئة المكررة كانت ترفض كل دخول بـ401.
        assert!(PUBLISHABLE.starts_with("sb_publishable_"));
        assert!(!PUBLISHABLE[15..].starts_with("sb_publishable_"));
        assert_eq!(PUBLISHABLE.len(), 46);
        assert!(!PUBLISHABLE.contains(char::is_whitespace));
    }

    #[test]
    fn auth_errors_are_arabic_and_specific() {
        assert!(arabic_auth_error("HTTP 400: {\"error_code\":\"invalid_credentials\"}")
            .contains("غير صحيحة"));
        assert!(arabic_auth_error("HTTP 401: {\"message\":\"Unauthorized\"}")
            .contains("رفض الخادم"));
        assert!(arabic_auth_error("transport").contains("الإنترنت"));
    }

    #[test]
    fn fallback_only_for_network_or_server_errors() {
        assert!(!worth_fallback("HTTP 400: invalid_credentials"));
        assert!(!worth_fallback("HTTP 401: Unauthorized"));
        assert!(worth_fallback("HTTP 503: unavailable"));
        assert!(worth_fallback("transport error"));
    }

    #[test]
    fn device_code_display_format() {
        assert_eq!(display_code("ab12cd34"), "AB1-2CD");
        assert_eq!(display_code("a-b"), "AB");
    }

    #[test]
    fn session_response_parsing() {
        let ok = parse_session_response(
            "{\"access_token\":\"a\",\"refresh_token\":\"r\"}",
        )
        .unwrap();
        assert_eq!(ok, ("a".to_owned(), "r".to_owned()));
        assert!(parse_session_response("{\"access_token\":\"\"}").is_err());
    }
}
