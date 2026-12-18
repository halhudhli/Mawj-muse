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
// المفتاح المنشور الافتراضي من موج (publishable، ليس سراً).
pub(crate) const PUBLISHABLE: &str = concat!(
    "sb_publishable_",
    include_str!("publishable_key.txt")
);

static SESSION: Mutex<Option<(String, String)>> = Mutex::new(None);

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

fn auth_request(path: &str, email: &str, password: &str) -> Result<(String, String), String> {
    let body = format!(
        "{{\"email\":\"{}\",\"password\":\"{}\"}}",
        core_services::json_escape(email),
        core_services::json_escape(password)
    );
    let url = format!("{BASE}{path}");
    let text = core_net::post_json(
        &url,
        &body,
        &[
            ("apikey", PUBLISHABLE),
            ("Authorization", &format!("Bearer {PUBLISHABLE}")),
        ],
    )
    .map_err(|e| e.to_string())?;
    let root = Json::parse(&text).map_err(|e| e.to_string())?;
    let access = root
        .get("access_token")
        .and_then(Json::as_str)
        .ok_or_else(|| "رد بلا رمز جلسة".to_owned())?
        .to_owned();
    let refresh = root
        .get("refresh_token")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok((access, refresh))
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
    let restore_dir = data_dir.clone();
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
                        state.set_error_text(format!("{label}: {msg}").into());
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
