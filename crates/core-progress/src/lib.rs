//! تقدم المشاهدة و«شوهد/قيد المتابعة» (بطاقتا parity 06 و07،
//! مرحلة 3، موج عند 28fa0ca). النصوص العربية حرفياً من البطاقتين.
//! لا حفظ ولا مزامنة ولا جلب هنا: الطبقة الأعلى تخزّن وتزامن،
//! وهذا الكريت يصنّف ويحسب «التالي» ويرتّب صف المتابعة.
//!
//! بنود [تحقق] لم تُخترع: عتبتا «بدأ/اكتمل» وإيقاع الحفظ ومسح
//! التقدم عند الاكتمال وحساب «التالي» الدقيق كلها في البطاقة
//! [تحقق]، فهي هنا معاملات إلزامية بلا قيم افتراضية، ومواضعها
//! معلّمة TODO(تحقق) ومجموعة في README مجلد phase23-code.

use core_addons::Video;
use std::collections::HashSet;

/// نصوص متابعة المشاهدة حرفياً من بطاقة 06 (و07 لزر المشاهدة).
pub mod strings {
    pub const CONTINUE_WATCHING: &str = "متابعة المشاهدة";
    pub const SHOW_CONTINUE: &str = "إظهار متابعة المشاهدة";
    pub const SHOW_CONTINUE_DESC: &str = "عرض صف «متابعة المشاهدة» على الشاشة الرئيسية.";
    pub const CARD_STYLE: &str = "نمط البطاقات";
    pub const CARD_STYLE_CARD: &str = "بطاقة";
    pub const CARD_STYLE_WIDE: &str = "عريض";
    pub const CARD_STYLE_POSTER: &str = "ملصق";
    pub const NEXT_EPISODE_BEHAVIOR: &str = "سلوك الحلقة التالية";
    pub const PREFER_EPISODE_IMAGES: &str = "تفضيل صور الحلقات في متابعة المشاهدة";
    pub const PREFER_EPISODE_IMAGES_DESC: &str = "تفضيل الصور المصغرة للحلقات عند توفرها.";
    pub const NEXT_AFTER_FURTHEST: &str = "الحلقة التالية بعد أبعد حلقة تمت مشاهدتها";
    pub const NEXT_AFTER_FURTHEST_DESC: &str =
        "يحدد الحلقة التالية بناءً على أعلى رقم حلقة شاهدته سابقاً.";
    pub const SHOW_UNAIRED: &str = "إظهار الحلقات غير المعروضة بعد";
    pub const SHOW_UNAIRED_DESC: &str =
        "إظهار الحلقات القادمة في متابعة المشاهدة قبل موعد عرضها.";
    pub const DIM_UNWATCHED_CONTINUE: &str = "تعتيم غير المشاهد في متابعة المشاهدة";
    pub const DIM_UNWATCHED_CONTINUE_DESC: &str =
        "تعتيم صور الحلقات التالية في متابعة المشاهدة لتجنب حرق الأحداث.";
    pub const ON_PLAY: &str = "عند التشغيل";
    pub const RESUME_PROMPT: &str = "طلب الاستئناف عند التشغيل";
    pub const RESUME_PROMPT_DESC: &str =
        "إظهار نافذة منبثقة لمتابعة المشاهدة من حيث توقفت عند فتح التطبيق.";
    pub const SORT_BY: &str = "الترتيب حسب";
    pub const SORT_DEFAULT: &str = "افتراضي";
    pub const SORT_NEWEST: &str = "فرز جميع العناصر حسب الأحدث";
    pub const SORT_STREAMING_STYLE: &str = "نمط منصات المشاهدة";
    pub const SORT_STREAMING_STYLE_DESC: &str =
        "الحلقات المتوفرة أولًا، والحلقات القادمة في الأخير";
    pub const UPCOMING_MERGED: &str = "مدمج";
    pub const UPCOMING_SEPARATE_ROW: &str = "صف منفصل للقادم";
    pub const PRIVATE_MODE: &str = "الوضع الخاص 🕶️";
    pub const WATCHED_BUTTON: &str = "تمّت المشاهدة";
    pub const MAWJ_SEAL: &str = "ختم موج";
    pub const MAWJ_SEAL_DESC: &str = "ختم ذهبي صغير على بوستر العمل المكتمل";
    pub const STALLED: &str = "ما بدأته ولم يكتمل ⏸️";
    // TODO(تحقق): نص نافذة الاستئناف وأزرارها، ونصوص بطاقة
    // المتابعة (المتبقي/النسبة/الحلقة) حرفياً من strings.
}

/// مفتاح عمل أو حلقة: معرّف العمل، ومعه الموسم/الحلقة إن وُجدا.
/// معرّف الحلقة في البروتوكول `tt…:season:episode` (بطاقة 02)،
/// لكن المفتاح هنا مفكك حتى لا يعتمد على صيغة المعرّف.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemKey {
    pub id: String,
    pub type_: String,
    pub season: Option<i32>,
    pub episode: Option<i32>,
}

impl ItemKey {
    pub fn work(id: &str, type_: &str) -> ItemKey {
        ItemKey {
            id: id.to_owned(),
            type_: type_.to_owned(),
            season: None,
            episode: None,
        }
    }

    pub fn episode(id: &str, type_: &str, season: i32, episode: i32) -> ItemKey {
        ItemKey {
            id: id.to_owned(),
            type_: type_.to_owned(),
            season: Some(season),
            episode: Some(episode),
        }
    }
}

/// سجل تقدم واحد: موضع ومدة ووقت آخر مشاهدة (بطاقة 06).
/// TODO(تحقق): حقول نموذج التقدم والمزامنة الفعلية في موج
/// (event_id وغيره) — هذه الحقول حدّ أدنى لما تذكره البطاقة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressRecord {
    pub key: ItemKey,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub updated_at_ms: i64,
}

impl ProgressRecord {
    /// نسبة التقدم 0.0–1.0؛ مدة غير موجبة تعني نسبة صفراً
    /// (لا قسمة على صفر ولا نسبة مخترعة).
    pub fn ratio(&self) -> f32 {
        if self.duration_ms <= 0 || self.position_ms <= 0 {
            return 0.0;
        }
        (self.position_ms as f64 / self.duration_ms as f64).clamp(0.0, 1.0) as f32
    }

    pub fn remaining_ms(&self) -> i64 {
        (self.duration_ms - self.position_ms).max(0)
    }
}

/// عتبتا «بدأ» و«اكتمل» كنسبتين من المدة.
/// TODO(تحقق): قيمتا موج الفعليتان (بطاقة 06: «عتبتا بدأ واكتمل
/// [تحقق — قلب البطاقة]») — لذلك لا `Default` هنا إطلاقاً؛
/// من يستدعي يمرّر القيمتين صراحة حتى تُقرآ من الكود.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub started_ratio: f32,
    pub completed_ratio: f32,
}

impl Thresholds {
    /// عتبتان صالحتان: 0 ≤ بدأ < اكتمل ≤ 1.
    pub fn is_valid(&self) -> bool {
        0.0 <= self.started_ratio
            && self.started_ratio < self.completed_ratio
            && self.completed_ratio <= 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchState {
    NotStarted,
    InProgress,
    Completed,
}

/// تصنيف سجل بالعتبتين الممرّرتين. موضع صفر = لم يبدأ مهما
/// كانت العتبة، وبلا مدة معروفة لا اكتمال (النسبة صفر).
pub fn classify(record: &ProgressRecord, thresholds: &Thresholds) -> WatchState {
    if record.position_ms <= 0 {
        return WatchState::NotStarted;
    }
    let ratio = record.ratio();
    if ratio >= thresholds.completed_ratio {
        WatchState::Completed
    } else if ratio >= thresholds.started_ratio {
        WatchState::InProgress
    } else {
        WatchState::NotStarted
    }
}

/// ما يحدث للسجل عند بلوغ الاكتمال.
/// TODO(تحقق): هل يمسح موج التقدم عند الاكتمال ويعلّم «شوهد»
/// تلقائياً (بطاقتا 06 و07) — السياسة معامل حتى تُحسم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnComplete {
    ClearProgress,
    KeepProgress,
    ClearAndMarkWatched,
}

/// أثر تحديث تقدم على التخزين؛ التنفيذ على الطبقة الأعلى.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressEffect {
    /// «المشاهدة الخاصة»: لا يُحفظ تقدم ولا سجل (بطاقة 06).
    DiscardPrivate,
    Save(ProgressRecord),
    Clear(ItemKey),
    ClearAndMarkWatched(ItemKey),
}

/// قرار حفظ تحديث موضع أثناء التشغيل.
/// TODO(تحقق): إيقاع الحفظ (كل كم ثانية/عند الإيقاف والخروج)
/// على الطبقة الأعلى حتى يُقرأ من الكود؛ هنا قرار «ماذا» لا «متى».
pub fn apply_update(
    record: ProgressRecord,
    thresholds: &Thresholds,
    on_complete: OnComplete,
    private_mode: bool,
) -> ProgressEffect {
    if private_mode {
        return ProgressEffect::DiscardPrivate;
    }
    if classify(&record, thresholds) == WatchState::Completed {
        return match on_complete {
            OnComplete::ClearProgress => ProgressEffect::Clear(record.key),
            OnComplete::KeepProgress => ProgressEffect::Save(record),
            OnComplete::ClearAndMarkWatched => {
                ProgressEffect::ClearAndMarkWatched(record.key)
            }
        };
    }
    ProgressEffect::Save(record)
}

/// مجموعة «شوهد»: حلقات وأعمال معلّمة (بطاقة 07).
/// TODO(تحقق): نموذجا watched/watching وحقولهما والمزامنة؛
/// هنا مجموعة مفاتيح محلية فقط.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchedSet {
    keys: HashSet<ItemKey>,
}

impl WatchedSet {
    pub fn new() -> WatchedSet {
        WatchedSet::default()
    }

    pub fn mark(&mut self, key: ItemKey) -> bool {
        self.keys.insert(key)
    }

    pub fn unmark(&mut self, key: &ItemKey) -> bool {
        self.keys.remove(key)
    }

    pub fn is_watched(&self, key: &ItemKey) -> bool {
        self.keys.contains(key)
    }

    /// تعليم موسم كاملاً من حلقاته المعروفة.
    /// TODO(تحقق): تعليم موسم فيه حلقات غير معروضة بعد،
    /// وتأكيدات التعليم/الإلغاء ونصوصها (بطاقة 07).
    pub fn mark_season(&mut self, work_id: &str, type_: &str, videos: &[Video], season: i32) {
        for video in videos.iter().filter(|v| v.season == Some(season)) {
            if let Some(episode) = video.episode {
                self.mark(ItemKey::episode(work_id, type_, season, episode));
            }
        }
    }

    pub fn watched_count(&self, work_id: &str, type_: &str) -> usize {
        self.keys
            .iter()
            .filter(|k| k.id == work_id && k.type_ == type_ && k.episode.is_some())
            .count()
    }

    /// حالة عمل من حلقاته: كامل/جزئي/لا شيء. عمل بلا حلقات
    /// (فيلم) حالته من مفتاح العمل نفسه.
    /// TODO(تحقق): حالة زر «تمّت المشاهدة» عند الجزئي، ومتى
    /// يظهر «ختم موج» (بطاقة 07).
    pub fn work_state(&self, work_id: &str, type_: &str, videos: &[Video]) -> WatchState {
        let episodes: Vec<&Video> = videos
            .iter()
            .filter(|v| v.season.is_some() && v.episode.is_some())
            .collect();
        if episodes.is_empty() {
            return if self.is_watched(&ItemKey::work(work_id, type_)) {
                WatchState::Completed
            } else {
                WatchState::NotStarted
            };
        }
        let watched = episodes
            .iter()
            .filter(|v| {
                self.is_watched(&ItemKey::episode(
                    work_id,
                    type_,
                    v.season.unwrap(),
                    v.episode.unwrap(),
                ))
            })
            .count();
        if watched == 0 {
            WatchState::NotStarted
        } else if watched == episodes.len() {
            WatchState::Completed
        } else {
            WatchState::InProgress
        }
    }
}

/// خيارات حساب «التالي» من إعدادات بطاقة 06 حرفياً.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextEpisodeOptions {
    /// «الحلقة التالية بعد أبعد حلقة تمت مشاهدتها».
    pub after_furthest_watched: bool,
    /// «إظهار الحلقات غير المعروضة بعد».
    pub show_unaired: bool,
    /// إدخال موسم 0 (الحلقات الخاصة) في التسلسل.
    /// TODO(تحقق): معاملة موج للحلقات الخاصة في «التالي».
    pub include_specials: bool,
}

/// هل الحلقة معروضة في تاريخ `today` (ISO `YYYY-MM-DD`)؟
/// بلا تاريخ إصدار تُعدّ معروضة (لا نخترع تاريخاً).
/// TODO(تحقق): صيغة `released` الفعلية ومقارنة موج لها
/// (توقيت/منطقة زمنية)؛ المقارنة هنا نصية على ISO.
pub fn is_aired(video: &Video, today: &str) -> bool {
    match &video.released {
        Some(released) if released.len() >= 10 => &released[..10] <= today,
        _ => true,
    }
}

/// الحلقة التالية للتشغيل/المتابعة من حلقات العمل و«شوهد».
/// بلا خيار «أبعد حلقة»: أول حلقة غير مشاهدة بالترتيب.
/// معه: أول حلقة بعد أعلى حلقة مشاهدة (حتى لو فاتت حلقات قبلها).
/// TODO(تحقق): حساب «التالي» الكامل في موج (علاقته بالتقدم
/// الجزئي داخل حلقة، والحلقة غير المتاحة `available`).
pub fn next_episode<'a>(
    work_id: &str,
    type_: &str,
    videos: &'a [Video],
    watched: &WatchedSet,
    options: &NextEpisodeOptions,
    today: &str,
) -> Option<&'a Video> {
    let mut ordered: Vec<&Video> = videos
        .iter()
        .filter(|v| v.season.is_some() && v.episode.is_some())
        .filter(|v| options.include_specials || v.season != Some(0))
        .filter(|v| options.show_unaired || is_aired(v, today))
        .collect();
    ordered.sort_by_key(|v| (v.season.unwrap(), v.episode.unwrap()));

    let is_watched = |v: &Video| {
        watched.is_watched(&ItemKey::episode(
            work_id,
            type_,
            v.season.unwrap(),
            v.episode.unwrap(),
        ))
    };

    if options.after_furthest_watched {
        let furthest = ordered.iter().rposition(|v| is_watched(v));
        return match furthest {
            Some(pos) => ordered.get(pos + 1).copied(),
            None => ordered.first().copied(),
        };
    }
    ordered.into_iter().find(|v| !is_watched(v))
}

/// «الترتيب حسب» في إعدادات متابعة المشاهدة (بطاقة 06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinueSort {
    /// «افتراضي» — TODO(تحقق): ما ترتيبه الفعلي؛ هنا يُبقي
    /// ترتيب الإدخال كما وصل من الطبقة الأعلى دون اختراع.
    Default,
    /// «فرز جميع العناصر حسب الأحدث».
    Newest,
    /// «نمط منصات المشاهدة»: المتوفر أولاً والقادم أخيراً.
    StreamingStyle,
}

impl ContinueSort {
    pub fn label(&self) -> &'static str {
        match self {
            ContinueSort::Default => strings::SORT_DEFAULT,
            ContinueSort::Newest => strings::SORT_NEWEST,
            ContinueSort::StreamingStyle => strings::SORT_STREAMING_STYLE,
        }
    }
}

/// «نمط البطاقات» (بطاقة 06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStyle {
    Card,
    Wide,
    Poster,
}

impl CardStyle {
    pub fn label(&self) -> &'static str {
        match self {
            CardStyle::Card => strings::CARD_STYLE_CARD,
            CardStyle::Wide => strings::CARD_STYLE_WIDE,
            CardStyle::Poster => strings::CARD_STYLE_POSTER,
        }
    }
}

/// عنصر في صف «متابعة المشاهدة»: سجل تقدم وحالة حلقته التالية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinueItem {
    pub record: ProgressRecord,
    /// الحلقة التالية متوفرة الآن؛ `false` يعني قادمة لم تُعرض.
    pub next_available: bool,
}

/// ترتيب صف المتابعة. الفرز ثابت (stable) فلا يتقلب ترتيب
/// المتساويات بين تحديث وآخر.
pub fn sort_continue(items: &mut [ContinueItem], sort: ContinueSort) {
    match sort {
        ContinueSort::Default => {}
        ContinueSort::Newest => {
            items.sort_by(|a, b| b.record.updated_at_ms.cmp(&a.record.updated_at_ms))
        }
        ContinueSort::StreamingStyle => {
            // المتوفر أولاً والقادم أخيراً، وداخل كلٍّ الأحدث أولاً.
            // TODO(تحقق): ترتيب موج داخل كل مجموعة في هذا النمط.
            items.sort_by(|a, b| {
                b.next_available
                    .cmp(&a.next_available)
                    .then(b.record.updated_at_ms.cmp(&a.record.updated_at_ms))
            })
        }
    }
}

/// فصل القادم في «صف منفصل للقادم» مقابل «مدمج» (بطاقة 06):
/// يعيد (المتوفر، القادم) بالترتيب الحالي نفسه.
pub fn split_upcoming(items: Vec<ContinueItem>) -> (Vec<ContinueItem>, Vec<ContinueItem>) {
    items.into_iter().partition(|i| i.next_available)
}

/// «ما بدأته ولم يكتمل ⏸️»: متوقف منذ أكثر من ثلاثة أسابيع
/// (بطاقة 07 حرفياً) ولم يكتمل بعد.
pub const STALLED_AFTER_MS: i64 = 21 * 24 * 60 * 60 * 1000;

pub fn is_stalled(
    record: &ProgressRecord,
    thresholds: &Thresholds,
    now_ms: i64,
) -> bool {
    classify(record, thresholds) == WatchState::InProgress
        && now_ms - record.updated_at_ms > STALLED_AFTER_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    // قيم اختبار فقط، ليست قيم موج (العتبات [تحقق]).
    fn thresholds() -> Thresholds {
        Thresholds {
            started_ratio: 0.05,
            completed_ratio: 0.9,
        }
    }

    fn record(position_ms: i64, duration_ms: i64) -> ProgressRecord {
        ProgressRecord {
            key: ItemKey::episode("tt1", "series", 1, 2),
            position_ms,
            duration_ms,
            updated_at_ms: 1_000,
        }
    }

    fn video(season: i32, episode: i32, released: Option<&str>) -> Video {
        Video {
            id: format!("tt1:{season}:{episode}"),
            title: String::new(),
            season: Some(season),
            episode: Some(episode),
            released: released.map(str::to_owned),
            overview: None,
            thumbnail: None,
            available: true,
        }
    }

    #[test]
    fn ratio_clamps_and_handles_zero_duration() {
        assert_eq!(record(0, 100).ratio(), 0.0);
        assert_eq!(record(50, 100).ratio(), 0.5);
        assert_eq!(record(150, 100).ratio(), 1.0);
        assert_eq!(record(50, 0).ratio(), 0.0);
        assert_eq!(record(150, 100).remaining_ms(), 0);
    }

    #[test]
    fn classify_uses_passed_thresholds_only() {
        let t = thresholds();
        assert!(t.is_valid());
        assert_eq!(classify(&record(0, 100), &t), WatchState::NotStarted);
        assert_eq!(classify(&record(2, 100), &t), WatchState::NotStarted);
        assert_eq!(classify(&record(50, 100), &t), WatchState::InProgress);
        assert_eq!(classify(&record(95, 100), &t), WatchState::Completed);
        assert!(!Thresholds {
            started_ratio: 0.9,
            completed_ratio: 0.5
        }
        .is_valid());
    }

    #[test]
    fn private_mode_discards_and_complete_policy_applies() {
        let t = thresholds();
        assert_eq!(
            apply_update(record(50, 100), &t, OnComplete::ClearProgress, true),
            ProgressEffect::DiscardPrivate
        );
        assert_eq!(
            apply_update(record(95, 100), &t, OnComplete::ClearAndMarkWatched, false),
            ProgressEffect::ClearAndMarkWatched(ItemKey::episode("tt1", "series", 1, 2))
        );
        assert!(matches!(
            apply_update(record(95, 100), &t, OnComplete::KeepProgress, false),
            ProgressEffect::Save(_)
        ));
        assert!(matches!(
            apply_update(record(50, 100), &t, OnComplete::ClearProgress, false),
            ProgressEffect::Save(_)
        ));
    }

    #[test]
    fn watched_set_season_and_work_state() {
        let videos = vec![video(1, 1, None), video(1, 2, None), video(2, 1, None)];
        let mut watched = WatchedSet::new();
        assert_eq!(
            watched.work_state("tt1", "series", &videos),
            WatchState::NotStarted
        );
        watched.mark_season("tt1", "series", &videos, 1);
        assert_eq!(watched.watched_count("tt1", "series"), 2);
        assert_eq!(
            watched.work_state("tt1", "series", &videos),
            WatchState::InProgress
        );
        watched.mark(ItemKey::episode("tt1", "series", 2, 1));
        assert_eq!(
            watched.work_state("tt1", "series", &videos),
            WatchState::Completed
        );
        // فيلم بلا حلقات: مفتاح العمل نفسه.
        let mut film = WatchedSet::new();
        film.mark(ItemKey::work("tt9", "movie"));
        assert_eq!(film.work_state("tt9", "movie", &[]), WatchState::Completed);
    }

    #[test]
    fn next_episode_first_unwatched_vs_after_furthest() {
        let videos = vec![video(1, 1, None), video(1, 2, None), video(1, 3, None)];
        let mut watched = WatchedSet::new();
        watched.mark(ItemKey::episode("tt1", "series", 1, 3));
        let base = NextEpisodeOptions {
            after_furthest_watched: false,
            show_unaired: false,
            include_specials: false,
        };
        assert_eq!(
            next_episode("tt1", "series", &videos, &watched, &base, "2026-01-01")
                .map(|v| v.episode),
            Some(Some(1))
        );
        let furthest = NextEpisodeOptions {
            after_furthest_watched: true,
            ..base
        };
        assert_eq!(
            next_episode("tt1", "series", &videos, &watched, &furthest, "2026-01-01"),
            None
        );
    }

    #[test]
    fn next_episode_unaired_and_specials() {
        let videos = vec![
            video(0, 1, None),
            video(1, 1, Some("2026-02-01T00:00:00.000Z")),
        ];
        let watched = WatchedSet::new();
        let hidden = NextEpisodeOptions {
            after_furthest_watched: false,
            show_unaired: false,
            include_specials: false,
        };
        assert_eq!(
            next_episode("tt1", "series", &videos, &watched, &hidden, "2026-01-01"),
            None
        );
        let shown = NextEpisodeOptions {
            show_unaired: true,
            include_specials: true,
            ..hidden
        };
        assert_eq!(
            next_episode("tt1", "series", &videos, &watched, &shown, "2026-01-01")
                .map(|v| v.season),
            Some(Some(0))
        );
        assert!(is_aired(&video(1, 1, None), "2026-01-01"));
    }

    #[test]
    fn continue_sorting_modes_and_split() {
        let item = |updated: i64, available: bool| ContinueItem {
            record: ProgressRecord {
                updated_at_ms: updated,
                ..record(50, 100)
            },
            next_available: available,
        };
        let mut items = vec![item(10, false), item(30, true), item(20, true)];
        sort_continue(&mut items, ContinueSort::Newest);
        assert_eq!(items[0].record.updated_at_ms, 30);
        sort_continue(&mut items, ContinueSort::StreamingStyle);
        assert!(items[0].next_available && items[1].next_available);
        assert!(!items[2].next_available);
        let (ready, upcoming) = split_upcoming(items);
        assert_eq!((ready.len(), upcoming.len()), (2, 1));
        assert_eq!(ContinueSort::StreamingStyle.label(), "نمط منصات المشاهدة");
        assert_eq!(CardStyle::Wide.label(), "عريض");
    }

    #[test]
    fn stalled_after_three_weeks_only_when_in_progress() {
        let t = thresholds();
        let mut r = record(50, 100);
        r.updated_at_ms = 0;
        assert!(!is_stalled(&r, &t, STALLED_AFTER_MS));
        assert!(is_stalled(&r, &t, STALLED_AFTER_MS + 1));
        r.position_ms = 95;
        assert!(!is_stalled(&r, &t, STALLED_AFTER_MS + 1));
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::SHOW_CONTINUE_DESC, "عرض صف «متابعة المشاهدة» على الشاشة الرئيسية.");
        assert_eq!(strings::NEXT_AFTER_FURTHEST, "الحلقة التالية بعد أبعد حلقة تمت مشاهدتها");
        assert_eq!(strings::SORT_STREAMING_STYLE_DESC, "الحلقات المتوفرة أولًا، والحلقات القادمة في الأخير");
        assert_eq!(strings::PRIVATE_MODE, "الوضع الخاص 🕶️");
        assert_eq!(strings::WATCHED_BUTTON, "تمّت المشاهدة");
    }
}
