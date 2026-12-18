//! البث المباشر: تحليل M3U وXtream Codes وXMLTV ومطابقة الدليل
//! (مهارة iptv-live، وشاشات mawj-2: 2.8–2.11).
//!
//! لا جلب ولا تخزين هنا: الطبقة الأعلى تجلب النص/JSON وتخزّن في
//! SQLite، وهذا الكريت يحلّل ويبني الروابط ويطابق القنوات بالبرامج.
//! لا محتوى ولا قوائم مدمجة؛ المصادر يُدخلها المستخدم، وبيانات
//! الاعتماد أسرار لا تُسجَّل ولا تظهر (Debug مقنّع أدناه).
//!
//! بنود غير مؤكدة معلّمة TODO(تحقق) ولم تُخترع: سلوك Stalker/MAG
//! (من بطاقة سلوك LiveTvPortalProviders.kt)، وفكّ Windows-1256،
//! وصيغة catch-up عند كل مزوّد.

use core_addons::json::Json;
use std::collections::HashMap;

/// نصوص البث المباشر حرفياً من mawj-2 (2.8–2.11) ومهارة iptv-live
/// (فصحى بصيغة المجهول حيث وردت في المهارة).
pub mod strings {
    pub const TITLE: &str = "البث المباشر";
    pub const LAST_WATCHED: &str = "آخر قناة شوهدت";
    pub const NOW: &str = "الآن";
    pub const NEXT: &str = "التالي";
    pub const RESUME: &str = "متابعة";
    pub const SEARCH_CHANNELS: &str = "البحث في القنوات";
    pub const ALL_CHANNELS: &str = "كل القنوات";
    pub const FAVOURITES: &str = "★ المفضلة";
    pub const CHANNELS: &str = "القنوات";
    pub const GUIDE: &str = "دليل البرامج";
    pub const AIRING_NOW: &str = "يُعرض الآن";
    pub const NO_PLAYLIST_TITLE: &str = "لا توجد قائمة مضبوطة";
    pub const NO_PLAYLIST_MESSAGE: &str =
        "تُضاف قائمة M3U أو أكثر من الإعدادات > التكاملات > البث المباشر لتظهر القنوات هنا.";
    pub const RECONNECTING: &str = "يُعاد الاتصال…";
    pub const ACCOUNT_EXPIRED: &str = "انتهى اشتراك هذا الحساب";
    pub const CHANNEL_UNAVAILABLE: &str = "القناة غير متاحة حاليًا";
    pub const NO_GUIDE: &str = "لا يوجد دليل برامج لهذه القناة";
    /// مثال mawj-2: «يُعرض الآن · متبقٍ ٢٩ د» (أرقام عربية مشرقية).
    pub fn remaining_minutes_label(minutes: u32) -> String {
        format!("{AIRING_NOW} · متبقٍ {} د", arabic_indic(minutes))
    }
    fn arabic_indic(mut n: u32) -> String {
        if n == 0 {
            return "٠".to_owned();
        }
        let mut out = String::new();
        while n > 0 {
            let d = char::from_u32('٠' as u32 + n % 10).unwrap_or('٠');
            out.insert(0, d);
            n /= 10;
        }
        out
    }
    // TODO(تحقق): بقية نصوص live_tv_* حرفياً من ملف نصوص موج
    // (إعدادات القوائم وXtream وStalker في mawj-3، وبطاقات parity).
}

// ---------------------------------------------------------------- M3U

/// ترويسة قائمة M3U: روابط الدليل وإزاحة التوقيت بالساعات.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaylistHeader {
    pub epg_urls: Vec<String>,
    pub tvg_shift_hours: f64,
}

/// قناة واحدة من قائمة M3U.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct M3uChannel {
    pub name: String,
    pub tvg_id: Option<String>,
    pub tvg_name: Option<String>,
    pub logo: Option<String>,
    pub group: Option<String>,
    pub chno: Option<u32>,
    pub tvg_shift_hours: Option<f64>,
    pub catchup: Option<String>,
    pub catchup_days: Option<u32>,
    pub catchup_source: Option<String>,
    pub user_agent: Option<String>,
    pub referrer: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct M3uPlaylist {
    pub header: PlaylistHeader,
    pub channels: Vec<M3uChannel>,
}

/// فكّ بايتات قائمة: UTF-8 أولاً (مع إزالة BOM)، وإلا Latin-1 مؤقتاً.
/// TODO(تحقق): Windows-1256 للقوائم العربية (مهارة iptv-live) —
/// يحتاج جدول ترميز أو اعتماد encoding_rs؛ لا يُخترع جدول هنا.
pub fn decode_playlist_bytes(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|b| *b as char).collect(),
    }
}

/// سمات `key="value"`؛ القيم قد تحوي مسافات وفواصل وعربية.
fn parse_attrs(text: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !(bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if key_start == i {
            break;
        }
        let key = text[key_start..i].to_ascii_lowercase();
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            // كلمة بلا قيمة (مثل مدة EXTINF): تُتجاوز.
            continue;
        }
        i += 1;
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let v = text[start..i].to_owned();
            i = (i + 1).min(bytes.len());
            v
        } else {
            let start = i;
            while i < bytes.len() && !(bytes[i] as char).is_whitespace() {
                i += 1;
            }
            text[start..i].to_owned()
        };
        attrs.push((key, value));
    }
    attrs
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

/// موضع أول فاصلة خارج علامات التنصيص: ما قبلها سمات، واسم
/// العرض بعدها كاملاً ولو حوى فواصل.
/// TODO(تحقق): مهارة iptv-live تصفها بآخر فاصلة خارج التنصيص؛
/// أول فاصلة هي سلوك المشغّلات الشائع وتحفظ أسماء فيها فواصل،
/// فيُراجَع وصف المهارة أو يُطابَق مع موج قبل الدمج.
fn first_comma_outside_quotes(text: &str) -> Option<usize> {
    let mut in_quotes = false;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'"' => in_quotes = !in_quotes,
            b',' if !in_quotes => return Some(i),
            _ => {}
        }
    }
    None
}

/// تحليل قائمة M3U سطراً سطراً، متسامحاً: ترويسة مفقودة، سمات
/// مفقودة، روابط بلا EXTINF، وسوم مجهولة تُتجاهل.
/// TODO(تحقق): حدّ طول السطر وعدد القنوات عند الاستيراد (SQLite
/// على دفعات في الطبقة الأعلى، مهارة iptv-live: data.md).
pub fn parse_m3u(text: &str) -> M3uPlaylist {
    let mut playlist = M3uPlaylist::default();
    let mut pending: Option<M3uChannel> = None;
    let mut pending_group: Option<String> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim().trim_start_matches('\u{FEFF}');
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTM3U") {
            let attrs = parse_attrs(rest);
            if let Some(urls) = attr(&attrs, "url-tvg").or_else(|| attr(&attrs, "x-tvg-url")) {
                playlist.header.epg_urls = urls
                    .split(',')
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            if let Some(shift) = attr(&attrs, "tvg-shift") {
                playlist.header.tvg_shift_hours = shift.parse().unwrap_or(0.0);
            }
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (meta, name) = match first_comma_outside_quotes(rest) {
                Some(i) => (&rest[..i], rest[i + 1..].trim()),
                None => (rest, ""),
            };
            let attrs = parse_attrs(meta);
            let mut channel = M3uChannel {
                name: name.to_owned(),
                tvg_id: attr(&attrs, "tvg-id").map(str::to_owned),
                tvg_name: attr(&attrs, "tvg-name").map(str::to_owned),
                logo: attr(&attrs, "tvg-logo").map(str::to_owned),
                group: attr(&attrs, "group-title")
                    .map(|g| normalize_group(g))
                    .or_else(|| pending_group.clone()),
                chno: attr(&attrs, "tvg-chno").and_then(|v| v.parse().ok()),
                tvg_shift_hours: attr(&attrs, "tvg-shift").and_then(|v| v.parse().ok()),
                catchup: attr(&attrs, "catchup").map(str::to_owned),
                catchup_days: attr(&attrs, "catchup-days").and_then(|v| v.parse().ok()),
                catchup_source: attr(&attrs, "catchup-source").map(str::to_owned),
                ..M3uChannel::default()
            };
            if channel.name.is_empty() {
                channel.name = channel.tvg_name.clone().unwrap_or_default();
            }
            pending = Some(channel);
        } else if let Some(rest) = line.strip_prefix("#EXTVLCOPT:") {
            if let Some(channel) = pending.as_mut() {
                if let Some((key, value)) = rest.split_once('=') {
                    match key.trim() {
                        "http-user-agent" => channel.user_agent = Some(value.trim().to_owned()),
                        "http-referrer" => channel.referrer = Some(value.trim().to_owned()),
                        _ => {}
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("#EXTGRP:") {
            pending_group = Some(normalize_group(rest));
            if let Some(channel) = pending.as_mut() {
                if channel.group.is_none() {
                    channel.group = pending_group.clone();
                }
            }
        } else if line.starts_with('#') {
            continue; // وسوم مجهولة (#KODIPROP وغيرها) تُتجاهل.
        } else {
            let mut channel = pending.take().unwrap_or_default();
            if channel.name.is_empty() {
                channel.name = line.to_owned();
            }
            channel.url = line.to_owned();
            playlist.channels.push(channel);
            pending_group = None;
        }
    }
    playlist
}

/// اسم مجموعة: تشذيب وطيّ المسافات، مع بقاء الأصل للعرض عملياً.
pub fn normalize_group(group: &str) -> String {
    group.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// رابط M3U من Xtream (`get.php`/`player_api.php`): يُعرض التحويل
/// إلى واجهة Xtream (أسرع، مع VOD ومسلسلات ودليل).
pub fn looks_like_xtream_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("get.php") || lower.contains("player_api.php")
}

/// تطبيع اسم قناة للمطابقة والبحث: أحرف صغيرة، إزالة وسوم الجودة
/// وبادئات الدول والترقيم، وتطبيع عربي (تشكيل وتطويل، أ/إ/آ→ا،
/// ى→ي، ة→ه، أرقام عربية مشرقية→غربية). مفتاح مطابقة فقط، لا عرض.
pub fn normalize_channel_name(name: &str) -> String {
    let mut cleaned = String::new();
    for ch in name.chars() {
        let ch = match ch {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            '٠'..='٩' => char::from_u32('0' as u32 + (ch as u32 - '٠' as u32)).unwrap_or(ch),
            '\u{0640}' | '\u{064B}'..='\u{0652}' | '\u{0670}' => continue,
            _ => ch,
        };
        if ch.is_alphanumeric() {
            cleaned.extend(ch.to_lowercase());
        } else {
            cleaned.push(' ');
        }
    }
    let mut words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|word| {
            !matches!(
                *word,
                "hd" | "fhd" | "uhd" | "4k" | "sd" | "hevc" | "h265" | "1080p" | "720p"
            )
        })
        .collect();
    // بادئة دولة من حرفين («AR:» و«|SA|» بعد إزالة الترقيم).
    if words.len() > 1
        && words[0].len() == 2
        && words[0].chars().all(|c| c.is_ascii_alphabetic())
    {
        words.remove(0);
    }
    words.join(" ")
}

// ------------------------------------------------------------- Xtream

/// بيانات اعتماد Xtream: سرّ، Debug مقنّع، ولا تُسجَّل أبداً.
/// الحفظ في Keystore بالطبقة الأعلى؛ هنا قيمة عابرة لبناء الروابط.
#[derive(Clone, PartialEq, Eq)]
pub struct XtreamCredentials {
    /// قاعدة الخادم كما أدخلها المستخدم، بلا شرطة أخيرة.
    pub base_url: String,
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for XtreamCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XtreamCredentials")
            .field("base_url", &self.base_url)
            .field("username", &"***")
            .field("password", &"***")
            .finish()
    }
}

impl XtreamCredentials {
    pub fn new(base_url: &str, username: &str, password: &str) -> XtreamCredentials {
        XtreamCredentials {
            base_url: base_url.trim().trim_end_matches('/').to_owned(),
            username: username.to_owned(),
            password: password.to_owned(),
        }
    }
    fn api(&self, action: Option<&str>) -> String {
        let mut url = format!(
            "{}/player_api.php?username={}&password={}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password)
        );
        if let Some(action) = action {
            url.push_str("&action=");
            url.push_str(action);
        }
        url
    }
    pub fn login_url(&self) -> String {
        self.api(None)
    }
    pub fn categories_url(&self, kind: XtreamKind) -> String {
        self.api(Some(kind.categories_action()))
    }
    pub fn streams_url(&self, kind: XtreamKind, category_id: Option<&str>) -> String {
        let mut url = self.api(Some(kind.streams_action()));
        if let Some(id) = category_id {
            url.push_str("&category_id=");
            url.push_str(&percent_encode(id));
        }
        url
    }
    pub fn vod_info_url(&self, vod_id: i64) -> String {
        format!("{}&vod_id={vod_id}", self.api(Some("get_vod_info")))
    }
    pub fn series_info_url(&self, series_id: i64) -> String {
        format!("{}&series_id={series_id}", self.api(Some("get_series_info")))
    }
    pub fn short_epg_url(&self, stream_id: i64, limit: u32) -> String {
        format!(
            "{}&stream_id={stream_id}&limit={limit}",
            self.api(Some("get_short_epg"))
        )
    }
    pub fn full_m3u_url(&self, output: &str) -> String {
        format!(
            "{}/get.php?username={}&password={}&type=m3u_plus&output={}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password),
            percent_encode(output)
        )
    }
    pub fn xmltv_url(&self) -> String {
        format!(
            "{}/xmltv.php?username={}&password={}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password)
        )
    }
    /// رابط بث مباشر؛ الامتداد من allowed_output_formats
    /// (يُفضَّل m3u8 إن سُمح، وإلا ts).
    pub fn live_stream_url(&self, stream_id: i64, allowed_formats: &[String]) -> String {
        let ext = if allowed_formats.iter().any(|f| f == "m3u8") {
            "m3u8"
        } else {
            "ts"
        };
        format!(
            "{}/live/{}/{}/{stream_id}.{ext}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password)
        )
    }
    pub fn movie_url(&self, stream_id: i64, container_extension: &str) -> String {
        format!(
            "{}/movie/{}/{}/{stream_id}.{}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password),
            container_extension.trim_start_matches('.')
        )
    }
    pub fn episode_url(&self, episode_id: i64, container_extension: &str) -> String {
        format!(
            "{}/series/{}/{}/{episode_id}.{}",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password),
            container_extension.trim_start_matches('.')
        )
    }
    /// رابط إعادة (catch-up) بالصيغة الشائعة؛ وقت البدء بتوقيت
    /// الخادم بصيغة `YYYY-MM-DD:HH-MM`.
    /// TODO(تحقق): الصيغة تختلف عند المزوّدين (بديل
    /// streaming/timeshift.php)؛ تُخفى الإعادة إن فشلت.
    pub fn catchup_url(
        &self,
        stream_id: i64,
        duration_minutes: u32,
        start_server_time: &str,
    ) -> String {
        format!(
            "{}/timeshift/{}/{}/{duration_minutes}/{start_server_time}/{stream_id}.ts",
            self.base_url,
            percent_encode(&self.username),
            percent_encode(&self.password)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XtreamKind {
    Live,
    Vod,
    Series,
}

impl XtreamKind {
    fn categories_action(&self) -> &'static str {
        match self {
            XtreamKind::Live => "get_live_categories",
            XtreamKind::Vod => "get_vod_categories",
            XtreamKind::Series => "get_series_categories",
        }
    }
    fn streams_action(&self) -> &'static str {
        match self {
            XtreamKind::Live => "get_live_streams",
            XtreamKind::Vod => "get_vod_streams",
            XtreamKind::Series => "get_series",
        }
    }
}

/// ترميز مئوي لمكوّن رابط (أسماء مستخدمين وكلمات مرور فيها رموز).
pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    Active,
    Expired,
    Banned,
    Disabled,
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamAccount {
    pub authenticated: bool,
    pub status: AccountStatus,
    /// انتهاء الاشتراك بثواني Unix، إن وُجد.
    pub exp_date_unix: Option<i64>,
    pub max_connections: Option<u32>,
    pub active_connections: Option<u32>,
    pub is_trial: bool,
    pub allowed_output_formats: Vec<String>,
}

impl Default for AccountStatus {
    fn default() -> Self {
        AccountStatus::Unknown
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamServer {
    pub url: Option<String>,
    pub port: Option<u32>,
    pub https_port: Option<u32>,
    pub protocol: Option<String>,
    pub timezone: Option<String>,
    pub timestamp_now: Option<i64>,
}

fn json_i64(value: Option<&Json>) -> Option<i64> {
    value.and_then(Json::as_i64)
}
fn json_u32(value: Option<&Json>) -> Option<u32> {
    json_i64(value).and_then(|n| u32::try_from(n).ok())
}
fn json_str(value: Option<&Json>) -> Option<String> {
    value.and_then(Json::as_nonempty_str).map(str::to_owned)
}
fn json_flag(value: Option<&Json>) -> bool {
    match value {
        Some(Json::Bool(b)) => *b,
        other => json_i64(other).unwrap_or(0) != 0,
    }
}

/// تحليل رد تسجيل الدخول (`user_info` و`server_info`) دفاعياً:
/// الأرقام قد تأتي نصوصاً، والحقول قد تغيب.
pub fn parse_xtream_login(root: &Json) -> (XtreamAccount, XtreamServer) {
    let user = root.get("user_info");
    let get = |key: &str| user.and_then(|u| u.get(key));
    let status = match json_str(get("status")).as_deref() {
        Some(s) if s.eq_ignore_ascii_case("active") => AccountStatus::Active,
        Some(s) if s.eq_ignore_ascii_case("expired") => AccountStatus::Expired,
        Some(s) if s.eq_ignore_ascii_case("banned") => AccountStatus::Banned,
        Some(s) if s.eq_ignore_ascii_case("disabled") => AccountStatus::Disabled,
        _ => AccountStatus::Unknown,
    };
    let account = XtreamAccount {
        authenticated: json_flag(get("auth")),
        status,
        exp_date_unix: json_i64(get("exp_date")),
        max_connections: json_u32(get("max_connections")),
        active_connections: json_u32(get("active_cons")),
        is_trial: json_flag(get("is_trial")),
        allowed_output_formats: get("allowed_output_formats")
            .map(Json::as_string_vec)
            .unwrap_or_default(),
    };
    let server_json = root.get("server_info");
    let sget = |key: &str| server_json.and_then(|s| s.get(key));
    let server = XtreamServer {
        url: json_str(sget("url")),
        port: json_u32(sget("port")),
        https_port: json_u32(sget("https_port")),
        protocol: json_str(sget("server_protocol")),
        timezone: json_str(sget("timezone")),
        timestamp_now: json_i64(sget("timestamp_now")),
    };
    (account, server)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamCategory {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
}

pub fn parse_xtream_categories(root: &Json) -> Vec<XtreamCategory> {
    root.as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(|item| {
            Some(XtreamCategory {
                id: json_str(item.get("category_id"))
                    .or_else(|| json_i64(item.get("category_id")).map(|n| n.to_string()))?,
                name: json_str(item.get("category_name")).unwrap_or_default(),
                parent_id: json_str(item.get("parent_id")),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamLiveStream {
    pub stream_id: i64,
    pub name: String,
    pub icon: Option<String>,
    pub epg_channel_id: Option<String>,
    pub category_id: Option<String>,
    pub has_archive: bool,
    pub archive_duration_days: Option<u32>,
}

pub fn parse_xtream_live_streams(root: &Json) -> Vec<XtreamLiveStream> {
    root.as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(|item| {
            Some(XtreamLiveStream {
                stream_id: json_i64(item.get("stream_id"))?,
                name: json_str(item.get("name")).unwrap_or_default(),
                icon: json_str(item.get("stream_icon")),
                epg_channel_id: json_str(item.get("epg_channel_id")),
                category_id: json_str(item.get("category_id"))
                    .or_else(|| json_i64(item.get("category_id")).map(|n| n.to_string())),
                has_archive: json_flag(item.get("tv_archive")),
                archive_duration_days: json_u32(item.get("tv_archive_duration")),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamVodStream {
    pub stream_id: i64,
    pub name: String,
    pub icon: Option<String>,
    pub rating: Option<f64>,
    pub container_extension: Option<String>,
    /// معرّف TMDB إن وُجد: يعيد استخدام صفحة تفاصيل المركز الإعلامي.
    pub tmdb_id: Option<i64>,
    pub category_id: Option<String>,
}

pub fn parse_xtream_vod_streams(root: &Json) -> Vec<XtreamVodStream> {
    root.as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(|item| {
            Some(XtreamVodStream {
                stream_id: json_i64(item.get("stream_id"))?,
                name: json_str(item.get("name")).unwrap_or_default(),
                icon: json_str(item.get("stream_icon")),
                rating: item.get("rating").and_then(Json::as_f64),
                container_extension: json_str(item.get("container_extension")),
                tmdb_id: json_i64(item.get("tmdb")).or_else(|| json_i64(item.get("tmdb_id"))),
                category_id: json_str(item.get("category_id")),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamSeries {
    pub series_id: i64,
    pub name: String,
    pub cover: Option<String>,
    pub plot: Option<String>,
    pub rating: Option<f64>,
    pub tmdb_id: Option<i64>,
    pub category_id: Option<String>,
}

pub fn parse_xtream_series(root: &Json) -> Vec<XtreamSeries> {
    root.as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(|item| {
            Some(XtreamSeries {
                series_id: json_i64(item.get("series_id"))?,
                name: json_str(item.get("name")).unwrap_or_default(),
                cover: json_str(item.get("cover")),
                plot: json_str(item.get("plot")),
                rating: item.get("rating").and_then(Json::as_f64),
                tmdb_id: json_i64(item.get("tmdb")).or_else(|| json_i64(item.get("tmdb_id"))),
                category_id: json_str(item.get("category_id")),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XtreamEpisode {
    pub id: i64,
    pub season: u32,
    pub episode_num: u32,
    pub title: String,
    pub container_extension: Option<String>,
}

/// حلقات `get_series_info`: `episodes` كائن بمفاتيح المواسم أو
/// مصفوفة عند بعض اللوحات؛ يُقبل الشكلان.
pub fn parse_xtream_episodes(root: &Json) -> Vec<XtreamEpisode> {
    let mut episodes = Vec::new();
    let mut push = |season: u32, item: &Json| {
        if let Some(id) = json_i64(item.get("id")) {
            episodes.push(XtreamEpisode {
                id,
                season: json_u32(item.get("season")).unwrap_or(season),
                episode_num: json_u32(item.get("episode_num")).unwrap_or(0),
                title: json_str(item.get("title")).unwrap_or_default(),
                container_extension: json_str(item.get("container_extension")),
            });
        }
    };
    match root.get("episodes") {
        Some(Json::Object(seasons)) => {
            for (season_key, list) in seasons {
                let season: u32 = season_key.parse().unwrap_or(0);
                for item in list.as_array().unwrap_or(&[]) {
                    push(season, item);
                }
            }
        }
        Some(Json::Array(list)) => {
            for item in list {
                push(0, item);
            }
        }
        _ => {}
    }
    episodes.sort_by_key(|e| (e.season, e.episode_num));
    episodes
}

/// فكّ Base64 صغير بلا تبعيات (عناوين دليل Xtream تأتي مشفّرة
/// عند لوحات كثيرة). يعيد None عند أي حرف غير صالح.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
            b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let cleaned: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in cleaned.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut acc: u32 = 0;
        let mut count = 0;
        for byte in chunk {
            if *byte == b'=' {
                break;
            }
            acc = (acc << 6) | value(*byte)?;
            count += 1;
        }
        if count < 2 {
            return None;
        }
        acc <<= 6 * (4 - count);
        out.push((acc >> 16) as u8);
        if count > 2 {
            out.push((acc >> 8) as u8);
        }
        if count > 3 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// نص دليل Xtream: يُفكّ Base64 إن كان صالحاً ونتج UTF-8 صالح،
/// وإلا يُستخدم كما هو.
pub fn decode_epg_text(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 4 && trimmed.len() % 4 == 0 {
        if let Some(bytes) = base64_decode(trimmed) {
            if let Ok(decoded) = String::from_utf8(bytes) {
                if !decoded.is_empty()
                    && decoded.chars().all(|c| !c.is_control() || c == '\n')
                {
                    return decoded;
                }
            }
        }
    }
    text.to_owned()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EpgListing {
    pub title: String,
    pub description: Option<String>,
    pub start_unix: Option<i64>,
    pub stop_unix: Option<i64>,
    pub now_playing: bool,
    pub has_archive: bool,
}

/// دليل قصير/كامل لقناة (`get_short_epg`/`get_simple_data_table`).
pub fn parse_xtream_epg(root: &Json) -> Vec<EpgListing> {
    root.get("epg_listings")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .map(|item| EpgListing {
            title: decode_epg_text(&json_str(item.get("title")).unwrap_or_default()),
            description: json_str(item.get("description")).map(|d| decode_epg_text(&d)),
            start_unix: json_i64(item.get("start_timestamp")),
            stop_unix: json_i64(item.get("stop_timestamp")),
            now_playing: json_flag(item.get("now_playing")),
            has_archive: json_flag(item.get("has_archive")),
        })
        .collect()
}

// TODO(تحقق): Stalker/MAG — بروتوكول مختلف (رابط بوابة + MAC ←
// مصافحة رمز). يُنقل سلوكه من بطاقة LiveTvPortalProviders.kt في
// موج قبل كتابة أي كود له؛ لا يُخترع هنا.

// -------------------------------------------------------------- XMLTV

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuideChannel {
    pub id: String,
    pub display_names: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Programme {
    pub channel_id: String,
    /// بدء/انتهاء بثواني Unix؛ الانتهاء قد يغيب فيُستنتج من التالي.
    pub start_unix: i64,
    pub stop_unix: Option<i64>,
    pub title: String,
    pub sub_title: Option<String>,
    pub description: Option<String>,
    pub categories: Vec<String>,
    /// (موسم، حلقة) من xmltv_ns بعد التحويل إلى ترقيم يبدأ من 1.
    pub season_episode: Option<(u32, u32)>,
    pub icon: Option<String>,
    pub is_new: bool,
    pub previously_shown: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guide {
    pub channels: Vec<GuideChannel>,
    pub programmes: Vec<Programme>,
}

/// أيام منذ 1970-01-01 (خوارزمية days-from-civil).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// وقت XMLTV `YYYYMMDDhhmmss ±hhmm` (الثواني أو الإزاحة قد تغيب؛
/// غياب الإزاحة UTC وفق المواصفة، ويُطبَّق tvg-shift فوقه عند الحاجة).
pub fn parse_xmltv_time(text: &str) -> Option<i64> {
    let text = text.trim();
    let (digits, offset) = match text.split_once(char::is_whitespace) {
        Some((d, o)) => (d, Some(o.trim())),
        None => (text, None),
    };
    if digits.len() < 12 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num = |from: usize, to: usize| digits[from..to].parse::<i64>().ok();
    let (year, month, day, hour, minute) =
        (num(0, 4)?, num(4, 6)?, num(6, 8)?, num(8, 10)?, num(10, 12)?);
    let second = if digits.len() >= 14 { num(12, 14)? } else { 0 };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let mut unix = days_from_civil(year, month, day) * 86400
        + hour * 3600
        + minute * 60
        + second;
    if let Some(offset) = offset {
        let sign = match offset.as_bytes().first() {
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return None,
        };
        let body = &offset[1..];
        if body.len() != 4 || !body.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let oh: i64 = body[..2].parse().ok()?;
        let om: i64 = body[2..].parse().ok()?;
        unix -= sign * (oh * 3600 + om * 60);
    }
    Some(unix)
}

/// `xmltv_ns`: `season.episode.part` بترقيم يبدأ من صفر، و`/total` اختياري.
pub fn parse_xmltv_ns(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    let season: u32 = parts.next()?.split('/').next()?.trim().parse().ok()?;
    let episode: u32 = parts.next()?.split('/').next()?.trim().parse().ok()?;
    Some((season + 1, episode + 1))
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        match decoded {
            Some(ch) => out.push(ch),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// سمات وسم XML (`key="value"` أو `key='value'`)، مفكوكة الكيانات.
fn parse_xml_attrs(text: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != b'=' && !(bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if start == i {
            break;
        }
        let key = text[start..i].to_ascii_lowercase();
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
            let quote = bytes[i];
            i += 1;
            let value_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            attrs.push((key, decode_entities(&text[value_start..i])));
            i = (i + 1).min(bytes.len());
        }
    }
    attrs
}

fn xml_attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// اختيار عنوان بلغات متعددة: العربية أولاً، ثم لغة ثانية يحددها
/// المستدعي، ثم أي عنوان.
fn pick_localized<'a>(values: &'a [(Option<String>, String)], second_lang: Option<&str>) -> Option<&'a str> {
    for wanted in [Some("ar"), second_lang] {
        if let Some(wanted) = wanted {
            if let Some((_, text)) = values
                .iter()
                .find(|(lang, _)| lang.as_deref() == Some(wanted))
            {
                return Some(text);
            }
        }
    }
    values.first().map(|(_, text)| text.as_str())
}

/// تحليل XMLTV بمسح متدفق بلا DOM (الملفات قد تتجاوز 100MB؛
/// يُمرَّر النص هنا والطبقة الأعلى تقرأ gzip وتقتطع النافذة).
/// `window` نافذة زمنية اختيارية (من، إلى) بثواني Unix تُبقي
/// البرامج المتقاطعة معها فقط. عناصر مجهولة تُتجاهل.
/// TODO(تحقق): قراءة متدفقة حقيقية من ملف (quick-xml/flate2 عند
/// اعتماد تبعيات) وحدّ طول النصوص.
pub fn parse_xmltv(text: &str, window: Option<(i64, i64)>, second_lang: Option<&str>) -> Guide {
    let mut guide = Guide::default();
    let mut channel: Option<GuideChannel> = None;
    let mut programme: Option<Programme> = None;
    let mut titles: Vec<(Option<String>, String)> = Vec::new();
    let mut descs: Vec<(Option<String>, String)> = Vec::new();
    // وسم نصي مفتوح حالياً: (الاسم، اللغة، النظام).
    let mut open_text: Option<(String, Option<String>, Option<String>)> = None;

    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        let before = &rest[..lt];
        if let Some((tag, lang, system)) = &open_text {
            let value = decode_entities(before).trim().to_owned();
            if !value.is_empty() {
                match tag.as_str() {
                    "display-name" => {
                        if let Some(ch) = channel.as_mut() {
                            ch.display_names.push(value);
                        }
                    }
                    "title" => titles.push((lang.clone(), value)),
                    "desc" => descs.push((lang.clone(), value)),
                    "sub-title" => {
                        if let Some(p) = programme.as_mut() {
                            if p.sub_title.is_none() {
                                p.sub_title = Some(value);
                            }
                        }
                    }
                    "category" => {
                        if let Some(p) = programme.as_mut() {
                            p.categories.push(value);
                        }
                    }
                    "episode-num" => {
                        if system.as_deref() == Some("xmltv_ns") {
                            if let Some(p) = programme.as_mut() {
                                p.season_episode = parse_xmltv_ns(&value);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some(gt) = rest[lt..].find('>') else { break };
        let raw_tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        let raw_tag = raw_tag.trim();
        if raw_tag.starts_with('!') || raw_tag.starts_with('?') {
            continue; // تعليقات وDOCTYPE وإعلانات XML.
        }
        if let Some(name) = raw_tag.strip_prefix('/') {
            match name.trim() {
                "channel" => {
                    if let Some(ch) = channel.take() {
                        guide.channels.push(ch);
                    }
                }
                "programme" => {
                    if let Some(mut p) = programme.take() {
                        p.title = pick_localized(&titles, second_lang)
                            .unwrap_or_default()
                            .to_owned();
                        p.description =
                            pick_localized(&descs, second_lang).map(str::to_owned);
                        titles.clear();
                        descs.clear();
                        let in_window = window.map_or(true, |(from, to)| {
                            p.start_unix < to && p.stop_unix.unwrap_or(p.start_unix) >= from
                        });
                        if in_window {
                            guide.programmes.push(p);
                        }
                    }
                }
                _ => {}
            }
            open_text = None;
            continue;
        }
        let self_closing = raw_tag.ends_with('/');
        let body = raw_tag.trim_end_matches('/').trim();
        let (name, attr_text) = match body.find(char::is_whitespace) {
            Some(i) => (&body[..i], &body[i..]),
            None => (body, ""),
        };
        let attrs = parse_xml_attrs(attr_text);
        match name {
            "channel" => {
                channel = Some(GuideChannel {
                    id: xml_attr(&attrs, "id").unwrap_or_default().to_owned(),
                    ..GuideChannel::default()
                });
            }
            "programme" => {
                let start = xml_attr(&attrs, "start").and_then(parse_xmltv_time);
                programme = start.map(|start_unix| Programme {
                    channel_id: xml_attr(&attrs, "channel").unwrap_or_default().to_owned(),
                    start_unix,
                    stop_unix: xml_attr(&attrs, "stop").and_then(parse_xmltv_time),
                    ..Programme::default()
                });
                titles.clear();
                descs.clear();
            }
            "icon" => {
                if let Some(src) = xml_attr(&attrs, "src") {
                    if let Some(p) = programme.as_mut() {
                        if p.icon.is_none() {
                            p.icon = Some(src.to_owned());
                        }
                    } else if let Some(ch) = channel.as_mut() {
                        if ch.icon.is_none() {
                            ch.icon = Some(src.to_owned());
                        }
                    }
                }
            }
            "new" => {
                if let Some(p) = programme.as_mut() {
                    p.is_new = true;
                }
            }
            "previously-shown" => {
                if let Some(p) = programme.as_mut() {
                    p.previously_shown = true;
                }
            }
            "display-name" | "title" | "desc" | "sub-title" | "category" | "episode-num"
                if !self_closing =>
            {
                open_text = Some((
                    name.to_owned(),
                    xml_attr(&attrs, "lang").map(str::to_owned),
                    xml_attr(&attrs, "system").map(str::to_owned),
                ));
            }
            _ => {}
        }
    }
    // انتهاء مفقود: يُستنتج من بدء البرنامج التالي على القناة نفسها.
    guide
        .programmes
        .sort_by(|a, b| a.channel_id.cmp(&b.channel_id).then(a.start_unix.cmp(&b.start_unix)));
    for i in 0..guide.programmes.len() {
        if guide.programmes[i].stop_unix.is_none() {
            let next_start = guide
                .programmes
                .get(i + 1)
                .filter(|next| next.channel_id == guide.programmes[i].channel_id)
                .map(|next| next.start_unix);
            guide.programmes[i].stop_unix = next_start;
        }
    }
    guide
}

// ----------------------------------------------------- مطابقة الدليل

/// مرجع قناة للمطابقة (من M3U أو Xtream).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChannelRef {
    pub epg_id: Option<String>,
    pub name: String,
    pub tvg_name: Option<String>,
}

/// مطابقة كل قناة بمعرّف قناة الدليل، بترتيب: ربط يدوي محفوظ
/// (يغلب دائماً)، ثم tvg-id/epg_channel_id (بلا حساسية حالة)،
/// ثم الاسم المطبّع. قناة بلا دليل تبقى None ولا تُحذف أبداً.
pub fn match_guide_channels(
    channels: &[ChannelRef],
    guide: &Guide,
    manual: &HashMap<String, String>,
) -> Vec<Option<String>> {
    let by_id: HashMap<String, &str> = guide
        .channels
        .iter()
        .map(|ch| (ch.id.trim().to_ascii_lowercase(), ch.id.as_str()))
        .collect();
    let mut by_name: HashMap<String, &str> = HashMap::new();
    for ch in &guide.channels {
        for name in &ch.display_names {
            by_name
                .entry(normalize_channel_name(name))
                .or_insert(ch.id.as_str());
        }
    }
    channels
        .iter()
        .map(|channel| {
            if let Some(mapped) = manual.get(&channel.name) {
                return Some(mapped.clone());
            }
            if let Some(epg_id) = &channel.epg_id {
                if let Some(id) = by_id.get(&epg_id.trim().to_ascii_lowercase()) {
                    return Some((*id).to_owned());
                }
            }
            for candidate in [channel.tvg_name.as_deref(), Some(channel.name.as_str())]
                .into_iter()
                .flatten()
            {
                if let Some(id) = by_name.get(&normalize_channel_name(candidate)) {
                    return Some((*id).to_owned());
                }
            }
            None
        })
        .collect()
}

/// الآن/التالي لقناة دليل عند لحظة معينة (نصف مفتوح [start, stop)).
pub fn now_next<'a>(
    guide: &'a Guide,
    guide_channel_id: &str,
    now_unix: i64,
) -> (Option<&'a Programme>, Option<&'a Programme>) {
    let mut now = None;
    let mut next = None;
    for programme in guide
        .programmes
        .iter()
        .filter(|p| p.channel_id == guide_channel_id)
    {
        if programme.start_unix <= now_unix
            && programme.stop_unix.map_or(true, |stop| now_unix < stop)
        {
            now = Some(programme);
        } else if programme.start_unix > now_unix {
            if next.map_or(true, |n: &Programme| programme.start_unix < n.start_unix) {
                next = Some(programme);
            }
        }
    }
    (now, next)
}

/// نسبة تقدّم البرنامج الحالي 0.0..=1.0 لخط التقدّم في البطاقة.
pub fn programme_progress(programme: &Programme, now_unix: i64) -> Option<f64> {
    let stop = programme.stop_unix?;
    if stop <= programme.start_unix {
        return None;
    }
    let ratio = (now_unix - programme.start_unix) as f64 / (stop - programme.start_unix) as f64;
    Some(ratio.clamp(0.0, 1.0))
}

// -------------------------------------------------- مصادر الدليل

/// أقصى عدد مصادر دليل تُجلب في المرة الواحدة (2.9): المحفوظ
/// أولاً، ثم ترويسة القائمة، ثم المشتق من Xtream.
pub const MAX_EPG_SOURCES: usize = 3;

fn valid_http_url(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && url.len() > "https://".len()
}

/// روابط الدليل المحفوظة (`livetv.epg_urls`): قد تحمل أكثر من
/// رابط مفصولاً بفاصلة أو سطر أو مسافة (صيغة الإدخال حرة).
pub fn split_saved_epg_urls(saved: &str) -> Vec<String> {
    saved
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|u| valid_http_url(u))
        .map(str::to_owned)
        .collect()
}

/// فكّ ترميز مئوي لقيمة استعلام؛ `+` يبقى حرفياً لأن كلمات
/// المرور قد تحمله.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next()?;
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

/// رابط `xmltv.php` مشتق من رابط Xtream المحفوظ (بصيغة
/// `get.php`/`player_api.php` أو قاعدة مع بيانات اعتماد في
/// الاستعلام). الناتج يحمل بيانات الاعتماد: سرّ لا يُسجَّل.
pub fn derive_xmltv_url(livetv_url: &str) -> Option<String> {
    let username = query_param(livetv_url, "username")?;
    let password = query_param(livetv_url, "password")?;
    if username.is_empty() || password.is_empty() {
        return None;
    }
    let (scheme, rest) = livetv_url.split_once("://")?;
    let authority = rest.split('/').next()?;
    if authority.is_empty() {
        return None;
    }
    let base = format!("{scheme}://{authority}");
    Some(XtreamCredentials::new(&base, &username, &password).xmltv_url())
}

/// تجميع مصادر الدليل بترتيب الأولوية، بلا تكرار، وبحدّ
/// `MAX_EPG_SOURCES`: ١) المحفوظ `livetv.epg_urls`
/// ٢) ترويسة `url-tvg` من القائمة ٣) `xmltv.php` المشتق.
pub fn collect_epg_sources(
    saved: Option<&str>,
    header_urls: &[String],
    livetv_url: Option<&str>,
) -> Vec<String> {
    let mut sources: Vec<String> = Vec::new();
    let mut push = |url: String| {
        if valid_http_url(&url) && !sources.contains(&url) && sources.len() < MAX_EPG_SOURCES {
            sources.push(url);
        }
    };
    if let Some(saved) = saved {
        for url in split_saved_epg_urls(saved) {
            push(url);
        }
    }
    for url in header_urls {
        push(url.trim().to_owned());
    }
    if let Some(url) = livetv_url.and_then(derive_xmltv_url) {
        push(url);
    }
    sources
}

/// دليل مضغوط gzip؟ بالامتداد (قبل الاستعلام) أو بالبصمة.
/// لا فكّ ضغط هنا ولا في الطبقة الأعلى بعد (لا تبعية flate2)،
/// فيُصرَّح للمستخدم بدل عرض فراغ صامت.
pub fn is_gzip_guide(url: &str, bytes: &[u8]) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    path.ends_with(".gz") || bytes.starts_with(&[0x1F, 0x8B])
}

/// مراجع مطابقة قنوات القائمة (tvg-id ثم tvg-name ثم الاسم)
/// بحدّ عدد القنوات المعروضة نفسه.
pub fn channel_refs(playlist: &M3uPlaylist, limit: usize) -> Vec<ChannelRef> {
    playlist
        .channels
        .iter()
        .take(limit)
        .map(|ch| ChannelRef {
            epg_id: ch.tvg_id.clone(),
            name: ch.name.clone(),
            tvg_name: ch.tvg_name.clone(),
        })
        .collect()
}

/// دمج أدلة مصادر متعددة: قنوات بلا تكرار معرّف، وبرامج بلا
/// تكرار (قناة، بدء، عنوان)، مرتبة بالقناة ثم البدء.
pub fn merge_guides(guides: Vec<Guide>) -> Guide {
    let mut merged = Guide::default();
    for guide in guides {
        for channel in guide.channels {
            if !merged.channels.iter().any(|c| c.id == channel.id) {
                merged.channels.push(channel);
            }
        }
        for programme in guide.programmes {
            let duplicate = merged.programmes.iter().any(|p| {
                p.channel_id == programme.channel_id
                    && p.start_unix == programme.start_unix
                    && p.title == programme.title
            });
            if !duplicate {
                merged.programmes.push(programme);
            }
        }
    }
    merged
        .programmes
        .sort_by(|a, b| a.channel_id.cmp(&b.channel_id).then(a.start_unix.cmp(&b.start_unix)));
    merged
}

/// برامج قناة دليل متقاطعة مع نافذة [from, to)، مرتبة بالبدء،
/// بحدّ أقصى لورقة الدليل.
pub fn programmes_for<'a>(
    guide: &'a Guide,
    guide_channel_id: &str,
    from_unix: i64,
    to_unix: i64,
    limit: usize,
) -> Vec<&'a Programme> {
    let mut list: Vec<&Programme> = guide
        .programmes
        .iter()
        .filter(|p| {
            p.channel_id == guide_channel_id
                && p.start_unix < to_unix
                && p.stop_unix.unwrap_or(p.start_unix) >= from_unix
        })
        .collect();
    list.sort_by_key(|p| p.start_unix);
    list.truncate(limit);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    const M3U: &str = "#EXTM3U url-tvg=\"https://example.com/guide.xml.gz,https://example.com/g2.xml\" tvg-shift=\"1\"\r\n\
#EXTINF:-1 tvg-id=\"kbs2.kr\" tvg-name=\"KBS2\" tvg-logo=\"https://example.com/k.png\" group-title=\"كوريا, دراما\" tvg-chno=\"12\" catchup=\"default\" catchup-days=\"3\",KBS2, القناة\r\n\
#EXTVLCOPT:http-user-agent=SomeUA\r\n\
#EXTVLCOPT:http-referrer=https://example.com/\r\n\
https://example.com/live/kbs2.m3u8\r\n\
#EXTINF:-1 group-title=\"أخبار\",الجزيرة\r\n\
https://example.com/live/aj.m3u8\r\n\
https://example.com/live/bare.m3u8\r\n";

    #[test]
    fn parses_m3u_with_arabic_and_commas_in_quotes() {
        let playlist = parse_m3u(M3U);
        assert_eq!(playlist.header.epg_urls.len(), 2);
        assert_eq!(playlist.header.tvg_shift_hours, 1.0);
        assert_eq!(playlist.channels.len(), 3);
        let first = &playlist.channels[0];
        assert_eq!(first.name, "KBS2, القناة");
        assert_eq!(first.tvg_id.as_deref(), Some("kbs2.kr"));
        assert_eq!(first.group.as_deref(), Some("كوريا, دراما"));
        assert_eq!(first.chno, Some(12));
        assert_eq!(first.catchup_days, Some(3));
        assert_eq!(first.user_agent.as_deref(), Some("SomeUA"));
        assert_eq!(first.referrer.as_deref(), Some("https://example.com/"));
        assert_eq!(playlist.channels[2].name, "https://example.com/live/bare.m3u8");
    }

    #[test]
    fn decodes_bom_and_detects_xtream_urls() {
        assert_eq!(decode_playlist_bytes(&[0xEF, 0xBB, 0xBF, b'a']), "a");
        assert!(looks_like_xtream_url(
            "http://host/get.php?username=u&password=p&type=m3u_plus"
        ));
        assert!(!looks_like_xtream_url("https://example.com/list.m3u"));
    }

    #[test]
    fn normalizes_channel_names_for_matching() {
        assert_eq!(normalize_channel_name("AR: Al Jazeera HD"), "al jazeera");
        assert_eq!(normalize_channel_name("|SA| KBS2 FHD"), "kbs2");
        assert_eq!(normalize_channel_name("الجزيرة"), normalize_channel_name("الجزيره"));
        assert_eq!(normalize_channel_name("قناة ١٢"), "قناه 12");
    }

    #[test]
    fn parses_xtream_login_defensively() {
        let root = Json::parse(
            r#"{"user_info":{"auth":1,"status":"Active","exp_date":"1893456000",
            "max_connections":"2","active_cons":1,"is_trial":0,
            "allowed_output_formats":["m3u8","ts"]},
            "server_info":{"url":"host","port":"8080","server_protocol":"http",
            "timezone":"Asia/Riyadh","timestamp_now":1700000000}}"#,
        )
        .expect("JSON صالح");
        let (account, server) = parse_xtream_login(&root);
        assert!(account.authenticated);
        assert_eq!(account.status, AccountStatus::Active);
        assert_eq!(account.exp_date_unix, Some(1893456000));
        assert_eq!(account.max_connections, Some(2));
        assert_eq!(server.port, Some(8080));
        assert_eq!(server.timezone.as_deref(), Some("Asia/Riyadh"));
    }

    #[test]
    fn builds_xtream_urls_and_masks_credentials() {
        let creds = XtreamCredentials::new("http://host:8080/", "user name", "p@ss");
        assert_eq!(
            creds.live_stream_url(42, &["ts".to_owned(), "m3u8".to_owned()]),
            "http://host:8080/live/user%20name/p%40ss/42.m3u8"
        );
        assert_eq!(
            creds.live_stream_url(42, &["ts".to_owned()]),
            "http://host:8080/live/user%20name/p%40ss/42.ts"
        );
        assert!(creds
            .streams_url(XtreamKind::Live, Some("3"))
            .ends_with("&action=get_live_streams&category_id=3"));
        let debug = format!("{creds:?}");
        assert!(!debug.contains("p@ss") && !debug.contains("user name"));
    }

    #[test]
    fn parses_xtream_catalogue_and_episodes() {
        let streams = Json::parse(
            r#"[{"stream_id":"7","name":"KBS2","epg_channel_id":"kbs2.kr",
            "category_id":"3","tv_archive":1,"tv_archive_duration":"3"}]"#,
        )
        .expect("JSON صالح");
        let parsed = parse_xtream_live_streams(&streams);
        assert_eq!(parsed[0].stream_id, 7);
        assert!(parsed[0].has_archive);
        let info = Json::parse(
            r#"{"episodes":{"1":[{"id":"11","episode_num":2,"title":"ب",
            "container_extension":"mp4"},{"id":10,"episode_num":1,"title":"أ"}]}}"#,
        )
        .expect("JSON صالح");
        let episodes = parse_xtream_episodes(&info);
        assert_eq!(episodes.len(), 2);
        assert_eq!(episodes[0].id, 10);
        assert_eq!(episodes[0].season, 1);
    }

    #[test]
    fn decodes_base64_epg_titles() {
        // «أخبار» بترميز Base64.
        assert_eq!(decode_epg_text("2KPYrtio2KfYsQ=="), "أخبار");
        assert_eq!(decode_epg_text("News"), "News");
        let root = Json::parse(
            r#"{"epg_listings":[{"title":"2KPYrtio2KfYsQ==",
            "start_timestamp":100,"stop_timestamp":200,"now_playing":1}]}"#,
        )
        .expect("JSON صالح");
        let listings = parse_xtream_epg(&root);
        assert_eq!(listings[0].title, "أخبار");
        assert!(listings[0].now_playing);
    }

    const XMLTV: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<tv>
<channel id="kbs2.kr"><display-name>KBS2</display-name><icon src="https://example.com/k.png"/></channel>
<channel id="aj.qa"><display-name>الجزيرة</display-name></channel>
<programme start="20261218213000 +0300" stop="20261218223500 +0300" channel="kbs2.kr">
<title lang="ko">힐러</title><title lang="ar">المعالج</title>
<desc lang="ar">حلقة &amp; وصف</desc><category>دراما</category>
<episode-num system="xmltv_ns">0.7.0/20</episode-num><new/></programme>
<programme start="20261218223500 +0300" channel="kbs2.kr">
<title lang="ar">أخبار التاسعة</title></programme>
<programme start="20261218230000 +0300" stop="20261219000000 +0300" channel="kbs2.kr">
<title lang="ar">فيلم السهرة</title></programme>
</tv>"#;

    #[test]
    fn parses_xmltv_times_and_programmes() {
        // 2026-12-18 21:30 +03:00 == 18:30 UTC.
        assert_eq!(
            parse_xmltv_time("20261218213000 +0300"),
            parse_xmltv_time("20261218183000 +0000")
        );
        assert_eq!(parse_xmltv_ns("0.7.0/20"), Some((1, 8)));
        let guide = parse_xmltv(XMLTV, None, None);
        assert_eq!(guide.channels.len(), 2);
        assert_eq!(guide.programmes.len(), 3);
        let first = &guide.programmes[0];
        assert_eq!(first.title, "المعالج"); // العربية تُفضَّل
        assert_eq!(first.description.as_deref(), Some("حلقة & وصف"));
        assert_eq!(first.season_episode, Some((1, 8)));
        assert!(first.is_new);
        // انتهاء مفقود يُستنتج من بدء التالي.
        assert_eq!(
            guide.programmes[1].stop_unix,
            Some(guide.programmes[2].start_unix)
        );
    }

    #[test]
    fn matches_channels_and_finds_now_next() {
        let guide = parse_xmltv(XMLTV, None, None);
        let channels = vec![
            ChannelRef {
                epg_id: Some("KBS2.KR".to_owned()),
                name: "أي اسم".to_owned(),
                tvg_name: None,
            },
            ChannelRef {
                epg_id: None,
                name: "الجزيره HD".to_owned(),
                tvg_name: None,
            },
            ChannelRef {
                epg_id: None,
                name: "قناة مجهولة".to_owned(),
                tvg_name: None,
            },
        ];
        let matched = match_guide_channels(&channels, &guide, &HashMap::new());
        assert_eq!(matched[0].as_deref(), Some("kbs2.kr"));
        assert_eq!(matched[1].as_deref(), Some("aj.qa"));
        assert_eq!(matched[2], None);
        let during = parse_xmltv_time("20261218220000 +0300").expect("وقت صالح");
        let (now, next) = now_next(&guide, "kbs2.kr", during);
        assert_eq!(now.map(|p| p.title.as_str()), Some("المعالج"));
        assert_eq!(next.map(|p| p.title.as_str()), Some("أخبار التاسعة"));
        let progress = programme_progress(now.expect("برنامج حالي"), during)
            .expect("تقدّم محسوب");
        assert!(progress > 0.4 && progress < 0.5);
    }

    #[test]
    fn collects_epg_sources_in_priority_order_capped() {
        let header = vec![
            "https://example.com/a.xml".to_owned(),
            "https://example.com/b.xml".to_owned(),
        ];
        let sources = collect_epg_sources(
            Some("https://example.com/saved.xml, https://example.com/a.xml"),
            &header,
            Some("http://host:8080/get.php?username=u%20ser&password=p%40ss&type=m3u_plus"),
        );
        assert_eq!(sources.len(), MAX_EPG_SOURCES);
        assert_eq!(sources[0], "https://example.com/saved.xml");
        assert_eq!(sources[1], "https://example.com/a.xml");
        assert_eq!(sources[2], "https://example.com/b.xml");
        // بلا محفوظ/ترويسة: المشتق من Xtream وحده، باعتماد مرمّز.
        let derived = collect_epg_sources(
            None,
            &[],
            Some("http://host:8080/get.php?username=u%20ser&password=p%40ss"),
        );
        assert_eq!(
            derived,
            vec!["http://host:8080/xmltv.php?username=u%20ser&password=p%40ss".to_owned()]
        );
        // قائمة M3U عادية بلا اعتماد: لا مصدر.
        assert!(collect_epg_sources(None, &[], Some("https://example.com/list.m3u")).is_empty());
        assert!(collect_epg_sources(Some("ليس رابطاً"), &[], None).is_empty());
    }

    #[test]
    fn detects_gzip_guides_and_merges_sources() {
        assert!(is_gzip_guide("https://example.com/guide.xml.gz?x=1", b""));
        assert!(is_gzip_guide("https://example.com/guide.xml", &[0x1F, 0x8B, 8]));
        assert!(!is_gzip_guide("https://example.com/guide.xml", b"<?xml"));
        let one = parse_xmltv(
            "<tv><channel id=\"a\"><display-name>A</display-name></channel>\
             <programme start=\"20261218210000 +0300\" stop=\"20261218220000 +0300\" channel=\"a\">\
             <title>أول</title></programme></tv>",
            None,
            None,
        );
        let two = parse_xmltv(
            "<tv><channel id=\"a\"><display-name>A2</display-name></channel>\
             <programme start=\"20261218210000 +0300\" stop=\"20261218220000 +0300\" channel=\"a\">\
             <title>أول</title></programme>\
             <programme start=\"20261218220000 +0300\" stop=\"20261218230000 +0300\" channel=\"a\">\
             <title>ثانٍ</title></programme></tv>",
            None,
            None,
        );
        let merged = merge_guides(vec![one, two]);
        assert_eq!(merged.channels.len(), 1);
        assert_eq!(merged.programmes.len(), 2);
        let from = parse_xmltv_time("20261218213000 +0300").expect("وقت");
        let to = parse_xmltv_time("20261219000000 +0300").expect("وقت");
        let list = programmes_for(&merged, "a", from, to, 10);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "أول");
        assert!(programmes_for(&merged, "missing", from, to, 10).is_empty());
    }

    #[test]
    fn channel_refs_keep_tvg_id_for_matching() {
        let playlist = parse_m3u(M3U);
        let refs = channel_refs(&playlist, 2);
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].epg_id.as_deref(), Some("kbs2.kr"));
        assert_eq!(refs[0].tvg_name.as_deref(), Some("KBS2"));
        assert_eq!(refs[1].epg_id, None);
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::TITLE, "البث المباشر");
        assert_eq!(strings::NO_PLAYLIST_TITLE, "لا توجد قائمة مضبوطة");
        assert_eq!(strings::remaining_minutes_label(29), "يُعرض الآن · متبقٍ ٢٩ د");
    }
}
