//! المكتبة «الخزانة» وقوائم المستخدم و«جدول المدّ»
//! (بطاقتا parity 05 و08، مرحلة 3، موج عند 28fa0ca).
//! النصوص العربية حرفياً من البطاقتين. لا مزامنة ولا جلب هنا:
//! الطبقة الأعلى تجلب مكتبة الحساب والمواعيد، وهذا الكريت
//! يرفّف ويصفّي ويحسب أرقام الأسبوع ويبني التقويم.
//!
//! بنود [تحقق] لم تُخترع: حساب أرقام الأسبوع وحدوده وترتيب
//! الرفوف وخيارات الفرز ومصدر مواعيد التقويم معلّمة TODO،
//! وما يحتاج قيمة منها يأخذه معاملاً صريحاً.

use core_addons::MetaPreview;

/// نصوص المكتبة حرفياً من بطاقتي 05 و08.
pub mod strings {
    pub const LIBRARY: &str = "المكتبة";
    pub const THIS_WEEK: &str = "هذا الأسبوع";
    pub const COMPLETED_THIS_WEEK: &str = "اكتمل هذا الأسبوع";
    pub const IN_PROGRESS: &str = "قيد المتابعة";
    pub const IN_LIBRARY: &str = "في المكتبة";
    pub const SOURCE_SAVED: &str = "محفوظ";
    pub const SOURCE_CLOUD: &str = "سحابي";
    pub const SOURCE_SERVERS: &str = "الخوادم";
    pub const ALL_TYPES: &str = "كل الأنواع";
    pub const RECENTLY_ADDED: &str = "الأحدث إضافةً";
    pub const CHOOSE_LIST: &str = "اختر القائمة";
    pub const SHOW_ALL: &str = "عرض الكل ›";
    pub const REMOVE_FROM_LIBRARY: &str = "إزالة من المكتبة؟";
    pub const REMOVE: &str = "إزالة";
    pub const TIDE_SCHEDULE: &str = "جدول المدّ";
    pub const LAST_WEEK: &str = "الأسبوع الماضي";
    pub const NEXT_WEEK: &str = "الأسبوع القادم";
    pub const SHOW_MONTH: &str = "عرض الشهر";
    pub const EMPTY_TITLE: &str = "مكتبتك فارغة";
    pub const EMPTY_MESSAGE: &str =
        "ستظهر العناوين المحفوظة هنا بعد الضغط على «حفظ» في شاشة التفاصيل.";
    pub const MY_LISTS: &str = "قوائمي";
    pub const NEW_LIST: &str = "+ قائمة جديدة";
    pub const NO_LISTS: &str =
        "لا توجد قوائم بعد. تُنشأ القوائم من صفحة أي عمل أو من «قوائمي».";
    pub const ADD_TO_LIST: &str = "إضافة لقائمة";
    // TODO(تحقق): نصوص فارغ/خطأ لكل مصدر وتصفية، وتلميحات
    // أزرار إدارة القوائم/تبديل العرض/التقويم حرفياً.
}

/// أرقام عربية مشرقية كما في أمثلة البطاقة («مسلسلات · ٨»،
/// أرقام بطاقة الأسبوع). TODO(تحقق): مواضعها الدقيقة في موج.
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

/// مصدر المكتبة في المبدّل (بطاقة 05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySource {
    Saved,
    Cloud,
    Servers,
}

impl LibrarySource {
    pub fn label(&self) -> &'static str {
        match self {
            LibrarySource::Saved => strings::SOURCE_SAVED,
            LibrarySource::Cloud => strings::SOURCE_CLOUD,
            LibrarySource::Servers => strings::SOURCE_SERVERS,
        }
    }
}

/// المصادر الظاهرة في المبدّل: «الخوادم» تظهر فقط إذا وُجدت
/// خوادم (بطاقة 05). TODO(تحقق): حدّ نطاق «سحابي» ومتى يظهر.
pub fn visible_sources(has_servers: bool) -> Vec<LibrarySource> {
    let mut sources = vec![LibrarySource::Saved, LibrarySource::Cloud];
    if has_servers {
        sources.push(LibrarySource::Servers);
    }
    sources
}

/// عنوان المكتبة حسب مصدرها؛ أمثلة البطاقة: «المكتبة»،
/// «مكتبة Trakt»، «قائمة مشاهدة Simkl…» (الربط مرحلة 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTitle {
    Library,
    Trakt,
    SimklWatchlist,
}

impl LibraryTitle {
    pub fn label(&self) -> &'static str {
        match self {
            LibraryTitle::Library => strings::LIBRARY,
            LibraryTitle::Trakt => "مكتبة Trakt",
            LibraryTitle::SimklWatchlist => "قائمة مشاهدة Simkl…",
        }
    }
}

/// عنصر مكتبة: بيانات العمل ووقت إضافته وقوائمه وحالته.
/// TODO(تحقق): نموذج مكتبة الحساب وحقوله وترتيبه المحفوظ؛
/// «مصدر محفوظ: مكتبة الحساب كما هي بترتيبها» (بطاقة 05).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryItem {
    pub meta: MetaPreview,
    pub added_at_ms: i64,
    pub list_ids: Vec<String>,
    pub source: LibrarySource,
    /// وقت إكماله إن اكتمل، لحساب «اكتمل هذا الأسبوع».
    pub completed_at_ms: Option<i64>,
    /// «قيد المتابعة» كما تحدده طبقة watched/watching.
    /// TODO(تحقق): تعريف «قيد المتابعة» الدقيق (بطاقة 07).
    pub in_progress: bool,
}

/// أرقام بطاقة الأسبوع «الخزانة» الأربعة (بطاقة 05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekStats {
    pub watched_seconds: i64,
    pub completed: usize,
    pub in_progress: usize,
    pub total: usize,
}

/// حساب أرقام الأسبوع لحدّين يمرّرهما المستدعي، وساعات
/// مشاهدة الأسبوع من طبقة التقدم.
/// TODO(تحقق): حدود «الأسبوع» وحساب كل رقم في موج (هل الساعات
/// من التقدم أم السجل، واكتمال الأسبوع بوقت التعليم أم الإنهاء).
pub fn week_stats(
    items: &[LibraryItem],
    week_start_ms: i64,
    week_end_ms: i64,
    watched_seconds_this_week: i64,
) -> WeekStats {
    WeekStats {
        watched_seconds: watched_seconds_this_week,
        completed: items
            .iter()
            .filter(|item| {
                item.completed_at_ms
                    .map(|at| at >= week_start_ms && at < week_end_ms)
                    .unwrap_or(false)
            })
            .count(),
        in_progress: items.iter().filter(|item| item.in_progress).count(),
        total: items.len(),
    }
}

impl WeekStats {
    /// سطور البطاقة الأربعة، أمثلة البطاقة: «هذا الأسبوع /
    /// ٦ ساعة»، «اكتمل هذا الأسبوع / ٢ أعمال»، «قيد المتابعة /
    /// ٣»، «في المكتبة / ١٢».
    /// TODO(تحقق): صيغ الجمع والتقريب (ساعة/ساعات، عمل/أعمال)
    /// وأين تظهر الأرقام العربية في موج.
    pub fn lines(&self) -> [(&'static str, String); 4] {
        [
            (
                strings::THIS_WEEK,
                format!("{} ساعة", arabic_indic(self.watched_seconds / 3600)),
            ),
            (
                strings::COMPLETED_THIS_WEEK,
                format!("{} أعمال", arabic_indic(self.completed as i64)),
            ),
            (strings::IN_PROGRESS, arabic_indic(self.in_progress as i64)),
            (strings::IN_LIBRARY, arabic_indic(self.total as i64)),
        ]
    }
}

/// تسمية نوع المحتوى كما في البطاقات («أفلام/مسلسلات»).
/// TODO(تحقق): قاموس التعريب الكامل (أنمي وغيره).
pub fn type_label(type_: &str) -> Option<&'static str> {
    match type_ {
        "movie" => Some("أفلام"),
        "series" => Some("مسلسلات"),
        _ => None,
    }
}

/// مرشحات المكتبة: «كل الأنواع» و«اختر القائمة» والفرز.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryFilters {
    /// `None` يعني «كل الأنواع».
    pub type_: Option<String>,
    /// قائمة مختارة من «اختر القائمة»؛ `None` يعني الكل.
    pub list_id: Option<String>,
    pub sort: LibrarySort,
}

/// فرز المكتبة. TODO(تحقق): خيارات الفرز الأخرى في موج؛
/// المذكور في البطاقة «الأحدث إضافةً» وترتيب الحساب كما هو.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LibrarySort {
    /// ترتيب مكتبة الحساب كما وصل.
    #[default]
    AsSaved,
    /// «الأحدث إضافةً».
    RecentlyAdded,
}

impl LibrarySort {
    pub fn label(&self) -> Option<&'static str> {
        match self {
            LibrarySort::AsSaved => None,
            LibrarySort::RecentlyAdded => Some(strings::RECENTLY_ADDED),
        }
    }
}

/// تطبيق المرشحات والفرز على عناصر مصدر واحد.
pub fn apply_filters<'a>(
    items: &'a [LibraryItem],
    source: LibrarySource,
    filters: &LibraryFilters,
) -> Vec<&'a LibraryItem> {
    let mut out: Vec<&LibraryItem> = items
        .iter()
        .filter(|item| item.source == source)
        .filter(|item| {
            filters
                .type_
                .as_ref()
                .map(|type_| &item.meta.type_ == type_)
                .unwrap_or(true)
        })
        .filter(|item| {
            filters
                .list_id
                .as_ref()
                .map(|list_id| item.list_ids.contains(list_id))
                .unwrap_or(true)
        })
        .collect();
    if filters.sort == LibrarySort::RecentlyAdded {
        out.sort_by(|a, b| b.added_at_ms.cmp(&a.added_at_ms));
    }
    out
}

/// رف حسب النوع مع عدده: «مسلسلات · ٨» و«عرض الكل ›» (بطاقة 05).
#[derive(Debug, Clone, PartialEq)]
pub struct Shelf<'a> {
    pub type_: String,
    pub items: Vec<&'a LibraryItem>,
}

impl Shelf<'_> {
    pub fn header(&self) -> String {
        let label = type_label(&self.type_).unwrap_or(&self.type_);
        format!("{label} · {}", arabic_indic(self.items.len() as i64))
    }
}

/// عرض الرفوف: تجميع حسب النوع مع حفظ ترتيب أول ظهور للنوع
/// وترتيب العناصر داخل الرف كما وصلت بعد المرشحات.
/// TODO(تحقق): ترتيب الرفوف الفعلي في موج (مسلسلات قبل أفلام؟).
pub fn shelves<'a>(items: &[&'a LibraryItem]) -> Vec<Shelf<'a>> {
    let mut out: Vec<Shelf<'a>> = Vec::new();
    for item in items {
        match out.iter_mut().find(|shelf| shelf.type_ == item.meta.type_) {
            Some(shelf) => shelf.items.push(item),
            None => out.push(Shelf {
                type_: item.meta.type_.clone(),
                items: vec![item],
            }),
        }
    }
    out
}

/// عرض الشبكة: العناصر نفسها مسطّحة بترتيب المرشحات.
/// TODO(تحقق): هل يحفظ اختيار العرض (LibraryDisplaySettingsStorage)
/// وعدد أعمدة الشبكة حسب العرض.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryView {
    Shelves,
    Grid,
}

/// إزالة عنصر من المكتبة بعد تأكيد «إزالة من المكتبة؟».
/// TODO(تحقق): تراجع (undo) بعد الإزالة ومزامنة الحذف.
pub fn remove_item(
    items: &mut Vec<LibraryItem>,
    type_: &str,
    id: &str,
    source: LibrarySource,
) -> bool {
    let before = items.len();
    items.retain(|item| {
        !(item.meta.type_ == type_ && item.meta.id == id && item.source == source)
    });
    items.len() != before
}

/// قائمة مستخدم من «قوائمي» (بطاقة 08).
/// TODO(تحقق): نموذج القائمة ومزامنتها وحدّ العدد والخصوصية،
/// وعلاقة المفضلة بها (هل هي قائمة خاصة؟).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserList {
    pub id: String,
    pub name: String,
    /// مفاتيح الأعمال (type, id) بترتيب إضافتها.
    pub item_keys: Vec<(String, String)>,
}

impl UserList {
    pub fn new(id: &str, name: &str) -> UserList {
        UserList {
            id: id.to_owned(),
            name: name.to_owned(),
            item_keys: Vec::new(),
        }
    }

    /// إضافة عمل؛ المكرر لا يتكرر.
    /// TODO(تحقق): سلوك الإضافة المكررة في موج (رسالة/تجاهل).
    pub fn add(&mut self, type_: &str, id: &str) -> bool {
        let key = (type_.to_owned(), id.to_owned());
        if self.item_keys.contains(&key) {
            return false;
        }
        self.item_keys.push(key);
        true
    }

    pub fn remove(&mut self, type_: &str, id: &str) -> bool {
        let before = self.item_keys.len();
        self.item_keys
            .retain(|(t, i)| !(t == type_ && i == id));
        self.item_keys.len() != before
    }

    pub fn contains(&self, type_: &str, id: &str) -> bool {
        self.item_keys
            .iter()
            .any(|(t, i)| t == type_ && i == id)
    }

    /// غلاف القائمة: بوستر أول عمل فيها إن وُجد في المكتبة.
    /// TODO(تحقق): صورة غلاف القائمة في موج (أول بوستر؟).
    pub fn cover_poster<'a>(&self, items: &'a [LibraryItem]) -> Option<&'a str> {
        let (type_, id) = self.item_keys.first()?;
        items
            .iter()
            .find(|item| &item.meta.type_ == type_ && &item.meta.id == id)
            .and_then(|item| item.meta.poster.as_deref())
    }
}

/// تاريخ مدني بسيط لتقويم «جدول المدّ» بلا تبعيات.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// أسماء الأيام «الأحد»…«السبت» (بطاقة 05)؛ الفهرس 0 = الأحد.
pub const WEEKDAY_NAMES: [&str; 7] = [
    "الأحد",
    "الاثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
    "السبت",
];

impl Date {
    /// أيام منذ 1970-01-01 (خوارزمية أيام مدنية قياسية).
    pub fn to_days(&self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = ((self.month + 9) % 12) as i64;
        let doy = (153 * mp + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Date {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Date {
            year: (y + if month <= 2 { 1 } else { 0 }) as i32,
            month,
            day,
        }
    }

    pub fn add_days(&self, days: i64) -> Date {
        Date::from_days(self.to_days() + days)
    }

    /// 0 = الأحد … 6 = السبت (1970-01-01 كان خميساً).
    pub fn weekday(&self) -> usize {
        (self.to_days() + 4).rem_euclid(7) as usize
    }

    pub fn weekday_name(&self) -> &'static str {
        WEEKDAY_NAMES[self.weekday()]
    }
}

/// موعد إصدار محفوظ في «جدول المدّ»: حلقة أو فيلم يُعرض في يوم.
/// مثال البطاقة: «المعالج S1 E17».
/// TODO(تحقق): مصدر المواعيد وتخزينها (LibraryReleaseScheduleStorage)
/// وحدّ الأيام المعروضة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseEntry {
    pub date: Date,
    pub title: String,
    pub season: Option<i32>,
    pub episode: Option<i32>,
}

impl ReleaseEntry {
    pub fn label(&self) -> String {
        match (self.season, self.episode) {
            (Some(season), Some(episode)) => {
                format!("{} S{season} E{episode}", self.title)
            }
            _ => self.title.clone(),
        }
    }
}

/// يوم في جدول المدّ: اسمه ورقمه ومواعيده، واليوم الحالي
/// بإطار ذهبي (بطاقة 05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TideDay {
    pub date: Date,
    pub is_today: bool,
    pub entries: Vec<ReleaseEntry>,
}

impl TideDay {
    /// رقم اليوم بأرقام عربية كما في البطاقة.
    pub fn day_label(&self) -> String {
        arabic_indic(self.date.day as i64)
    }
}

/// أسبوع كامل يبدأ من `week_start` كما يمرّره المستدعي.
/// TODO(تحقق): أول يوم في أسبوع موج (الأحد؟) — لذلك البداية
/// معامل لا افتراض. التنقّل: «الأسبوع الماضي»/«هذا الأسبوع»/
/// «الأسبوع القادم» بإزاحة ±7 أيام من البداية نفسها.
pub fn tide_week(
    week_start: Date,
    today: Date,
    entries: &[ReleaseEntry],
) -> [TideDay; 7] {
    std::array::from_fn(|offset| {
        let date = week_start.add_days(offset as i64);
        TideDay {
            date,
            is_today: date == today,
            entries: entries
                .iter()
                .filter(|entry| entry.date == date)
                .cloned()
                .collect(),
        }
    })
}

/// شبكة شهرية من «عرض الشهر»: أسابيع كاملة تغطي الشهر،
/// تبدأ من يوم أسبوع `first_weekday` (0 = الأحد) في أسبوع
/// أول الشهر أو قبله.
pub fn tide_month(
    year: i32,
    month: u32,
    first_weekday: usize,
    today: Date,
    entries: &[ReleaseEntry],
) -> Vec<[TideDay; 7]> {
    let first = Date {
        year,
        month,
        day: 1,
    };
    let back = (first.weekday() + 7 - first_weekday % 7) % 7;
    let start = first.add_days(-(back as i64));
    let next_month = if month == 12 {
        Date {
            year: year + 1,
            month: 1,
            day: 1,
        }
    } else {
        Date {
            year,
            month: month + 1,
            day: 1,
        }
    };
    let mut weeks = Vec::new();
    let mut cursor = start;
    while cursor < next_month {
        weeks.push(tide_week(cursor, today, entries));
        cursor = cursor.add_days(7);
    }
    weeks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(type_: &str, id: &str, added_at_ms: i64) -> LibraryItem {
        LibraryItem {
            meta: MetaPreview {
                id: id.to_owned(),
                type_: type_.to_owned(),
                name: id.to_owned(),
                poster: Some(format!("poster-{id}")),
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
            added_at_ms,
            list_ids: Vec::new(),
            source: LibrarySource::Saved,
            completed_at_ms: None,
            in_progress: false,
        }
    }

    #[test]
    fn sources_and_titles() {
        assert_eq!(visible_sources(false).len(), 2);
        assert_eq!(visible_sources(true)[2].label(), "الخوادم");
        assert_eq!(LibraryTitle::Trakt.label(), "مكتبة Trakt");
        assert_eq!(LibraryTitle::SimklWatchlist.label(), "قائمة مشاهدة Simkl…");
    }

    #[test]
    fn week_stats_lines_match_card_examples() {
        let mut items = vec![item("series", "a", 0), item("movie", "b", 0)];
        items[0].completed_at_ms = Some(500);
        items[0].in_progress = true;
        items[1].completed_at_ms = Some(1_500);
        let stats = week_stats(&items, 0, 1_000, 6 * 3600);
        assert_eq!(stats.completed, 1);
        assert_eq!(stats.in_progress, 1);
        assert_eq!(stats.total, 2);
        let lines = stats.lines();
        assert_eq!(lines[0], ("هذا الأسبوع", "٦ ساعة".to_owned()));
        assert_eq!(lines[3], ("في المكتبة", "٢".to_owned()));
    }

    #[test]
    fn filters_sort_and_shelves() {
        let mut items = vec![
            item("series", "s1", 10),
            item("movie", "m1", 30),
            item("series", "s2", 20),
        ];
        items[0].list_ids = vec!["fav".to_owned()];
        let recent = LibraryFilters {
            sort: LibrarySort::RecentlyAdded,
            ..LibraryFilters::default()
        };
        let filtered = apply_filters(&items, LibrarySource::Saved, &recent);
        assert_eq!(filtered[0].meta.id, "m1");
        let series_only = LibraryFilters {
            type_: Some("series".to_owned()),
            ..LibraryFilters::default()
        };
        let filtered = apply_filters(&items, LibrarySource::Saved, &series_only);
        assert_eq!(filtered.len(), 2);
        let by_list = LibraryFilters {
            list_id: Some("fav".to_owned()),
            ..LibraryFilters::default()
        };
        assert_eq!(
            apply_filters(&items, LibrarySource::Saved, &by_list).len(),
            1
        );
        let all = apply_filters(&items, LibrarySource::Saved, &LibraryFilters::default());
        let shelves = shelves(&all);
        assert_eq!(shelves.len(), 2);
        assert_eq!(shelves[0].header(), "مسلسلات · ٢");
        assert_eq!(shelves[1].header(), "أفلام · ١");
    }

    #[test]
    fn remove_item_only_matching_source() {
        let mut items = vec![item("movie", "m1", 0)];
        assert!(!remove_item(&mut items, "movie", "m1", LibrarySource::Cloud));
        assert!(remove_item(&mut items, "movie", "m1", LibrarySource::Saved));
        assert!(items.is_empty());
    }

    #[test]
    fn user_list_add_dedupe_cover() {
        let items = vec![item("movie", "m1", 0)];
        let mut list = UserList::new("l1", "المفضلة");
        assert!(list.add("movie", "m1"));
        assert!(!list.add("movie", "m1"));
        assert!(list.contains("movie", "m1"));
        assert_eq!(list.cover_poster(&items), Some("poster-m1"));
        assert!(list.remove("movie", "m1"));
        assert_eq!(list.cover_poster(&items), None);
    }

    #[test]
    fn date_math_weekday_and_roundtrip() {
        // 2026-12-18 يوم جمعة.
        let date = Date {
            year: 2026,
            month: 12,
            day: 18,
        };
        assert_eq!(date.weekday_name(), "الجمعة");
        assert_eq!(Date::from_days(date.to_days()), date);
        assert_eq!(date.add_days(14).day, 1);
        assert_eq!(date.add_days(14).month, 1);
        let leap = Date {
            year: 2024,
            month: 2,
            day: 29,
        };
        assert_eq!(Date::from_days(leap.to_days()), leap);
        assert_eq!(leap.add_days(1).month, 3);
    }

    #[test]
    fn tide_week_and_month() {
        let sunday = Date {
            year: 2026,
            month: 12,
            day: 13,
        };
        assert_eq!(sunday.weekday_name(), "الأحد");
        let entries = vec![ReleaseEntry {
            date: Date {
                year: 2026,
                month: 12,
                day: 18,
            },
            title: "المعالج".to_owned(),
            season: Some(1),
            episode: Some(17),
        }];
        let week = tide_week(
            sunday,
            Date {
                year: 2026,
                month: 12,
                day: 18,
            },
            &entries,
        );
        assert_eq!(week[0].date.weekday_name(), "الأحد");
        assert!(week[5].is_today);
        assert_eq!(week[5].entries[0].label(), "المعالج S1 E17");
        assert_eq!(week[5].day_label(), "١٨");
        let month = tide_month(2026, 12, 0, sunday, &entries);
        assert!((4..=6).contains(&month.len()));
        assert!(month.iter().flatten().any(|day| day.date.day == 31
            && day.date.month == 12));
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::EMPTY_TITLE, "مكتبتك فارغة");
        assert_eq!(
            strings::EMPTY_MESSAGE,
            "ستظهر العناوين المحفوظة هنا بعد الضغط على «حفظ» في شاشة التفاصيل."
        );
        assert_eq!(strings::TIDE_SCHEDULE, "جدول المدّ");
        assert_eq!(
            strings::NO_LISTS,
            "لا توجد قوائم بعد. تُنشأ القوائم من صفحة أي عمل أو من «قوائمي»."
        );
        assert_eq!(strings::REMOVE_FROM_LIBRARY, "إزالة من المكتبة؟");
    }
}
