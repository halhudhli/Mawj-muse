//! صفحة العمل: أقسامها وترتيبها وإعداداتها (بطاقة parity 01،
//! مرحلة 2، موج عند 28fa0ca). النصوص العربية حرفياً من البطاقة.
//! لا جلب ولا رسم هنا: الطبقة الأعلى تجلب meta/TMDB وترسم،
//! وهذا الكريت يقرر أي الأقسام تظهر وبأي ترتيب ونصوص عناوينها.
//!
//! تنبيه البطاقة نفسه: ترتيب HTML وترتيب مهارة parity لا يتطابقان،
//! والحسم من `MetaDetailsScreen.kt` [تحقق]. لذلك الترتيبان هنا
//! ثابتان مسمّيان بمصدرهما ولا يُدّعى أن أحدهما هو موج، ومن
//! يستدعي يختار صراحة حتى يُحسم. بقية [تحقق] معلّمة TODO.

use core_addons::{MetaDetail, Video};

/// نصوص صفحة العمل حرفياً من بطاقة 01.
pub mod strings {
    pub const EPISODE_GRAPH: &str = "خط الحلقات";
    pub const EPISODE_GRAPH_HINT: &str =
        "كل نقطة حلقة، وارتفاعها تقييمها. النقطة الذهبية أقوى حلقة في الموسم.";
    pub const EPISODES: &str = "الحلقات";
    pub const WHY_LIKE: &str = "لماذا قد يعجب";
    pub const CHANNELS_PLATFORMS: &str = "القنوات والمنصات";
    pub const CHANNEL_PLATFORM_DESC: &str = "قناة / منصة";
    pub const PRODUCTION_STUDIOS: &str = "الإنتاج والاستوديوهات";
    pub const PRODUCTION_COMPANY_DESC: &str = "شركة إنتاج";
    pub const CAST: &str = "طاقم العمل";
    pub const MEDIA: &str = "الوسائط";
    pub const MEDIA_TRAILERS: &str = "الإعلانات";
    pub const MEDIA_CLIPS: &str = "المقاطع";
    pub const MEDIA_POSTERS: &str = "الملصقات";
    pub const MEDIA_BACKDROPS: &str = "الخلفيات";
    pub const MEDIA_RATINGS_MAP: &str = "خريطة تقييم الحلقات";
    pub const MEDIA_CHARACTERS_GUIDE: &str = "دليل الشخصيات";
    pub const MEDIA_QUOTE_SEARCH: &str = "أين قيلت هذه العبارة؟";
    pub const MEDIA_COMPARE: &str = "مقارنة مع عمل آخر";
    pub const MEDIA_MUSIC: &str = "الموسيقى";
    pub const EXTRA_INFO: &str = "عرض التفاصيل";
    pub const EXTRA_STATUS: &str = "الحالة";
    pub const EXTRA_RELEASE_INFO: &str = "معلومات الإصدار";
    pub const EXTRA_RUNTIME: &str = "مدة التشغيل";
    pub const EXTRA_AGE_RATING: &str = "التصنيف العمري";
    pub const EXTRA_COUNTRY: &str = "بلد المنشأ";
    pub const EXTRA_LANGUAGE: &str = "اللغة الأصلية";
    pub const SIMILAR: &str = "مقترحات مشابهة";
    pub const COMPANION_BUTTON: &str = "✨ رفيق موج";
    pub const OPEN_WITHOUT_WAITING: &str = "فتح العمل بلا انتظار";
    // إعدادات الصفحة [HTML-3 في البطاقة].
    pub const BACKDROP_STYLE: &str = "نمط الخلفية";
    pub const BACKDROP_STYLE_DESC: &str = "اختر كيفية ظهور الصور خلف صفحات البيانات الوصفية.";
    pub const BACKDROP_NORMAL: &str = "عادي";
    pub const BACKDROP_CINEMATIC: &str = "سينمائي";
    pub const BACKDROP_DOMINANT: &str = "اللون السائد";
    pub const POSTER_TRANSITION: &str = "انتقال البوستر";
    pub const POSTER_TRANSITION_DESC: &str = "تكبير البوستر وتمويهه عند فتح صفحة العمل.";
    pub const ICON_ACTION_ROW: &str = "صف أزرار بالأيقونات";
    pub const ICON_ACTION_ROW_DESC: &str =
        "إظهار الإجراءات أيقونات تحت زر التشغيل بدل إخفائها في قائمة.";
    pub const HERO_TRAILER: &str = "تشغيل الإعلان في الواجهة البارزة";
    pub const HERO_TRAILER_DESC: &str =
        "تشغيل معاينات الإعلان في الواجهة البارزة للبيانات الوصفية عند توفر إعلان.";
    pub const HERO_TRAILER_SOUND: &str = "البدء بالصوت";
    pub const HERO_TRAILER_SOUND_DESC: &str =
        "تشغيل الإعلان بالصوت، مع إمكانية كتمه من زر السماعة.";
    pub const DIM_UNWATCHED_EPISODES: &str = "تعتيم الحلقات غير المشاهدة";
    pub const DIM_UNWATCHED_EPISODES_DESC: &str =
        "تعتيم صور الحلقات حتى تشاهدها لتجنب حرق الأحداث.";
    pub const RANDOM_EPISODE: &str = "عشوائي";
    pub const RANDOM_EPISODE_DESC: &str =
        "حلقات عشوائية من أي مسلسل، وعند الإيقاف يتوقف الاختيار العشوائي.";
    pub const TAB_LAYOUT: &str = "تخطيط علامات التبويب";
    pub const TAB_LAYOUT_DESC: &str = "جمّع الأقسام ضمن علامات تبويب مثل تطبيق التلفاز.";
    pub const VISIBLE: &str = "ظاهر";
    pub const RESTORE_DEFAULT: &str = "استعادة الافتراضي";
    pub const RESTORE: &str = "استعادة";
    // TODO(تحقق): نصوص أزرار المسرح حرفياً (تشغيل فيلم/تنزيل/
    // المقطع الدعائي/المكتبة/إضافة لقائمة/مفضّلة/مشاركة) وحالاتها
    // من الكود وstrings؛ البطاقة تذكرها وصفاً لا نصاً حرفياً،
    // فلم تُخترع هنا. «تمّت المشاهدة» في core-progress (بطاقة 07).
}

/// قسم في صفحة العمل. `Hero` المسرح أعلى الصفحة (صورة وعنوان
/// وأزرار)، و`Actions`/`Meta` أجزاؤه عند فصلها في ترتيب المهارة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Hero,
    Actions,
    Meta,
    EpisodeGraph,
    Episodes,
    WhyLike,
    ChannelsPlatforms,
    Production,
    Cast,
    Media,
    Trailers,
    ExtraInfo,
    Similar,
}

impl Section {
    /// عنوان القسم كما في البطاقة؛ `None` لأجزاء المسرح بلا عنوان.
    pub fn title(&self) -> Option<&'static str> {
        match self {
            Section::Hero | Section::Actions | Section::Meta => None,
            Section::EpisodeGraph => Some(strings::EPISODE_GRAPH),
            Section::Episodes => Some(strings::EPISODES),
            Section::WhyLike => Some(strings::WHY_LIKE),
            Section::ChannelsPlatforms => Some(strings::CHANNELS_PLATFORMS),
            Section::Production => Some(strings::PRODUCTION_STUDIOS),
            Section::Cast => Some(strings::CAST),
            Section::Media => Some(strings::MEDIA),
            // TODO(تحقق): عنوان قسم الإعلانات المستقل إن وُجد في
            // ترتيب الكود؛ في HTML الإعلانات شريحة داخل «الوسائط».
            Section::Trailers => None,
            Section::ExtraInfo => Some(strings::EXTRA_INFO),
            Section::Similar => Some(strings::SIMILAR),
        }
    }

    /// الأقسام الستة في إعداد إظهار/إخفاء وترتيب الأقسام
    /// (بطاقة 01): الحلقات، لماذا قد يعجب، القنوات والمنصات،
    /// طاقم العمل، الوسائط، مقترحات مشابهة.
    pub fn is_user_reorderable(&self) -> bool {
        matches!(
            self,
            Section::Episodes
                | Section::WhyLike
                | Section::ChannelsPlatforms
                | Section::Cast
                | Section::Media
                | Section::Similar
        )
    }
}

/// ترتيب أقسام HTML المرجعي (بطاقة 01، بعد المسرح):
/// خط الحلقات ← الحلقات ← لماذا قد يعجب ← القنوات والمنصات ←
/// الإنتاج والاستوديوهات ← طاقم العمل ← الوسائط ← عرض التفاصيل
/// ← مقترحات مشابهة.
/// TODO(تحقق): ليس مؤكداً أنه ترتيب الكود؛ انظر `SKILL_ORDER`.
pub const HTML_ORDER: [Section; 10] = [
    Section::Hero,
    Section::EpisodeGraph,
    Section::Episodes,
    Section::WhyLike,
    Section::ChannelsPlatforms,
    Section::Production,
    Section::Cast,
    Section::Media,
    Section::ExtraInfo,
    Section::Similar,
];

/// ترتيب مهارة parity كما تلخّصه البطاقة:
/// hero → actions → meta → production → cast → media hub →
/// trailers → seasons/episodes → extra info → rails.
/// TODO(تحقق): الحسم بينه وبين `HTML_ORDER` من MetaDetailsScreen.kt
/// قبل البناء؛ لا يُبنى على أيٍّ منهما وحده (تنبيه البطاقة).
pub const SKILL_ORDER: [Section; 11] = [
    Section::Hero,
    Section::Actions,
    Section::Meta,
    Section::Production,
    Section::Cast,
    Section::Media,
    Section::Trailers,
    Section::Episodes,
    Section::ExtraInfo,
    Section::Similar,
    // «لماذا قد يعجب» و«خط الحلقات» و«القنوات والمنصات» غير
    // مذكورة في تلخيص المهارة؛ مواضعها في ترتيب الكود [تحقق].
    Section::WhyLike,
];

/// تفضيل قسم محفوظ من إعدادات الصفحة: ترتيب وإظهار.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionPref {
    pub section: Section,
    pub visible: bool,
}

/// تطبيق تفضيلات المستخدم على ترتيب أساسي: الأقسام القابلة
/// للترتيب تتحرك حسب المحفوظ، وغير القابلة تبقى بمواضعها
/// النسبية، والمخفية تُسقط. «استعادة الافتراضي» = تجاهل
/// المحفوظ واستدعاء الترتيب الأساسي وحده.
pub fn apply_section_prefs(base: &[Section], saved: &[SectionPref]) -> Vec<Section> {
    if saved.is_empty() {
        return base.to_vec();
    }
    let hidden: Vec<Section> = saved
        .iter()
        .filter(|p| !p.visible)
        .map(|p| p.section)
        .collect();
    let mut reorderable: Vec<Section> = saved
        .iter()
        .filter(|p| {
            p.visible && p.section.is_user_reorderable() && base.contains(&p.section)
        })
        .map(|p| p.section)
        .collect();
    let mut seen: Vec<Section> = Vec::new();
    reorderable.retain(|section| {
        if seen.contains(section) {
            false
        } else {
            seen.push(*section);
            true
        }
    });
    // قسم قابل للترتيب غير مذكور في المحفوظ يلحق بترتيبه الأساسي.
    for section in base.iter().filter(|s| s.is_user_reorderable()) {
        if !reorderable.contains(section) && !hidden.contains(section) {
            reorderable.push(*section);
        }
    }
    let mut next = reorderable.into_iter();
    let mut out = Vec::with_capacity(base.len());
    for section in base {
        if hidden.contains(section) {
            continue;
        }
        if section.is_user_reorderable() {
            if let Some(replacement) = next.next() {
                out.push(replacement);
            }
        } else {
            out.push(*section);
        }
    }
    out
}

/// توفر بيانات كل قسم لعمل بعينه؛ يبنيه المستدعي مما وصل
/// (meta/TMDB) لأن فشل مصدر لا يُسقط الصفحة كلها (بطاقة 01).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SectionAvailability {
    pub has_episodes: bool,
    pub has_episode_ratings: bool,
    pub has_why_like: bool,
    pub has_channels: bool,
    pub has_production: bool,
    pub has_cast: bool,
    pub has_media: bool,
    pub has_trailers: bool,
    pub has_extra_info: bool,
    pub has_similar: bool,
}

impl SectionAvailability {
    /// ما يمكن اشتقاقه من meta الإضافة وحده؛ بقية الحقول
    /// (قنوات/وسائط/مشابهات…) من إثراء TMDB على المستدعي.
    pub fn from_meta(meta: &MetaDetail) -> SectionAvailability {
        SectionAvailability {
            has_episodes: !meta.videos.is_empty(),
            has_cast: !meta.cast.is_empty(),
            ..SectionAvailability::default()
        }
    }

    pub fn has_data(&self, section: Section) -> bool {
        match section {
            Section::Hero | Section::Actions | Section::Meta => true,
            Section::EpisodeGraph => self.has_episodes && self.has_episode_ratings,
            Section::Episodes => self.has_episodes,
            Section::WhyLike => self.has_why_like,
            Section::ChannelsPlatforms => self.has_channels,
            Section::Production => self.has_production,
            Section::Cast => self.has_cast,
            Section::Media => self.has_media,
            Section::Trailers => self.has_trailers,
            Section::ExtraInfo => self.has_extra_info,
            Section::Similar => self.has_similar,
        }
    }
}

/// سياسة قسم بلا بيانات.
/// TODO(تحقق): إخفاء القسم أم حالة فارغة لكل قسم (بطاقة 01) —
/// السياسة معامل إلزامي حتى تُحسم من الكود قسماً قسماً.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptySectionPolicy {
    Hide,
    ShowEmpty,
}

/// تركيب أقسام الصفحة النهائي: ترتيب أساسي مختار صراحة،
/// ثم تفضيلات المستخدم، ثم سياسة الفارغ. فيلم بلا حلقات
/// لا خط حلقات له ولا قسم حلقات عند سياسة الإخفاء.
pub fn compose_sections(
    base_order: &[Section],
    saved: &[SectionPref],
    availability: &SectionAvailability,
    empty_policy: EmptySectionPolicy,
) -> Vec<Section> {
    apply_section_prefs(base_order, saved)
        .into_iter()
        .filter(|section| {
            empty_policy == EmptySectionPolicy::ShowEmpty
                || availability.has_data(*section)
        })
        .collect()
}

/// أرقام عربية مشرقية كما في أمثلة البطاقة («الموسم ١»،
/// «٢٠ حلقة»، «٢٠١٤–٢٠١٥»).
/// TODO(تحقق): أين يستعمل موج الأرقام العربية وأين الغربية
/// («ح19»، «8.5» في البطاقة نفسها) — تُستعمل هنا فقط حيث
/// أظهرتها أمثلة البطاقة.
pub fn arabic_indic(n: i64) -> String {
    let digits = ['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'];
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for ch in n.unsigned_abs().to_string().chars() {
        out.push(digits[ch as usize - '0' as usize]);
    }
    out
}

/// سطر النوع والمواسم والسنوات الذهبي، مثال البطاقة:
/// «مسلسل · ١ موسم · ٢٠١٤–٢٠١٥». الأجزاء الغائبة تُحذف.
/// TODO(تحقق): صيغ الجمع (موسم/موسمان/مواسم) وسنة الفيلم
/// المفردة واسم النوع للأنمي من strings.
pub fn hero_subtitle(
    type_label: Option<&str>,
    seasons: Option<i64>,
    years: Option<(i64, Option<i64>)>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(label) = type_label {
        parts.push(label.to_owned());
    }
    if let Some(count) = seasons {
        parts.push(format!("{} موسم", arabic_indic(count)));
    }
    if let Some((from, to)) = years {
        parts.push(match to {
            Some(to) if to != from => {
                format!("{}–{}", arabic_indic(from), arabic_indic(to))
            }
            _ => arabic_indic(from),
        });
    }
    parts.join(" · ")
}

/// نص زر التشغيل الذهبي لحلقة تالية، مثال البطاقة:
/// «التالي • S1 E16» (حرفياً بنقطة • وأرقام غربية).
/// `None` للفيلم أو مسلسل بلا حلقة تالية:
/// TODO(تحقق): نص الزر وسلوكه عندها من الكود وstrings.
pub fn play_label_next(next: Option<(i32, i32)>) -> Option<String> {
    next.map(|(season, episode)| format!("التالي • S{season} E{episode}"))
}

/// تجميع حلقات meta حسب الموسم بترتيب المواسم والحلقات.
/// حلقات بلا موسم/رقم تُسقط من التجميع (لا تُخترع أرقامها).
/// TODO(تحقق): محدد المواسم وعروضه (SeasonViewModeStorage)
/// ومعاملة الموسم 0 في العرض.
pub fn group_by_season(videos: &[Video]) -> Vec<(i32, Vec<&Video>)> {
    let mut seasons: Vec<(i32, Vec<&Video>)> = Vec::new();
    let mut ordered: Vec<&Video> = videos
        .iter()
        .filter(|v| v.season.is_some() && v.episode.is_some())
        .collect();
    ordered.sort_by_key(|v| (v.season.unwrap(), v.episode.unwrap()));
    for video in ordered {
        let season = video.season.unwrap();
        match seasons.last_mut() {
            Some((current, list)) if *current == season => list.push(video),
            _ => seasons.push((season, vec![video])),
        }
    }
    seasons
}

/// «الموسم ١» لمحدد المواسم.
pub fn season_label(season: i32) -> String {
    format!("الموسم {}", arabic_indic(season as i64))
}

/// عنوان قسم الحلقات، مثال البطاقة: «الحلقات» و«الموسم ١ · ٢٠ حلقة».
/// TODO(تحقق): صيغة جمع «حلقة» حسب العدد في موج.
pub fn episodes_header(season: i32, count: usize) -> String {
    format!(
        "{} · {} حلقة",
        season_label(season),
        arabic_indic(count as i64)
    )
}

/// شارة حلقة في صف أفضل الحلقات، مثالا البطاقة: «ح19» و«الحلقة 19»
/// (أرقام غربية كما في المثالين).
pub fn episode_badge(episode: i32) -> String {
    format!("ح{episode}")
}

pub fn episode_title_label(episode: i32) -> String {
    format!("الحلقة {episode}")
}

/// تقييم حلقة لخط الحلقات وصف الأفضل؛ مصدره OMDb ثم TMDB
/// عند غيابه (بطاقة 01، وحدة «تقييمات الحلقات»).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpisodeRating {
    pub season: i32,
    pub episode: i32,
    pub rating: f32,
}

/// أقوى حلقة في الموسم: النقطة الذهبية الكبيرة في خط الحلقات.
/// التعادل يُحسم بالأسبق رقماً حتى لا تتقلب النقطة بين تحديثين.
/// TODO(تحقق): حسم موج للتعادل وحدّ التقييم الأدنى للعرض.
pub fn strongest_episode(ratings: &[EpisodeRating]) -> Option<EpisodeRating> {
    ratings.iter().copied().reduce(|best, candidate| {
        if candidate.rating > best.rating
            || (candidate.rating == best.rating && candidate.episode < best.episode)
        {
            candidate
        } else {
            best
        }
    })
}

/// صف أفضل الحلقات: الأعلى تقييماً أولاً، بعدد يمرّره المستدعي.
/// TODO(تحقق): عدد بطاقات الصف في موج.
pub fn top_episodes(ratings: &[EpisodeRating], count: usize) -> Vec<EpisodeRating> {
    let mut sorted = ratings.to_vec();
    sorted.sort_by(|a, b| {
        b.rating
            .partial_cmp(&a.rating)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.episode.cmp(&b.episode))
    });
    sorted.truncate(count);
    sorted
}

/// عدّادات شرائح «الوسائط»، أمثلة البطاقة: «الإعلانات ٢»،
/// «المقاطع ٣»، «الملصقات ١٢»، «الخلفيات ٢٨».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MediaCounts {
    pub trailers: usize,
    pub clips: usize,
    pub posters: usize,
    pub backdrops: usize,
}

impl MediaCounts {
    /// شرائح بعدّاداتها؛ الصفرية تُحذف.
    /// TODO(تحقق): هل تظهر شريحة صفرية في موج أم تُخفى.
    pub fn chips(&self) -> Vec<String> {
        [
            (strings::MEDIA_TRAILERS, self.trailers),
            (strings::MEDIA_CLIPS, self.clips),
            (strings::MEDIA_POSTERS, self.posters),
            (strings::MEDIA_BACKDROPS, self.backdrops),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(label, count)| format!("{label} {}", arabic_indic(count as i64)))
        .collect()
    }
}

/// روابط قسم «الوسائط» بالترتيب من البطاقة.
pub const MEDIA_LINKS: [&str; 5] = [
    strings::MEDIA_RATINGS_MAP,
    strings::MEDIA_CHARACTERS_GUIDE,
    strings::MEDIA_QUOTE_SEARCH,
    strings::MEDIA_COMPARE,
    strings::MEDIA_MUSIC,
];

/// حقول «عرض التفاصيل»؛ الغائب لا يظهر صفاً له.
/// TODO(تحقق): ترتيب الصفوف الفعلي وقيم «الحالة» المعربة
/// (مثال البطاقة «مكتمل») من الكود.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraInfo {
    pub status: Option<String>,
    pub release_info: Option<String>,
    pub runtime: Option<String>,
    pub age_rating: Option<String>,
    pub country: Option<String>,
    pub language: Option<String>,
}

impl ExtraInfo {
    pub fn rows(&self) -> Vec<(&'static str, &str)> {
        [
            (strings::EXTRA_STATUS, &self.status),
            (strings::EXTRA_RELEASE_INFO, &self.release_info),
            (strings::EXTRA_RUNTIME, &self.runtime),
            (strings::EXTRA_AGE_RATING, &self.age_rating),
            (strings::EXTRA_COUNTRY, &self.country),
            (strings::EXTRA_LANGUAGE, &self.language),
        ]
        .into_iter()
        .filter_map(|(label, value)| value.as_deref().map(|v| (label, v)))
        .collect()
    }
}

/// «نمط الخلفية» في إعدادات الصفحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropStyle {
    Normal,
    Cinematic,
    DominantColor,
}

impl BackdropStyle {
    pub fn label(&self) -> &'static str {
        match self {
            BackdropStyle::Normal => strings::BACKDROP_NORMAL,
            BackdropStyle::Cinematic => strings::BACKDROP_CINEMATIC,
            BackdropStyle::DominantColor => strings::BACKDROP_DOMINANT,
        }
    }
}

/// مفاتيح إعدادات صفحة العمل من البطاقة.
/// TODO(تحقق): أسماء حقول LuxoFeatures وافتراضيات كل مفتاح —
/// لذلك لا `Default`؛ القيم تأتي من التخزين/الإعدادات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailsSettings {
    pub backdrop_style: BackdropStyle,
    pub poster_transition: bool,
    pub icon_action_row: bool,
    pub hero_trailer: bool,
    pub hero_trailer_sound: bool,
    pub dim_unwatched_episodes: bool,
    pub random_episode: bool,
    pub tab_layout: bool,
    pub open_without_waiting: bool,
}

/// تعتيم صورة حلقة غير مشاهدة حسب الإعداد (بطاقة 01).
pub fn episode_dimmed(watched: bool, settings: &DetailsSettings) -> bool {
    settings.dim_unwatched_episodes && !watched
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_addons::MetaPreview;

    fn video(season: i32, episode: i32) -> Video {
        Video {
            id: format!("tt1:{season}:{episode}"),
            title: String::new(),
            season: Some(season),
            episode: Some(episode),
            released: None,
            overview: None,
            thumbnail: None,
            available: true,
        }
    }

    fn availability_full() -> SectionAvailability {
        SectionAvailability {
            has_episodes: true,
            has_episode_ratings: true,
            has_why_like: true,
            has_channels: true,
            has_production: true,
            has_cast: true,
            has_media: true,
            has_trailers: true,
            has_extra_info: true,
            has_similar: true,
        }
    }

    #[test]
    fn html_order_matches_card_sequence() {
        let composed = compose_sections(
            &HTML_ORDER,
            &[],
            &availability_full(),
            EmptySectionPolicy::Hide,
        );
        assert_eq!(composed, HTML_ORDER.to_vec());
        assert_eq!(Section::Episodes.title(), Some("الحلقات"));
        assert_eq!(Section::WhyLike.title(), Some("لماذا قد يعجب"));
    }

    #[test]
    fn film_without_episodes_hides_episode_sections() {
        let mut availability = availability_full();
        availability.has_episodes = false;
        availability.has_episode_ratings = false;
        let composed = compose_sections(
            &HTML_ORDER,
            &[],
            &availability,
            EmptySectionPolicy::Hide,
        );
        assert!(!composed.contains(&Section::Episodes));
        assert!(!composed.contains(&Section::EpisodeGraph));
        let shown_empty = compose_sections(
            &HTML_ORDER,
            &[],
            &availability,
            EmptySectionPolicy::ShowEmpty,
        );
        assert!(shown_empty.contains(&Section::Episodes));
    }

    #[test]
    fn user_prefs_reorder_and_hide_only_reorderable() {
        let saved = [
            SectionPref {
                section: Section::Cast,
                visible: true,
            },
            SectionPref {
                section: Section::Episodes,
                visible: true,
            },
            SectionPref {
                section: Section::Media,
                visible: false,
            },
        ];
        let composed = compose_sections(
            &HTML_ORDER,
            &saved,
            &availability_full(),
            EmptySectionPolicy::Hide,
        );
        assert!(!composed.contains(&Section::Media));
        // أول موضع قابل للترتيب صار للطاقم، والمسرح ثابت أولاً.
        assert_eq!(composed[0], Section::Hero);
        assert_eq!(composed[2], Section::Cast);
        assert_eq!(composed[3], Section::Episodes);
        // غير القابل للترتيب (الإنتاج) بقي بموضعه النسبي.
        assert!(composed.contains(&Section::Production));
    }

    #[test]
    fn availability_from_meta() {
        let meta = MetaDetail {
            preview: MetaPreview {
                id: "tt1".to_owned(),
                type_: "series".to_owned(),
                name: "عمل".to_owned(),
                poster: None,
                poster_shape: None,
                background: None,
                logo: None,
                description: None,
                release_info: None,
                year: None,
                imdb_rating: None,
                genres: Vec::new(),
                runtime: None,
                released: None,
            },
            videos: vec![video(1, 1)],
            cast: vec!["ممثل".to_owned()],
            director: Vec::new(),
            writer: Vec::new(),
        };
        let availability = SectionAvailability::from_meta(&meta);
        assert!(availability.has_episodes && availability.has_cast);
        assert!(!availability.has_similar);
    }

    #[test]
    fn hero_subtitle_and_play_label_match_card_examples() {
        assert_eq!(
            hero_subtitle(Some("مسلسل"), Some(1), Some((2014, Some(2015)))),
            "مسلسل · ١ موسم · ٢٠١٤–٢٠١٥"
        );
        assert_eq!(hero_subtitle(None, None, Some((2024, None))), "٢٠٢٤");
        assert_eq!(
            play_label_next(Some((1, 16))).as_deref(),
            Some("التالي • S1 E16")
        );
        assert_eq!(play_label_next(None), None);
    }

    #[test]
    fn seasons_grouped_sorted_and_labeled() {
        let videos = vec![video(2, 1), video(1, 2), video(1, 1)];
        let grouped = group_by_season(&videos);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].0, 1);
        assert_eq!(grouped[0].1[0].episode, Some(1));
        assert_eq!(season_label(1), "الموسم ١");
        assert_eq!(episodes_header(1, 20), "الموسم ١ · ٢٠ حلقة");
        assert_eq!(episode_badge(19), "ح19");
        assert_eq!(episode_title_label(19), "الحلقة 19");
    }

    #[test]
    fn strongest_and_top_episodes() {
        let ratings = [
            EpisodeRating { season: 1, episode: 3, rating: 8.5 },
            EpisodeRating { season: 1, episode: 19, rating: 9.4 },
            EpisodeRating { season: 1, episode: 7, rating: 9.4 },
        ];
        assert_eq!(strongest_episode(&ratings).map(|r| r.episode), Some(7));
        let top = top_episodes(&ratings, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].rating, 9.4);
        assert_eq!(strongest_episode(&[]), None);
    }

    #[test]
    fn media_chips_and_extra_rows_skip_absent() {
        let counts = MediaCounts {
            trailers: 2,
            clips: 3,
            posters: 12,
            backdrops: 28,
        };
        assert_eq!(
            counts.chips(),
            vec!["الإعلانات ٢", "المقاطع ٣", "الملصقات ١٢", "الخلفيات ٢٨"]
        );
        assert_eq!(MediaCounts::default().chips().len(), 0);
        let info = ExtraInfo {
            status: Some("مكتمل".to_owned()),
            age_rating: Some("TV-14".to_owned()),
            ..ExtraInfo::default()
        };
        assert_eq!(
            info.rows(),
            vec![("الحالة", "مكتمل"), ("التصنيف العمري", "TV-14")]
        );
    }

    #[test]
    fn settings_labels_and_dimming() {
        assert_eq!(BackdropStyle::DominantColor.label(), "اللون السائد");
        let settings = DetailsSettings {
            backdrop_style: BackdropStyle::Cinematic,
            poster_transition: false,
            icon_action_row: false,
            hero_trailer: false,
            hero_trailer_sound: false,
            dim_unwatched_episodes: true,
            random_episode: false,
            tab_layout: false,
            open_without_waiting: true,
        };
        assert!(episode_dimmed(false, &settings));
        assert!(!episode_dimmed(true, &settings));
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(
            strings::EPISODE_GRAPH_HINT,
            "كل نقطة حلقة، وارتفاعها تقييمها. النقطة الذهبية أقوى حلقة في الموسم."
        );
        assert_eq!(strings::COMPANION_BUTTON, "✨ رفيق موج");
        assert_eq!(
            strings::DIM_UNWATCHED_EPISODES_DESC,
            "تعتيم صور الحلقات حتى تشاهدها لتجنب حرق الأحداث."
        );
        assert_eq!(MEDIA_LINKS[2], "أين قيلت هذه العبارة؟");
    }
}
