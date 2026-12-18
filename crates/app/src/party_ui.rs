//! المشاهدة الجماعية الحقيقية كما في موج@28fa0ca
//! (بطاقة parity/party-realtime.md): Supabase PostgREST RPC
//! على api.nuvio.tv + قناة Realtime خاصة ببروتوكول Phoenix
//! عبر WebSocket (tungstenite بـrustls) على خيط خلفي واحد
//! بقنوات، وإعادة اتصال بتراجع. نصوص الواجهة عربية (استثناء
//! معتمد من طبق الأصل).
//!
//! ما لم يُتحقق على جهاز/خادم بعد: أسماء وسائط RPC غير
//! المؤكدة (heartbeat/update/leave/end/set_host_only/
//! remove_member/send_message/list_messages/clock/enabled)
//! بصيغة p_party_id + الهوية، وحقول أعضاء اللقطة، وشكل
//! حمولات broadcast (ومنها stream وكون media.source رابط
//! تشغيل مباشراً)؛ التحليل متسامح مع بدائل الحقول. مصدر
//! المضيف يُشغَّل عند الضيف تلقائياً مرة لكل مصدر
//! (GuestSourceGate)، وحدود ربطه في parity/party-realtime.md.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use core_addons::json::Json;
use core_party::wire::{
    correction, ChatMsg, Correction, GuestSourceGate, PartyInfo, PartyServerError,
    PresenceInfo, PresenceStatus, ServerClock, Snapshot, WireMedia, WireMember,
    WirePlayback,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MainWindow, PartyState};

// ---------- حالة عامة ----------

static UI_WEAK: Mutex<Option<slint::Weak<MainWindow>>> = Mutex::new(None);
static DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// سرعة التشغيل التي اختارها المستخدم (للبث؛ nudge لا يُبث).
static OWN_RATE: Mutex<f64> = Mutex::new(1.0);

fn mono_ms() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as i64
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

enum Cmd {
    Broadcast { event: String, payload: String },
    Shutdown,
}

struct Session {
    party_id: String,
    code: String,
    member_id: String,
    host_member_id: String,
    host_only: bool,
    max_members: i64,
    media: Option<WireMedia>,
    /// الأعضاء وعضويتنا أولاً (زر الإزالة في الواجهة يعتمد ذلك).
    members: Vec<WireMember>,
    messages: Vec<ChatMsg>,
    presence: Vec<PresenceInfo>,
    clock: ServerClock,
    seq: i64,
    remote: Option<WirePlayback>,
    nudging: bool,
    /// بوابة تشغيل مصدر المضيف عند الضيف (مرة لكل مصدر).
    source_gate: GuestSourceGate,
    generation: u64,
    cmd: mpsc::Sender<Cmd>,
    status_text: String,
}

impl Session {
    fn is_host(&self) -> bool {
        !self.member_id.is_empty() && self.member_id == self.host_member_id
    }
    fn server_now_ms(&self) -> i64 {
        self.clock.now_ms(mono_ms()).unwrap_or_else(wall_ms)
    }
}

// ---------- هوية الجهاز ----------

struct Identity {
    device_id: String,
    display_name: String,
    avatar_color: String,
}

fn new_id() -> String {
    // معرّف جهاز/رسالة: زمن + عملية + عدّاد، بصيغة UUID شكلاً.
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let seed = (wall_ms() as u64)
        ^ ((std::process::id() as u64) << 32)
        ^ n.wrapping_mul(0x9e3779b97f4a7c15);
    let mut x = seed;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let (a, b) = (next(), next());
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (a >> 32) as u32,
        (a >> 16) as u16,
        a as u16,
        (b >> 48) as u16,
        b & 0xffff_ffff_ffff
    )
}

fn identity() -> Identity {
    let dir = DATA_DIR.lock().unwrap().clone();
    let path = dir.as_ref().map(|d| d.join("party_identity.txt"));
    if let Some(path) = &path {
        if let Ok(text) = std::fs::read_to_string(path) {
            let mut lines = text.lines();
            if let (Some(device), Some(name), Some(color)) =
                (lines.next(), lines.next(), lines.next())
            {
                if !device.trim().is_empty() {
                    return Identity {
                        device_id: device.trim().to_owned(),
                        display_name: name.trim().to_owned(),
                        avatar_color: color.trim().to_owned(),
                    };
                }
            }
        }
    }
    // TODO(تحقق): اسم عرض الملف الشخصي من الحساب؛ افتراضي عربي
    // حتى يُربط، ويُحفظ ليبقى ثابتاً بين الجلسات.
    let id = Identity {
        device_id: new_id(),
        display_name: "مشاهد موج".to_owned(),
        avatar_color: "#C9A227".to_owned(),
    };
    if let (Some(dir), Some(path)) = (&dir, &path) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(
            path,
            format!("{}\n{}\n{}", id.device_id, id.display_name, id.avatar_color),
        );
    }
    id
}

// ---------- JSON: كتابة وقراءة متسامحة ----------

fn q(text: &str) -> String {
    format!("\"{}\"", core_services::json_escape(text))
}

fn opt_num(value: Option<i64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_else(|| "null".into())
}

fn media_json(media: &WireMedia) -> String {
    format!(
        "{{\"type\":{},\"meta_id\":{},\"meta_type\":{},\"video_id\":{},\"season\":{},\"episode\":{},\"title\":{},\"episode_title\":{},\"description\":{},\"poster\":{},\"background\":{},\"logo\":{},\"source\":{}}}",
        q(&media.type_),
        q(&media.meta_id),
        q(&media.meta_type),
        q(&media.video_id),
        opt_num(media.season),
        opt_num(media.episode),
        q(&media.title),
        q(&media.episode_title),
        q(&media.description),
        q(&media.poster),
        q(&media.background),
        q(&media.logo),
        q(&media.source),
    )
}

fn playback_json(pb: &WirePlayback) -> String {
    format!(
        "{{\"seq\":{},\"member_id\":{},\"paused\":{},\"position_ms\":{},\"rate\":{},\"at\":{},\"media_key\":{},\"waiting\":{}}}",
        pb.seq,
        q(&pb.member_id),
        pb.paused,
        pb.position_ms,
        pb.rate_or_one(),
        pb.at_ms,
        q(&pb.media_key),
        pb.waiting,
    )
}

fn chat_json(msg: &ChatMsg) -> String {
    format!(
        "{{\"id\":{},\"member_id\":{},\"name\":{},\"body\":{},\"client_id\":{},\"sent_at\":{}}}",
        q(&msg.id),
        q(&msg.member_id),
        q(&msg.name),
        q(&msg.body),
        q(&msg.client_id),
        msg.sent_at_ms,
    )
}

fn presence_json(p: &PresenceInfo) -> String {
    format!(
        "{{\"member_id\":{},\"status\":{},\"media_key\":{},\"behind_ms\":{}}}",
        q(&p.member_id),
        q(p.status.as_str()),
        q(&p.media_key),
        p.behind_ms,
    )
}

fn str_field(json: &Json, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = json.get(key).and_then(Json::as_str) {
            if !value.is_empty() {
                return value.to_owned();
            }
        }
        if let Some(value) = json.get(key).and_then(Json::as_i64) {
            return value.to_string();
        }
    }
    String::new()
}

fn i64_field(json: &Json, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| json.get(k).and_then(Json::as_i64))
}

fn bool_field(json: &Json, keys: &[&str]) -> Option<bool> {
    keys.iter().find_map(|k| json.get(k).and_then(Json::as_bool))
}

fn parse_media(json: Option<&Json>) -> Option<WireMedia> {
    let json = json?;
    if matches!(json, Json::Null) {
        return None;
    }
    Some(WireMedia {
        type_: str_field(json, &["type"]),
        meta_id: str_field(json, &["meta_id", "metaId", "id"]),
        meta_type: str_field(json, &["meta_type", "metaType"]),
        video_id: str_field(json, &["video_id", "videoId"]),
        season: i64_field(json, &["season"]),
        episode: i64_field(json, &["episode"]),
        title: str_field(json, &["title", "name"]),
        episode_title: str_field(json, &["episode_title", "episodeTitle"]),
        description: str_field(json, &["description"]),
        poster: str_field(json, &["poster"]),
        background: str_field(json, &["background"]),
        logo: str_field(json, &["logo"]),
        source: str_field(json, &["source", "stream_url", "url"]),
    })
}

fn parse_playback(json: Option<&Json>) -> Option<WirePlayback> {
    let json = json?;
    if matches!(json, Json::Null) {
        return None;
    }
    Some(WirePlayback {
        seq: i64_field(json, &["seq"]).unwrap_or(0),
        member_id: str_field(json, &["member_id", "memberId"]),
        paused: bool_field(json, &["paused"]).unwrap_or(false),
        position_ms: i64_field(json, &["position_ms", "positionMs", "position"])
            .unwrap_or(0),
        rate: json.get("rate").and_then(Json::as_f64).unwrap_or(1.0),
        at_ms: i64_field(json, &["at", "at_ms", "atMs"]).unwrap_or(0),
        media_key: str_field(json, &["media_key", "mediaKey"]),
        waiting: bool_field(json, &["waiting"]).unwrap_or(false),
    })
}

fn parse_member(json: &Json) -> Option<WireMember> {
    let member_id = str_field(json, &["member_id", "memberId", "id"]);
    if member_id.is_empty() {
        return None;
    }
    Some(WireMember {
        member_id,
        display_name: str_field(json, &["display_name", "displayName", "name"]),
        avatar_url: str_field(json, &["avatar_url", "avatarUrl"]),
        avatar_color: str_field(json, &["avatar_color", "avatarColor"]),
        is_host: bool_field(json, &["is_host", "isHost", "host"]).unwrap_or(false),
        status: PresenceStatus::parse(&str_field(json, &["status"])),
    })
}

fn parse_chat(json: &Json) -> Option<ChatMsg> {
    let body = str_field(json, &["body", "text"]);
    if body.is_empty() {
        return None;
    }
    Some(ChatMsg {
        id: str_field(json, &["id"]),
        member_id: str_field(json, &["member_id", "memberId"]),
        name: str_field(json, &["name", "display_name", "displayName"]),
        body,
        client_id: str_field(json, &["client_id", "clientId"]),
        sent_at_ms: i64_field(json, &["sent_at", "sentAt", "sent_at_ms"])
            .unwrap_or(0),
    })
}

fn parse_snapshot(root: &Json) -> Snapshot {
    // الرد كائن لقطة أو مصفوفة فيها لقطة واحدة (PostgREST).
    let root = match root {
        Json::Array(items) if !items.is_empty() => &items[0],
        other => other,
    };
    let error = match root.get("error") {
        Some(Json::String(text)) => text.clone(),
        Some(other) => str_field(other, &["code", "message", "error"]),
        None => String::new(),
    };
    let party = root.get("party").and_then(|p| {
        if matches!(p, Json::Null) {
            return None;
        }
        Some(PartyInfo {
            id: str_field(p, &["id", "party_id"]),
            code: str_field(p, &["code"]),
            host_member_id: str_field(p, &["host_member_id", "hostMemberId"]),
            host_only: bool_field(p, &["host_only", "hostOnly"]).unwrap_or(false),
            media: parse_media(p.get("media")),
            playback: parse_playback(p.get("playback")),
            max_members: i64_field(p, &["max_members", "maxMembers"]).unwrap_or(3),
        })
    });
    let members = root
        .get("members")
        .and_then(Json::as_array)
        .map(|items| items.iter().filter_map(parse_member).collect())
        .unwrap_or_default();
    Snapshot {
        party,
        members,
        member_id: str_field(root, &["member_id", "memberId"]),
        server_time_ms: i64_field(root, &["server_time_ms", "serverTimeMs"]),
        ok: bool_field(root, &["ok"]).unwrap_or(error.is_empty()),
        error,
    }
}

// ---------- RPC ----------

fn identity_fields(id: &Identity) -> String {
    format!(
        "\"p_device_id\":{},\"p_display_name\":{},\"p_avatar_url\":null,\"p_avatar_color\":{}",
        q(&id.device_id),
        q(&id.display_name),
        q(&id.avatar_color),
    )
}

/// RPC مشاهدة جماعية بالهوية، مع p_profile_index اختياري
/// وسقوط بدونه عند PGRST202 كما في موج.
fn rpc_party(name: &str, extra_fields: &str) -> Result<Json, String> {
    let id = identity();
    let extra = if extra_fields.is_empty() {
        String::new()
    } else {
        format!(",{extra_fields}")
    };
    let with_profile = format!(
        "{{{},\"p_profile_index\":1{extra}}}",
        identity_fields(&id)
    );
    match crate::auth_ui::rpc_result(name, &with_profile) {
        Err(err) if err.contains("PGRST202") => {
            let without = format!("{{{}}}", identity_fields(&id));
            let without = if extra_fields.is_empty() {
                without
            } else {
                format!("{{{},{extra_fields}}}", identity_fields(&id))
            };
            crate::auth_ui::rpc_result(name, &without)
        }
        other => other,
    }
}

fn rpc_snapshot(name: &str, extra_fields: &str) -> Result<Snapshot, String> {
    let started = mono_ms();
    let root = rpc_party(name, extra_fields)?;
    let rtt = mono_ms() - started;
    let snap = parse_snapshot(&root);
    if let Some(server_ms) = snap.server_time_ms {
        if let Some(session) = SESSION.lock().unwrap().as_mut() {
            session.clock.observe(server_ms, rtt, mono_ms());
        }
    }
    if !snap.error.is_empty() {
        return Err(snap.error);
    }
    if !snap.ok {
        return Err("unavailable".to_owned());
    }
    Ok(snap)
}

fn arabic_error(err: &str) -> String {
    let known = PartyServerError::from_text(err);
    if known != PartyServerError::Unknown {
        known.message_ar().to_owned()
    } else if err.contains("لا جلسة") {
        "يلزم تسجيل الدخول لاستخدام المشاهدة الجماعية".to_owned()
    } else {
        // رمز الخادم الخام للتشخيص بجانب النص العربي.
        let short: String = err.chars().take(120).collect();
        format!("{} ({short})", known.message_ar())
    }
}

/// watch_party_enabled: false صريحة تمنع، وفشل النداء لا يمنع
/// (توقيعه غير مؤكد؛ create/join يحسمان).
fn party_enabled() -> Option<bool> {
    let parse = |root: &Json| -> Option<bool> {
        match root {
            Json::Bool(value) => Some(*value),
            Json::Array(items) if !items.is_empty() => {
                bool_field(&items[0], &["enabled", "ok"])
            }
            other => bool_field(other, &["enabled", "ok"]),
        }
    };
    if let Ok(root) = crate::auth_ui::rpc_result("watch_party_enabled", "{}") {
        if let Some(value) = parse(&root) {
            return Some(value);
        }
    }
    rpc_party("watch_party_enabled", "").ok().and_then(|r| parse(&r))
}

/// مزامنة ساعة الخادم: عيّنات clock وأفضل RTT يحسم (wire).
fn sync_clock(generation: u64) {
    for _ in 0..3 {
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }
        let started = mono_ms();
        let Ok(root) = crate::auth_ui::rpc_result("watch_party_clock", "{}")
            .or_else(|_| rpc_party("watch_party_clock", ""))
        else {
            return;
        };
        let rtt = mono_ms() - started;
        let server_ms = match &root {
            Json::Number(value) => Some(*value as i64),
            Json::Array(items) if !items.is_empty() => {
                i64_field(&items[0], &["server_time_ms", "now_ms", "server_time"])
            }
            other => i64_field(other, &["server_time_ms", "now_ms", "server_time"]),
        };
        if let Some(server_ms) = server_ms {
            if let Some(session) = SESSION.lock().unwrap().as_mut() {
                if session.generation == generation {
                    session.clock.observe(server_ms, rtt, mono_ms());
                }
            }
        }
    }
}

fn fetch_messages(generation: u64, party_id: &str) {
    let extra = format!("\"p_party_id\":{}", q(party_id));
    let Ok(root) = rpc_party("watch_party_list_messages", &extra) else {
        return;
    };
    let items: Vec<ChatMsg> = match &root {
        Json::Array(items) => items.iter().filter_map(parse_chat).collect(),
        other => other
            .get("messages")
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(parse_chat).collect())
            .unwrap_or_default(),
    };
    if items.is_empty() {
        return;
    }
    {
        let mut guard = SESSION.lock().unwrap();
        let Some(session) = guard.as_mut() else { return };
        if session.generation != generation {
            return;
        }
        for msg in items {
            push_message(session, msg);
        }
        session.messages.sort_by_key(|m| m.sent_at_ms);
    }
    refresh_ui();
}

fn push_message(session: &mut Session, msg: ChatMsg) {
    let duplicate = session.messages.iter().any(|m| {
        (!msg.id.is_empty() && m.id == msg.id)
            || (!msg.client_id.is_empty() && m.client_id == msg.client_id)
    });
    if !duplicate {
        session.messages.push(msg);
    }
}

// ---------- واجهة المستخدم ----------

fn refresh_ui() {
    let data = {
        let guard = SESSION.lock().unwrap();
        guard.as_ref().map(|s| {
            let host_name = s
                .members
                .iter()
                .find(|m| m.member_id == s.host_member_id)
                .map(|m| {
                    if m.member_id == s.member_id {
                        "أنت".to_owned()
                    } else if m.display_name.is_empty() {
                        "المضيف".to_owned()
                    } else {
                        m.display_name.clone()
                    }
                })
                .unwrap_or_else(|| "المضيف".to_owned());
            let members: Vec<String> = s
                .members
                .iter()
                .map(|m| {
                    let name = if m.member_id == s.member_id {
                        "أنت".to_owned()
                    } else if m.display_name.is_empty() {
                        "عضو".to_owned()
                    } else {
                        m.display_name.clone()
                    };
                    let status = s
                        .presence
                        .iter()
                        .find(|p| p.member_id == m.member_id)
                        .map(|p| p.status)
                        .unwrap_or(m.status);
                    if m.member_id == s.host_member_id {
                        format!("{name} · المضيف · {}", status.label_ar())
                    } else {
                        format!("{name} · {}", status.label_ar())
                    }
                })
                .collect();
            let messages: Vec<String> = s
                .messages
                .iter()
                .map(|m| {
                    let name = if m.member_id == s.member_id {
                        "أنت".to_owned()
                    } else if m.name.is_empty() {
                        "عضو".to_owned()
                    } else {
                        m.name.clone()
                    };
                    format!("{name}: {}", m.body)
                })
                .collect();
            let media_text = s
                .media
                .as_ref()
                .map(|media| {
                    let episode = match (media.season, media.episode) {
                        (Some(season), Some(episode)) => {
                            format!(" · S{season} E{episode}")
                        }
                        _ => String::new(),
                    };
                    format!("{}{episode}", media.title)
                })
                .unwrap_or_default();
            (
                s.code.clone(),
                core_party::strings::hosted_by_label(
                    &host_name,
                    s.members.len(),
                    s.max_members.max(1) as usize,
                ),
                members,
                messages,
                s.is_host(),
                s.host_only,
                media_text,
                s.status_text.clone(),
            )
        })
    };
    let weak = UI_WEAK.lock().unwrap().clone();
    let Some(weak) = weak else { return };
    let _ = slint::invoke_from_event_loop(move || {
        let Some(ui) = weak.upgrade() else { return };
        let state = ui.global::<PartyState>();
        state.set_busy(false);
        match data {
            Some((code, hosted, members, messages, is_host, host_only, media, status)) => {
                state.set_room_code(code.into());
                state.set_hosted_text(hosted.into());
                state.set_members(ModelRc::new(VecModel::from(
                    members.into_iter().map(SharedString::from).collect::<Vec<_>>(),
                )));
                state.set_messages(ModelRc::new(VecModel::from(
                    messages.into_iter().map(SharedString::from).collect::<Vec<_>>(),
                )));
                state.set_is_host(is_host);
                state.set_host_only(host_only);
                state.set_media_text(media.into());
                state.set_state_text(status.into());
            }
            None => {
                state.set_room_code("".into());
                state.set_hosted_text("".into());
                state.set_members(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
                state.set_messages(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
                state.set_is_host(false);
                state.set_host_only(false);
                state.set_media_text("".into());
            }
        }
    });
}

fn set_status(text: String) {
    {
        let mut guard = SESSION.lock().unwrap();
        if let Some(session) = guard.as_mut() {
            session.status_text = text.clone();
        }
    }
    refresh_ui();
    // بلا جلسة: refresh لا يمس نص الحالة، فيُكتب مباشرة.
    if SESSION.lock().unwrap().is_none() {
        let weak = UI_WEAK.lock().unwrap().clone();
        if let Some(weak) = weak {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    let state = ui.global::<PartyState>();
                    state.set_busy(false);
                    state.set_state_text(text.into());
                }
            });
        }
    }
}

fn set_busy(busy: bool) {
    let weak = UI_WEAK.lock().unwrap().clone();
    if let Some(weak) = weak {
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<PartyState>().set_busy(busy);
            }
        });
    }
}

// ---------- بدء/إنهاء جلسة ----------

fn sort_members(session: &mut Session) {
    let own = session.member_id.clone();
    session
        .members
        .sort_by_key(|m| if m.member_id == own { 0 } else { 1 });
}

fn start_session(snap: Snapshot, status: String) -> Result<(), String> {
    let party = snap.party.ok_or_else(|| "unavailable".to_owned())?;
    if party.id.is_empty() || snap.member_id.is_empty() {
        return Err("unavailable".to_owned());
    }
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::channel::<Cmd>();
    let mut session = Session {
        party_id: party.id.clone(),
        code: party.code.clone(),
        member_id: snap.member_id.clone(),
        host_member_id: party.host_member_id.clone(),
        host_only: party.host_only,
        max_members: party.max_members,
        media: party.media.clone(),
        members: snap.members.clone(),
        messages: Vec::new(),
        presence: Vec::new(),
        clock: ServerClock::default(),
        seq: 0,
        remote: party.playback.clone(),
        nudging: false,
        source_gate: GuestSourceGate::default(),
        generation,
        cmd: tx,
        status_text: status,
    };
    if let Some(server_ms) = snap.server_time_ms {
        session.clock.anchor(server_ms, mono_ms());
    }
    if session.members.is_empty() {
        session.members.push(WireMember {
            member_id: session.member_id.clone(),
            display_name: identity().display_name,
            is_host: session.is_host(),
            ..WireMember::default()
        });
    }
    sort_members(&mut session);
    let party_id = session.party_id.clone();
    let member_id = session.member_id.clone();
    *SESSION.lock().unwrap() = Some(session);
    std::thread::spawn(move || realtime_thread(generation, party_id, member_id, rx));
    std::thread::spawn(move || heartbeat_thread(generation));
    let party_id = SESSION
        .lock()
        .unwrap()
        .as_ref()
        .map(|s| s.party_id.clone())
        .unwrap_or_default();
    std::thread::spawn(move || {
        sync_clock(generation);
        fetch_messages(generation, &party_id);
    });
    refresh_ui();
    // ضيف انضم لغرفة فيها مصدر مضيف: يُفتح المشغّل عليه
    // فوراً (البوابة تمنع التكرار؛ المضيف لا يُشغَّل له شيء).
    maybe_play_host_source();
    Ok(())
}

fn end_session_local(status: String) {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    if let Some(session) = SESSION.lock().unwrap().take() {
        let _ = session.cmd.send(Cmd::Shutdown);
    }
    refresh_ui();
    set_status(status);
}

fn apply_snapshot(snap: Snapshot) {
    {
        let mut guard = SESSION.lock().unwrap();
        let Some(session) = guard.as_mut() else { return };
        if let Some(party) = snap.party {
            if !party.code.is_empty() {
                session.code = party.code;
            }
            if !party.host_member_id.is_empty() {
                session.host_member_id = party.host_member_id;
            }
            session.host_only = party.host_only;
            session.max_members = party.max_members;
            if party.media.is_some() {
                session.media = party.media;
            }
            if let Some(pb) = party.playback {
                if pb.member_id != session.member_id
                    && session.remote.as_ref().map(|r| pb.seq > r.seq).unwrap_or(true)
                {
                    session.remote = Some(pb);
                }
            }
        }
        if !snap.members.is_empty() {
            session.members = snap.members;
            sort_members(session);
        }
    }
    refresh_ui();
    // لقطة heartbeat قد تحمل مصدراً جديداً من المضيف؛
    // البوابة تضمن مرة واحدة لكل مصدر فلا حلقة إعادة.
    maybe_play_host_source();
    apply_correction();
}

/// فتح المشغّل على مصدر المضيف عند الضيف إن وصل مصدر غير
/// فارغ ولم يُشغَّل بعد (قرار البوابة في core-party). الربط
/// المباشر نفسه في data_ui عند اختيار مصدر: إظهار السطح،
/// play_source بمحرّك Auto، وإظهار شاشة المشغّل. موضع
/// البدء مستقرأ من حالة المضيف المرجعية إن طابقت العمل،
/// وبقية المزامنة (إيقاف/سرعة/قفز) على apply_correction
/// القائمة بعد اكتمال التحميل. حدود معروفة: PLAYING في
/// data_ui بلا setter فلا يُحدَّث العمل الحالي هنا (تقدم
/// الحفظ وscrobble يبقيان على العمل السابق)، واختيار محرّك
/// شاشة تجربة المشغّل في player_ui خاص بها فلا يُحترم.
fn maybe_play_host_source() {
    let (source, start_seconds, title) = {
        let mut guard = SESSION.lock().unwrap();
        let Some(session) = guard.as_mut() else { return };
        let media = session.media.clone();
        let is_host = session.is_host();
        let Some(source) = session.source_gate.observe(is_host, media.as_ref())
        else {
            return;
        };
        let media_key = media.as_ref().map(|m| m.key()).unwrap_or_default();
        let title = media
            .as_ref()
            .map(|m| m.title.clone())
            .unwrap_or_default();
        let server_now = session.server_now_ms();
        let start_ms = session
            .remote
            .as_ref()
            .filter(|pb| pb.member_id != session.member_id)
            .filter(|pb| pb.media_key.is_empty() || pb.media_key == media_key)
            .map(|pb| pb.position_at(server_now))
            .unwrap_or(0);
        (source, start_ms.max(0) as f64 / 1000.0, title)
    };
    crate::jni_player::set_video_visible(true);
    crate::jni_player::play_source(
        &source,
        start_seconds,
        feat_player::EngineSetting::Auto,
        feat_player::ImageEnhancements::default(),
    );
    let weak = UI_WEAK.lock().unwrap().clone();
    if let Some(weak) = weak {
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_show_player(true);
            }
        });
    }
    if title.is_empty() {
        set_status("يُشغَّل مصدر المضيف…".to_owned());
    } else {
        set_status(format!("يُشغَّل مصدر المضيف: {title}"));
    }
}

// ---------- تشغيل محلي وبثه ----------

fn current_media() -> Option<WireMedia> {
    let (type_, id, title) = crate::data_ui::playing_work()?;
    Some(WireMedia {
        type_: type_.clone(),
        meta_id: id.clone(),
        meta_type: type_,
        video_id: id,
        title,
        ..WireMedia::default()
    })
}

fn local_playback(
    paused: Option<bool>,
    position_ms: Option<i64>,
    rate: Option<f64>,
) -> Option<WirePlayback> {
    let state = crate::jni_player::last_state()?;
    if !state.loaded && position_ms.is_none() {
        return None;
    }
    let mut guard = SESSION.lock().unwrap();
    let session = guard.as_mut()?;
    session.seq += 1;
    let media_key = session
        .media
        .as_ref()
        .map(|m| m.key())
        .or_else(|| current_media().map(|m| m.key()))
        .unwrap_or_default();
    Some(WirePlayback {
        seq: session.seq,
        member_id: session.member_id.clone(),
        paused: paused.unwrap_or(state.paused),
        position_ms: position_ms
            .unwrap_or_else(|| (state.position * 1000.0) as i64)
            .max(0),
        rate: rate.unwrap_or_else(|| *OWN_RATE.lock().unwrap()),
        at_ms: session.server_now_ms(),
        media_key,
        waiting: state.loading || state.paused_for_cache,
    })
}

fn broadcast(event: &str, payload: String) {
    if let Some(session) = SESSION.lock().unwrap().as_ref() {
        let _ = session.cmd.send(Cmd::Broadcast {
            event: event.to_owned(),
            payload,
        });
    }
}

/// تحكم محلي من المشغّل (إيقاف/استئناف/تقديم/سرعة): بث
/// control لحظياً وتحديث الخادم بـwatch_party_update.
pub fn on_local_control(
    action: &str,
    paused: Option<bool>,
    position_ms: Option<i64>,
    rate: Option<f64>,
) {
    {
        let guard = SESSION.lock().unwrap();
        match guard.as_ref() {
            None => return,
            Some(s) if s.host_only && !s.is_host() => return,
            Some(_) => {}
        }
    }
    if let Some(rate) = rate {
        *OWN_RATE.lock().unwrap() = rate;
    }
    let Some(pb) = local_playback(paused, position_ms, rate) else {
        return;
    };
    broadcast(
        "control",
        format!(
            "{{\"member_id\":{},\"action\":{},\"playback\":{}}}",
            q(&pb.member_id),
            q(action),
            playback_json(&pb),
        ),
    );
    std::thread::spawn(move || {
        let party_id = SESSION
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.party_id.clone());
        if let Some(party_id) = party_id {
            let extra = format!(
                "\"p_party_id\":{},\"p_playback\":{}",
                q(&party_id),
                playback_json(&pb),
            );
            let _ = rpc_party("watch_party_update", &extra);
        }
    });
}

/// تطبيق تصحيح المزامنة الوارد على المشغّل بعتبات موج.
fn apply_correction() {
    let (remote, server_now, nudging, auto_played_key) = {
        let guard = SESSION.lock().unwrap();
        let Some(session) = guard.as_ref() else { return };
        let Some(remote) = session.remote.clone() else { return };
        (
            remote,
            session.server_now_ms(),
            session.nudging,
            session.source_gate.played_media_key().to_owned(),
        )
    };
    let Some(state) = crate::jni_player::last_state() else { return };
    if !state.loaded {
        return;
    }
    // عمل مختلف عن عمل الغرفة: لا تصحيح. استثناء: مصدر
    // المضيف شُغِّل تلقائياً لهذا العمل نفسه، فالمشغّل على
    // عمل الغرفة وإن بقي PLAYING في data_ui على عمل سابق
    // (بلا setter؛ حد موثق في maybe_play_host_source).
    if !remote.media_key.is_empty() && remote.media_key != auto_played_key {
        if let Some(media) = current_media() {
            if media.key() != remote.media_key {
                return;
            }
        }
    }
    let local_ms = (state.position * 1000.0) as i64;
    let decision = correction(&remote, local_ms, state.paused, server_now, nudging);
    let mut now_nudging = nudging;
    match decision {
        Correction::None => {}
        Correction::SeekTo(ms) => {
            crate::jni_player::seek_to(ms as f64 / 1000.0);
            now_nudging = false;
        }
        Correction::Nudge(rate) => {
            crate::jni_player::set_speed(rate);
            now_nudging = true;
        }
        Correction::RestoreRate(rate) => {
            crate::jni_player::set_speed(rate);
            now_nudging = false;
        }
        Correction::SetPaused { paused, seek_to } => {
            if let Some(ms) = seek_to {
                crate::jni_player::seek_to(ms as f64 / 1000.0);
            }
            crate::jni_player::set_paused(paused);
            now_nudging = false;
        }
    }
    if now_nudging != nudging {
        if let Some(session) = SESSION.lock().unwrap().as_mut() {
            session.nudging = now_nudging;
        }
    }
}

fn own_presence() -> PresenceInfo {
    let (member_id, media_key, remote) = {
        let guard = SESSION.lock().unwrap();
        match guard.as_ref() {
            Some(s) => (
                s.member_id.clone(),
                s.media.as_ref().map(|m| m.key()).unwrap_or_default(),
                s.remote.clone(),
            ),
            None => return PresenceInfo::default(),
        }
    };
    let state = crate::jni_player::last_state();
    let (status, behind_ms) = match &state {
        Some(state) if state.loaded && (state.loading || state.paused_for_cache) => {
            (PresenceStatus::Buffering, 0)
        }
        Some(state) if state.loaded => {
            let behind = remote
                .as_ref()
                .map(|r| {
                    let now = SESSION
                        .lock()
                        .unwrap()
                        .as_ref()
                        .map(|s| s.server_now_ms())
                        .unwrap_or_else(wall_ms);
                    (r.position_at(now) - (state.position * 1000.0) as i64).max(0)
                })
                .unwrap_or(0);
            if behind > core_party::wire::SEEK_ABOVE_MS {
                (PresenceStatus::Behind, behind)
            } else {
                (PresenceStatus::Ready, behind)
            }
        }
        Some(state) if state.loading => (PresenceStatus::Loading, 0),
        _ => (PresenceStatus::Browsing, 0),
    };
    PresenceInfo {
        member_id,
        status,
        media_key,
        behind_ms,
    }
}

// ---------- heartbeat RPC دوري ----------

fn heartbeat_thread(generation: u64) {
    let mut tick = 0u64;
    loop {
        for _ in 0..15 {
            if GENERATION.load(Ordering::Relaxed) != generation {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }
        tick += 1;
        let party_id = {
            let guard = SESSION.lock().unwrap();
            match guard.as_ref() {
                Some(s) if s.generation == generation => s.party_id.clone(),
                _ => return,
            }
        };
        let extra = format!("\"p_party_id\":{}", q(&party_id));
        match rpc_snapshot("watch_party_heartbeat", &extra) {
            Ok(snap) => apply_snapshot(snap),
            Err(err) => {
                let known = PartyServerError::from_text(&err);
                match known {
                    PartyServerError::PartyEnded
                    | PartyServerError::Removed
                    | PartyServerError::NotMember
                    | PartyServerError::PartyNotFound => {
                        end_session_local(known.message_ar().to_owned());
                        return;
                    }
                    _ => {}
                }
            }
        }
        // تحديث حالة التشغيل عند الخادم لمن ينضم لاحقاً.
        if let Some(pb) = local_playback(None, None, None) {
            let extra = format!(
                "\"p_party_id\":{},\"p_playback\":{}",
                q(&party_id),
                playback_json(&pb),
            );
            let _ = rpc_party("watch_party_update", &extra);
        }
        if tick % 4 == 0 {
            sync_clock(generation);
        }
    }
}

// ---------- Realtime: Phoenix عبر WebSocket ----------

fn phoenix_frame(topic: &str, event: &str, payload: &str, reference: Option<&str>) -> String {
    let reference = reference.map(q).unwrap_or_else(|| "null".into());
    format!(
        "{{\"topic\":{},\"event\":{},\"payload\":{payload},\"ref\":{reference}}}",
        q(topic),
        q(event),
    )
}

fn handle_broadcast(event: &str, payload: &Json) {
    match event {
        "state" | "control" => {
            let pb = parse_playback(payload.get("playback").or(Some(payload)));
            // حالة مرفقة بعمل الغرفة (إن أرسلها المضيف) قد
            // تحمل مصدراً جديداً للضيف.
            let media = parse_media(payload.get("media"));
            {
                let mut guard = SESSION.lock().unwrap();
                let Some(session) = guard.as_mut() else { return };
                if let Some(pb) = pb {
                    if pb.member_id == session.member_id {
                        return;
                    }
                    if session.host_only
                        && pb.member_id != session.host_member_id
                    {
                        return;
                    }
                    if session
                        .remote
                        .as_ref()
                        .map(|r| pb.seq <= r.seq && pb.seq > 0)
                        .unwrap_or(false)
                    {
                        return;
                    }
                    session.remote = Some(pb);
                }
                if media.is_some() {
                    session.media = media;
                }
            }
            maybe_play_host_source();
            apply_correction();
        }
        "state_request" => {
            let from = str_field(payload, &["member_id", "memberId"]);
            let own = SESSION
                .lock()
                .unwrap()
                .as_ref()
                .map(|s| s.member_id.clone())
                .unwrap_or_default();
            if from != own {
                if let Some(pb) = local_playback(None, None, None) {
                    broadcast(
                        "state",
                        format!("{{\"playback\":{}}}", playback_json(&pb)),
                    );
                }
            }
        }
        "status" => {
            let member_id = str_field(payload, &["member_id", "memberId"]);
            let status = str_field(payload, &["status"]);
            {
                let mut guard = SESSION.lock().unwrap();
                let Some(session) = guard.as_mut() else { return };
                if let Some(host_only) = bool_field(payload, &["host_only", "hostOnly"]) {
                    session.host_only = host_only;
                }
                if !member_id.is_empty() && !status.is_empty() {
                    let info = PresenceInfo {
                        member_id: member_id.clone(),
                        status: PresenceStatus::parse(&status),
                        media_key: str_field(payload, &["media_key", "mediaKey"]),
                        behind_ms: i64_field(payload, &["behind_ms"]).unwrap_or(0),
                    };
                    session.presence.retain(|p| p.member_id != member_id);
                    session.presence.push(info);
                }
            }
            refresh_ui();
        }
        "member_joined" => {
            let member = payload
                .get("member")
                .and_then(parse_member)
                .or_else(|| parse_member(payload));
            if let Some(member) = member {
                let name = member.display_name.clone();
                {
                    let mut guard = SESSION.lock().unwrap();
                    let Some(session) = guard.as_mut() else { return };
                    if !session.members.iter().any(|m| m.member_id == member.member_id) {
                        session.members.push(member);
                        sort_members(session);
                    }
                }
                set_status(core_party::strings::joined_toast(&name));
            }
        }
        "member_left" => {
            let member_id = str_field(payload, &["member_id", "memberId", "id"]);
            let own = SESSION
                .lock()
                .unwrap()
                .as_ref()
                .map(|s| s.member_id.clone())
                .unwrap_or_default();
            if !member_id.is_empty() && member_id == own {
                end_session_local(
                    PartyServerError::Removed.message_ar().to_owned(),
                );
                return;
            }
            let mut name = String::new();
            {
                let mut guard = SESSION.lock().unwrap();
                let Some(session) = guard.as_mut() else { return };
                if let Some(member) =
                    session.members.iter().find(|m| m.member_id == member_id)
                {
                    name = member.display_name.clone();
                }
                session.members.retain(|m| m.member_id != member_id);
                session.presence.retain(|p| p.member_id != member_id);
            }
            refresh_ui();
            if !name.is_empty() {
                set_status(core_party::strings::left_toast(&name));
            }
        }
        "ended" => {
            end_session_local(core_party::strings::PARTY_ENDED.to_owned());
        }
        "media" => {
            if let Some(media) = parse_media(payload.get("media").or(Some(payload))) {
                let sender = str_field(payload, &["member_id", "memberId"]);
                let title = media.title.clone();
                {
                    let mut guard = SESSION.lock().unwrap();
                    let Some(session) = guard.as_mut() else { return };
                    // قصر التحكم على المضيف يشمل تغيير العمل
                    // إن عُرف المُرسل؛ بلا مُرسل يُقبل كما كان.
                    if session.host_only
                        && !sender.is_empty()
                        && sender != session.host_member_id
                    {
                        return;
                    }
                    session.media = Some(media);
                }
                refresh_ui();
                set_status(format!("عمل الغرفة الآن: {title}"));
                // عمل جديد بمصدر: الضيف ينتقل إليه تلقائياً.
                maybe_play_host_source();
            }
        }
        "stream" => {
            // مصدر المضيف: شكل الحمولة غير مؤكد، فيُقرأ
            // بتسامح (media مدمج أو source/stream_url/url
            // مباشرة) ويُدمج في عمل الغرفة ثم يُشغَّل عند
            // الضيف مرة واحدة عبر البوابة.
            let sender = str_field(payload, &["member_id", "memberId"]);
            let incoming = parse_media(payload.get("media").or(Some(payload)));
            let source = incoming
                .as_ref()
                .map(|m| m.source.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    str_field(payload, &["source", "stream_url", "url"])
                        .trim()
                        .to_owned()
                });
            if source.is_empty() {
                // إشعار بلا رابط: إن كان مصدر الغرفة معلوماً
                // من قبل فالبوابة تحسم، وإلا يُعلن بصدق.
                maybe_play_host_source();
                let known = SESSION
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|s| s.media.as_ref())
                    .map(|m| !m.source.trim().is_empty())
                    .unwrap_or(false);
                if !known {
                    set_status(
                        "وصل إشعار مصدر من المجموعة دون رابط تشغيل"
                            .to_owned(),
                    );
                }
                return;
            }
            {
                let mut guard = SESSION.lock().unwrap();
                let Some(session) = guard.as_mut() else { return };
                if session.host_only
                    && !sender.is_empty()
                    && sender != session.host_member_id
                {
                    return;
                }
                // عمل وارد معرّف يحل محل الحالي؛ وإلا يُحفظ
                // العمل الحالي (ومفتاحه) ويُحدَّث مصدره فقط.
                let mut media = match incoming {
                    Some(m) if !m.meta_id.is_empty() => m,
                    Some(m) => {
                        let mut current =
                            session.media.clone().unwrap_or_default();
                        if current.title.is_empty() {
                            current.title = m.title;
                        }
                        current
                    }
                    None => session.media.clone().unwrap_or_default(),
                };
                media.source = source;
                session.media = Some(media);
            }
            refresh_ui();
            maybe_play_host_source();
        }
        "chat" => {
            if let Some(msg) = payload
                .get("message")
                .and_then(parse_chat)
                .or_else(|| parse_chat(payload))
            {
                {
                    let mut guard = SESSION.lock().unwrap();
                    let Some(session) = guard.as_mut() else { return };
                    push_message(session, msg);
                }
                refresh_ui();
            }
        }
        _ => {}
    }
}

fn handle_presence_map(map: &Json, joins: bool) {
    let Json::Object(entries) = map else { return };
    let mut guard = SESSION.lock().unwrap();
    let Some(session) = guard.as_mut() else { return };
    for (member_id, value) in entries {
        if joins {
            let meta = value
                .get("metas")
                .and_then(Json::as_array)
                .and_then(|metas| metas.first());
            let info = PresenceInfo {
                member_id: member_id.clone(),
                status: meta
                    .map(|m| PresenceStatus::parse(&str_field(m, &["status"])))
                    .unwrap_or_default(),
                media_key: meta
                    .map(|m| str_field(m, &["media_key", "mediaKey"]))
                    .unwrap_or_default(),
                behind_ms: meta
                    .and_then(|m| i64_field(m, &["behind_ms"]))
                    .unwrap_or(0),
            };
            session.presence.retain(|p| &p.member_id != member_id);
            session.presence.push(info);
        } else {
            session.presence.retain(|p| &p.member_id != member_id);
        }
    }
    drop(guard);
    refresh_ui();
}

/// يعيد true إن وجب قطع الاتصال وإعادة المحاولة.
fn handle_frame(text: &str, joined: &mut bool) -> bool {
    let Ok(root) = Json::parse(text) else { return false };
    let event = str_field(&root, &["event"]);
    let payload = root.get("payload").cloned().unwrap_or(Json::Null);
    match event.as_str() {
        "phx_reply" => {
            if str_field(&payload, &["status"]) == "ok" {
                *joined = true;
            }
            false
        }
        "phx_error" | "phx_close" => true,
        "broadcast" => {
            let inner_event = str_field(&payload, &["event"]);
            let inner = payload.get("payload").cloned().unwrap_or(Json::Null);
            handle_broadcast(&inner_event, &inner);
            false
        }
        "presence_state" => {
            handle_presence_map(&payload, true);
            false
        }
        "presence_diff" => {
            if let Some(joins) = payload.get("joins") {
                handle_presence_map(joins, true);
            }
            if let Some(leaves) = payload.get("leaves") {
                handle_presence_map(leaves, false);
            }
            false
        }
        _ => false,
    }
}

fn realtime_thread(
    generation: u64,
    party_id: String,
    member_id: String,
    rx: mpsc::Receiver<Cmd>,
) {
    let topic = format!("realtime:watch-party:{party_id}");
    let mut backoff_secs = 1u64;
    while GENERATION.load(Ordering::Relaxed) == generation {
        let url = format!(
            "wss://api.nuvio.tv/realtime/v1/websocket?apikey={}&vsn=1.0.0",
            crate::auth_ui::PUBLISHABLE
        );
        let connected = tungstenite::connect(url.as_str());
        let mut socket = match connected {
            Ok((socket, _response)) => socket,
            Err(_) => {
                // تراجع أسي مع فحص الإنهاء أثناء الانتظار.
                for _ in 0..backoff_secs {
                    if GENERATION.load(Ordering::Relaxed) != generation {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
                backoff_secs = (backoff_secs * 2).min(30);
                continue;
            }
        };
        backoff_secs = 1;
        // مهلة قراءة قصيرة: خيط واحد يقرأ ويكتب ويوقّت.
        match socket.get_mut() {
            tungstenite::stream::MaybeTlsStream::Plain(stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
            }
            tungstenite::stream::MaybeTlsStream::Rustls(stream) => {
                let _ = stream.sock.set_read_timeout(Some(Duration::from_millis(200)));
            }
            _ => {}
        }
        let access = crate::auth_ui::access_token().unwrap_or_default();
        let join_payload = format!(
            "{{\"config\":{{\"broadcast\":{{\"ack\":false,\"self\":false}},\"presence\":{{\"key\":{}}},\"private\":true}},\"access_token\":{}}}",
            q(&member_id),
            q(&access),
        );
        let join_frame = format!(
            "{{\"topic\":{},\"event\":\"phx_join\",\"payload\":{join_payload},\"ref\":\"1\",\"join_ref\":\"1\"}}",
            q(&topic),
        );
        if socket.send(tungstenite::Message::Text(join_frame)).is_err() {
            continue;
        }
        let mut joined = false;
        let mut presence_tracked = false;
        let mut reference = 1u64;
        let mut last_phoenix_heartbeat = Instant::now();
        let mut last_state_broadcast = Instant::now();
        let mut last_presence = Instant::now();
        let mut last_correction = Instant::now();
        'connected: while GENERATION.load(Ordering::Relaxed) == generation {
            // أوامر صادرة من بقية التطبيق.
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Shutdown) => return,
                    Ok(Cmd::Broadcast { event, payload }) => {
                        let frame = phoenix_frame(
                            &topic,
                            "broadcast",
                            &format!(
                                "{{\"type\":\"broadcast\",\"event\":{},\"payload\":{payload}}}",
                                q(&event),
                            ),
                            None,
                        );
                        if socket.send(tungstenite::Message::Text(frame)).is_err() {
                            break 'connected;
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
            if joined && !presence_tracked {
                presence_tracked = true;
                let frame = phoenix_frame(
                    &topic,
                    "presence",
                    &format!(
                        "{{\"type\":\"presence\",\"event\":\"track\",\"payload\":{}}}",
                        presence_json(&own_presence()),
                    ),
                    None,
                );
                let _ = socket.send(tungstenite::Message::Text(frame));
                broadcast(
                    "state_request",
                    format!("{{\"member_id\":{}}}", q(&member_id)),
                );
                set_status("متصل بغرفة المشاهدة الجماعية".to_owned());
            }
            if last_phoenix_heartbeat.elapsed() >= Duration::from_secs(25) {
                last_phoenix_heartbeat = Instant::now();
                reference += 1;
                let frame = phoenix_frame(
                    "phoenix",
                    "heartbeat",
                    "{}",
                    Some(&reference.to_string()),
                );
                if socket.send(tungstenite::Message::Text(frame)).is_err() {
                    break 'connected;
                }
            }
            if joined && last_presence.elapsed() >= Duration::from_secs(20) {
                last_presence = Instant::now();
                let frame = phoenix_frame(
                    &topic,
                    "presence",
                    &format!(
                        "{{\"type\":\"presence\",\"event\":\"track\",\"payload\":{}}}",
                        presence_json(&own_presence()),
                    ),
                    None,
                );
                let _ = socket.send(tungstenite::Message::Text(frame));
            }
            if joined && last_state_broadcast.elapsed() >= Duration::from_secs(5) {
                last_state_broadcast = Instant::now();
                if let Some(pb) = local_playback(None, None, None) {
                    let frame = phoenix_frame(
                        &topic,
                        "broadcast",
                        &format!(
                            "{{\"type\":\"broadcast\",\"event\":\"state\",\"payload\":{{\"playback\":{}}}}}",
                            playback_json(&pb),
                        ),
                        None,
                    );
                    let _ = socket.send(tungstenite::Message::Text(frame));
                }
            }
            if last_correction.elapsed() >= Duration::from_secs(1) {
                last_correction = Instant::now();
                apply_correction();
            }
            match socket.read() {
                Ok(tungstenite::Message::Text(text)) => {
                    if handle_frame(&text, &mut joined) {
                        break 'connected;
                    }
                }
                Ok(tungstenite::Message::Ping(data)) => {
                    let _ = socket.send(tungstenite::Message::Pong(data));
                }
                Ok(tungstenite::Message::Close(_)) => break 'connected,
                Ok(_) => {}
                Err(tungstenite::Error::Io(err))
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => break 'connected,
            }
        }
        // انقطع: إعادة اتصال بتراجع ما دامت الجلسة قائمة.
        if GENERATION.load(Ordering::Relaxed) == generation {
            set_status("انقطع الاتصال اللحظي؛ تجري إعادة الاتصال…".to_owned());
            for _ in 0..backoff_secs {
                if GENERATION.load(Ordering::Relaxed) != generation {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            backoff_secs = (backoff_secs * 2).min(30);
        }
    }
}

// ---------- ربط الواجهة ----------

pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    *UI_WEAK.lock().unwrap() = Some(ui.as_weak());
    *DATA_DIR.lock().unwrap() = Some(data_dir);
    let state = ui.global::<PartyState>();

    state.on_create_room(|| {
        set_busy(true);
        std::thread::spawn(|| {
            if party_enabled() == Some(false) {
                set_status(
                    PartyServerError::Unavailable.message_ar().to_owned(),
                );
                return;
            }
            let media = current_media();
            let media_field = media
                .as_ref()
                .map(media_json)
                .unwrap_or_else(|| "null".into());
            // حالة تشغيل أولية من المشغّل إن كان يعمل.
            let playback_field = crate::jni_player::last_state()
                .filter(|s| s.loaded)
                .map(|s| {
                    playback_json(&WirePlayback {
                        seq: 0,
                        member_id: String::new(),
                        paused: s.paused,
                        position_ms: (s.position * 1000.0) as i64,
                        rate: *OWN_RATE.lock().unwrap(),
                        at_ms: wall_ms(),
                        media_key: media.as_ref().map(|m| m.key()).unwrap_or_default(),
                        waiting: s.loading || s.paused_for_cache,
                    })
                })
                .unwrap_or_else(|| "null".into());
            let extra = format!(
                "\"p_media\":{media_field},\"p_playback\":{playback_field}"
            );
            match rpc_snapshot("watch_party_create", &extra) {
                Ok(snap) => {
                    if let Err(err) =
                        start_session(snap, core_party::strings::YOURE_IN.to_owned())
                    {
                        set_status(arabic_error(&err));
                    }
                }
                Err(err) => set_status(arabic_error(&err)),
            }
        });
    });

    state.on_join_room(|code: SharedString| {
        let Some(code) = core_party::normalize_room_code(code.as_str()) else {
            set_status(core_party::strings::INVALID_CODE.to_owned());
            return;
        };
        set_busy(true);
        std::thread::spawn(move || {
            if party_enabled() == Some(false) {
                set_status(
                    PartyServerError::Unavailable.message_ar().to_owned(),
                );
                return;
            }
            let extra = format!("\"p_code\":{}", q(&code));
            // معاينة أولاً: خطأ معروف منها يحسم قبل الانضمام.
            match rpc_snapshot("watch_party_preview", &extra) {
                Ok(_) => {}
                Err(err) => {
                    if PartyServerError::from_text(&err)
                        != PartyServerError::Unknown
                    {
                        set_status(arabic_error(&err));
                        return;
                    }
                }
            }
            match rpc_snapshot("watch_party_join", &extra) {
                Ok(snap) => {
                    if let Err(err) =
                        start_session(snap, core_party::strings::YOURE_IN.to_owned())
                    {
                        set_status(arabic_error(&err));
                    }
                }
                Err(err) => set_status(arabic_error(&err)),
            }
        });
    });

    state.on_leave_room(|| leave_or_end(false));
    state.on_end_room(|| leave_or_end(true));

    state.on_toggle_host_only(|| {
        let (party_id, next) = {
            let guard = SESSION.lock().unwrap();
            match guard.as_ref() {
                Some(s) if s.is_host() => (s.party_id.clone(), !s.host_only),
                _ => return,
            }
        };
        std::thread::spawn(move || {
            let extra = format!(
                "\"p_party_id\":{},\"p_host_only\":{next}",
                q(&party_id)
            );
            match rpc_snapshot("watch_party_set_host_only", &extra) {
                Ok(snap) => {
                    apply_snapshot(snap);
                    if let Some(session) = SESSION.lock().unwrap().as_mut() {
                        session.host_only = next;
                    }
                    refresh_ui();
                    let member_id = SESSION
                        .lock()
                        .unwrap()
                        .as_ref()
                        .map(|s| s.member_id.clone())
                        .unwrap_or_default();
                    broadcast(
                        "status",
                        format!(
                            "{{\"member_id\":{},\"host_only\":{next}}}",
                            q(&member_id)
                        ),
                    );
                }
                Err(err) => set_status(arabic_error(&err)),
            }
        });
    });

    state.on_remove_member(|index: i32| {
        let (party_id, member_id) = {
            let guard = SESSION.lock().unwrap();
            let Some(session) = guard.as_ref() else { return };
            if !session.is_host() || index < 0 {
                return;
            }
            match session.members.get(index as usize) {
                Some(member) if member.member_id != session.member_id => {
                    (session.party_id.clone(), member.member_id.clone())
                }
                _ => return,
            }
        };
        std::thread::spawn(move || {
            let extra = format!(
                "\"p_party_id\":{},\"p_member_id\":{}",
                q(&party_id),
                q(&member_id),
            );
            match rpc_snapshot("watch_party_remove_member", &extra) {
                Ok(snap) => {
                    broadcast(
                        "member_left",
                        format!(
                            "{{\"member_id\":{},\"removed\":true}}",
                            q(&member_id)
                        ),
                    );
                    apply_snapshot(snap);
                    if let Some(session) = SESSION.lock().unwrap().as_mut() {
                        session.members.retain(|m| m.member_id != member_id);
                    }
                    refresh_ui();
                }
                Err(err) => set_status(arabic_error(&err)),
            }
        });
    });

    state.on_send_message(|text: SharedString| {
        let body = text.trim().to_owned();
        if body.is_empty() {
            return;
        }
        let (party_id, msg) = {
            let mut guard = SESSION.lock().unwrap();
            let Some(session) = guard.as_mut() else { return };
            let msg = ChatMsg {
                id: String::new(),
                member_id: session.member_id.clone(),
                name: identity().display_name,
                body: body.clone(),
                client_id: new_id(),
                sent_at_ms: session.server_now_ms(),
            };
            push_message(session, msg.clone());
            (session.party_id.clone(), msg)
        };
        refresh_ui();
        broadcast("chat", format!("{{\"message\":{}}}", chat_json(&msg)));
        std::thread::spawn(move || {
            let extra = format!(
                "\"p_party_id\":{},\"p_body\":{},\"p_client_id\":{}",
                q(&party_id),
                q(&msg.body),
                q(&msg.client_id),
            );
            if let Err(err) = rpc_party("watch_party_send_message", &extra) {
                set_status(arabic_error(&err));
            }
        });
    });
}

fn leave_or_end(end: bool) {
    let (party_id, member_id) = {
        let guard = SESSION.lock().unwrap();
        match guard.as_ref() {
            Some(s) => (s.party_id.clone(), s.member_id.clone()),
            None => return,
        }
    };
    if end {
        broadcast(
            "ended",
            format!("{{\"member_id\":{}}}", q(&member_id)),
        );
    } else {
        broadcast(
            "member_left",
            format!("{{\"member_id\":{}}}", q(&member_id)),
        );
    }
    std::thread::spawn(move || {
        let extra = format!("\"p_party_id\":{}", q(&party_id));
        let name = if end {
            "watch_party_end"
        } else {
            "watch_party_leave"
        };
        let result = rpc_party(name, &extra);
        // المغادرة المحلية تتم حتى لو فشل إشعار الخادم؛
        // heartbeat الغائب يُنهي العضوية عنده.
        end_session_local(match result {
            Ok(_) => core_party::strings::PARTY_ENDED.to_owned(),
            Err(err) => arabic_error(&err),
        });
    });
}
