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
use std::sync::{Arc, Condvar, Mutex};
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

/// جلسة حساب واحدة بحالة واضحة (إصلاح سحب الإضافات 164):
/// الاستعادة والدخول والتجديد كلها تمر من هذه البوابة، فلا
/// يسابق سحبٌ تجديداً ولا يستخدم رمزاً منتهياً بصمت.
#[derive(Clone)]
pub(crate) struct Session {
    pub access: String,
    pub refresh: String,
    /// وقت انتهاء access (ثوانٍ Unix) من expires_in أو من
    /// حقل exp داخل JWT نفسه للجلسات القديمة المحفوظة.
    pub expires_at: Option<i64>,
}

enum GateState {
    /// الاستعادة من التخزين لم تنتهِ بعد.
    Restoring,
    NoSession,
    Ready(Session),
}

static SESSION_GATE: Mutex<GateState> = Mutex::new(GateState::Restoring);
static SESSION_GATE_CV: Condvar = Condvar::new();
/// يسلّسل التجديد: خيط واحد يجدّد والباقي ينتظر نتيجته.
static REFRESH_LOCK: Mutex<()> = Mutex::new(());
static AUTH_DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// خطأ مزامنة مهيكل بدل ابتلاع الفشل في قائمة فارغة؛
/// تشخيصه عربي وبلا أي رمز أو جسم رد من الخادم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    NoSession,
    SessionExpired,
    Http(u16),
    Network,
    Parse,
}

impl SyncError {
    pub fn diag(&self) -> String {
        match self {
            SyncError::NoSession => "تشخيص مزامنة الإضافات: لا جلسة حساب".to_owned(),
            SyncError::SessionExpired => {
                "تشخيص مزامنة الإضافات: انتهت الجلسة ورفض الخادم تجديدها؛ يلزم تسجيل الدخول مجدداً".to_owned()
            }
            SyncError::Http(code) => {
                format!("تشخيص مزامنة الإضافات: رفض الخادم الطلب (HTTP {code})")
            }
            SyncError::Network => {
                "تشخيص مزامنة الإضافات: تعذّر الاتصال بالخادم".to_owned()
            }
            SyncError::Parse => {
                "تشخيص مزامنة الإضافات: رد الخادم غير مفهوم".to_owned()
            }
        }
    }
}

/// تصنيف خطأ خام من طبقة الشبكة («HTTP 401: …» أو نقل).
fn classify_raw(raw: &str) -> SyncError {
    let lower = raw.to_ascii_lowercase();
    if let Some(pos) = lower.find("http ") {
        let digits: String = lower[pos + 5..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(code) = digits.parse::<u16>() {
            return SyncError::Http(code);
        }
    }
    SyncError::Network
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// التجديد استباقي: قبل الانتهاء بدقيقة لا بعده.
fn needs_refresh(expires_at: Option<i64>, now: i64) -> bool {
    matches!(expires_at, Some(exp) if exp - now <= 60)
}

/// فك base64url بلا مكتبة (حمولة JWT فقط).
fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes = input.trim_end_matches('=').as_bytes();
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &c in bytes {
        acc = (acc << 6) | val(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// وقت انتهاء access من حقل exp في JWT إن كان JWT أصلاً.
fn jwt_exp(access: &str) -> Option<i64> {
    let payload = access.split('.').nth(1)?;
    let decoded = base64url_decode(payload)?;
    let root = Json::parse(std::str::from_utf8(&decoded).ok()?).ok()?;
    root.get("exp").and_then(Json::as_i64)
}

/// إشعار «الجلسة جاهزة»: يُطلق عند الاستعادة والدخول الجديد
/// وربط الجهاز، والتسجيل بعد الجاهزية يُستدعى فوراً حتى لا
/// يضيع الإطلاق إن سبقت الاستعادةُ ربطَ الواجهات.
struct SessionReadyBus {
    inner: Mutex<BusInner>,
}

struct BusInner {
    callbacks: Vec<Arc<dyn Fn() + Send + Sync>>,
    ready: bool,
}

impl SessionReadyBus {
    const fn new() -> Self {
        SessionReadyBus {
            inner: Mutex::new(BusInner { callbacks: Vec::new(), ready: false }),
        }
    }

    fn register(&self, callback: Arc<dyn Fn() + Send + Sync>) {
        let fire_now = {
            let mut inner = self.inner.lock().unwrap();
            inner.callbacks.push(callback.clone());
            inner.ready
        };
        if fire_now {
            callback();
        }
    }

    fn fire(&self) {
        let callbacks = {
            let mut inner = self.inner.lock().unwrap();
            inner.ready = true;
            inner.callbacks.clone()
        };
        for callback in callbacks {
            callback();
        }
    }

    fn reset(&self) {
        self.inner.lock().unwrap().ready = false;
    }
}

static SESSION_READY: SessionReadyBus = SessionReadyBus::new();

/// تسجيل عمل يُطلق عند كل جاهزية جلسة (سحب إضافات الحساب).
pub fn on_session_ready(callback: impl Fn() + Send + Sync + 'static) {
    SESSION_READY.register(Arc::new(callback));
}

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

/// صيغة الجلسة المحفوظة: سطر access ثم refresh ثم expires_at
/// (السطر الثالث جديد؛ غيابه في الجلسات القديمة يُعوَّض بقراءة
/// exp من JWT نفسه فلا تُعامل المنتهية كصالحة).
fn parse_session(text: &str) -> Option<Session> {
    let mut lines = text.lines();
    let access = lines.next()?;
    if access.is_empty() {
        return None;
    }
    let refresh = lines.next().unwrap_or_default().to_owned();
    let expires_at = lines
        .next()
        .and_then(|line| line.trim().parse::<i64>().ok())
        .or_else(|| jwt_exp(access));
    Some(Session {
        access: access.to_owned(),
        refresh,
        expires_at,
    })
}

fn serialize_session(session: &Session) -> String {
    format!(
        "{}\n{}\n{}",
        session.access,
        session.refresh,
        session.expires_at.map(|e| e.to_string()).unwrap_or_default()
    )
}

/// تثبيت جلسة في البوابة وحفظها مشفرة؛ `notify` عند الاستعادة
/// والدخول الجديد وربط الجهاز فقط، لا عند كل تجديد (حتى لا
/// يدور السحب على نفسه). الحفظ عبر Keystore واحتياطه الموثّق
/// في secrets كما كان.
fn set_session(dir: &PathBuf, session: Session, notify: bool) {
    {
        let mut gate = SESSION_GATE.lock().unwrap();
        *gate = GateState::Ready(session.clone());
    }
    SESSION_GATE_CV.notify_all();
    let _ = crate::secrets::save_blob_with_fallback(
        crate::secrets::names::ACCOUNT_SESSION,
        &serialize_session(&session),
        &session_path(dir),
    );
    if notify {
        SESSION_READY.fire();
    }
}

fn clear_session(dir: &PathBuf) {
    {
        let mut gate = SESSION_GATE.lock().unwrap();
        *gate = GateState::NoSession;
    }
    SESSION_GATE_CV.notify_all();
    SESSION_READY.reset();
    let _ = crate::secrets::delete(crate::secrets::names::ACCOUNT_SESSION);
    let _ = std::fs::remove_file(session_path(dir));
}

fn mark_no_session() {
    let mut gate = SESSION_GATE.lock().unwrap();
    if matches!(*gate, GateState::Restoring) {
        *gate = GateState::NoSession;
        drop(gate);
        SESSION_GATE_CV.notify_all();
    }
}

fn current_session() -> Option<Session> {
    match &*SESSION_GATE.lock().unwrap() {
        GateState::Ready(session) => Some(session.clone()),
        _ => None,
    }
}

/// انتظار انتهاء الاستعادة (حتى 15 ثانية كمهلة Keystore) ثم
/// إرجاع الجلسة إن وُجدت؛ بلا هذا كان السحب يسبق الاستعادة
/// أو يسبق التجديد فيرجع 401 يُبتلع (سبب 164).
fn wait_session() -> Option<Session> {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    let mut gate = SESSION_GATE.lock().unwrap();
    loop {
        match &*gate {
            GateState::Ready(session) => return Some(session.clone()),
            GateState::NoSession => return None,
            GateState::Restoring => {
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    return None;
                }
                let (guard, _) = SESSION_GATE_CV.wait_timeout(gate, remaining).unwrap();
                gate = guard;
            }
        }
    }
}

pub fn access_token() -> Option<String> {
    current_session().map(|s| s.access)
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

fn post_auth(base: &str, path: &str, body: &str) -> Result<Session, String> {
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

fn parse_session_response(text: &str) -> Result<Session, String> {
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
    // expires_in من الخادم أولاً، وإلا exp داخل JWT.
    let expires_at = root
        .get("expires_in")
        .and_then(Json::as_i64)
        .filter(|secs| *secs > 0)
        .map(|secs| now_secs() + secs)
        .or_else(|| jwt_exp(&access));
    Ok(Session { access, refresh, expires_at })
}

fn auth_request(path: &str, email: &str, password: &str) -> Result<Session, String> {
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

/// تجديد الجلسة عند الحاجة، مسلسلاً بخيط واحد: من يصل ثانياً
/// يجد الرمز الجديد جاهزاً فلا يجدّد مرتين (رمز التجديد يُدوَّر
/// عند كل استعمال فالتجديد المزدوج يقتل الجلسة). `force` بعد
/// 401 فعلي، و`seen_access` الرمز الذي رُفض: إن تغيّر فغيرنا
/// جدّد already. فشل الشبكة يُبقي الجلسة، ورفض الخادم الصريح
/// (400/401) يمسحها ويُرجع خطأ مهيكلاً لا صمتاً.
fn refresh_if_needed(force: bool, seen_access: Option<&str>) -> Result<Session, SyncError> {
    let _guard = REFRESH_LOCK.lock().unwrap();
    let session = wait_session().ok_or(SyncError::NoSession)?;
    if force {
        if let Some(seen) = seen_access {
            if seen != session.access {
                return Ok(session);
            }
        }
    } else if !needs_refresh(session.expires_at, now_secs()) {
        return Ok(session);
    }
    if session.refresh.is_empty() {
        return Err(SyncError::SessionExpired);
    }
    let dir = AUTH_DATA_DIR
        .lock()
        .unwrap()
        .clone()
        .ok_or(SyncError::NoSession)?;
    let body = format!(
        "{{\"refresh_token\":\"{}\"}}",
        core_services::json_escape(&session.refresh)
    );
    let path = "/auth/v1/token?grant_type=refresh_token";
    let result = match post_auth(BASE, path, &body) {
        Ok(new_session) => Ok(new_session),
        Err(raw) if worth_fallback(&raw) => post_auth(FALLBACK_BASE, path, &body),
        Err(raw) => Err(raw),
    };
    match result {
        Ok(mut new_session) => {
            if new_session.refresh.is_empty() {
                new_session.refresh = session.refresh.clone();
            }
            set_session(&dir, new_session.clone(), false);
            Ok(new_session)
        }
        Err(raw) => {
            let error = classify_raw(&raw);
            if matches!(error, SyncError::Http(400) | SyncError::Http(401)) {
                clear_session(&dir);
                Err(SyncError::SessionExpired)
            } else {
                Err(error)
            }
        }
    }
}

/// رمز صالح الآن: ينتظر الاستعادة، ويجدّد استباقياً قرب
/// الانتهاء. إن فشل التجديد شبكياً والرمز لم ينتهِ بعد يُستعمل
/// كما هو؛ المنتهي فعلاً لا يُرسل أبداً.
fn valid_access_token() -> Result<String, SyncError> {
    let session = wait_session().ok_or(SyncError::NoSession)?;
    if !needs_refresh(session.expires_at, now_secs()) {
        return Ok(session.access);
    }
    match refresh_if_needed(false, None) {
        Ok(new_session) => Ok(new_session.access),
        Err(error) => {
            if matches!(session.expires_at, Some(exp) if exp > now_secs()) {
                Ok(session.access)
            } else {
                Err(error)
            }
        }
    }
}

/// تنفيذ طلب حساب برمز صالح؛ عند 401 تجديد واحد وإعادة واحدة
/// فقط، ثم خطأ مهيكل. القلب عام ليُختبر بمزيفات بلا شبكة.
fn execute_with_auth<T, G, R, F>(
    mut token: G,
    mut refresh: R,
    mut op: F,
) -> Result<T, SyncError>
where
    G: FnMut() -> Result<String, SyncError>,
    R: FnMut(&str) -> Result<String, SyncError>,
    F: FnMut(&str) -> Result<T, String>,
{
    let access = token()?;
    match op(&access) {
        Ok(value) => Ok(value),
        Err(raw) if classify_raw(&raw) == SyncError::Http(401) => {
            let renewed = refresh(&access)?;
            op(&renewed).map_err(|raw| classify_raw(&raw))
        }
        Err(raw) => Err(classify_raw(&raw)),
    }
}

/// طلب حساب (GET/POST مزامنة) عبر البوابة والتجديد والإعادة.
pub(crate) fn with_auth<T>(op: impl FnMut(&str) -> Result<T, String>) -> Result<T, SyncError> {
    execute_with_auth(
        valid_access_token,
        |seen| refresh_if_needed(true, Some(seen)).map(|s| s.access),
        op,
    )
}

/// سحب إضافات ملف من جدول addons بترتيب sort_order كما في
/// موج؛ النجاح قائمة (قد تكون فارغة فعلاً) والفشل خطأ مهيكل
/// يظهر تشخيصه، لا قائمة فارغة صامتة كما كان في 164.
pub fn pull_addon_urls(profile_id: i64) -> Result<Vec<(bool, String, Option<String>)>, SyncError> {
    let url = format!(
        "{BASE}/rest/v1/addons?profile_id=eq.{profile_id}&order=sort_order.asc&select=url,enabled,name"
    );
    let text = with_auth(|access| {
        core_net::get_text_headers(
            &url,
            &[
                ("apikey", PUBLISHABLE),
                ("Authorization", &format!("Bearer {access}")),
            ],
        )
        .map_err(|e| e.to_string())
    })?;
    let root = Json::parse(&text).map_err(|_| SyncError::Parse)?;
    let items = root.as_array().ok_or(SyncError::Parse)?;
    Ok(items
        .iter()
        .filter_map(|item| {
            let url = item.get("url").and_then(Json::as_str)?.to_owned();
            let enabled = item
                .get("enabled")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let name = item
                .get("name")
                .and_then(Json::as_str)
                .filter(|n| !n.is_empty())
                .map(|n| n.to_owned());
            Some((enabled, url, name))
        })
        .collect())
}

/// معرّف عميل ثابت للمزامنة كما في موج
/// (`nuvio-mobile-` + 32 حرفاً)، يُولَّد مرة ويُحفظ محلياً.
fn origin_client_id(dir: &PathBuf) -> String {
    let path = dir.join("sync-client-id.txt");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let existing = existing.trim().to_owned();
        if existing.starts_with("nuvio-mobile-") && existing.len() == 45 {
            return existing;
        }
    }
    let mut bytes = [0u8; 32];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut bytes);
    }
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let suffix: String = bytes
        .iter()
        .map(|b| CHARS[(*b % 36) as usize] as char)
        .collect();
    let id = format!("nuvio-mobile-{suffix}");
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&path, &id);
    id
}

/// دفع قائمة الإضافات الحالية إلى الحساب (sync_push_addons
/// كما في موج) بترتيبها sort_order. بلا جلسة خطأ NoSession
/// يبتلعه المستدعي بصمت لأن العمل المحلي مشروع.
pub fn push_addon_urls(
    profile_id: i64,
    items: &[(bool, String, Option<String>)],
) -> Result<(), SyncError> {
    let dir = AUTH_DATA_DIR
        .lock()
        .unwrap()
        .clone()
        .ok_or(SyncError::NoSession)?;
    let entries: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(index, (enabled, url, name))| {
            format!(
                "{{\"url\":\"{}\",\"name\":{},\"enabled\":{},\"sort_order\":{index}}}",
                esc(url),
                name.as_ref()
                    .map(|n| format!("\"{}\"", esc(n)))
                    .unwrap_or_else(|| "null".to_owned()),
                enabled
            )
        })
        .collect();
    let body = format!(
        "{{\"p_profile_id\":{profile_id},\"p_addons\":[{}],\"p_origin_client_id\":\"{}\"}}",
        entries.join(","),
        origin_client_id(&dir)
    );
    rpc_result("sync_push_addons", &body).map(|_| ()).map_err(|raw| {
        if raw.contains("لا جلسة") {
            SyncError::NoSession
        } else {
            classify_raw(&raw)
        }
    })
}

/// ملف شخصي من sync_pull_profiles كما في موج: رقمه
/// profile_index (1..6) وuses_primary_addons تعني أن ملفاً
/// ثانوياً يستخدم إضافات الملف الرئيسي ولا يدفع لها.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub index: i64,
    pub name: String,
    pub uses_primary_addons: bool,
}

static PROFILES: Mutex<Vec<Profile>> = Mutex::new(Vec::new());
static ACTIVE_PROFILE: Mutex<i64> = Mutex::new(1);

pub fn active_profile_id() -> i64 {
    *ACTIVE_PROFILE.lock().unwrap()
}

/// تعيين الملف النشط وحفظه محلياً ليبقى بعد الإغلاق.
pub fn set_active_profile_id(index: i64) {
    *ACTIVE_PROFILE.lock().unwrap() = index;
    if let Some(dir) = AUTH_DATA_DIR.lock().unwrap().clone() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("active-profile.txt"), index.to_string());
    }
}

/// resolveEffectiveProfileId بمعنى موج: 1 إن كان الملف
/// النشط ثانوياً يستخدم إضافات الرئيسي، وإلا رقم النشط.
fn resolve_effective_profile_id(active: i64, profiles: &[Profile]) -> i64 {
    if active != 1
        && profiles
            .iter()
            .any(|p| p.index == active && p.uses_primary_addons)
    {
        1
    } else {
        active
    }
}

pub fn effective_addon_profile_id() -> i64 {
    resolve_effective_profile_id(active_profile_id(), &PROFILES.lock().unwrap())
}

/// سحب الملفات الشخصية وتحديث الحالة؛ ملف نشط لم يعد في
/// القائمة يرجع إلى 1. الفشل خطأ مهيكل لا قائمة صامتة.
pub fn pull_profiles() -> Result<Vec<Profile>, SyncError> {
    let root = rpc_result("sync_pull_profiles", "{}")
        .map_err(|raw| classify_raw(&raw))?;
    let items = root.as_array().ok_or(SyncError::Parse)?;
    let profiles: Vec<Profile> = items
        .iter()
        .filter_map(|item| {
            let index = item
                .get("profile_index")
                .and_then(Json::as_i64)
                .or_else(|| item.get("id").and_then(Json::as_i64))?;
            Some(Profile {
                index,
                name: item
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                uses_primary_addons: item
                    .get("uses_primary_addons")
                    .and_then(Json::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect();
    *PROFILES.lock().unwrap() = profiles.clone();
    if !profiles.is_empty() && !profiles.iter().any(|p| p.index == active_profile_id()) {
        set_active_profile_id(1);
    }
    Ok(profiles)
}

pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    *AUTH_DATA_DIR.lock().unwrap() = Some(data_dir.clone());
    if let Ok(text) = std::fs::read_to_string(data_dir.join("active-profile.txt")) {
        if let Ok(index) = text.trim().parse::<i64>() {
            if (1..=6).contains(&index) {
                *ACTIVE_PROFILE.lock().unwrap() = index;
            }
        }
    }
    // استعادة جلسة محفوظة: الصريح القديم إن وُجد يُقرأ فوراً
    // على خيط الواجهة كما كان (لا انتظار Keystore)، ثم خيط
    // خلفي يرحّله مشفراً ويحذفه؛ وإن غاب ينتظر الخيط جاهزية
    // طبقة الحفظ (JavaVM تصل غير متزامنة) حتى 15 ثانية كما
    // رابط البث ثم يقرأ المشفر. البوابة تبقى «تستعيد» حتى
    // ينتهي الخيط، فتنتظره طلبات المزامنة بدل سباقه، ولا
    // يُكتب فوق جلسة أحدث سجّلها المستخدم أثناء الانتظار.
    let mut restored_plain = false;
    if let Ok(text) = std::fs::read_to_string(session_path(&data_dir)) {
        if let Some(session) = parse_session(&text) {
            let mut gate = SESSION_GATE.lock().unwrap();
            *gate = GateState::Ready(session);
            restored_plain = true;
        }
    }
    // جلسة صريحة قديمة موجودة: دخول مباشر بلا انتظار.
    if restored_plain {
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
        let restored = text.as_deref().and_then(parse_session);
        // لا كتابة فوق جلسة أحدث (دخول أثناء الانتظار): إن كانت
        // البوابة جاهزة أصلاً فهي الأحدث أو نفسها.
        let already_ready = current_session().is_some();
        match restored {
            Some(session) if !already_ready => {
                // إشعار الجاهزية يطلق سحب إضافات الحساب؛ السحب
                // نفسه يجدّد استباقياً إن قرب الانتهاء، فلا
                // تجديد موازٍ يسابقه كما كان في 164.
                set_session(&restore_dir, session, true);
            }
            Some(_) => SESSION_READY.fire(),
            None if !already_ready => mark_no_session(),
            None => {}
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
                    Ok(session) => {
                        // دخول جديد داخل الجلسة يطلق سحب الحساب
                        // فوراً، لا عند الإقلاع التالي فقط.
                        set_session(&dir, session, true);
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
    // كل RPC مزامنة يمر بالبوابة: رمز صالح أو تجديد استباقي،
    // وعند 401 تجديد واحد وإعادة واحدة (with_auth).
    let url = format!("{BASE}/rest/v1/rpc/{name}");
    let text = with_auth(|access| {
        core_net::post_json(
            &url,
            body,
            &[
                ("apikey", PUBLISHABLE),
                ("Authorization", &format!("Bearer {access}")),
            ],
        )
        .map_err(|e| e.to_string())
    })
    .map_err(|e| e.diag())?;
    Json::parse(&text).map_err(|e| e.to_string())
}

fn rpc(name: &str, body: &str) -> Option<Json> {
    rpc_result(name, body).ok()
}

fn esc(s: &str) -> String {
    core_services::json_escape(s)
}

/// سحب مكتبة الملف النشط: (النوع، id، العنوان).
pub fn pull_library() -> Vec<(String, String, String)> {
    let body = format!(
        "{{\"p_profile_id\":{},\"p_limit\":500,\"p_offset\":0}}",
        active_profile_id()
    );
    let Some(root) = rpc("sync_pull_library", &body) else {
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
        "{{\"p_profile_id\":{},\"p_items\":[{}]}}",
        active_profile_id(),
        entries.join(",")
    );
    let _ = rpc("sync_push_library_items", &body);
}

/// سحب تقدم المشاهدة: (النوع، id، video_id، الموضع ms، المدة ms).
pub fn pull_progress() -> Vec<(String, String, String, i64, i64)> {
    let body = format!(
        "{{\"p_profile_id\":{},\"p_limit\":200}}",
        active_profile_id()
    );
    let Some(root) = rpc("sync_pull_watch_progress", &body) else {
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
        "{{\"p_profile_id\":{},\"p_entries\":[{{\"content_id\":\"{}\",\"content_type\":\"{}\",\"video_id\":\"{}\",\"position\":{position_ms},\"duration\":{duration_ms},\"last_watched\":{now},\"progress_key\":\"{}:{}\"}}]}}",
        active_profile_id(),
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
                    Ok(session) => {
                        // دخول جديد داخل الجلسة يطلق سحب الحساب
                        // فوراً، لا عند الإقلاع التالي فقط.
                        set_session(&dir, session, true);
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

fn device_link_flow(weak: &slint::Weak<MainWindow>) -> Result<Session, String> {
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
            "{\"access_token\":\"a\",\"refresh_token\":\"r\",\"expires_in\":3600}",
        )
        .unwrap();
        assert_eq!(ok.access, "a");
        assert_eq!(ok.refresh, "r");
        assert!(ok.expires_at.is_some_and(|exp| exp > now_secs()));
        assert!(parse_session_response("{\"access_token\":\"\"}").is_err());
    }
    #[test]
    fn expired_token_needs_refresh_before_use() {
        // أصل 164: رمز منتهٍ كان يُرسل فيرجع 401 يُبتلع.
        assert!(needs_refresh(Some(1_000), 2_000));
        assert!(needs_refresh(Some(2_030), 2_000)); // قرب الانتهاء
        assert!(!needs_refresh(Some(9_999), 2_000));
        assert!(!needs_refresh(None, 2_000)); // مجهول: 401 يعالجه
    }

    #[test]
    fn jwt_expiry_read_from_payload() {
        // حمولة {"exp":2000000000} بـbase64url.
        assert_eq!(jwt_exp("x.eyJleHAiOjIwMDAwMDAwMDB9.y"), Some(2_000_000_000));
        assert_eq!(jwt_exp("not-a-jwt"), None);
    }

    #[test]
    fn saved_session_roundtrip_keeps_expiry() {
        let session = Session {
            access: "a".to_owned(),
            refresh: "r".to_owned(),
            expires_at: Some(123),
        };
        let parsed = parse_session(&serialize_session(&session)).unwrap();
        assert_eq!(parsed.expires_at, Some(123));
        // صيغة قديمة بسطرين ما زالت تُقرأ.
        assert!(parse_session("a\nr").is_some());
    }

    #[test]
    fn unauthorized_refreshes_once_and_retries_once() {
        let mut refreshes = 0;
        let result = execute_with_auth(
            || Ok("old".to_owned()),
            |seen| {
                assert_eq!(seen, "old");
                refreshes += 1;
                Ok("new".to_owned())
            },
            |access| {
                if access == "old" {
                    Err("HTTP 401: {\"message\":\"JWT expired\"}".to_owned())
                } else {
                    Ok(access.to_owned())
                }
            },
        );
        assert_eq!(result.unwrap(), "new");
        assert_eq!(refreshes, 1);
    }

    #[test]
    fn second_unauthorized_is_structured_error_not_silence() {
        let result: Result<(), SyncError> = execute_with_auth(
            || Ok("old".to_owned()),
            |_| Ok("new".to_owned()),
            |_| Err("HTTP 401: expired".to_owned()),
        );
        assert_eq!(result.unwrap_err(), SyncError::Http(401));
    }

    #[test]
    fn new_login_fires_session_ready_pull() {
        // تسجيل قبل الجاهزية: يُستدعى عند الإطلاق (دخول جديد).
        // وتسجيل بعدها: يُستدعى فوراً (استعادة سبقت الربط).
        use std::sync::atomic::{AtomicUsize, Ordering};
        let bus = SessionReadyBus::new();
        let count = Arc::new(AtomicUsize::new(0));
        let counter = count.clone();
        bus.register(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        bus.fire();
        assert_eq!(count.load(Ordering::SeqCst), 1);
        let counter = count.clone();
        bus.register(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }
    #[test]
    fn effective_profile_uses_primary_when_flagged() {
        let profiles = vec![
            Profile { index: 1, name: "رئيسي".to_owned(), uses_primary_addons: false },
            Profile { index: 2, name: "ثانوي".to_owned(), uses_primary_addons: true },
            Profile { index: 3, name: "مستقل".to_owned(), uses_primary_addons: false },
        ];
        assert_eq!(resolve_effective_profile_id(1, &profiles), 1);
        assert_eq!(resolve_effective_profile_id(2, &profiles), 1);
        assert_eq!(resolve_effective_profile_id(3, &profiles), 3);
        // ملف غير معروف في القائمة يبقى رقمه كما هو.
        assert_eq!(resolve_effective_profile_id(4, &profiles), 4);
    }
}
