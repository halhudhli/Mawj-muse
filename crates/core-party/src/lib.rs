//! المشاهدة الجماعية: غرف برمز من ٦ أحرف، أعضاء وحالاتهم،
//! ومزامنة موضع التشغيل (شاشتا mawj-4: 4.9 و4.10).
//!
//! نصوص موج الحالية للمشاهدة الجماعية إنجليزية (لا ملف نصوص عربي
//! لها)، وقرّرت المالكة ترجمتها إلى العربية في نسخة Rust استثناءً
//! معتمداً من شرط طبق الأصل. الترجمة هنا بفصحى موج وبصيغة
//! المجهول، ومقابل كل نص أصله الإنجليزي في تعليق.
//!
//! لا نقل شبكي هنا: هذا الكريت حالة الغرفة وقواعدها والأحداث
//! وآثارها، والطبقة الأعلى تنقلها. نماذج خادم موج وعتبات
//! المزامنة المؤكدة في `wire` (بطاقة parity/party-realtime.md)؛
//! يبقى TODO(تحقق): حدود المحادثة وسلوك مغادرة المضيف.
//!
pub mod wire;

/// نصوص المشاهدة الجماعية مترجمة (الأصل الإنجليزي من mawj-4).
pub mod strings {
    /// Watch party
    pub const TITLE: &str = "المشاهدة الجماعية";
    /// Join a watch party
    pub const JOIN_TITLE: &str = "الانضمام إلى مشاهدة جماعية";
    /// Enter the 6-character code your friend shared.
    pub const JOIN_HINT: &str = "يُدخل هنا الرمز المكوّن من ٦ أحرف الذي تمت مشاركته.";
    /// To host, start a party from the player.
    pub const HOST_HINT: &str = "لاستضافة غرفة، تُبدأ المشاهدة الجماعية من المشغّل.";
    /// Join
    pub const JOIN: &str = "انضمام";
    /// You're in
    pub const YOURE_IN: &str = "تم الانضمام";
    /// Invite a friend
    pub const INVITE: &str = "دعوة صديق";
    /// Watch with the party
    pub const WATCH_WITH_PARTY: &str = "المشاهدة مع المجموعة";
    /// Party (تبويب)
    pub const TAB_PARTY: &str = "الغرفة";
    /// Chat (تبويب)
    pub const TAB_CHAT: &str = "المحادثة";
    /// Host · Watching
    pub const HOST_WATCHING: &str = "المضيف · قيد المشاهدة";
    /// Watching
    pub const WATCHING: &str = "قيد المشاهدة";
    /// Buffering
    pub const BUFFERING: &str = "جارٍ التخزين المؤقت";
    /// Only I can control playback
    pub const HOST_ONLY_CONTROL: &str = "يقتصر التحكم بالتشغيل على المضيف";
    /// Others can still pause or rewind for themselves.
    pub const HOST_ONLY_CONTROL_HINT: &str =
        "يمكن للآخرين مع ذلك الإيقاف المؤقت أو الإرجاع لأنفسهم.";
    /// Copy invite
    pub const COPY_INVITE: &str = "نسخ الدعوة";
    /// End for everyone
    pub const END_FOR_EVERYONE: &str = "إنهاء للجميع";
    /// Leave party
    pub const LEAVE: &str = "مغادرة الغرفة";
    /// Message (حقل المحادثة)
    pub const MESSAGE_HINT: &str = "رسالة";
    /// You
    pub const YOU: &str = "أنت";
    /// Hosted by {name} · {taken} of {max} seats
    pub fn hosted_by_label(host_name: &str, taken: usize, max: usize) -> String {
        format!("باستضافة {host_name} · {taken} من {max} مقاعد")
    }
    /// {name} paused (تنبيه قصير أعلى الشاشة)
    pub fn paused_toast(name: &str) -> String {
        format!("أُوقف التشغيل مؤقتاً ({name})")
    }
    /// {name} resumed — TODO(تحقق): وجود هذا التنبيه في موج.
    pub fn resumed_toast(name: &str) -> String {
        format!("استُؤنف التشغيل ({name})")
    }
    /// {name} joined / left — TODO(تحقق): وجودهما في موج.
    pub fn joined_toast(name: &str) -> String {
        format!("تم انضمام {name} إلى الغرفة")
    }
    pub fn left_toast(name: &str) -> String {
        format!("غادر {name} الغرفة")
    }
    pub const ROOM_FULL: &str = "الغرفة ممتلئة";
    pub const ROOM_NOT_FOUND: &str = "لم يُعثر على غرفة بهذا الرمز";
    pub const INVALID_CODE: &str = "الرمز غير صالح؛ يُتحقق منه ويُعاد المحاولة";
    pub const PARTY_ENDED: &str = "انتهت المشاهدة الجماعية";
    // TODO(تحقق): بقية نصوص strings_party.xml الإنجليزية في موج
    // (الأخطاء وإعادة الاتصال وانتهاء الجلسة) وترجمتها بنفس الصيغة.
}

/// رمز الغرفة: ٦ أحرف (مثال mawj-4: K7Q2ZX).
pub const ROOM_CODE_LEN: usize = 6;
/// مقاعد الغرفة القصوى: max_members الافتراضي في موج ٣
/// (تصميم mawj-4 «3 of 8 seats» كان تقريبياً؛ الخادم يحسم).
pub const MAX_SEATS: usize = 3;

/// أبجدية الرمز بلا أحرف ملتبسة (0/O و1/I/L).
/// TODO(تحقق): أبجدية موج الفعلية؛ التطبيع والقبول أوسع من التوليد.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// تطبيع رمز مُدخل: تشذيب وأحرف كبيرة وإزالة مسافات وشرطات.
pub fn normalize_room_code(input: &str) -> Option<String> {
    let code: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(char::to_uppercase)
        .collect();
    if code.len() == ROOM_CODE_LEN && code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Some(code)
    } else {
        None
    }
}

/// توليد رمز من بايتات عشوائية يوفّرها المستدعي (لا مصدر عشوائية
/// في هذا الكريت). يحتاج ٦ بايتات على الأقل.
pub fn room_code_from_entropy(entropy: &[u8]) -> Option<String> {
    if entropy.len() < ROOM_CODE_LEN {
        return None;
    }
    Some(
        entropy[..ROOM_CODE_LEN]
            .iter()
            .map(|b| CODE_ALPHABET[*b as usize % CODE_ALPHABET.len()] as char)
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberRole {
    Host,
    Guest,
}

/// حالة عضو بنقطة ملوّنة في لوحة الغرفة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberState {
    Watching,
    Buffering,
    Paused,
    Away,
}

impl MemberState {
    pub fn label(&self, role: MemberRole) -> &'static str {
        match (role, self) {
            (MemberRole::Host, MemberState::Watching) => strings::HOST_WATCHING,
            (_, MemberState::Watching) => strings::WATCHING,
            (_, MemberState::Buffering) => strings::BUFFERING,
            // TODO(تحقق): نصا الإيقاف والغياب في موج.
            (_, MemberState::Paused) => "إيقاف مؤقت",
            (_, MemberState::Away) => "غير متصل",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub role: MemberRole,
    pub state: MemberState,
    pub joined_at_ms: i64,
}

/// العمل قيد المشاهدة في الغرفة.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartyMedia {
    /// معرّف العمل (IMDb أو غيره كما في موج).
    /// TODO(تحقق): صيغة المعرّف ونوعه في بروتوكول موج.
    pub media_id: String,
    pub title: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

impl PartyMedia {
    /// مثال mawj-4: «المعالج» وتحته «S1 E8» (تبقى كما هي).
    pub fn episode_label(&self) -> Option<String> {
        match (self.season, self.episode) {
            (Some(season), Some(episode)) => Some(format!("S{season} E{episode}")),
            _ => None,
        }
    }
}

/// حالة تشغيل مرجعية: موضع عند لحظة، وسرعة، وتشغيل/إيقاف.
/// الموضع المرجعي عند أي لحظة يُستقرأ منها (انظر position_at).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackState {
    pub position_ms: i64,
    pub playing: bool,
    pub rate: f64,
    /// لحظة تثبيت الموضع (ساعة الخادم/المضيف، مللي ثانية).
    pub anchored_at_ms: i64,
}

impl Default for PlaybackState {
    fn default() -> Self {
        PlaybackState {
            position_ms: 0,
            playing: false,
            rate: 1.0,
            anchored_at_ms: 0,
        }
    }
}

impl PlaybackState {
    /// الموضع المتوقع عند لحظة معينة إن استمر التشغيل بالسرعة نفسها.
    pub fn position_at(&self, now_ms: i64) -> i64 {
        if !self.playing || now_ms <= self.anchored_at_ms {
            return self.position_ms.max(0);
        }
        let advanced = ((now_ms - self.anchored_at_ms) as f64 * self.rate) as i64;
        (self.position_ms + advanced).max(0)
    }
    /// إعادة تثبيت عند لحظة (قبل تغيير السرعة أو الإيقاف).
    pub fn reanchor(&mut self, now_ms: i64) {
        self.position_ms = self.position_at(now_ms);
        self.anchored_at_ms = now_ms;
    }
}

/// سياسة تصحيح الانحراف عند الضيف بعتبات موج المؤكدة
/// (wire::correction هي المسار الحي؛ هذه للمنطق المحلي).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncPolicy {
    /// انحراف يُتجاهل تماماً.
    pub ignore_below_ms: i64,
    /// انحراف يُصحَّح بتعديل السرعة مؤقتاً بدل القفز.
    pub rate_adjust_below_ms: i64,
    /// مقدار تعديل السرعة (نسبة، مثل 0.05).
    pub rate_adjust_step: f64,
}

impl Default for SyncPolicy {
    fn default() -> Self {
        SyncPolicy {
            ignore_below_ms: wire::NUDGE_START_MS,
            rate_adjust_below_ms: wire::SEEK_ABOVE_MS,
            rate_adjust_step: wire::NUDGE_FACTOR,
        }
    }
}

/// قرار مزامنة لضيف انحرف موضعه عن المرجعي.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncDecision {
    InSync,
    /// سرعة مؤقتة للحاق/الانتظار دون قفز مرئي.
    AdjustRate(f64),
    /// قفز إلى الموضع المرجعي (مللي ثانية).
    SeekTo(i64),
    /// مطابقة حالة التشغيل/الإيقاف أولاً.
    SetPlaying(bool),
}

pub fn sync_decision(
    reference: &PlaybackState,
    local_position_ms: i64,
    local_playing: bool,
    now_ms: i64,
    policy: &SyncPolicy,
) -> SyncDecision {
    if local_playing != reference.playing {
        return SyncDecision::SetPlaying(reference.playing);
    }
    let expected = reference.position_at(now_ms);
    let drift = expected - local_position_ms;
    if drift.abs() <= policy.ignore_below_ms {
        SyncDecision::InSync
    } else if drift.abs() <= policy.rate_adjust_below_ms && reference.playing {
        let factor = if drift > 0 {
            1.0 + policy.rate_adjust_step
        } else {
            1.0 - policy.rate_adjust_step
        };
        SyncDecision::AdjustRate(reference.rate * factor)
    } else {
        SyncDecision::SeekTo(expected)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartyError {
    InvalidCode,
    RoomFull,
    AlreadyMember,
    NotMember,
    NotHost,
    /// التحكم مقصور على المضيف والمُرسل ضيف.
    ControlRestricted,
    PartyEnded,
    EmptyMessage,
    MessageTooLong,
}

impl PartyError {
    pub fn message_ar(&self) -> &'static str {
        match self {
            PartyError::InvalidCode => strings::INVALID_CODE,
            PartyError::RoomFull => strings::ROOM_FULL,
            PartyError::PartyEnded => strings::PARTY_ENDED,
            // TODO(تحقق): نصوص بقية الأخطاء في موج وترجمتها.
            PartyError::AlreadyMember => "الانضمام إلى هذه الغرفة قائم بالفعل",
            PartyError::NotMember => "لا عضوية في هذه الغرفة",
            PartyError::NotHost => "هذا الإجراء للمضيف فقط",
            PartyError::ControlRestricted => strings::HOST_ONLY_CONTROL,
            PartyError::EmptyMessage => "الرسالة فارغة",
            PartyError::MessageTooLong => "الرسالة أطول من المسموح",
        }
    }
}

/// حد طول رسالة المحادثة بالأحرف.
/// TODO(تحقق): حد موج الفعلي.
pub const MAX_CHAT_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub member_id: String,
    pub member_name: String,
    pub text: String,
    pub sent_at_ms: i64,
}

/// أحداث الغرفة كما تنتقل بين الأعضاء (النقل نفسه خارج الكريت).
#[derive(Debug, Clone, PartialEq)]
pub enum PartyEvent {
    Join { member_id: String, name: String },
    Leave { member_id: String },
    MemberState { member_id: String, state: MemberState },
    Play { member_id: String, position_ms: i64 },
    Pause { member_id: String, position_ms: i64 },
    Seek { member_id: String, position_ms: i64 },
    SetRate { member_id: String, rate: f64 },
    SetHostOnlyControl { member_id: String, enabled: bool },
    SetMedia { member_id: String, media: PartyMedia },
    Chat { member_id: String, text: String },
    EndForEveryone { member_id: String },
}

/// آثار تطبيق حدث، تنفّذها الطبقة الأعلى (بثّ، تنبيه، إغلاق).
#[derive(Debug, Clone, PartialEq)]
pub enum PartyEffect {
    Broadcast(PartyEvent),
    Toast(String),
    PlaybackChanged(PlaybackState),
    MemberJoined(String),
    MemberLeft(String),
    ChatReceived(ChatMessage),
    PartyEnded,
}

/// غرفة مشاهدة جماعية واحدة.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub code: String,
    pub host_id: String,
    pub members: Vec<Member>,
    pub max_seats: usize,
    /// «يقتصر التحكم بالتشغيل على المضيف».
    pub host_only_control: bool,
    pub media: Option<PartyMedia>,
    pub playback: PlaybackState,
    pub ended: bool,
}

impl Room {
    pub fn create(
        code: &str,
        host_id: &str,
        host_name: &str,
        media: Option<PartyMedia>,
        now_ms: i64,
    ) -> Result<Room, PartyError> {
        let code = normalize_room_code(code).ok_or(PartyError::InvalidCode)?;
        Ok(Room {
            code,
            host_id: host_id.to_owned(),
            members: vec![Member {
                id: host_id.to_owned(),
                name: host_name.to_owned(),
                role: MemberRole::Host,
                state: MemberState::Watching,
                joined_at_ms: now_ms,
            }],
            max_seats: MAX_SEATS,
            host_only_control: false,
            media,
            playback: PlaybackState {
                anchored_at_ms: now_ms,
                ..PlaybackState::default()
            },
            ended: false,
        })
    }

    pub fn host(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.id == self.host_id)
    }

    /// «باستضافة {name} · {taken} من {max} مقاعد»
    pub fn hosted_by_label(&self) -> String {
        let host_name = self.host().map(|m| m.name.as_str()).unwrap_or("");
        strings::hosted_by_label(host_name, self.members.len(), self.max_seats)
    }

    fn member_index(&self, member_id: &str) -> Option<usize> {
        self.members.iter().position(|m| m.id == member_id)
    }

    fn can_control(&self, member_id: &str) -> bool {
        member_id == self.host_id || !self.host_only_control
    }

    /// تشغيل/إيقاف/قفز: playing=None قفز يحفظ حالة التشغيل.
    fn apply_control(
        &mut self,
        member_id: &str,
        position_ms: i64,
        playing: Option<bool>,
        now_ms: i64,
    ) -> Result<Vec<PartyEffect>, PartyError> {
        let index = self.member_index(member_id).ok_or(PartyError::NotMember)?;
        if !self.can_control(member_id) {
            return Err(PartyError::ControlRestricted);
        }
        let name = self.members[index].name.clone();
        self.playback = PlaybackState {
            position_ms: position_ms.max(0),
            playing: playing.unwrap_or(self.playback.playing),
            rate: self.playback.rate,
            anchored_at_ms: now_ms,
        };
        let mut effects = vec![PartyEffect::PlaybackChanged(self.playback)];
        if playing == Some(false) {
            effects.push(PartyEffect::Toast(strings::paused_toast(&name)));
        }
        Ok(effects)
    }

    /// تطبيق حدث عند لحظة معينة؛ يعيد الآثار أو سبب الرفض.
    /// أحداث التحكم من ضيف مع قصر التحكم على المضيف تُرفض هنا،
    /// لكن إيقاف الضيف لنفسه محلياً لا يمرّ بهذا المسار أصلاً
    /// («يمكن للآخرين الإيقاف المؤقت أو الإرجاع لأنفسهم»).
    pub fn apply(
        &mut self,
        event: PartyEvent,
        now_ms: i64,
    ) -> Result<Vec<PartyEffect>, PartyError> {
        if self.ended {
            return Err(PartyError::PartyEnded);
        }
        match event {
            PartyEvent::Join { member_id, name } => {
                if self.member_index(&member_id).is_some() {
                    return Err(PartyError::AlreadyMember);
                }
                if self.members.len() >= self.max_seats {
                    return Err(PartyError::RoomFull);
                }
                self.members.push(Member {
                    id: member_id.clone(),
                    name: name.clone(),
                    role: MemberRole::Guest,
                    state: MemberState::Watching,
                    joined_at_ms: now_ms,
                });
                Ok(vec![
                    PartyEffect::MemberJoined(member_id),
                    PartyEffect::Toast(strings::joined_toast(&name)),
                ])
            }
            PartyEvent::Leave { member_id } => {
                let index = self
                    .member_index(&member_id)
                    .ok_or(PartyError::NotMember)?;
                let leaving = self.members.remove(index);
                let mut effects = vec![
                    PartyEffect::MemberLeft(member_id.clone()),
                    PartyEffect::Toast(strings::left_toast(&leaving.name)),
                ];
                if member_id == self.host_id {
                    // TODO(تحقق): مغادرة المضيف في موج — إنهاء للجميع
                    // أم نقل الاستضافة؟ هنا تُنقل لأقدم عضو باقٍ،
                    // وتُنهى الغرفة إن لم يبقَ أحد.
                    if let Some(next) = self.members.first_mut() {
                        next.role = MemberRole::Host;
                        self.host_id = next.id.clone();
                    } else {
                        self.ended = true;
                        effects.push(PartyEffect::PartyEnded);
                    }
                }
                Ok(effects)
            }
            PartyEvent::MemberState { member_id, state } => {
                let index = self
                    .member_index(&member_id)
                    .ok_or(PartyError::NotMember)?;
                self.members[index].state = state;
                Ok(vec![])
            }
            PartyEvent::Play { member_id, position_ms } => {
                self.apply_control(&member_id, position_ms, Some(true), now_ms)
            }
            PartyEvent::Pause { member_id, position_ms } => {
                self.apply_control(&member_id, position_ms, Some(false), now_ms)
            }
            PartyEvent::Seek { member_id, position_ms } => {
                self.apply_control(&member_id, position_ms, None, now_ms)
            }
            PartyEvent::SetRate { member_id, rate } => {
                if self.member_index(&member_id).is_none() {
                    return Err(PartyError::NotMember);
                }
                if !self.can_control(&member_id) {
                    return Err(PartyError::ControlRestricted);
                }
                self.playback.reanchor(now_ms);
                // TODO(تحقق): حدود السرعة المسموحة في موج.
                self.playback.rate = rate.clamp(0.25, 3.0);
                Ok(vec![PartyEffect::PlaybackChanged(self.playback)])
            }
            PartyEvent::SetHostOnlyControl { member_id, enabled } => {
                if member_id != self.host_id {
                    return Err(PartyError::NotHost);
                }
                self.host_only_control = enabled;
                Ok(vec![])
            }
            PartyEvent::SetMedia { member_id, media } => {
                if member_id != self.host_id {
                    return Err(PartyError::NotHost);
                }
                self.media = Some(media);
                self.playback = PlaybackState {
                    anchored_at_ms: now_ms,
                    ..PlaybackState::default()
                };
                Ok(vec![PartyEffect::PlaybackChanged(self.playback)])
            }
            PartyEvent::Chat { member_id, text } => {
                let index = self
                    .member_index(&member_id)
                    .ok_or(PartyError::NotMember)?;
                let text = text.trim().to_owned();
                if text.is_empty() {
                    return Err(PartyError::EmptyMessage);
                }
                if text.chars().count() > MAX_CHAT_CHARS {
                    return Err(PartyError::MessageTooLong);
                }
                Ok(vec![PartyEffect::ChatReceived(ChatMessage {
                    member_name: self.members[index].name.clone(),
                    member_id,
                    text,
                    sent_at_ms: now_ms,
                })])
            }
            PartyEvent::EndForEveryone { member_id } => {
                if member_id != self.host_id {
                    return Err(PartyError::NotHost);
                }
                self.ended = true;
                Ok(vec![
                    PartyEffect::Toast(strings::PARTY_ENDED.to_owned()),
                    PartyEffect::PartyEnded,
                ])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Room {
        Room::create(
            "K7Q2ZX",
            "host",
            "Zoro",
            Some(PartyMedia {
                media_id: "tt0000000".to_owned(),
                title: "المعالج".to_owned(),
                season: Some(1),
                episode: Some(8),
            }),
            1_000,
        )
        .expect("غرفة صالحة")
    }

    #[test]
    fn room_codes_normalize_and_generate() {
        assert_eq!(normalize_room_code(" k7q-2zx ").as_deref(), Some("K7Q2ZX"));
        assert_eq!(normalize_room_code("K7Q2Z"), None);
        assert_eq!(normalize_room_code("K7Q2Z!"), None);
        let code = room_code_from_entropy(&[0, 1, 2, 3, 4, 5]).expect("رمز مولّد");
        assert_eq!(code.len(), ROOM_CODE_LEN);
        assert!(normalize_room_code(&code).is_some());
        assert_eq!(room_code_from_entropy(&[1, 2]), None);
    }

    #[test]
    fn join_capacity_and_labels() {
        let mut room = room();
        room.apply(
            PartyEvent::Join {
                member_id: "sara".to_owned(),
                name: "Sara".to_owned(),
            },
            2_000,
        )
        .expect("انضمام صالح");
        assert_eq!(room.hosted_by_label(), "باستضافة Zoro · 2 من 3 مقاعد");
        assert_eq!(
            room.media.as_ref().and_then(PartyMedia::episode_label).as_deref(),
            Some("S1 E8")
        );
        assert_eq!(
            room.apply(
                PartyEvent::Join {
                    member_id: "sara".to_owned(),
                    name: "Sara".to_owned(),
                },
                3_000,
            ),
            Err(PartyError::AlreadyMember)
        );
        for i in 0..1 {
            room.apply(
                PartyEvent::Join {
                    member_id: format!("g{i}"),
                    name: format!("ضيف {i}"),
                },
                4_000,
            )
            .expect("مقعد متاح");
        }
        assert_eq!(
            room.apply(
                PartyEvent::Join {
                    member_id: "extra".to_owned(),
                    name: "زائد".to_owned(),
                },
                5_000,
            ),
            Err(PartyError::RoomFull)
        );
    }

    #[test]
    fn playback_sync_extrapolates_and_decides() {
        let reference = PlaybackState {
            position_ms: 60_000,
            playing: true,
            rate: 1.0,
            anchored_at_ms: 10_000,
        };
        assert_eq!(reference.position_at(15_000), 65_000);
        let policy = SyncPolicy::default();
        assert_eq!(
            sync_decision(&reference, 65_050, true, 15_000, &policy),
            SyncDecision::InSync
        );
        match sync_decision(&reference, 63_500, true, 15_000, &policy) {
            SyncDecision::AdjustRate(rate) => assert!((rate - 1.05).abs() < 1e-9),
            other => panic!("قرار غير متوقع: {other:?}"),
        }
        assert_eq!(
            sync_decision(&reference, 50_000, true, 15_000, &policy),
            SyncDecision::SeekTo(65_000)
        );
        assert_eq!(
            sync_decision(&reference, 65_000, false, 15_000, &policy),
            SyncDecision::SetPlaying(true)
        );
    }

    #[test]
    fn host_only_control_restricts_guests() {
        let mut room = room();
        room.apply(
            PartyEvent::Join {
                member_id: "sara".to_owned(),
                name: "Sara".to_owned(),
            },
            2_000,
        )
        .expect("انضمام");
        // بلا قصر: الضيف يوقف ويظهر تنبيه بصيغة المجهول.
        let effects = room
            .apply(
                PartyEvent::Pause {
                    member_id: "sara".to_owned(),
                    position_ms: 30_000,
                },
                3_000,
            )
            .expect("إيقاف ضيف مسموح");
        assert!(effects.contains(&PartyEffect::Toast(
            "أُوقف التشغيل مؤقتاً (Sara)".to_owned()
        )));
        room.apply(
            PartyEvent::SetHostOnlyControl {
                member_id: "host".to_owned(),
                enabled: true,
            },
            4_000,
        )
        .expect("قصر التحكم");
        assert_eq!(
            room.apply(
                PartyEvent::Play {
                    member_id: "sara".to_owned(),
                    position_ms: 30_000,
                },
                5_000,
            ),
            Err(PartyError::ControlRestricted)
        );
        assert_eq!(
            room.apply(
                PartyEvent::SetHostOnlyControl {
                    member_id: "sara".to_owned(),
                    enabled: false,
                },
                5_000,
            ),
            Err(PartyError::NotHost)
        );
    }

    #[test]
    fn chat_and_end_for_everyone() {
        let mut room = room();
        let effects = room
            .apply(
                PartyEvent::Chat {
                    member_id: "host".to_owned(),
                    text: "المشهد هذا 🔥".to_owned(),
                },
                2_000,
            )
            .expect("رسالة صالحة");
        match &effects[0] {
            PartyEffect::ChatReceived(message) => {
                assert_eq!(message.member_name, "Zoro");
                assert_eq!(message.text, "المشهد هذا 🔥");
            }
            other => panic!("أثر غير متوقع: {other:?}"),
        }
        assert_eq!(
            room.apply(
                PartyEvent::Chat {
                    member_id: "host".to_owned(),
                    text: "   ".to_owned(),
                },
                3_000,
            ),
            Err(PartyError::EmptyMessage)
        );
        room.apply(
            PartyEvent::EndForEveryone {
                member_id: "host".to_owned(),
            },
            4_000,
        )
        .expect("إنهاء");
        assert_eq!(
            room.apply(
                PartyEvent::Chat {
                    member_id: "host".to_owned(),
                    text: "بعد النهاية".to_owned(),
                },
                5_000,
            ),
            Err(PartyError::PartyEnded)
        );
    }

    #[test]
    fn host_leave_transfers_hosting() {
        let mut room = room();
        room.apply(
            PartyEvent::Join {
                member_id: "sara".to_owned(),
                name: "Sara".to_owned(),
            },
            2_000,
        )
        .expect("انضمام");
        room.apply(
            PartyEvent::Leave {
                member_id: "host".to_owned(),
            },
            3_000,
        )
        .expect("مغادرة المضيف");
        assert_eq!(room.host_id, "sara");
        assert!(!room.ended);
    }

    #[test]
    fn arabic_strings_follow_mawj_voice() {
        assert_eq!(strings::TITLE, "المشاهدة الجماعية");
        assert_eq!(
            strings::JOIN_HINT,
            "يُدخل هنا الرمز المكوّن من ٦ أحرف الذي تمت مشاركته."
        );
        assert_eq!(
            strings::HOST_ONLY_CONTROL,
            "يقتصر التحكم بالتشغيل على المضيف"
        );
        assert_eq!(
            MemberState::Watching.label(MemberRole::Host),
            "المضيف · قيد المشاهدة"
        );
        assert_eq!(
            MemberState::Buffering.label(MemberRole::Guest),
            "جارٍ التخزين المؤقت"
        );
    }
}
