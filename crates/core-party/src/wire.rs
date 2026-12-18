//! نماذج خادم المشاهدة الجماعية كما في موج@28fa0ca (بطاقة
//! parity/party-realtime.md): Supabase PostgREST RPC على
//! api.nuvio.tv وقناة Realtime خاصة لكل غرفة.
//!
//! هذا الملف أنواع وقواعد نقية فقط؛ النقل (HTTP/WebSocket)
//! في طبقة التطبيق (party_ui.rs) عبر core-net وtungstenite.

/// عمل الغرفة كما ينتقل في p_media وأحداث media.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireMedia {
    /// نوع الوسائط كما في موج (type).
    pub type_: String,
    pub meta_id: String,
    pub meta_type: String,
    pub video_id: String,
    pub season: Option<i64>,
    pub episode: Option<i64>,
    pub title: String,
    pub episode_title: String,
    pub description: String,
    pub poster: String,
    pub background: String,
    pub logo: String,
    pub source: String,
}

impl WireMedia {
    /// مفتاح العمل: metaType.lower|metaId|season|episode
    /// (الموسم/الحلقة فارغان عند غيابهما).
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.meta_type.to_lowercase(),
            self.meta_id,
            self.season.map(|s| s.to_string()).unwrap_or_default(),
            self.episode.map(|e| e.to_string()).unwrap_or_default(),
        )
    }
}

/// بوابة تشغيل مصدر المضيف عند الضيف: يُشغَّل المصدر مرة
/// واحدة فقط، ولا يُعاد عند كل heartbeat/لقطة، ويُعاد فقط
/// إن تغيّر المصدر فعلاً عن آخر مصدر شُغِّل (العودة لمصدر
/// سابق بعد مصدر آخر تُعدّ تغيّراً). مصدر فارغ/غياب العمل
/// لا يمسح الذاكرة، فعودة المصدر نفسه بعد فراغ عابر لا
/// تُعيد التشغيل. المضيف لا يُشغَّل له شيء، لكن مصدره
/// يُحفظ بذرةً حتى لا يُعاد تشغيله إن صار ضيفاً لاحقاً
/// (نقل الاستضافة) والمصدر نفسه ما زال يعمل عنده.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestSourceGate {
    played_source: String,
    played_media_key: String,
}

impl GuestSourceGate {
    /// مفتاح عمل آخر مصدر شُغِّل (أو بُذر عند المضيف)؛
    /// طبقة التطبيق تقارنه بمفتاح الحالة المرجعية لتعرف أن
    /// المشغّل على عمل الغرفة رغم قدم حالة العمل المحلي.
    pub fn played_media_key(&self) -> &str {
        &self.played_media_key
    }

    /// ملاحظة حالة غرفة واردة: يعيد المصدر (مشذّباً) إن
    /// وجب فتح المشغّل عليه الآن، وNone غير ذلك. التسجيل
    /// يسبق محاولة التشغيل عمداً: فشل التحميل لا يتحول إلى
    /// حلقة إعادة عند كل لقطة، والمحاولة التالية عند تغيّر
    /// المصدر فقط.
    pub fn observe(
        &mut self,
        is_host: bool,
        media: Option<&WireMedia>,
    ) -> Option<String> {
        let media = media?;
        let source = media.source.trim();
        if source.is_empty() {
            return None;
        }
        if is_host || self.played_source == source {
            self.played_source = source.to_owned();
            // مصدر نفسه بعمل جديد التسمية: لا إعادة تحميل،
            // لكن مفتاح العمل يتبع الجديد (إن كان معلوماً)
            // حتى تستمر مزامنة الموضع على العمل الحالي.
            if !media.meta_id.is_empty() {
                self.played_media_key = media.key();
            }
            return None;
        }
        self.played_source = source.to_owned();
        self.played_media_key = media.key();
        Some(source.to_owned())
    }
}

/// حالة تشغيل مرجعية من عضو: موضع مثبّت عند لحظة خادم (at).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WirePlayback {
    pub seq: i64,
    pub member_id: String,
    pub paused: bool,
    pub position_ms: i64,
    pub rate: f64,
    /// لحظة التثبيت بساعة الخادم (مللي ثانية).
    pub at_ms: i64,
    pub media_key: String,
    pub waiting: bool,
}

impl WirePlayback {
    pub fn rate_or_one(&self) -> f64 {
        if self.rate > 0.0 {
            self.rate
        } else {
            1.0
        }
    }

    /// الموضع المتوقع عند لحظة خادم إن استمر التشغيل.
    pub fn position_at(&self, server_now_ms: i64) -> i64 {
        if self.paused || self.waiting || server_now_ms <= self.at_ms {
            return self.position_ms.max(0);
        }
        let advanced =
            ((server_now_ms - self.at_ms) as f64 * self.rate_or_one()) as i64;
        (self.position_ms + advanced).max(0)
    }
}

/// عضو غرفة كما يرد في لقطة الخادم.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireMember {
    pub member_id: String,
    pub display_name: String,
    pub avatar_url: String,
    pub avatar_color: String,
    pub is_host: bool,
    pub status: PresenceStatus,
}

/// معلومات الغرفة (party في اللقطة).
#[derive(Debug, Clone, PartialEq)]
pub struct PartyInfo {
    pub id: String,
    pub code: String,
    pub host_member_id: String,
    pub host_only: bool,
    pub media: Option<WireMedia>,
    pub playback: Option<WirePlayback>,
    /// افتراضي موج: ٣ مقاعد.
    pub max_members: i64,
}

impl Default for PartyInfo {
    fn default() -> Self {
        PartyInfo {
            id: String::new(),
            code: String::new(),
            host_member_id: String::new(),
            host_only: false,
            media: None,
            playback: None,
            max_members: 3,
        }
    }
}

/// لقطة رد RPC: الغرفة وأعضاؤها وهويتنا ولحظة الخادم.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub party: Option<PartyInfo>,
    pub members: Vec<WireMember>,
    pub member_id: String,
    pub server_time_ms: Option<i64>,
    pub error: String,
    pub ok: bool,
}

/// رسالة محادثة غرفة.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatMsg {
    pub id: String,
    pub member_id: String,
    pub name: String,
    pub body: String,
    pub client_id: String,
    pub sent_at_ms: i64,
}

/// حالة حضور عضو في قناة Realtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresenceStatus {
    #[default]
    Browsing,
    Loading,
    Buffering,
    Ready,
    Behind,
}

impl PresenceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PresenceStatus::Browsing => "browsing",
            PresenceStatus::Loading => "loading",
            PresenceStatus::Buffering => "buffering",
            PresenceStatus::Ready => "ready",
            PresenceStatus::Behind => "behind",
        }
    }

    pub fn parse(text: &str) -> PresenceStatus {
        match text {
            "loading" => PresenceStatus::Loading,
            "buffering" => PresenceStatus::Buffering,
            "ready" => PresenceStatus::Ready,
            "behind" => PresenceStatus::Behind,
            _ => PresenceStatus::Browsing,
        }
    }

    /// تسمية عربية لقائمة الأعضاء (استثناء الترجمة المعتمد).
    pub fn label_ar(&self) -> &'static str {
        match self {
            PresenceStatus::Browsing => "يتصفح",
            PresenceStatus::Loading => "جارٍ التحميل",
            PresenceStatus::Buffering => "جارٍ التخزين المؤقت",
            PresenceStatus::Ready => "قيد المشاهدة",
            PresenceStatus::Behind => "متأخر عن المجموعة",
        }
    }
}

/// حضور عضو: حالته والعمل الذي عنده ومقدار تأخره.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresenceInfo {
    pub member_id: String,
    pub status: PresenceStatus,
    pub media_key: String,
    pub behind_ms: i64,
}

/// أخطاء خادم المشاهدة الجماعية كما في موج، بنصوص عربية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyServerError {
    PartyNotFound,
    PartyFull,
    Removed,
    NotMember,
    PartyEnded,
    RateLimited,
    Unavailable,
    Unknown,
}

impl PartyServerError {
    /// يتعرف على رمز الخطأ داخل نص رد الخادم أياً كان موضعه.
    pub fn from_text(text: &str) -> PartyServerError {
        for (code, err) in [
            ("party_not_found", PartyServerError::PartyNotFound),
            ("party_full", PartyServerError::PartyFull),
            ("removed", PartyServerError::Removed),
            ("not_member", PartyServerError::NotMember),
            ("party_ended", PartyServerError::PartyEnded),
            ("rate_limited", PartyServerError::RateLimited),
            ("unavailable", PartyServerError::Unavailable),
        ] {
            if text.contains(code) {
                return err;
            }
        }
        PartyServerError::Unknown
    }

    pub fn message_ar(&self) -> &'static str {
        match self {
            PartyServerError::PartyNotFound => super::strings::ROOM_NOT_FOUND,
            PartyServerError::PartyFull => super::strings::ROOM_FULL,
            PartyServerError::Removed => "تمت إزالة العضوية من هذه الغرفة",
            PartyServerError::NotMember => "لا عضوية في هذه الغرفة",
            PartyServerError::PartyEnded => super::strings::PARTY_ENDED,
            PartyServerError::RateLimited => {
                "طلبات كثيرة في وقت قصير؛ يُنتظر قليلاً وتُعاد المحاولة"
            }
            PartyServerError::Unavailable => {
                "المشاهدة الجماعية غير متاحة حالياً"
            }
            PartyServerError::Unknown => "تعذّر إتمام طلب المشاهدة الجماعية",
        }
    }
}

// ---------- ساعة الخادم وعتبات المزامنة (مؤكدة من كود موج) ----------

/// بدء تعديل السرعة (nudge) فوق هذا الانحراف.
pub const NUDGE_START_MS: i64 = 250;
/// إيقاف تعديل السرعة تحت هذا الانحراف (تخلفية/هيستيريسيس).
pub const NUDGE_STOP_MS: i64 = 80;
/// عامل تعديل السرعة: ٥٪.
pub const NUDGE_FACTOR: f64 = 0.05;
/// قفز (seek) فوق هذا الانحراف.
pub const SEEK_ABOVE_MS: i64 = 1500;
/// تسامح موضع عند الإيقاف المؤقت.
pub const PAUSE_TOLERANCE_MS: i64 = 500;

/// ساعة خادم: مرساة لحظة خادم + ساعة رتيبة محلية، تُحدَّث
/// بأفضل زمن ذهاب وعودة (RTT) فقط كما في موج. اللحظات الرتيبة
/// يوفّرها المستدعي (مللي ثانية منذ بداية العملية).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ServerClock {
    anchor_server_ms: i64,
    anchor_mono_ms: i64,
    best_rtt_ms: i64,
    anchored: bool,
}

impl Default for ServerClock {
    fn default() -> Self {
        ServerClock {
            anchor_server_ms: 0,
            anchor_mono_ms: 0,
            best_rtt_ms: i64::MAX,
            anchored: false,
        }
    }
}

impl ServerClock {
    /// ملاحظة لحظة خادم وصلت بعد RTT معلوم؛ تُقبل إن كانت
    /// الأفضل حتى الآن، وتُزاح بنصف الرحلة تقديراً لزمن الوصول.
    pub fn observe(&mut self, server_ms: i64, rtt_ms: i64, mono_ms: i64) {
        if server_ms <= 0 {
            return;
        }
        let rtt = rtt_ms.max(0);
        if !self.anchored || rtt < self.best_rtt_ms {
            self.anchor_server_ms = server_ms + rtt / 2;
            self.anchor_mono_ms = mono_ms;
            self.best_rtt_ms = rtt;
            self.anchored = true;
        }
    }

    /// مرساة أولية من لقطة بلا RTT مقاس: تعمل فوراً ولا تمنع
    /// ملاحظة لاحقة بأي RTT من إزاحتها.
    pub fn anchor(&mut self, server_ms: i64, mono_ms: i64) {
        if !self.anchored && server_ms > 0 {
            self.anchor_server_ms = server_ms;
            self.anchor_mono_ms = mono_ms;
            self.anchored = true;
        }
    }

    /// لحظة الخادم التقديرية الآن، أو None قبل أول ملاحظة.
    pub fn now_ms(&self, mono_ms: i64) -> Option<i64> {
        if !self.anchored {
            return None;
        }
        Some(self.anchor_server_ms + (mono_ms - self.anchor_mono_ms))
    }
}

/// قرار تصحيح انحراف المشغّل المحلي عن حالة مرجعية واردة.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Correction {
    None,
    /// قفز إلى موضع (مللي ثانية).
    SeekTo(i64),
    /// سرعة مؤقتة للحاق/الانتظار دون قفز مرئي.
    Nudge(f64),
    /// انتهى اللحاق: عودة إلى سرعة المرجع.
    RestoreRate(f64),
    /// مطابقة إيقاف/تشغيل، مع قفز إن تجاوز الانحراف التسامح.
    SetPaused { paused: bool, seek_to: Option<i64> },
}

/// تصحيح المزامنة بعتبات موج المؤكدة. `nudging` يعني أن تعديل
/// سرعة جارٍ حالياً (للهيستيريسيس بين ٢٥٠ و٨٠).
pub fn correction(
    reference: &WirePlayback,
    local_position_ms: i64,
    local_paused: bool,
    server_now_ms: i64,
    nudging: bool,
) -> Correction {
    let expected = reference.position_at(server_now_ms);
    let drift = expected - local_position_ms;
    if reference.paused != local_paused {
        let tolerance = if reference.paused {
            PAUSE_TOLERANCE_MS
        } else {
            SEEK_ABOVE_MS
        };
        return Correction::SetPaused {
            paused: reference.paused,
            seek_to: (drift.abs() > tolerance).then_some(expected),
        };
    }
    if reference.paused || reference.waiting {
        if drift.abs() > PAUSE_TOLERANCE_MS {
            return Correction::SeekTo(expected);
        }
        return if nudging {
            Correction::RestoreRate(reference.rate_or_one())
        } else {
            Correction::None
        };
    }
    if drift.abs() > SEEK_ABOVE_MS {
        Correction::SeekTo(expected)
    } else if drift.abs() > NUDGE_START_MS || (nudging && drift.abs() > NUDGE_STOP_MS) {
        let factor = if drift > 0 {
            1.0 + NUDGE_FACTOR
        } else {
            1.0 - NUDGE_FACTOR
        };
        Correction::Nudge(reference.rate_or_one() * factor)
    } else if nudging {
        Correction::RestoreRate(reference.rate_or_one())
    } else {
        Correction::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(position_ms: i64, at_ms: i64) -> WirePlayback {
        WirePlayback {
            seq: 1,
            member_id: "host".into(),
            paused: false,
            position_ms,
            rate: 1.0,
            at_ms,
            media_key: "movie|tt1||".into(),
            waiting: false,
        }
    }

    #[test]
    fn media_key_format() {
        let media = WireMedia {
            meta_type: "Series".into(),
            meta_id: "tt9".into(),
            season: Some(1),
            episode: Some(8),
            ..WireMedia::default()
        };
        assert_eq!(media.key(), "series|tt9|1|8");
        let movie = WireMedia {
            meta_type: "movie".into(),
            meta_id: "tt1".into(),
            ..WireMedia::default()
        };
        assert_eq!(movie.key(), "movie|tt1||");
    }

    #[test]
    fn correction_thresholds() {
        // المرجع عند ٦٥٠٠٠ لحظة الخادم ١٥٠٠٠.
        let reference = playing(60_000, 10_000);
        // انحراف ٢٠٠: لا شيء (تحت بدء nudge).
        assert_eq!(correction(&reference, 64_800, false, 15_000, false), Correction::None);
        // انحراف ٣٠٠: nudge أسرع ٥٪.
        assert_eq!(
            correction(&reference, 64_700, false, 15_000, false),
            Correction::Nudge(1.05)
        );
        // أثناء nudge وانحراف ١٠٠: يستمر (هيستيريسيس فوق ٨٠).
        assert_eq!(
            correction(&reference, 64_900, false, 15_000, true),
            Correction::Nudge(1.05)
        );
        // أثناء nudge وانحراف ٥٠: عودة لسرعة المرجع.
        assert_eq!(
            correction(&reference, 64_950, false, 15_000, true),
            Correction::RestoreRate(1.0)
        );
        // متقدم على المرجع ٣٠٠: nudge أبطأ.
        assert_eq!(
            correction(&reference, 65_300, false, 15_000, false),
            Correction::Nudge(0.95)
        );
        // انحراف ٢٠٠٠: قفز.
        assert_eq!(
            correction(&reference, 63_000, false, 15_000, false),
            Correction::SeekTo(65_000)
        );
        // مرجع موقوف ومحلي يعمل: إيقاف، وقفز فوق تسامح ٥٠٠ فقط.
        let mut paused = playing(60_000, 10_000);
        paused.paused = true;
        assert_eq!(
            correction(&paused, 60_400, false, 15_000, false),
            Correction::SetPaused { paused: true, seek_to: None }
        );
        assert_eq!(
            correction(&paused, 61_000, false, 15_000, false),
            Correction::SetPaused { paused: true, seek_to: Some(60_000) }
        );
        // كلاهما موقوف وانحراف داخل التسامح: لا شيء.
        assert_eq!(correction(&paused, 60_500, true, 15_000, false), Correction::None);
    }

    #[test]
    fn server_clock_keeps_best_rtt() {
        let mut clock = ServerClock::default();
        assert_eq!(clock.now_ms(1_000), None);
        clock.observe(100_000, 400, 1_000);
        // مرساة ١٠٠٢٠٠ عند رتيبة ١٠٠٠؛ بعد ثانية: ١٠١٢٠٠.
        assert_eq!(clock.now_ms(2_000), Some(101_200));
        // RTT أسوأ لا يزيح المرساة.
        clock.observe(200_000, 900, 2_000);
        assert_eq!(clock.now_ms(2_000), Some(101_200));
        // RTT أفضل يزيحها.
        clock.observe(102_000, 100, 2_000);
        assert_eq!(clock.now_ms(3_000), Some(103_050));
    }

    fn media_with_source(meta_id: &str, source: &str) -> WireMedia {
        WireMedia {
            meta_type: "movie".into(),
            meta_id: meta_id.into(),
            source: source.into(),
            ..WireMedia::default()
        }
    }

    #[test]
    fn guest_source_gate_plays_once_per_source() {
        let mut gate = GuestSourceGate::default();
        let a = media_with_source("tt1", "https://example.test/a.m3u8");
        // أول وصول: يُشغَّل؛ تكرار heartbeat بالحالة نفسها: لا.
        assert_eq!(
            gate.observe(false, Some(&a)).as_deref(),
            Some("https://example.test/a.m3u8")
        );
        assert_eq!(gate.observe(false, Some(&a)), None);
        assert_eq!(gate.played_media_key(), "movie|tt1||");
        // فراغ عابر (مصدر فارغ/لا عمل) لا يمسح الذاكرة.
        assert_eq!(
            gate.observe(false, Some(&media_with_source("tt1", "  "))),
            None
        );
        assert_eq!(gate.observe(false, None), None);
        assert_eq!(gate.observe(false, Some(&a)), None);
        // تغيّر فعلي: يُشغَّل الجديد، والعودة للسابق تغيّر أيضاً.
        let b = media_with_source("tt2", "https://example.test/b.m3u8");
        assert_eq!(
            gate.observe(false, Some(&b)).as_deref(),
            Some("https://example.test/b.m3u8")
        );
        assert_eq!(gate.played_media_key(), "movie|tt2||");
        assert_eq!(
            gate.observe(false, Some(&a)).as_deref(),
            Some("https://example.test/a.m3u8")
        );
        // مصدر مشذّب: مسافات حول الرابط نفسه ليست تغيّراً.
        let padded = media_with_source("tt1", "  https://example.test/a.m3u8 ");
        assert_eq!(gate.observe(false, Some(&padded)), None);
    }

    #[test]
    fn guest_source_gate_host_seeds_and_same_source_rekeys() {
        let mut gate = GuestSourceGate::default();
        let a = media_with_source("tt1", "https://example.test/a.m3u8");
        // المضيف: لا تشغيل، لكن المصدر يُبذر.
        assert_eq!(gate.observe(true, Some(&a)), None);
        // صار ضيفاً والمصدر نفسه: لا إعادة تشغيل.
        assert_eq!(gate.observe(false, Some(&a)), None);
        // مصدر نفسه بعمل جديد: لا تحميل، والمفتاح يتبع الجديد.
        let relabeled = media_with_source("tt9", "https://example.test/a.m3u8");
        assert_eq!(gate.observe(false, Some(&relabeled)), None);
        assert_eq!(gate.played_media_key(), "movie|tt9||");
        // عمل بلا معرّف لا يمحو المفتاح المعلوم.
        let anonymous = media_with_source("", "https://example.test/a.m3u8");
        assert_eq!(gate.observe(false, Some(&anonymous)), None);
        assert_eq!(gate.played_media_key(), "movie|tt9||");
    }

    #[test]
    fn server_errors_map_to_arabic() {
        assert_eq!(
            PartyServerError::from_text("{\"error\":\"party_full\"}"),
            PartyServerError::PartyFull
        );
        assert_eq!(
            PartyServerError::from_text("party_not_found").message_ar(),
            "لم يُعثر على غرفة بهذا الرمز"
        );
        assert_eq!(
            PartyServerError::from_text("شيء آخر"),
            PartyServerError::Unknown
        );
        assert_eq!(PresenceStatus::parse("behind").label_ar(), "متأخر عن المجموعة");
        assert_eq!(PresenceStatus::parse("???"), PresenceStatus::Browsing);
    }
}
