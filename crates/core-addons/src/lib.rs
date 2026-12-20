//! بروتوكول إضافات Stremio: الأنواع وتحليل الردود وبناء الروابط.
//! بطاقتا parity 04-addons و05-catalogs (موج عند 28fa0ca) ومرجع
//! مهارة mawj-rust لبروتوكول Stremio. النصوص العربية حرفياً من
//! البطاقات. لا شبكة هنا: الجلب على طبقة أعلى، وهذا الكريت يحلّل
//! ما وصل فقط، فإضافة فاشلة لا تحجب غيرها ولا الشاشة.
//!
//! بنود موسومة في البطاقات [يحتاج تأكيد كود] لم تُخترع؛ مواضعها
//! معلّمة TODO في الكود ومجموعة في README مجلد phase1-code.

pub mod json;

use json::Json;

/// نصوص شاشة «الإضافات» حرفياً من بطاقة 04.
pub mod strings {
    pub const TITLE: &str = "الإضافات";
    pub const SECTION_DESCRIPTION: &str = "أضف الإضافات التي تستخدمها مع موج وأدرها.";
    pub const INSTALL: &str = "تثبيت";
    pub const VERSION: &str = "الإصدار";
    pub const ACTIVE: &str = "نشط";
    pub const DISABLED: &str = "معطل";
    pub const CONFIGURABLE: &str = "قابل للإعداد";
    // TODO(تأكيد كود): نصوص الحذف/التأكيد/الأخطاء من AddonsScreen + strings.

    /// قالب «{n} مورد» من البطاقة.
    pub fn resources_label(n: usize) -> String {
        format!("{n} مورد")
    }

    /// قالب «{n} كتالوج» من البطاقة.
    pub fn catalogs_label(n: usize) -> String {
        format!("{n} كتالوج")
    }

    /// قالب «{n} نشطة» (عدّاد قسم «المحتوى والاستكشاف»).
    pub fn active_label(n: usize) -> String {
        format!("{n} نشطة")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddonError {
    /// رد ليس JSON صالحاً أو بنيته لا تطابق البروتوكول.
    Malformed(String),
    /// رابط تثبيت لا يمكن تطبيعه.
    InvalidUrl(String),
}

impl std::fmt::Display for AddonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AddonError::Malformed(msg) => write!(f, "رد إضافة مشوه: {msg}"),
            AddonError::InvalidUrl(msg) => write!(f, "رابط إضافة غير صالح: {msg}"),
        }
    }
}

impl std::error::Error for AddonError {}

impl From<json::JsonError> for AddonError {
    fn from(e: json::JsonError) -> Self {
        AddonError::Malformed(e.to_string())
    }
}

fn field_str(obj: &Json, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Json::as_nonempty_str)
        .map(str::to_owned)
}

fn field_vec(obj: &Json, key: &str) -> Vec<String> {
    obj.get(key).map(Json::as_string_vec).unwrap_or_default()
}

fn field_bool(obj: &Json, key: &str) -> bool {
    obj.get(key).and_then(Json::as_bool).unwrap_or(false)
}

/// مورد تعلنه الإضافة في المانيفست.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    Catalog,
    Meta,
    Stream,
    Subtitles,
    Other(String),
}

impl Resource {
    pub fn from_name(name: &str) -> Resource {
        match name {
            "catalog" => Resource::Catalog,
            "meta" => Resource::Meta,
            "stream" => Resource::Stream,
            "subtitles" => Resource::Subtitles,
            other => Resource::Other(other.to_owned()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Resource::Catalog => "catalog",
            Resource::Meta => "meta",
            Resource::Stream => "stream",
            Resource::Subtitles => "subtitles",
            Resource::Other(name) => name,
        }
    }
}

/// تعريف مورد: يرد في المانيفست بصيغتين (بطاقة 04، حدية):
/// نص وحده `"stream"` أو كائن `{name, types, idPrefixes}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceDef {
    pub resource: Resource,
    pub types: Vec<String>,
    pub id_prefixes: Vec<String>,
}

/// خاصية إضافية لكتالوج: `search`/`genre`/`skip` وغيرها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraDef {
    pub name: String,
    pub is_required: bool,
    pub options: Vec<String>,
    pub options_limit: Option<i64>,
}

/// تعريف كتالوج في المانيفست: صف محتمل في الرئيسية/البحث.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogDef {
    pub type_: String,
    pub id: String,
    pub name: String,
    pub extra: Vec<ExtraDef>,
}

impl CatalogDef {
    pub fn extra_named(&self, name: &str) -> Option<&ExtraDef> {
        self.extra.iter().find(|e| e.name == name)
    }

    /// هل يعلن الكتالوج `skip` للتمرير اللانهائي؟ (بطاقة 05)
    pub fn supports_skip(&self) -> bool {
        self.extra_named("skip").is_some()
    }

    /// كتالوج بحث فقط (`search` إلزامي) لا يظهر صفاً في الرئيسية.
    pub fn is_search_only(&self) -> bool {
        self.extra_named("search")
            .map(|e| e.is_required)
            .unwrap_or(false)
    }
}

/// `behaviorHints` في المانيفست.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManifestHints {
    pub configurable: bool,
    pub configuration_required: bool,
}

/// مانيفست إضافة: `GET {base}/manifest.json` (بطاقة 04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub logo: Option<String>,
    pub background: Option<String>,
    pub resources: Vec<ResourceDef>,
    pub types: Vec<String>,
    pub id_prefixes: Vec<String>,
    pub catalogs: Vec<CatalogDef>,
    pub behavior_hints: ManifestHints,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, AddonError> {
        let root = Json::parse(text)?;
        // بلا id/name لا هوية للإضافة؛ بقية الحقول متسامحة.
        let id = field_str(&root, "id")
            .ok_or_else(|| AddonError::Malformed("مانيفست بلا id".to_owned()))?;
        let name = field_str(&root, "name")
            .ok_or_else(|| AddonError::Malformed("مانيفست بلا name".to_owned()))?;

        let resources = root
            .get("resources")
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(parse_resource_def).collect())
            .unwrap_or_default();

        let catalogs = root
            .get("catalogs")
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(parse_catalog_def).collect())
            .unwrap_or_default();

        let hints = root.get("behaviorHints");
        let behavior_hints = ManifestHints {
            configurable: hints.map(|h| field_bool(h, "configurable")).unwrap_or(false),
            configuration_required: hints
                .map(|h| field_bool(h, "configurationRequired"))
                .unwrap_or(false),
        };

        Ok(Manifest {
            id,
            name,
            version: field_str(&root, "version").unwrap_or_default(),
            description: field_str(&root, "description"),
            logo: field_str(&root, "logo"),
            background: field_str(&root, "background"),
            resources,
            types: field_vec(&root, "types"),
            id_prefixes: field_vec(&root, "idPrefixes"),
            catalogs,
            behavior_hints,
        })
    }

    pub fn has_resource(&self, resource: &Resource) -> bool {
        self.resources.iter().any(|r| &r.resource == resource)
    }

    /// شارة «{n} مورد» في بطاقة الإضافة.
    pub fn resources_label(&self) -> String {
        strings::resources_label(self.resources.len())
    }

    /// شارة «{n} كتالوج» في بطاقة الإضافة.
    pub fn catalogs_label(&self) -> String {
        strings::catalogs_label(self.catalogs.len())
    }
}

fn parse_resource_def(item: &Json) -> Option<ResourceDef> {
    if let Some(name) = item.as_nonempty_str() {
        return Some(ResourceDef {
            resource: Resource::from_name(name),
            types: Vec::new(),
            id_prefixes: Vec::new(),
        });
    }
    let name = field_str(item, "name")?;
    Some(ResourceDef {
        resource: Resource::from_name(&name),
        types: field_vec(item, "types"),
        id_prefixes: field_vec(item, "idPrefixes"),
    })
}

fn parse_catalog_def(item: &Json) -> Option<CatalogDef> {
    let type_ = field_str(item, "type")?;
    let id = field_str(item, "id")?;
    // TODO(تأكيد كود): صيغة extraProps/extraSupported في AddonManifestParser؛
    // هنا تُقرأ صيغة extra القياسية فقط.
    let extra = item
        .get("extra")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|e| {
                    Some(ExtraDef {
                        name: field_str(e, "name")?,
                        is_required: field_bool(e, "isRequired"),
                        options: field_vec(e, "options"),
                        options_limit: e.get("optionsLimit").and_then(Json::as_i64),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(CatalogDef {
        name: field_str(item, "name").unwrap_or_else(|| id.clone()),
        type_,
        id,
        extra,
    })
}

/// عنصر كتالوج/هيرو: `metas[]` في رد الكتالوج (بطاقة 05).
#[derive(Debug, Clone, PartialEq)]
pub struct MetaPreview {
    pub id: String,
    pub type_: String,
    pub name: String,
    pub poster: Option<String>,
    pub poster_shape: Option<String>,
    pub background: Option<String>,
    pub logo: Option<String>,
    pub description: Option<String>,
    /// كما ورد: `"2024"` أو `"2020-2024"` أو سنة مفردة.
    pub release_info: Option<String>,
    pub year: Option<i32>,
    pub imdb_rating: Option<f32>,
    pub genres: Vec<String>,
    pub runtime: Option<String>,
    pub released: Option<String>,
}

fn parse_year(value: Option<&Json>) -> Option<i32> {
    let text = match value? {
        Json::Number(n) => return Some(*n as i32),
        Json::String(s) => s.clone(),
        _ => return None,
    };
    // أول رقم من 4 خانات في النص ("2020-2024" ← 2020).
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(3)).find_map(|i| {
        let slice = &text[i..i + 4];
        if slice.bytes().all(|b| b.is_ascii_digit()) {
            slice.parse().ok()
        } else {
            None
        }
    })
}

fn parse_meta_preview(item: &Json) -> Option<MetaPreview> {
    // عنصر بلا id لا يُفتح ولا يُطابَق؛ يُتخطى وحده (بطاقة 05، حدية).
    let id = field_str(item, "id")?;
    let release_info = field_str(item, "releaseInfo").or_else(|| {
        item.get("year")
            .and_then(Json::as_i64)
            .map(|y| y.to_string())
    });
    let year = parse_year(item.get("year")).or_else(|| {
        parse_year(release_info.as_ref().map(|s| Json::String(s.clone())).as_ref())
    });
    Some(MetaPreview {
        id,
        type_: field_str(item, "type").unwrap_or_default(),
        name: field_str(item, "name").unwrap_or_default(),
        poster: field_str(item, "poster"),
        poster_shape: field_str(item, "posterShape"),
        background: field_str(item, "background"),
        logo: field_str(item, "logo"),
        description: field_str(item, "description"),
        release_info,
        year,
        imdb_rating: item
            .get("imdbRating")
            .and_then(Json::as_f64)
            .map(|r| r as f32)
            .filter(|r| *r > 0.0),
        genres: field_vec(item, "genres"),
        runtime: field_str(item, "runtime"),
        released: field_str(item, "released"),
    })
}

/// رد كتالوج: `GET {base}/catalog/{type}/{id}[/{extra}].json` → `metas[]`.
/// المكرر عبر الصفحات يُزال مع حفظ الترتيب (بطاقة 05، حدية).
pub fn parse_catalog_response(text: &str) -> Result<Vec<MetaPreview>, AddonError> {
    let root = Json::parse(text)?;
    let items = root
        .get("metas")
        .and_then(Json::as_array)
        .ok_or_else(|| AddonError::Malformed("رد كتالوج بلا metas".to_owned()))?;
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut out = Vec::new();
    for item in items {
        if let Some(meta) = parse_meta_preview(item) {
            let key = (meta.type_.clone(), meta.id.clone());
            if !seen.contains(&key) {
                seen.push(key);
                out.push(meta);
            }
        }
    }
    Ok(out)
}

/// قيمة `skip` التالية للتمرير اللانهائي، أو `None` عند التوقف:
/// الكتالوج لا يعلن `skip`، أو الصفحة فارغة (نهاية pagination).
/// TODO(تأكيد كود): هل تتوقف موج عند صفحة ناقصة عن حجم متوقع، وما حجمه؟
pub fn next_skip(current_skip: usize, page_len: usize, catalog: &CatalogDef) -> Option<usize> {
    if page_len == 0 || !catalog.supports_skip() {
        None
    } else {
        Some(current_skip + page_len)
    }
}

/// حلقة/فيديو داخل `meta.videos[]` للمسلسلات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub released: Option<String>,
    pub overview: Option<String>,
    pub thumbnail: Option<String>,
    pub available: bool,
}

/// رد meta الكامل: `GET {base}/meta/{type}/{id}.json` → `meta`.
#[derive(Debug, Clone, PartialEq)]
pub struct MetaDetail {
    pub preview: MetaPreview,
    pub videos: Vec<Video>,
    pub cast: Vec<String>,
    pub director: Vec<String>,
    pub writer: Vec<String>,
}

pub fn parse_meta_response(text: &str) -> Result<MetaDetail, AddonError> {
    let root = Json::parse(text)?;
    let meta = root
        .get("meta")
        .ok_or_else(|| AddonError::Malformed("رد meta بلا meta".to_owned()))?;
    let preview = parse_meta_preview(meta)
        .ok_or_else(|| AddonError::Malformed("meta بلا id".to_owned()))?;
    let videos = meta
        .get("videos")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| {
                    Some(Video {
                        id: field_str(v, "id")?,
                        title: field_str(v, "title")
                            .or_else(|| field_str(v, "name"))
                            .unwrap_or_default(),
                        season: v.get("season").and_then(Json::as_i64).map(|n| n as i32),
                        episode: v.get("episode").and_then(Json::as_i64).map(|n| n as i32),
                        released: field_str(v, "released"),
                        overview: field_str(v, "overview")
                            .or_else(|| field_str(v, "description")),
                        thumbnail: field_str(v, "thumbnail"),
                        // غياب available يعني متاحاً في البروتوكول.
                        available: v
                            .get("available")
                            .and_then(Json::as_bool)
                            .unwrap_or(true),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(MetaDetail {
        preview,
        videos,
        cast: field_vec(meta, "cast"),
        director: field_vec(meta, "director"),
        writer: field_vec(meta, "writer"),
    })
}

/// `behaviorHints` في مصدر بث.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamHints {
    pub filename: Option<String>,
    pub video_size: Option<i64>,
    pub binge_group: Option<String>,
    pub not_web_ready: bool,
    /// ترويسات بروكسي مطلوبة للتشغيل، إن أعلنتها الإضافة.
    /// TODO(تأكيد كود): شكل proxyHeaders الذي تقرأه موج فعلياً.
    pub proxy_headers: Vec<(String, String)>,
}

/// مصدر بث: `GET {base}/stream/{type}/{id}.json` → `streams[]`.
/// إما `url` مباشر أو `infoHash` + `fileIdx` (تورنت/ديبريد لاحقاً).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub name: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub info_hash: Option<String>,
    pub file_idx: Option<i64>,
    pub sources: Vec<String>,
    pub behavior_hints: StreamHints,
}

impl Stream {
    pub fn is_direct(&self) -> bool {
        self.url.is_some()
    }
}

pub fn parse_stream_response(text: &str) -> Result<Vec<Stream>, AddonError> {
    let root = Json::parse(text)?;
    let items = root
        .get("streams")
        .and_then(Json::as_array)
        .ok_or_else(|| AddonError::Malformed("رد stream بلا streams".to_owned()))?;
    Ok(items
        .iter()
        .map(|s| {
            let hints = s.get("behaviorHints");
            let proxy_headers = hints
                .and_then(|h| h.get("proxyHeaders"))
                .and_then(|p| p.get("request"))
                .map(|req| match req {
                    Json::Object(fields) => fields
                        .iter()
                        .filter_map(|(k, v)| {
                            v.as_nonempty_str().map(|v| (k.clone(), v.to_owned()))
                        })
                        .collect(),
                    _ => Vec::new(),
                })
                .unwrap_or_default();
            Stream {
                name: field_str(s, "name"),
                title: field_str(s, "title"),
                description: field_str(s, "description"),
                url: field_str(s, "url"),
                info_hash: field_str(s, "infoHash"),
                file_idx: s.get("fileIdx").and_then(Json::as_i64),
                sources: field_vec(s, "sources"),
                behavior_hints: StreamHints {
                    filename: hints.and_then(|h| field_str(h, "filename")),
                    video_size: hints
                        .and_then(|h| h.get("videoSize"))
                        .and_then(Json::as_i64),
                    binge_group: hints.and_then(|h| field_str(h, "bingeGroup")),
                    not_web_ready: hints
                        .map(|h| field_bool(h, "notWebReady"))
                        .unwrap_or(false),
                    proxy_headers,
                },
            }
        })
        .filter(|s| s.url.is_some() || s.info_hash.is_some())
        .collect())
}

/// ترجمة: `GET {base}/subtitles/{type}/{id}.json` → `subtitles[]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitle {
    pub id: String,
    pub url: String,
    pub lang: String,
}

pub fn parse_subtitles_response(text: &str) -> Result<Vec<Subtitle>, AddonError> {
    let root = Json::parse(text)?;
    let items = root
        .get("subtitles")
        .and_then(Json::as_array)
        .ok_or_else(|| AddonError::Malformed("رد subtitles بلا subtitles".to_owned()))?;
    Ok(items
        .iter()
        .filter_map(|s| {
            Some(Subtitle {
                id: field_str(s, "id").unwrap_or_default(),
                url: field_str(s, "url")?,
                lang: field_str(s, "lang").unwrap_or_default(),
            })
        })
        .collect())
}

/// عنوان إضافة مطبّع: قاعدة بلا `/manifest.json` وبلا `/` أخير،
/// والـquery الأصلي محفوظ منفصلاً (بطاقة 04: يُحفظ عند التثبيت).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonEndpoint {
    pub base: String,
    pub query: Option<String>,
}

impl AddonEndpoint {
    /// تطبيع رابط تثبيت كما في موج (بطاقة verify-mawj §3):
    /// قصّ، حذف fragment، `stremio://` تصبح `https://`، وبلا
    /// مخطط يُضاف `https://`، وإلحاق `/manifest.json` عند
    /// غيابه مع إبقاء query. بهذا تتطابق نسختا الحساب والمحلي
    /// لنفس الإضافة مهما اختلفت صيغة الرابط.
    pub fn normalize(input: &str) -> Result<AddonEndpoint, AddonError> {
        let input = input.trim();
        let input = input.split('#').next().unwrap_or_default();
        let owned;
        let input = if let Some(rest) = input.strip_prefix("stremio://") {
            owned = format!("https://{rest}");
            owned.as_str()
        } else if input.contains("://") {
            input
        } else {
            owned = format!("https://{input}");
            owned.as_str()
        };
        let (without_query, query) = match input.split_once('?') {
            Some((head, q)) if !q.is_empty() => (head, Some(q.to_owned())),
            Some((head, _)) => (head, None),
            None => (input, None),
        };
        if !(without_query.starts_with("https://") || without_query.starts_with("http://")) {
            return Err(AddonError::InvalidUrl(
                "الرابط يجب أن يبدأ بـ https://".to_owned(),
            ));
        }
        let mut base = without_query.trim_end_matches('/').to_owned();
        if let Some(stripped) = base.strip_suffix("/manifest.json") {
            base = stripped.trim_end_matches('/').to_owned();
        }
        // لا بد من مضيف بعد المخطط.
        let host = base
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .unwrap_or("");
        if host.is_empty() || !host.contains('.') && host != "localhost" {
            return Err(AddonError::InvalidUrl("رابط بلا مضيف صالح".to_owned()));
        }
        Ok(AddonEndpoint { base, query })
    }

    pub fn manifest_url(&self) -> String {
        match &self.query {
            Some(q) => format!("{}/manifest.json?{q}", self.base),
            None => format!("{}/manifest.json", self.base),
        }
    }

    /// TODO(تأكيد كود): هل يُلحق query الأصلي بطلبات الموارد أيضاً
    /// أم بالمانيفست فقط؟ البطاقة تؤكد المانيفست وحده، فنلتزم بها.
    pub fn catalog_url(&self, type_: &str, id: &str, extra: &[(String, String)]) -> String {
        let mut url = format!(
            "{}/catalog/{}/{}",
            self.base,
            encode_segment(type_),
            encode_segment(id)
        );
        if !extra.is_empty() {
            let joined = extra
                .iter()
                .map(|(k, v)| format!("{}={}", encode_segment(k), encode_segment(v)))
                .collect::<Vec<_>>()
                .join("&");
            url.push('/');
            url.push_str(&joined);
        }
        url.push_str(".json");
        url
    }

    pub fn meta_url(&self, type_: &str, id: &str) -> String {
        self.resource_url("meta", type_, id)
    }

    pub fn stream_url(&self, type_: &str, id: &str) -> String {
        self.resource_url("stream", type_, id)
    }

    pub fn subtitles_url(&self, type_: &str, id: &str) -> String {
        self.resource_url("subtitles", type_, id)
    }

    fn resource_url(&self, resource: &str, type_: &str, id: &str) -> String {
        format!(
            "{}/{}/{}/{}.json",
            self.base,
            resource,
            encode_segment(type_),
            encode_segment(id)
        )
    }

    /// نسخة آمنة للسجلات: الـquery قد يحمل بيانات حساسة فلا يُسجَّل
    /// كاملاً أبداً (بطاقة 04، حدية).
    pub fn redacted(&self) -> String {
        match &self.query {
            Some(_) => format!("{}?…", self.base),
            None => self.base.clone(),
        }
    }
}

/// ترميز مقطع مسار: يبقي `:` كما هي (معرّفات الحلقات `tt123:1:2`
/// من مرجع المهارة) ويرمّز ما عداها من غير الآمن.
pub fn encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// إضافة مثبتة بحالتها وترتيبها المحفوظ (بطاقة 04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAddon {
    pub endpoint: AddonEndpoint,
    pub manifest: Manifest,
    pub enabled: bool,
}

impl InstalledAddon {
    /// شارة الحالة: «نشط»/«معطل».
    pub fn status_label(&self) -> &'static str {
        if self.enabled {
            strings::ACTIVE
        } else {
            strings::DISABLED
        }
    }
}

/// مرجع صف كتالوج جاهز للجلب: (إضافة، type، catalog id) بترتيب
/// الإضافات المحفوظ، وهو ترتيب صفوف الرئيسية والبحث (بطاقة 04/05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogRowRef {
    pub addon_id: String,
    pub addon_name: String,
    pub endpoint: AddonEndpoint,
    pub catalog: CatalogDef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    Installed,
    /// نفس الإضافة بنفس الرابط كانت موجودة فاستُبدل مانيفستها.
    Replaced,
}

/// قائمة الإضافات المثبتة بترتيبها؛ التزامن/الحفظ على طبقة أعلى.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddonList {
    pub addons: Vec<InstalledAddon>,
}

impl AddonList {
    /// تثبيت أو تحديث.
    /// TODO(تأكيد كود): سياسة التثبيت المكرر في موج (نفس id برابط
    /// مختلف/إعدادات query مختلفة). حتى التأكيد: الاستبدال عند
    /// تطابق id والرابط معاً فقط، وغيره يُضاف إدخالاً مستقلاً.
    pub fn install(&mut self, addon: InstalledAddon) -> InstallOutcome {
        if let Some(existing) = self.addons.iter_mut().find(|a| {
            a.manifest.id == addon.manifest.id && a.endpoint == addon.endpoint
        }) {
            let enabled = existing.enabled;
            *existing = addon;
            existing.enabled = enabled;
            InstallOutcome::Replaced
        } else {
            self.addons.push(addon);
            InstallOutcome::Installed
        }
    }

    pub fn remove(&mut self, addon_id: &str, endpoint: &AddonEndpoint) -> bool {
        let before = self.addons.len();
        self.addons
            .retain(|a| !(a.manifest.id == addon_id && &a.endpoint == endpoint));
        self.addons.len() != before
    }

    /// نقل لأعلى/لأسفل؛ نقل أول/آخر عنصر لا يفعل شيئاً (حدية).
    pub fn move_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.addons.len() {
            return false;
        }
        self.addons.swap(index, index - 1);
        true
    }

    pub fn move_down(&mut self, index: usize) -> bool {
        if index + 1 >= self.addons.len() {
            return false;
        }
        self.addons.swap(index, index + 1);
        true
    }

    /// عدّاد «{n} نشطة».
    pub fn active_label(&self) -> String {
        strings::active_label(self.addons.iter().filter(|a| a.enabled).count())
    }

    /// صفوف الكتالوج المساهمة في الرئيسية: المفعّلة فقط (المعطّلة
    /// تبقى مدرجة مختصرة ولا تساهم)، بترتيب القائمة، وبلا كتالوجات
    /// البحث فقط.
    pub fn catalog_rows(&self) -> Vec<CatalogRowRef> {
        let mut rows = Vec::new();
        for addon in self.addons.iter().filter(|a| a.enabled) {
            for catalog in &addon.manifest.catalogs {
                if catalog.is_search_only() {
                    continue;
                }
                rows.push(CatalogRowRef {
                    addon_id: addon.manifest.id.clone(),
                    addon_name: addon.manifest.name.clone(),
                    endpoint: addon.endpoint.clone(),
                    catalog: catalog.clone(),
                });
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{
        "id": "org.example.catalog",
        "name": "Example",
        "version": "1.2.3",
        "description": "وصف",
        "resources": ["catalog", {"name": "stream", "types": ["movie"], "idPrefixes": ["tt"]}],
        "types": ["movie", "series"],
        "idPrefixes": ["tt"],
        "catalogs": [
            {"type": "movie", "id": "top", "name": "Top",
             "extra": [{"name": "skip"}, {"name": "genre", "options": ["Action"]}]},
            {"type": "series", "id": "search", "name": "Search",
             "extra": [{"name": "search", "isRequired": true}]}
        ],
        "behaviorHints": {"configurable": true, "configurationRequired": false}
    }"#;

    fn installed(enabled: bool) -> InstalledAddon {
        InstalledAddon {
            endpoint: AddonEndpoint::normalize("https://example.com/manifest.json?cfg=secret")
                .expect("رابط صالح"),
            manifest: Manifest::parse(MANIFEST).expect("مانيفست صالح"),
            enabled,
        }
    }

    #[test]
    fn manifest_parses_both_resource_forms() {
        let m = Manifest::parse(MANIFEST).expect("مانيفست صالح");
        assert_eq!(m.id, "org.example.catalog");
        assert!(m.has_resource(&Resource::Catalog));
        assert!(m.has_resource(&Resource::Stream));
        assert!(!m.has_resource(&Resource::Meta));
        assert_eq!(m.resources[1].id_prefixes, vec!["tt".to_owned()]);
        assert!(m.behavior_hints.configurable);
        assert_eq!(m.resources_label(), "2 مورد");
        assert_eq!(m.catalogs_label(), "2 كتالوج");
    }

    #[test]
    fn manifest_without_catalogs_or_id() {
        let m = Manifest::parse(r#"{"id":"a.b","name":"B"}"#).expect("بلا كتالوجات صالح");
        assert!(m.catalogs.is_empty());
        assert_eq!(m.catalogs_label(), "0 كتالوج");
        assert!(Manifest::parse(r#"{"name":"B"}"#).is_err());
        assert!(Manifest::parse("ليس JSON").is_err());
    }

    #[test]
    fn catalog_response_dedupes_and_skips_idless() {
        let text = r#"{"metas":[
            {"id":"tt1","type":"movie","name":"أ","poster":"p","releaseInfo":"2020-2024","imdbRating":"8.5","genres":["دراما"]},
            {"id":"tt1","type":"movie","name":"أ مكرر"},
            {"type":"movie","name":"بلا معرّف"},
            {"id":"tt2","type":"series","name":"ب","year":2024,"imdbRating":7}
        ]}"#;
        let metas = parse_catalog_response(text).expect("رد صالح");
        assert_eq!(metas.len(), 2);
        assert_eq!(metas[0].year, Some(2020));
        assert_eq!(metas[0].imdb_rating, Some(8.5));
        assert_eq!(metas[1].release_info.as_deref(), Some("2024"));
        assert!(parse_catalog_response("{}").is_err());
    }

    #[test]
    fn pagination_stops_without_skip_or_on_empty_page() {
        let m = Manifest::parse(MANIFEST).expect("مانيفست صالح");
        assert_eq!(next_skip(0, 100, &m.catalogs[0]), Some(100));
        assert_eq!(next_skip(100, 0, &m.catalogs[0]), None);
        assert_eq!(next_skip(0, 10, &m.catalogs[1]), None);
    }

    #[test]
    fn meta_stream_subtitles_parse() {
        let meta = parse_meta_response(
            r#"{"meta":{"id":"tt9","type":"series","name":"س","videos":[
                {"id":"tt9:1:2","title":"حلقة","season":1,"episode":2}]}}"#,
        )
        .expect("meta صالح");
        assert_eq!(meta.videos[0].episode, Some(2));
        assert!(meta.videos[0].available);

        let streams = parse_stream_response(
            r#"{"streams":[
                {"name":"A","url":"https://cdn.example.com/v.mkv",
                 "behaviorHints":{"filename":"v.mkv","videoSize":123,"notWebReady":true}},
                {"name":"B","infoHash":"abc","fileIdx":1},
                {"name":"فارغ"}]}"#,
        )
        .expect("streams صالح");
        assert_eq!(streams.len(), 2);
        assert!(streams[0].is_direct());
        assert_eq!(streams[0].behavior_hints.video_size, Some(123));
        assert!(!streams[1].is_direct());

        let subs = parse_subtitles_response(
            r#"{"subtitles":[{"id":"1","url":"https://x.example.com/a.srt","lang":"ara"},
                            {"id":"2","lang":"eng"}]}"#,
        )
        .expect("subtitles صالح");
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].lang, "ara");
    }

    #[test]
    fn endpoint_normalizes_and_builds_urls() {
        let ep = AddonEndpoint::normalize(" https://example.com/addon/manifest.json?cfg=secret ")
            .expect("رابط صالح");
        assert_eq!(ep.base, "https://example.com/addon");
        assert_eq!(
            ep.manifest_url(),
            "https://example.com/addon/manifest.json?cfg=secret"
        );
        assert_eq!(ep.redacted(), "https://example.com/addon?…");
        assert_eq!(
            ep.catalog_url(
                "series",
                "top",
                &[("genre".to_owned(), "Sci-Fi".to_owned()), ("skip".to_owned(), "100".to_owned())]
            ),
            "https://example.com/addon/catalog/series/top/genre=Sci-Fi&skip=100.json"
        );
        // معرّف حلقة يبقي النقطتين، والمسافة تُرمّز.
        assert_eq!(
            ep.stream_url("series", "tt123:1:2"),
            "https://example.com/addon/stream/series/tt123:1:2.json"
        );
        assert_eq!(encode_segment("a b"), "a%20b");
        // stremio:// وبلا مخطط وfragment كما في موج.
        assert_eq!(
            AddonEndpoint::normalize("stremio://example.com/manifest.json")
                .unwrap()
                .manifest_url(),
            "https://example.com/manifest.json"
        );
        assert_eq!(
            AddonEndpoint::normalize("example.com/addon#frag")
                .unwrap()
                .manifest_url(),
            "https://example.com/addon/manifest.json"
        );
        assert!(AddonEndpoint::normalize("https://").is_err());
    }

    #[test]
    fn addon_list_order_moves_and_rows() {
        let mut list = AddonList::default();
        assert_eq!(list.install(installed(true)), InstallOutcome::Installed);
        assert_eq!(list.install(installed(true)), InstallOutcome::Replaced);
        assert_eq!(list.addons.len(), 1);
        assert!(!list.move_up(0));
        assert!(!list.move_down(0));
        assert_eq!(list.active_label(), "1 نشطة");
        // كتالوج البحث فقط لا يظهر صفاً.
        let rows = list.catalog_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].catalog.id, "top");

        list.addons[0].enabled = false;
        assert_eq!(list.addons[0].status_label(), "معطل");
        assert!(list.catalog_rows().is_empty());
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::TITLE, "الإضافات");
        assert_eq!(
            strings::SECTION_DESCRIPTION,
            "أضف الإضافات التي تستخدمها مع موج وأدرها."
        );
        assert_eq!(strings::INSTALL, "تثبيت");
        assert_eq!(strings::CONFIGURABLE, "قابل للإعداد");
    }
}
