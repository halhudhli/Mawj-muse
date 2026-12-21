//! إعدادات موج ومفاتيحه (المرحلة 4، محلي فقط).
//!
//! المصدر: المرجع `mawj-3-settings.html` (الأقسام 3.1–3.21،
//! موج v1.0.183). النصوص العربية حرفياً منه. الإعدادات على ثلاث
//! طبقات كما في مدخل الملف الشخصي (3.1): «السطح» ما يُرى،
//! «العمق» ما يُسمع ويُقرأ، «القاع» ما يعمل خلف الستار.
//!
//! حدود هذا الكريت: نموذج الصفحات والصفوف، قائمة مفاتيح
//! «إضافات موج» الـ136، وحفظ/استرجاع JSON بسيط. لا شبكة ولا
//! حسابات ولا أسرار هنا: مفاتيح API (TMDB/OMDb/Real-Debrid…)
//! TODO(تحقق) مخزنها الآمن في أندرويد، ولا تُحفظ في JSON العام.
//! كل افتراضي غير مؤكد من نص المرجع `None` معلّم TODO(تحقق)؛
//! القيم المعروضة في المرجع أمثلة لا افتراضيات.

pub mod pages;
pub mod switches;

pub use pages::PAGES;
pub use switches::{SWITCHES, SWITCH_COUNT};

use std::collections::BTreeMap;
use std::path::Path;

/// نصوص مدخل الإعدادات حرفياً من المرجع (3.1 و3.17).
pub mod strings {
    pub const PROFILE_HUB: &str = "الملف الشخصي";
    pub const LISTS: &str = "قوائمي";
    pub const NEW_LIST: &str = "+ قائمة جديدة";
    pub const NO_LISTS: &str =
        "لا توجد قوائم بعد. تُنشأ القوائم من صفحة أي عمل أو من «قوائمي».";
    pub const MODES: &str = "أوضاع بلمسة";
    pub const MODES_SUBTITLE: &str =
        "كل وضع يضبط الصورة والصوت دفعة واحدة، ولمسة ثانية تعيد ما كان.";
    pub const POSTER_SIZE: &str = "حجم البوسترات";
    pub const TOOLS: &str = "أدوات موج";
    pub const SWITCHES_TITLE: &str = "إضافات موج";
    /// قالب: العدد 136 من المرجع؛ يُركَّب عند العرض إن تغيّر.
    pub const SWITCHES_SUBTITLE: &str =
        "مفتاح لكل ميزة، تُطفأ كل واحدة لوحدها · 136 ميزة";
    pub const SIGN_OUT_CONFIRM: &str = "تسجيل الخروج؟";
    pub const DELETE_ACCOUNT_CONFIRM: &str =
        "حذف الحساب؟ لا يمكن التراجع عن هذا الإجراء…";
    // TODO(تحقق): نصوص تأكيدات/أخطاء بقية الصفحات من الكود؛
    // لا تُخترع هنا، يمرّرها المستدعي جاهزة حتى التأكيد.
}

/// طبقات الإعدادات الثلاث (3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    /// «السطح» — ما يُرى.
    Surface,
    /// «العمق» — ما يُسمع ويُقرأ.
    Depth,
    /// «القاع» — ما يعمل خلف الستار.
    Bottom,
}

impl Layer {
    pub const ALL: [Layer; 3] = [Layer::Surface, Layer::Depth, Layer::Bottom];

    pub fn title(&self) -> &'static str {
        match self {
            Layer::Surface => "السطح",
            Layer::Depth => "العمق",
            Layer::Bottom => "القاع",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Layer::Surface => "ما يُرى",
            Layer::Depth => "ما يُسمع ويُقرأ",
            Layer::Bottom => "ما يعمل خلف الستار",
        }
    }
}

/// صفحات الإعدادات. الترتيب ترتيب أقسام المرجع 3.2–3.21
/// (TMDB/MDBList/OMDb والخطوط/الافتتاحية والإشعارات/التنزيلات
/// والحساب/متقدم والتحديثات/حول صفحات منفصلة في موج جُمعت
/// في إطار واحد بالمرجع للاختصار).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageId {
    Appearance,
    Homescreen,
    Meta,
    ContinueWatching,
    PosterStyle,
    Streams,
    ContentDiscovery,
    Addons,
    Plugins,
    Playback,
    Integrations,
    Debrid,
    LiveTv,
    Tmdb,
    MdbList,
    Omdb,
    Tracking,
    Switches,
    Fonts,
    Splash,
    Notifications,
    Downloads,
    Account,
    Advanced,
    Updates,
    About,
    /// «ذوقي» من السطح؛ صفحتها خارج أقسام mawj-3.
    /// TODO(تحقق): عنوانها وصفوفها من مرجعها/الكود.
    Taste,
}

/// نوع صف الإعداد كما يُعرض: مفتاح ذهبي، اختيار، تنقّل،
/// إجراء، إدخال نصي، رقم، أو معلومة للعرض فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Toggle,
    Choice,
    Navigation,
    Action,
    TextInput,
    Number,
    Info,
}

/// افتراضي مؤكد من نص المرجع فقط؛ غيابه (`None` في الصف)
/// يعني TODO(تحقق) من كود موج، لا قيمة مخترعة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultValue {
    Bool(bool),
    Int(i64),
    Text(&'static str),
}

/// تعريف صف إعداد ثابت من كتالوج الصفحات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowDef {
    /// معرّف مؤقت مقروء. TODO(تحقق): مفتاح التخزين الحقيقي.
    pub id: &'static str,
    /// عنوان القسم داخل الصفحة (نقطة ذهبية في المرجع).
    pub section: &'static str,
    pub title: &'static str,
    /// الوصف تحت العنوان؛ فارغ إن لم يعرض المرجع وصفاً.
    pub description: &'static str,
    pub kind: SettingKind,
    /// خيارات الاختيار حرفياً؛ فارغة إن لم يعرضها المرجع
    /// (TODO(تحقق): قائمتها الكاملة من الكود).
    pub options: &'static [&'static str],
    pub default: Option<DefaultValue>,
    /// قيمة معروضة في المرجع مثالاً، ليست افتراضياً مؤكداً.
    pub example: Option<&'static str>,
}

/// تعريف صفحة إعدادات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageDef {
    pub id: PageId,
    pub title: &'static str,
    /// طبقة الصفحة في مدخل الملف الشخصي إن انتمت لواحدة.
    pub layer: Option<Layer>,
    /// ملف موج المقابل كما سمّاه المرجع.
    pub source: &'static str,
    pub rows: &'static [RowDef],
}

impl PageDef {
    /// أقسام الصفحة بترتيب ظهورها دون تكرار.
    pub fn sections(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for row in self.rows {
            if !out.contains(&row.section) {
                out.push(row.section);
            }
        }
        out
    }

    pub fn row(&self, id: &str) -> Option<&'static RowDef> {
        self.rows.iter().find(|r| r.id == id)
    }
}

pub fn page(id: PageId) -> Option<&'static PageDef> {
    PAGES.iter().find(|p| p.id == id)
}

pub fn row_def(id: &str) -> Option<&'static RowDef> {
    PAGES.iter().flat_map(|p| p.rows.iter()).find(|r| r.id == id)
}

/// عنصر في مدخل الملف الشخصي يفتح صفحة إعدادات (3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubEntry {
    pub layer: Layer,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub target: PageId,
    /// اسم أيقونة مرجع SVG (RefIcon في الواجهة).
    pub icon: &'static str,
}

/// عناصر السطح/العمق/القاع حرفياً من 3.1، أربعة لكل طبقة.
pub const HUB: [HubEntry; 12] = [
    HubEntry { layer: Layer::Surface, title: "ذوقي", subtitle: "الإحصائيات والأوسمة وخريطة المشاهدة", target: PageId::Taste, icon: "chart" },
    HubEntry { layer: Layer::Surface, title: "المظهر", subtitle: "الثيمات والخطوط والشريط وإضافات موج", target: PageId::Appearance, icon: "palette" },
    HubEntry { layer: Layer::Surface, title: "الإشعارات", subtitle: "تنبيهات الحلقات", target: PageId::Notifications, icon: "bell" },
    // TODO(تحقق): العنصر الرابع في السطح بالمرجع «حجم البوسترات»
    // (صغير/متوسط/كبير/كبير جداً) اختيارٌ لا صفحة؛ يُعرض من
    // POSTER_SIZES لا من هنا. هذا العنصر يقابله تقريباً.
    HubEntry { layer: Layer::Surface, title: "حجم البوسترات", subtitle: "", target: PageId::PosterStyle, icon: "grid" },
    HubEntry { layer: Layer::Depth, title: "المحتوى", subtitle: "الإضافات والكتالوج", target: PageId::ContentDiscovery, icon: "puzzle" },
    HubEntry { layer: Layer::Depth, title: "التشغيل", subtitle: "المشغل والترجمة", target: PageId::Playback, icon: "play" },
    HubEntry { layer: Layer::Depth, title: "التكاملات", subtitle: "الخدمات المرتبطة", target: PageId::Integrations, icon: "link" },
    HubEntry { layer: Layer::Depth, title: "التتبع", subtitle: "Trakt", target: PageId::Tracking, icon: "sync" },
    HubEntry { layer: Layer::Bottom, title: "الحساب", subtitle: "نوفيو والمزامنة", target: PageId::Account, icon: "user" },
    HubEntry { layer: Layer::Bottom, title: "متقدم", subtitle: "النسخ الاحتياطي وكل الخيارات", target: PageId::Advanced, icon: "sliders" },
    HubEntry { layer: Layer::Bottom, title: "التحديثات", subtitle: "آخر إصدار من موج", target: PageId::Updates, icon: "refresh" },
    HubEntry { layer: Layer::Bottom, title: "حول", subtitle: "التراخيص والشكر", target: PageId::About, icon: "info" },
];

pub fn hub_entries(layer: Layer) -> Vec<&'static HubEntry> {
    HUB.iter().filter(|e| e.layer == layer).collect()
}

/// «أوضاع بلمسة» (3.1). TODO(تحقق): ما يضبطه كل وضع فعلياً
/// من صورة/صوت، وحفظ الحالة السابقة لإعادتها بلمسة ثانية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeDef {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

pub const MODES: [ModeDef; 4] = [
    ModeDef { id: "mode.evening", title: "سهرة", subtitle: "صورة أنقى وتدرج ألوان ناعم" },
    ModeDef { id: "mode.headphone", title: "سماعة", subtitle: "صوت مكاني حول الرأس" },
    ModeDef { id: "mode.travel", title: "سفر", subtitle: "أخف على البطارية" },
    ModeDef { id: "mode.night", title: "هدوء الليل", subtitle: "موازنة الصوت وخفض الانفجارات" },
];

/// خيارات «حجم البوسترات» حرفياً (3.1). TODO(تحقق): الافتراضي
/// ومقاس كل خيار بالـdp وعلاقته بعرض بطاقة نمط الملصقات.
pub const POSTER_SIZES: [&str; 4] = ["صغير", "متوسط", "كبير", "كبير جداً"];

/// شرائح «أدوات موج» حرفياً (3.1) تفتح «القاعات».
/// TODO(تحقق): وجهة كل شريحة وحارسها بمفتاح Luxo المقابل.
pub const TOOLS: [&str; 14] = [
    "🎞️ السلاسل",
    "⏱️ كم عندي وقت؟",
    "📅 تقويم الأنمي",
    "🍿 ماذا نشاهد معاً؟",
    "🖥️ الشاشة الثانية",
    "🏆 ترتيبي الخاص",
    "⏸️ ما بدأته ولم يكتمل",
    "▶️ يوتيوب",
    "🎲 خمّن العمل",
    "🎡 عجلة الاختيار",
    "📱 التحكم بالشاشة",
    "🧸 ملف الأطفال",
    "🕶️ الوضع الخاص",
    "🥂 سهرة جماعية",
];

/// مفتاح من مفاتيح «إضافات موج» الـ136.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchDef {
    /// ترتيبه في المرجع 1..=136.
    pub index: u16,
    /// معرّف مؤقت بالترتيب. TODO(تحقق): اسم حقل LuxoFeatures.
    pub id: &'static str,
    /// الاسم العربي حرفياً من المرجع (مع إيموجيه إن وُجد).
    pub name: &'static str,
    /// الوصف الكامل حرفياً من المرجع.
    pub description: &'static str,
    /// TODO(تحقق): الافتراضي الحقيقي من LuxoFeatures؛ حالة
    /// المرجع للتوضيح فقط فلا تُنسخ هنا.
    pub default_on: Option<bool>,
}

pub fn switch_by_index(index: u16) -> Option<&'static SwitchDef> {
    SWITCHES.iter().find(|s| s.index == index)
}

pub fn switch_by_id(id: &str) -> Option<&'static SwitchDef> {
    SWITCHES.iter().find(|s| s.id == id)
}

/// قيمة إعداد محفوظة.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Text(String),
}

impl From<DefaultValue> for Value {
    fn from(d: DefaultValue) -> Value {
        match d {
            DefaultValue::Bool(b) => Value::Bool(b),
            DefaultValue::Int(n) => Value::Int(n),
            DefaultValue::Text(s) => Value::Text(s.to_owned()),
        }
    }
}

/// مخزن الإعدادات: قيم الصفوف وتجاوزات المفاتيح فقط؛
/// ما لم يغيّره المستخدم لا يُكتب، فيبقى الافتراضي (متى
/// تأكد) مصدر الحقيقة. المفاتيح المجهولة عند الاسترجاع
/// تُحفظ كما هي حتى لا يضيع إعداد نسخة أحدث عند الرجوع.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsStore {
    pub values: BTreeMap<String, Value>,
    pub switches: BTreeMap<String, bool>,
}

impl SettingsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, id: &str, value: Value) {
        self.values.insert(id.to_owned(), value);
    }

    pub fn clear(&mut self, id: &str) {
        self.values.remove(id);
    }

    /// القيمة الفعلية: المحفوظة، وإلا الافتراضي المؤكد،
    /// وإلا `None` (TODO(تحقق) — لا يخترع المستدعي بديلاً).
    pub fn effective(&self, id: &str) -> Option<Value> {
        if let Some(v) = self.values.get(id) {
            return Some(v.clone());
        }
        row_def(id).and_then(|r| r.default).map(Value::from)
    }

    pub fn effective_bool(&self, id: &str) -> Option<bool> {
        match self.effective(id) {
            Some(Value::Bool(b)) => Some(b),
            _ => None,
        }
    }

    pub fn set_switch(&mut self, id: &str, on: bool) {
        self.switches.insert(id.to_owned(), on);
    }

    /// حالة مفتاح إضافات موج الفعلية؛ `None` حتى يتأكد
    /// افتراضيه من LuxoFeatures أو يغيّره المستخدم.
    pub fn effective_switch(&self, def: &SwitchDef) -> Option<bool> {
        self.switches.get(def.id).copied().or(def.default_on)
    }

    /// قلب مفتاح. إن لم تُعرف حالته الحالية (افتراضي غير
    /// مؤكد ولم يُغيَّر) يبدأ من `false` فيصير `true` —
    /// TODO(تحقق): سلوك موج قبل تأكيد الافتراضيات.
    pub fn toggle_switch(&mut self, def: &SwitchDef) -> bool {
        let next = !self.effective_switch(def).unwrap_or(false);
        self.set_switch(def.id, next);
        next
    }

    /// كم مفتاحاً حالته معروفة (مغيّر أو افتراضي مؤكد).
    pub fn known_switches(&self) -> usize {
        SWITCHES
            .iter()
            .filter(|s| self.effective_switch(s).is_some())
            .count()
    }

    /// JSON بسيط ثابت الترتيب (BTreeMap) يصلح للتصدير
    /// («ملف واحد فيه كل الإعدادات والإضافات» — الإضافات
    /// نفسها خارج هذا الكريت TODO(تحقق) صيغة النسخة).
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"version\":1,\"values\":{");
        for (i, (k, v)) in self.values.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            escape_json_string(k, &mut out);
            out.push(':');
            match v {
                Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                Value::Int(n) => out.push_str(&n.to_string()),
                Value::Text(s) => escape_json_string(s, &mut out),
            }
        }
        out.push_str("},\"switches\":{");
        for (i, (k, on)) in self.switches.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            escape_json_string(k, &mut out);
            out.push(':');
            out.push_str(if *on { "true" } else { "false" });
        }
        out.push_str("}}");
        out
    }

    /// استرجاع متسامح: حقول زائدة تُتجاهل، وأنواع غير
    /// متوقعة داخل `values`/`switches` تُتخطى لا تُسقط الكل،
    /// وبنية مشوهة خطأ واضح من محلّل core-addons.
    pub fn from_json(text: &str) -> Result<SettingsStore, String> {
        let root = core_addons::json::Json::parse(text).map_err(|e| e.to_string())?;
        let mut store = SettingsStore::new();
        if let Some(core_addons::json::Json::Object(fields)) = root.get("values") {
            for (k, v) in fields {
                let value = match v {
                    core_addons::json::Json::Bool(b) => Some(Value::Bool(*b)),
                    core_addons::json::Json::Number(n) if n.fract() == 0.0 => {
                        Some(Value::Int(*n as i64))
                    }
                    core_addons::json::Json::String(s) => Some(Value::Text(s.clone())),
                    _ => None,
                };
                if let Some(value) = value {
                    store.values.insert(k.clone(), value);
                }
            }
        }
        if let Some(core_addons::json::Json::Object(fields)) = root.get("switches") {
            for (k, v) in fields {
                if let core_addons::json::Json::Bool(on) = v {
                    store.switches.insert(k.clone(), *on);
                }
            }
        }
        Ok(store)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_json())
    }

    /// ملف غائب = إعدادات فارغة (أول تشغيل)، لا خطأ.
    pub fn load_from(path: &Path) -> Result<SettingsStore, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::new()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn escape_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_are_136_unique_and_literal() {
        assert_eq!(SWITCHES.len(), 136);
        assert_eq!(SWITCH_COUNT, 136);
        let mut names: Vec<&str> = SWITCHES.iter().map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 136);
        assert_eq!(SWITCHES[0].name, "السلاسل 🎞️");
        assert_eq!(SWITCHES[135].name, "استوديو الثيمات");
        for (i, s) in SWITCHES.iter().enumerate() {
            assert_eq!(s.index as usize, i + 1);
            assert!(!s.description.is_empty());
            // الافتراضي غير مؤكد إلا luxo-051 «أيقونات
            // متحركة»: مرجع 3.17 يظهره مفعّلاً (toggle on).
            if s.id == "luxo-051" {
                assert_eq!(s.default_on, Some(true));
            } else {
                assert_eq!(s.default_on, None);
            }
        }
    }

    #[test]
    fn hub_has_three_layers_of_four() {
        for layer in Layer::ALL {
            assert_eq!(hub_entries(layer).len(), 4, "{}", layer.title());
        }
        assert_eq!(Layer::Surface.subtitle(), "ما يُرى");
        assert_eq!(Layer::Depth.subtitle(), "ما يُسمع ويُقرأ");
        assert_eq!(Layer::Bottom.subtitle(), "ما يعمل خلف الستار");
        assert_eq!(MODES.len(), 4);
        assert_eq!(TOOLS.len(), 14);
        assert_eq!(POSTER_SIZES, ["صغير", "متوسط", "كبير", "كبير جداً"]);
    }

    #[test]
    fn pages_cover_reference_sections() {
        assert_eq!(PAGES.len(), 26);
        assert_eq!(page(PageId::Appearance).unwrap().title, "التخطيط (المظهر)");
        assert_eq!(page(PageId::Playback).unwrap().title, "التشغيل");
        assert_eq!(page(PageId::Switches).unwrap().title, "إضافات موج");
        // صفوف المفاتيح تأتي من SWITCHES لا مكررة في الكتالوج.
        assert!(page(PageId::Switches).unwrap().rows.is_empty());
        let ids: Vec<&str> = PAGES.iter().flat_map(|p| p.rows.iter().map(|r| r.id)).collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(ids.len(), unique.len());
        assert!(ids.len() > 150);
    }

    #[test]
    fn only_text_confirmed_defaults_exist() {
        let store = SettingsStore::new();
        // مؤكدان من نص المرجع نفسه.
        assert_eq!(store.effective_bool("advanced.sentry"), Some(true));
        assert_eq!(store.effective_bool("downloads.allow_mobile_data"), Some(false));
        // أمثلة معروضة لا افتراضيات.
        assert_eq!(store.effective("debrid.max_results"), None);
        assert_eq!(row_def("debrid.max_results").unwrap().example, Some("20"));
        assert_eq!(store.effective_bool("appearance.amoled"), None);
    }

    #[test]
    fn json_round_trip_arabic_and_escapes() {
        let mut store = SettingsStore::new();
        store.set("appearance.language", Value::Text("العربية \"✨\"\n".into()));
        store.set("debrid.max_results", Value::Int(20));
        store.set("appearance.amoled", Value::Bool(true));
        store.set_switch(SWITCHES[0].id, true);
        store.set_switch(SWITCHES[135].id, false);
        let json = store.to_json();
        let back = SettingsStore::from_json(&json).unwrap();
        assert_eq!(back, store);
        assert_eq!(back.to_json(), json);
    }

    #[test]
    fn json_tolerates_unknown_and_skips_bad_types() {
        let text = r#"{"version":99,"future":{"x":1},
            "values":{"unknown.key":true,"bad":[1,2],"n":3.5},
            "switches":{"luxo-001":true,"luxo-002":"yes"}}"#;
        let store = SettingsStore::from_json(text).unwrap();
        assert_eq!(store.values.get("unknown.key"), Some(&Value::Bool(true)));
        assert!(!store.values.contains_key("bad"));
        assert!(!store.values.contains_key("n"));
        assert_eq!(store.switches.get("luxo-001"), Some(&true));
        assert!(!store.switches.contains_key("luxo-002"));
        assert!(SettingsStore::from_json("{مشوه").is_err());
    }

    #[test]
    fn toggle_switch_and_known_count() {
        let mut store = SettingsStore::new();
        // luxo-051 وحده افتراضيه معروف من المرجع.
        assert_eq!(store.known_switches(), 1);
        assert_eq!(store.effective_switch(&SWITCHES[0]), None);
        assert!(store.toggle_switch(&SWITCHES[0]));
        assert_eq!(store.effective_switch(&SWITCHES[0]), Some(true));
        assert!(!store.toggle_switch(&SWITCHES[0]));
        assert_eq!(store.known_switches(), 2);
    }

    #[test]
    fn save_and_load_file() {
        let dir = std::env::temp_dir().join("mawj-core-settings-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        // غائب = فارغ لا خطأ.
        let _ = std::fs::remove_file(&path);
        assert_eq!(SettingsStore::load_from(&path).unwrap(), SettingsStore::new());
        let mut store = SettingsStore::new();
        store.set_switch("luxo-042", true);
        store.save_to(&path).unwrap();
        assert_eq!(SettingsStore::load_from(&path).unwrap(), store);
        let _ = std::fs::remove_file(&path);
    }
}
