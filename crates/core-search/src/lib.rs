//! البحث «المنارة» ونتائجه لكل كتالوج واستكشافه
//! (بطاقتا parity 09 و10، مرحلة 3، موج عند 28fa0ca).
//! النصوص العربية حرفياً من البطاقتين. لا جلب هنا: الطبقة
//! الأعلى تطلب من كل كتالوج بحث، وهذا الكريت يبني صفوف
//! النتائج ويجمعها تباعاً ويدير سجل البحث واختيار الاستكشاف.
//!
//! بنود [تحقق] لم تُخترع: debounce والحد الأدنى للأحرف وقواعد
//! سجل البحث وترتيب الصفوف وحدّ كل صف معلّمة TODO، وما يحتاج
//! قيمة منها يأخذه معاملاً. التطبيع العربي للبحث ورد في خطة
//! «أشياء سهلة النسيان» وموضعه في موج [تحقق]، فلم يُنفَّذ هنا
//! حتى لا يصير تحسيناً ممنوعاً بلا موافقة.

use core_addons::{AddonList, CatalogDef, MetaPreview};

/// نصوص البحث حرفياً من بطاقتي 09 و10.
pub mod strings {
    pub const BEACON: &str = "المنارة";
    pub const BEACON_QUESTION: &str = "عمّ يكون البحث الليلة؟";
    pub const SEARCH_HINT: &str = "ابحث عن أفلام ومسلسلات...";
    pub const SEARCH_TITLE: &str = "بحث";
    pub const DESCRIBE_SEARCH: &str = "🔮 البحث بالوصف";
    pub const VOICE_SEARCH: &str = "🎙️ البحث بالصوت";
    pub const IMAGE_SEARCH: &str = "🖼️ البحث بصورة";
    pub const RECENT_SEARCHES: &str = "عمليات البحث الأخيرة";
    pub const RECENT_SEARCHES_DESC: &str =
        "حفظ عمليات البحث الأخيرة وعرضها عند فتح شريط البحث.";
    pub const DISCOVER: &str = "استكشاف";
    pub const ALL_GENRES: &str = "جميع التصنيفات";
    pub const SHOW_ALL: &str = "عرض الكل ›";
    pub const DESCRIBE_HINT: &str = "يُكتب ما يُتذكَّر من القصة أو المشهد، ويُعثر على العمل";
    pub const DESCRIBE_VOICE: &str = "🎙️ بالصوت";
    pub const DESCRIBE_BUTTON: &str = "بحث";
    pub const DESCRIBE_CLOSEST: &str = "أقرب النتائج";
    pub const DESCRIBE_NO_MATCH: &str = "لم يُعثر على أعمال مطابقة، يمكن تجربة وصف آخر";
    // TODO(تحقق): نص «بلا نتائج لأي كتالوج» وحالات الخطأ
    // والاستعلام القصير حرفياً من strings.
}

/// قالب نسبة التطابق في البحث بالوصف، مثال البطاقة: «96% تطابق»
/// (أرقام غربية كما في المثال).
pub fn match_percent_label(percent: u32) -> String {
    format!("{percent}% تطابق")
}

/// حالة البحث: «المنارة» قبل الكتابة، و«بحث» بعدها (بطاقة 09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchPhase {
    Beacon,
    Results,
}

impl SearchPhase {
    pub fn from_query(query: &str) -> SearchPhase {
        if query.trim().is_empty() {
            SearchPhase::Beacon
        } else {
            SearchPhase::Results
        }
    }

    /// عنوان الرأس: «المنارة» قبل الكتابة و«بحث» بعدها.
    pub fn header_title(&self) -> &'static str {
        match self {
            SearchPhase::Beacon => strings::BEACON,
            SearchPhase::Results => strings::SEARCH_TITLE,
        }
    }
}

/// توقيت إطلاق البحث أثناء الكتابة.
/// TODO(تحقق): debounce والحد الأدنى للأحرف وإلغاء الطلبات
/// السابقة في موج — لا افتراضيات هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchTiming {
    pub debounce_ms: u64,
    pub min_chars: usize,
}

/// هل الاستعلام جاهز للإطلاق بعد انقضاء debounce؟
/// عدّ الأحرف بالحروف لا البايتات (العربية متعددة البايتات).
pub fn should_search(query: &str, timing: &SearchTiming) -> bool {
    query.trim().chars().count() >= timing.min_chars && !query.trim().is_empty()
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

/// مرجع صف نتائج بحث: كتالوج يعلن `search` في extra مانيفست
/// إضافته (بطاقة 09: بحث الكتالوجات عبر extra search).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRowRef {
    pub addon_id: String,
    pub addon_name: String,
    pub catalog: CatalogDef,
}

impl SearchRowRef {
    /// عنوان الصف، مثالا البطاقة: «Cinemeta - مسلسلات» و
    /// «Cinemeta - أفلام»: اسم الإضافة ثم نوع الكتالوج.
    /// TODO(تحقق): عنوان الصف عند نوع غير معرّب ومتى يظهر
    /// اسم الكتالوج نفسه بدل النوع.
    pub fn title(&self) -> String {
        match type_label(&self.catalog.type_) {
            Some(label) => format!("{} - {label}", self.addon_name),
            None => format!("{} - {}", self.addon_name, self.catalog.name),
        }
    }
}

/// صفوف البحث من الإضافات المثبتة المفعّلة بترتيبها: كل
/// كتالوج يعلن `search` (إلزامياً كان أم لا).
/// TODO(تحقق): مصادر النتائج وترتيب الصفوف الفعلي في موج،
/// وهل يدخل كتالوج بحثه اختياري.
pub fn search_rows(addons: &AddonList) -> Vec<SearchRowRef> {
    let mut rows = Vec::new();
    for addon in addons.addons.iter().filter(|a| a.enabled) {
        for catalog in &addon.manifest.catalogs {
            if catalog.extra_named("search").is_some() {
                rows.push(SearchRowRef {
                    addon_id: addon.manifest.id.clone(),
                    addon_name: addon.manifest.name.clone(),
                    catalog: catalog.clone(),
                });
            }
        }
    }
    rows
}

/// حالة رد كتالوج بحث واحد؛ النتائج تصل تباعاً وفشل إضافة
/// لا يحجب البقية (بطاقة 09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Loading,
    Ready,
    Failed,
}

/// صف نتائج كتالوج واحد كما وصل.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchRow {
    pub reference: SearchRowRef,
    pub state: RowState,
    pub metas: Vec<MetaPreview>,
}

/// لوحة نتائج البحث: صف لكل كتالوج بترتيب `search_rows`.
/// TODO(تحقق): حدّ عناصر كل صف في موج — القصّ بيد المستدعي
/// حتى يُحسم، و«عرض الكل ›» يفتح الكتالوج كاملاً (بطاقة 10).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchBoard {
    pub rows: Vec<SearchRow>,
}

impl SearchBoard {
    /// لوحة جديدة لاستعلام جديد: كل الصفوف بانتظار الرد.
    pub fn loading(references: Vec<SearchRowRef>) -> SearchBoard {
        SearchBoard {
            rows: references
                .into_iter()
                .map(|reference| SearchRow {
                    reference,
                    state: RowState::Loading,
                    metas: Vec::new(),
                })
                .collect(),
        }
    }

    fn row_mut(&mut self, addon_id: &str, catalog_id: &str, type_: &str) -> Option<&mut SearchRow> {
        self.rows.iter_mut().find(|row| {
            row.reference.addon_id == addon_id
                && row.reference.catalog.id == catalog_id
                && row.reference.catalog.type_ == type_
        })
    }

    /// وصول نتائج كتالوج: يستبدل صفه وحده.
    pub fn apply_result(
        &mut self,
        addon_id: &str,
        catalog_id: &str,
        type_: &str,
        metas: Vec<MetaPreview>,
    ) -> bool {
        match self.row_mut(addon_id, catalog_id, type_) {
            Some(row) => {
                row.state = RowState::Ready;
                row.metas = metas;
                true
            }
            None => false,
        }
    }

    /// فشل كتالوج: يُعلَّم صفه وحده وبقية الصفوف كما هي.
    pub fn apply_failure(&mut self, addon_id: &str, catalog_id: &str, type_: &str) -> bool {
        match self.row_mut(addon_id, catalog_id, type_) {
            Some(row) => {
                row.state = RowState::Failed;
                row.metas.clear();
                true
            }
            None => false,
        }
    }

    pub fn any_loading(&self) -> bool {
        self.rows.iter().any(|row| row.state == RowState::Loading)
    }

    pub fn total_results(&self) -> usize {
        self.rows.iter().map(|row| row.metas.len()).sum()
    }

    /// الصفوف المرئية: ذات نتائج، وما زال يُنتظر رده إن طُلب.
    /// TODO(تحقق): صف فارغ/فاشل يُخفى أم يظهر بحالة، ونصها.
    pub fn visible_rows(&self, include_loading: bool) -> Vec<&SearchRow> {
        self.rows
            .iter()
            .filter(|row| {
                !row.metas.is_empty()
                    || (include_loading && row.state == RowState::Loading)
            })
            .collect()
    }
}

/// سجل «عمليات البحث الأخيرة» (بطاقة 09): سطر لكل بحث مع زر
/// حذف لكل سطر، خلف إعداد «عمليات البحث الأخيرة».
/// TODO(تحقق): حدّ العدد وحذف الكل والحفظ عند الضغط أم
/// الكتابة — الحدّ معامل إلزامي بلا افتراض.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHistory {
    entries: Vec<String>,
    max_entries: usize,
    pub enabled: bool,
}

impl SearchHistory {
    pub fn new(max_entries: usize, enabled: bool) -> SearchHistory {
        SearchHistory {
            entries: Vec::new(),
            max_entries,
            enabled,
        }
    }

    /// تسجيل بحث: الأحدث أولاً، والمكرر ينتقل للأمام بدل
    /// التكرار. الإعداد المطفأ لا يحفظ شيئاً.
    pub fn record(&mut self, query: &str) {
        let query = query.trim();
        if !self.enabled || query.is_empty() || self.max_entries == 0 {
            return;
        }
        self.entries.retain(|entry| entry != query);
        self.entries.insert(0, query.to_owned());
        self.entries.truncate(self.max_entries);
    }

    /// حذف سطر واحد بزر حذفه.
    pub fn remove(&mut self, query: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry != query);
        self.entries.len() != before
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

/// اختيار «استكشاف» المحفوظ: النوع والكتالوج والتصنيف
/// (بطاقة 09، DiscoverSelectionStorage).
/// TODO(تحقق): الكتالوجات الافتراضية للاستكشاف وتصنيفاتها
/// وترقيم شبكتها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverSelection {
    pub type_: String,
    pub addon_id: String,
    pub catalog_id: String,
    pub catalog_name: String,
    /// `None` يعني «جميع التصنيفات».
    pub genre: Option<String>,
}

impl DiscoverSelection {
    /// تسميات القوائم المنسدلة، أمثلة البطاقة: «النوع:
    /// مسلسلات»، «الكتالوج: Cinemeta · مسلسلات»، «جميع التصنيفات».
    pub fn type_label(&self) -> String {
        format!(
            "النوع: {}",
            type_label(&self.type_).unwrap_or(&self.type_)
        )
    }

    pub fn catalog_label(&self, addon_name: &str) -> String {
        match type_label(&self.type_) {
            Some(label) => format!("الكتالوج: {addon_name} · {label}"),
            None => format!("الكتالوج: {addon_name} · {}", self.catalog_name),
        }
    }

    pub fn genre_label(&self) -> &str {
        self.genre.as_deref().unwrap_or(strings::ALL_GENRES)
    }
}

/// تصنيفات كتالوج من extra ‏`genre` في مانيفسته (بطاقة 10:
/// تصنيفات/أنواع وفرز إن أعلنته الإضافة في extra).
pub fn genre_options(catalog: &CatalogDef) -> Vec<String> {
    catalog
        .extra_named("genre")
        .map(|extra| extra.options.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_addons::{AddonEndpoint, InstalledAddon, Manifest};

    const MANIFEST: &str = r#"{
        "id": "org.example.cinemeta",
        "name": "Cinemeta",
        "version": "1.0.0",
        "resources": ["catalog"],
        "types": ["movie", "series"],
        "catalogs": [
            {"type": "series", "id": "search-series", "name": "Search",
             "extra": [{"name": "search", "isRequired": true},
                       {"name": "genre", "options": ["دراما", "كوميديا"]}]},
            {"type": "movie", "id": "search-movie", "name": "Search",
             "extra": [{"name": "search", "isRequired": true}]},
            {"type": "movie", "id": "top", "name": "Top",
             "extra": [{"name": "skip"}]}
        ]
    }"#;

    fn addons(enabled: bool) -> AddonList {
        AddonList {
            addons: vec![InstalledAddon {
                endpoint: AddonEndpoint::normalize("https://example.com/manifest.json")
                    .expect("رابط صالح"),
                manifest: Manifest::parse(MANIFEST).expect("مانيفست صالح"),
                enabled,
            }],
        }
    }

    fn meta(id: &str) -> MetaPreview {
        MetaPreview {
            id: id.to_owned(),
            type_: "series".to_owned(),
            name: id.to_owned(),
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
        }
    }

    #[test]
    fn phase_and_header_follow_query() {
        assert_eq!(SearchPhase::from_query("  "), SearchPhase::Beacon);
        assert_eq!(SearchPhase::Beacon.header_title(), "المنارة");
        assert_eq!(SearchPhase::from_query("المعالج"), SearchPhase::Results);
        assert_eq!(SearchPhase::Results.header_title(), "بحث");
    }

    #[test]
    fn should_search_counts_chars_not_bytes() {
        // قيم اختبار فقط، ليست قيم موج ([تحقق]).
        let timing = SearchTiming {
            debounce_ms: 300,
            min_chars: 3,
        };
        assert!(!should_search("اب", &timing));
        assert!(should_search("ابح", &timing));
        assert!(!should_search("   ", &timing));
    }

    #[test]
    fn search_rows_only_search_catalogs_of_enabled_addons() {
        let rows = search_rows(&addons(true));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title(), "Cinemeta - مسلسلات");
        assert_eq!(rows[1].title(), "Cinemeta - أفلام");
        assert!(search_rows(&addons(false)).is_empty());
    }

    #[test]
    fn board_collects_per_catalog_and_failure_is_isolated() {
        let mut board = SearchBoard::loading(search_rows(&addons(true)));
        assert!(board.any_loading());
        assert_eq!(board.visible_rows(true).len(), 2);
        assert!(board.apply_result(
            "org.example.cinemeta",
            "search-series",
            "series",
            vec![meta("tt1"), meta("tt2")],
        ));
        assert!(board.apply_failure("org.example.cinemeta", "search-movie", "movie"));
        assert!(!board.any_loading());
        assert_eq!(board.total_results(), 2);
        assert_eq!(board.visible_rows(false).len(), 1);
        assert!(!board.apply_result("غير-موجود", "x", "movie", Vec::new()));
    }

    #[test]
    fn history_dedupes_caps_and_respects_toggle() {
        // حدّ اختبار فقط، ليس حدّ موج ([تحقق]).
        let mut history = SearchHistory::new(3, true);
        history.record("المعالج");
        history.record("المعالج 2014");
        history.record("المعالج");
        assert_eq!(
            history.entries(),
            ["المعالج".to_owned(), "المعالج 2014".to_owned()].as_slice()
        );
        history.record("أ");
        history.record("ب");
        assert_eq!(history.entries().len(), 3);
        assert!(history.remove("أ"));
        assert!(!history.remove("غير موجود"));
        let mut disabled = SearchHistory::new(3, false);
        disabled.record("المعالج");
        assert!(disabled.entries().is_empty());
    }

    #[test]
    fn discover_labels_match_card_examples() {
        let selection = DiscoverSelection {
            type_: "series".to_owned(),
            addon_id: "org.example.cinemeta".to_owned(),
            catalog_id: "search-series".to_owned(),
            catalog_name: "Search".to_owned(),
            genre: None,
        };
        assert_eq!(selection.type_label(), "النوع: مسلسلات");
        assert_eq!(
            selection.catalog_label("Cinemeta"),
            "الكتالوج: Cinemeta · مسلسلات"
        );
        assert_eq!(selection.genre_label(), "جميع التصنيفات");
        let manifest = Manifest::parse(MANIFEST).expect("مانيفست صالح");
        assert_eq!(
            genre_options(&manifest.catalogs[0]),
            vec!["دراما".to_owned(), "كوميديا".to_owned()]
        );
        assert!(genre_options(&manifest.catalogs[2]).is_empty());
    }

    #[test]
    fn describe_search_strings_and_percent() {
        assert_eq!(match_percent_label(96), "96% تطابق");
        assert_eq!(strings::DESCRIBE_SEARCH, "🔮 البحث بالوصف");
        assert_eq!(
            strings::DESCRIBE_NO_MATCH,
            "لم يُعثر على أعمال مطابقة، يمكن تجربة وصف آخر"
        );
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::BEACON_QUESTION, "عمّ يكون البحث الليلة؟");
        assert_eq!(strings::SEARCH_HINT, "ابحث عن أفلام ومسلسلات...");
        assert_eq!(
            strings::RECENT_SEARCHES_DESC,
            "حفظ عمليات البحث الأخيرة وعرضها عند فتح شريط البحث."
        );
        assert_eq!(strings::SHOW_ALL, "عرض الكل ›");
    }
}
