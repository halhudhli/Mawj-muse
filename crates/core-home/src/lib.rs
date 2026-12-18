//! نموذج صفوف الرئيسية وترتيبها (بطاقة parity 06-home، موج عند
//! 28fa0ca، شاشة mawj-1 1.1). النصوص العربية حرفياً من البطاقة.
//! لا جلب ولا رسم هنا: الطبقة الأعلى تجلب كل صف مستقلاً (الفاشل
//! يُتخطى ولا يحجب غيره)، وهذا الكريت يقرر الترتيب والإظهار
//! ونصوص الشارات، فيُعرض الكاش فوراً ثم يتحدث صفاً صفاً.
//!
//! بنود [يحتاج تأكيد كود] في البطاقة لم تُخترع؛ مواضعها TODO.

use core_addons::{CatalogRowRef, MetaPreview};

/// نصوص الرئيسية حرفياً من بطاقة 06 (و05 لعناوين الكتالوج).
pub mod strings {
    pub const HERO_TITLE: &str = "مدّ الليلة";
    pub const CONTINUE_WATCHING: &str = "متابعة المشاهدة";
    pub const NEW_EPISODE: &str = "حلقة جديدة";
    pub const MOOD_COMPASS: &str = "بوصلة المزاج";
    pub const WHAT_TONIGHT: &str = "ماذا يُشاهَد الليلة؟";
    pub const MOOD_HINT: &str = "اختيار المزاج يعطي اقتراحات من الكتالوج";
    pub const ISLANDS: &str = "الجزر";
    pub const COUNTDOWN: &str = "العد التنازلي ⏳";
    pub const COUNTDOWN_CHOOSE: &str = "✎ اختيار";
    pub const ALL: &str = "الكل ›";
    pub const SHOW_ALL: &str = "عرض الكل ›";
    pub const SHOW_HERO: &str = "إظهار القسم المميز";
    pub const SHOW_CONTINUE: &str = "إظهار متابعة المشاهدة";
    pub const SHOW_CATALOG_TYPE: &str = "إظهار نوع الكتالوج";
    pub const RESTORE_DEFAULT: &str = "استعادة الافتراضي";
    pub const VISIBLE: &str = "ظاهر";
    // TODO(تأكيد كود): نصوص HomeStateCards للحالات الفارغة/الخطأ.

    /// قالب «متبقي {n} د» من البطاقة («متبقي 41 د»).
    pub fn remaining_minutes_label(n: u32) -> String {
        format!("متبقي {n} د")
    }

    /// قالب «بعد {n} يوم» من البطاقة («بعد 12 يوم»).
    /// TODO(تأكيد كود): صيغ الجمع العربية (يوم/يومان/أيام) في موج.
    pub fn days_label(n: i64) -> String {
        format!("بعد {n} يوم")
    }
}

/// شرائح «بوصلة المزاج» بالترتيب من البطاقة.
pub const MOOD_CHIPS: [&str; 5] = ["هادئ", "مشوّق", "يُضحك", "مؤثر", "يدعو للتفكير"];

/// شرائح «الجزر» بالترتيب من البطاقة.
pub const ISLAND_CHIPS: [&str; 9] = [
    "شبكات التلفزيون",
    "اكتشف",
    "منصات البث",
    "التصنيفات",
    "حسب مزاجك",
    "مقتبس من",
    "الجوائز",
    "مجموعات الأفلام",
    "الممثلون",
];

/// نوع صف في الرئيسية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// بطاقة «مدّ الليلة» (هيرو) — أول الصفحة.
    Hero,
    /// «متابعة المشاهدة».
    ContinueWatching,
    /// «بوصلة المزاج» + «ماذا يُشاهَد الليلة؟».
    MoodCompass,
    /// صف كتالوج من إضافة.
    Catalog(CatalogRowRef),
    /// صف مجموعة مخصصة («المجموعات»)؛ معرّفها من إعدادات المستخدم.
    Collection { id: String, title: String },
    /// صف «لأنه تمت مشاهدة…»؛ العنوان يبنى من العمل المصدر.
    BecauseWatched { source_title: String },
    /// «الجزر».
    Islands,
    /// «العد التنازلي ⏳» — آخر الصفحة في الترتيب المرجعي.
    Countdown,
}

/// صف رئيسية بمعرّف ثابت يحفظ به الترتيب/الإظهار عبر الجلسات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeRow {
    pub id: String,
    pub kind: RowKind,
    pub visible: bool,
}

impl HomeRow {
    fn new(id: &str, kind: RowKind) -> HomeRow {
        HomeRow {
            id: id.to_owned(),
            kind,
            visible: true,
        }
    }

    /// عنوان الصف كما يظهر؛ `show_catalog_type` هو مفتاح
    /// «إظهار نوع الكتالوج» (بطاقة 05).
    pub fn title(&self, show_catalog_type: bool) -> String {
        match &self.kind {
            RowKind::Hero => strings::HERO_TITLE.to_owned(),
            RowKind::ContinueWatching => strings::CONTINUE_WATCHING.to_owned(),
            RowKind::MoodCompass => strings::MOOD_COMPASS.to_owned(),
            RowKind::Catalog(row) => catalog_row_title(row, show_catalog_type),
            RowKind::Collection { title, .. } => title.clone(),
            RowKind::BecauseWatched { source_title } => {
                format!("لأنه تمت مشاهدة {source_title}")
            }
            RowKind::Islands => strings::ISLANDS.to_owned(),
            RowKind::Countdown => strings::COUNTDOWN.to_owned(),
        }
    }
}

/// معرّف ثابت لصف كتالوج: (إضافة، type، catalog id).
pub fn catalog_row_id(row: &CatalogRowRef) -> String {
    format!(
        "catalog:{}:{}:{}",
        row.addon_id, row.catalog.type_, row.catalog.id
    )
}

/// تسمية نوع المحتوى بالعربية كما في البطاقات («أفلام/مسلسلات»).
/// TODO(تأكيد كود): قاموس LuxoCatalogLocalizer الكامل (أنمي وغيره).
pub fn type_label(type_: &str) -> Option<&'static str> {
    match type_ {
        "movie" => Some("أفلام"),
        "series" => Some("مسلسلات"),
        _ => None,
    }
}

/// عنوان صف كتالوج: الاسم، ومع مفتاح النوع «{الاسم} - {النوع}»
/// (مثال البطاقة: «الرائج الآن مسلسلات - مسلسلات»). اسم الإضافة
/// يلحق بصيغة «{الاسم} · {الإضافة}» عند طلبه (مثال: «· Cinemeta»).
/// TODO(تأكيد كود): متى يظهر اسم الإضافة في العنوان فعلياً،
/// وتعريب أسماء الكتالوجات (LuxoCatalogLocalizer) — الاسم هنا كما
/// ورد من الإضافة حتى يصل القاموس.
pub fn catalog_row_title(row: &CatalogRowRef, show_catalog_type: bool) -> String {
    match (show_catalog_type, type_label(&row.catalog.type_)) {
        (true, Some(label)) => format!("{} - {}", row.catalog.name, label),
        _ => row.catalog.name.clone(),
    }
}

pub fn catalog_row_title_with_addon(row: &CatalogRowRef, show_catalog_type: bool) -> String {
    format!(
        "{} · {}",
        catalog_row_title(row, show_catalog_type),
        row.addon_name
    )
}

/// تفضيل صف محفوظ من إعدادات المستخدم (مُزامَن قراءةً، بطاقة 05):
/// الترتيب بالسحب ولكل صف مفتاح إظهار («تنسيق الواجهة الرئيسية»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRowPref {
    pub id: String,
    pub visible: bool,
}

/// الترتيب الافتراضي من بطاقة 06 (mawj-1 1.1):
/// هيرو ← متابعة المشاهدة ← بوصلة المزاج ← صفوف الكتالوج بترتيب
/// الإضافات ← الجزر ← العد التنازلي.
/// TODO(تأكيد كود): مواضع الصفوف الخاصة الافتراضية (مجموعات،
/// «لأنه تمت مشاهدة…»، أفضل 10) بين صفوف الكتالوج.
pub fn default_layout(catalog_rows: &[CatalogRowRef]) -> Vec<HomeRow> {
    let mut rows = vec![
        HomeRow::new("hero", RowKind::Hero),
        HomeRow::new("continue", RowKind::ContinueWatching),
        HomeRow::new("mood", RowKind::MoodCompass),
    ];
    for row in catalog_rows {
        rows.push(HomeRow {
            id: catalog_row_id(row),
            kind: RowKind::Catalog(row.clone()),
            visible: true,
        });
    }
    rows.push(HomeRow::new("islands", RowKind::Islands));
    rows.push(HomeRow::new("countdown", RowKind::Countdown));
    rows
}

/// تطبيق الترتيب/الإظهار المحفوظ على الصفوف المتاحة الآن:
/// المحفوظ الذي لم يعد موجوداً (إضافة محذوفة) يُسقط، والجديد غير
/// المحفوظ يلحق بموضعه الافتراضي النسبي في آخر القائمة.
/// «استعادة الافتراضي» = تجاهل المحفوظ واستدعاء `default_layout`.
pub fn apply_saved_prefs(rows: Vec<HomeRow>, saved: &[SavedRowPref]) -> Vec<HomeRow> {
    if saved.is_empty() {
        return rows;
    }
    let mut remaining = rows;
    let mut out: Vec<HomeRow> = Vec::with_capacity(remaining.len());
    for pref in saved {
        if let Some(pos) = remaining.iter().position(|r| r.id == pref.id) {
            let mut row = remaining.remove(pos);
            row.visible = pref.visible;
            out.push(row);
        }
    }
    out.extend(remaining);
    out
}

/// مفاتيح إظهار الأقسام الخاصة.
/// TODO(تأكيد كود): أسماء حقول LuxoFeatures وقيمها الافتراضية؛
/// الافتراضي هنا «ظاهر» لما يظهر في الشاشة المرجعية mawj-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeToggles {
    /// «إظهار القسم المميز»
    pub show_hero: bool,
    /// «إظهار متابعة المشاهدة»
    pub show_continue: bool,
    /// «إظهار نوع الكتالوج»
    pub show_catalog_type: bool,
    /// «أفضل 10 بالأرقام 🔟» لصفوف الأكثر شعبية/الرائج.
    pub top10: bool,
}

impl Default for HomeToggles {
    fn default() -> Self {
        HomeToggles {
            show_hero: true,
            show_continue: true,
            show_catalog_type: false,
            top10: false,
        }
    }
}

/// توفر بيانات كل صف لحظة التركيب؛ الصف الفاشل/الفارغ لا يحجب غيره.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowAvailability {
    pub hero_has_items: bool,
    pub continue_has_items: bool,
    pub countdown_has_items: bool,
    /// معرّفات صفوف الكتالوج/المجموعات التي وصلت بعناصر فعلاً.
    pub non_empty_row_ids: Vec<String>,
}

/// تركيب الصفوف المعروضة فعلاً: إخفاء المطفأ بالمفتاح أو بتفضيل
/// المستخدم، وإخفاء الفارغ.
/// TODO(تأكيد كود): هل صف الكتالوج الفارغ يُخفى أم تظهر بطاقة خطأ
/// مع إعادة (HomeStateCards)؟ البطاقة ترجح الإخفاء في الرئيسية.
pub fn compose_visible(
    rows: &[HomeRow],
    toggles: &HomeToggles,
    availability: &RowAvailability,
) -> Vec<HomeRow> {
    rows.iter()
        .filter(|row| row.visible)
        .filter(|row| match &row.kind {
            RowKind::Hero => toggles.show_hero && availability.hero_has_items,
            RowKind::ContinueWatching => {
                toggles.show_continue && availability.continue_has_items
            }
            RowKind::MoodCompass => true,
            RowKind::Catalog(_) | RowKind::Collection { .. } | RowKind::BecauseWatched { .. } => {
                availability.non_empty_row_ids.contains(&row.id)
            }
            RowKind::Islands => true,
            RowKind::Countdown => availability.countdown_has_items,
        })
        .cloned()
        .collect()
}

/// شريحة هيرو «مدّ الليلة» من عمل كتالوج القسم المميز.
#[derive(Debug, Clone, PartialEq)]
pub struct HeroSlide {
    pub meta: MetaPreview,
    /// تصنيف عمري كما ورد («TV-14» في مثال البطاقة) إن توفر.
    pub certification: Option<String>,
}

impl HeroSlide {
    /// سطر «★ تقييم • سنة • تصنيفات • TV-14 • مسلسلات» من البطاقة،
    /// بحذف الغائب بدل فواصل فارغة.
    pub fn subtitle(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(rating) = self.meta.imdb_rating {
            parts.push(format!("★ {rating:.1}"));
        }
        if let Some(year) = self.meta.year {
            parts.push(year.to_string());
        }
        if !self.meta.genres.is_empty() {
            parts.push(self.meta.genres.join("، "));
        }
        if let Some(cert) = &self.certification {
            parts.push(cert.clone());
        }
        if let Some(label) = type_label(&self.meta.type_) {
            parts.push(label.to_owned());
        }
        parts.join(" • ")
    }
}

/// عنصر «متابعة المشاهدة».
#[derive(Debug, Clone, PartialEq)]
pub struct ContinueItem {
    pub meta: MetaPreview,
    /// تقدم المشاهدة 0.0..=1.0 (خط التقدم الذهبي).
    pub progress: f32,
    pub remaining_minutes: Option<u32>,
    pub is_new_episode: bool,
    pub season: Option<i32>,
    pub episode: Option<i32>,
}

impl ContinueItem {
    pub fn clamped_progress(&self) -> f32 {
        self.progress.clamp(0.0, 1.0)
    }

    /// شارة البطاقة: «حلقة جديدة» تسبق «متبقي {n} د».
    pub fn badge(&self) -> Option<String> {
        if self.is_new_episode {
            Some(strings::NEW_EPISODE.to_owned())
        } else {
            self.remaining_minutes
                .map(strings::remaining_minutes_label)
        }
    }

    /// وسم S/E كما في البطاقة.
    /// TODO(تأكيد كود): صيغة العرض الدقيقة (S01E02 أم غيرها).
    pub fn season_episode_label(&self) -> Option<String> {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => Some(format!("S{s}E{e}")),
            _ => None,
        }
    }
}

/// عنصر «العد التنازلي»: عمل قادم وعدد الأيام حتى موعده.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountdownItem {
    pub title: String,
    pub days_until: i64,
}

impl CountdownItem {
    pub fn label(&self) -> String {
        strings::days_label(self.days_until)
    }
}

/// ترتيب العد التنازلي: الأقرب أولاً، والماضي يُسقط.
/// TODO(تأكيد كود): مصدر المواعيد (TMDB/إضافة) وتقسيم الصفحة
/// الكاملة (كيدراما، أجنبي، أنمي، أقسام مخصصة).
pub fn sort_countdown(mut items: Vec<CountdownItem>) -> Vec<CountdownItem> {
    items.retain(|i| i.days_until >= 0);
    items.sort_by_key(|i| i.days_until);
    items
}

/// «أفضل 10 بالأرقام»: أول عشرة أعمال مرقمة 1..=10.
pub fn top10(metas: &[MetaPreview]) -> Vec<(usize, MetaPreview)> {
    metas
        .iter()
        .take(10)
        .enumerate()
        .map(|(i, m)| (i + 1, m.clone()))
        .collect()
}

/// موضع تمرير الرئيسية المحفوظ عند الرجوع (HomeScrollPosition).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScrollPosition {
    pub offset: f32,
}

impl ScrollPosition {
    pub fn save(offset: f32) -> ScrollPosition {
        ScrollPosition {
            offset: offset.max(0.0),
        }
    }

    /// الاستعادة لا تتجاوز نهاية المحتوى الحالي.
    pub fn restore(&self, max_offset: f32) -> f32 {
        self.offset.min(max_offset.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_addons::{AddonEndpoint, CatalogDef};

    fn catalog_row(addon: &str, type_: &str, id: &str, name: &str) -> CatalogRowRef {
        CatalogRowRef {
            addon_id: addon.to_owned(),
            addon_name: "Cinemeta".to_owned(),
            endpoint: AddonEndpoint::normalize("https://example.com/manifest.json")
                .expect("رابط صالح"),
            catalog: CatalogDef {
                type_: type_.to_owned(),
                id: id.to_owned(),
                name: name.to_owned(),
                extra: Vec::new(),
            },
        }
    }

    fn meta(id: &str, type_: &str) -> MetaPreview {
        MetaPreview {
            id: id.to_owned(),
            type_: type_.to_owned(),
            name: "عمل".to_owned(),
            poster: None,
            poster_shape: None,
            background: None,
            logo: None,
            description: None,
            release_info: Some("2024".to_owned()),
            year: Some(2024),
            imdb_rating: Some(8.5),
            genres: vec!["دراما".to_owned()],
            runtime: None,
            released: None,
        }
    }

    #[test]
    fn default_order_matches_card() {
        let rows = default_layout(&[
            catalog_row("a", "series", "top", "الرائج الآن مسلسلات"),
            catalog_row("a", "movie", "top", "الرائج الآن أفلام"),
        ]);
        let titles: Vec<String> = rows.iter().map(|r| r.title(false)).collect();
        assert_eq!(
            titles,
            vec![
                "مدّ الليلة",
                "متابعة المشاهدة",
                "بوصلة المزاج",
                "الرائج الآن مسلسلات",
                "الرائج الآن أفلام",
                "الجزر",
                "العد التنازلي ⏳",
            ]
        );
    }

    #[test]
    fn catalog_title_with_type_and_addon() {
        let row = catalog_row("a", "series", "top", "الرائج الآن مسلسلات");
        assert_eq!(
            catalog_row_title(&row, true),
            "الرائج الآن مسلسلات - مسلسلات"
        );
        assert_eq!(
            catalog_row_title_with_addon(&row, false),
            "الرائج الآن مسلسلات · Cinemeta"
        );
    }

    #[test]
    fn saved_prefs_drop_deleted_and_append_new() {
        let rows = default_layout(&[catalog_row("a", "movie", "top", "أفلام")]);
        let saved = vec![
            SavedRowPref {
                id: "countdown".to_owned(),
                visible: true,
            },
            SavedRowPref {
                id: "catalog:محذوفة:movie:top".to_owned(),
                visible: true,
            },
            SavedRowPref {
                id: "hero".to_owned(),
                visible: false,
            },
        ];
        let applied = apply_saved_prefs(rows, &saved);
        assert_eq!(applied[0].id, "countdown");
        assert_eq!(applied[1].id, "hero");
        assert!(!applied[1].visible);
        // البقية بترتيبها الافتراضي، والمحذوفة غائبة.
        assert!(applied.iter().all(|r| !r.id.contains("محذوفة")));
        assert_eq!(applied.len(), 6);
    }

    #[test]
    fn compose_hides_empty_and_toggled_off() {
        let rows = default_layout(&[catalog_row("a", "movie", "top", "أفلام")]);
        let availability = RowAvailability {
            hero_has_items: true,
            continue_has_items: false,
            countdown_has_items: false,
            non_empty_row_ids: Vec::new(),
        };
        let visible = compose_visible(&rows, &HomeToggles::default(), &availability);
        let ids: Vec<&str> = visible.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["hero", "mood", "islands"]);

        let toggles = HomeToggles {
            show_hero: false,
            ..HomeToggles::default()
        };
        let visible = compose_visible(&rows, &toggles, &availability);
        assert!(visible.iter().all(|r| r.id != "hero"));
    }

    #[test]
    fn hero_subtitle_and_continue_badge() {
        let slide = HeroSlide {
            meta: meta("tt1", "series"),
            certification: Some("TV-14".to_owned()),
        };
        assert_eq!(slide.subtitle(), "★ 8.5 • 2024 • دراما • TV-14 • مسلسلات");

        let item = ContinueItem {
            meta: meta("tt1", "series"),
            progress: 1.4,
            remaining_minutes: Some(41),
            is_new_episode: false,
            season: Some(1),
            episode: Some(2),
        };
        assert_eq!(item.badge().as_deref(), Some("متبقي 41 د"));
        assert_eq!(item.clamped_progress(), 1.0);
        assert_eq!(item.season_episode_label().as_deref(), Some("S1E2"));

        let fresh = ContinueItem {
            is_new_episode: true,
            ..item
        };
        assert_eq!(fresh.badge().as_deref(), Some("حلقة جديدة"));
    }

    #[test]
    fn countdown_sorts_and_drops_past() {
        let items = sort_countdown(vec![
            CountdownItem {
                title: "بعيد".to_owned(),
                days_until: 12,
            },
            CountdownItem {
                title: "ماضٍ".to_owned(),
                days_until: -1,
            },
            CountdownItem {
                title: "قريب".to_owned(),
                days_until: 2,
            },
        ]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "قريب");
        assert_eq!(items[1].label(), "بعد 12 يوم");
    }

    #[test]
    fn top10_and_scroll_and_chips() {
        let metas: Vec<MetaPreview> = (0..15).map(|i| meta(&format!("tt{i}"), "movie")).collect();
        let ranked = top10(&metas);
        assert_eq!(ranked.len(), 10);
        assert_eq!(ranked[9].0, 10);

        assert_eq!(ScrollPosition::save(-5.0).offset, 0.0);
        assert_eq!(ScrollPosition::save(500.0).restore(300.0), 300.0);

        assert_eq!(MOOD_CHIPS[0], "هادئ");
        assert_eq!(ISLAND_CHIPS[0], "شبكات التلفزيون");
        assert_eq!(strings::WHAT_TONIGHT, "ماذا يُشاهَد الليلة؟");
    }
}
