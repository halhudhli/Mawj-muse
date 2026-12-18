//! واجهات الخدمات الخارجية: TMDB وMDBList وAniList وTrakt وSimkl
//! كنواع وبناة روابط وطلبات ومحللات ردود — بلا مفاتيح محفوظة هنا.
//!
//! كل دالة تعيد `RequestSpec` (طريقة ورابط وترويسات وجسم) تنفّذه
//! الطبقة الأعلى (services_ui في app: خيوط خلفية وكاش ومهلات)،
//! والمفاتيح/الرموز تُمرَّر من الخارج ولا تُحفظ هنا ولا تظهر في
//! Debug. تحليل الردود دفاعي بمحلّل JSON من core-addons.
//!
//! TODO(تحقق): أي الخدمات يستخدمها موج فعلياً وبأي مفاتيح (مدمجة أم
//! يدخلها المستخدم)، وتدفقات OAuth لـTrakt/Simkl/AniList، وحدود
//! المعدل، من كود موج وبطاقات parity قبل الربط. الروابط أدناه من
//! واجهات الخدمات العامة الموثقة.

use core_addons::json::Json;

/// مفتاح/رمز وصول يمرّره المستدعي؛ Debug مقنّع دائماً.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: &str) -> Secret {
        Secret(value.to_owned())
    }
    /// القيمة الخام لبناء الطلب فقط؛ لا تُسجَّل ولا تُعرض.
    pub fn expose(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

/// طلب جاهز للتنفيذ بالطبقة الأعلى. Debug مقنّع للرابط والترويسات
/// لأنها قد تحمل مفاتيح في الاستعلام.
#[derive(Clone, PartialEq)]
pub struct RequestSpec {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl std::fmt::Debug for RequestSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestSpec")
            .field("method", &self.method)
            .field("url", &redact_url(&self.url))
            .field("headers", &self.headers.len())
            .field("body", &self.body.as_ref().map(|b| b.len()))
            .finish()
    }
}

/// تقنيع قيم معلمات حساسة في رابط للعرض/التسجيل.
pub fn redact_url(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let redacted: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((key, _))
                if matches!(
                    key.to_ascii_lowercase().as_str(),
                    "api_key" | "apikey" | "client_id" | "access_token" | "password"
                ) =>
            {
                format!("{key}=***")
            }
            _ => pair.to_owned(),
        })
        .collect();
    format!("{base}?{}", redacted.join("&"))
}

/// ترميز مئوي لمكوّن استعلام.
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

/// هروب نص داخل JSON (لبناء أجسام الطلبات بلا serde).
pub fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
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
    out
}

fn get(url: String) -> RequestSpec {
    RequestSpec {
        method: HttpMethod::Get,
        url,
        headers: Vec::new(),
        body: None,
    }
}

fn post_json(url: String, body: String) -> RequestSpec {
    RequestSpec {
        method: HttpMethod::Post,
        url,
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        body: Some(body),
    }
}

/// معرّفات عمل واحد عبر الخدمات، للربط بينها.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaIds {
    pub tmdb: Option<i64>,
    pub imdb: Option<String>,
    pub tvdb: Option<i64>,
    pub anilist: Option<i64>,
    pub mal: Option<i64>,
    pub trakt: Option<i64>,
    pub simkl: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Movie,
    Series,
    Anime,
}

fn json_i64(value: Option<&Json>) -> Option<i64> {
    value.and_then(Json::as_i64)
}
fn json_str(value: Option<&Json>) -> Option<String> {
    value.and_then(Json::as_nonempty_str).map(str::to_owned)
}

// ------------------------------------------------- OAuth (جهاز/رمز)
//
// لا أسرار مدمجة أبداً: client_id (وclient_secret إن احتاجته
// الخدمة/تسجيل المستخدم) يدخلهما المستخدم ويُحفظان في الحفظ
// الآمن بالطبقة الأعلى، ويُمران هنا كـSecret فقط. النهايات
// والأجسام من وثائق الخدمتين العامة (تحقق 2026-12-18):
// Trakt: auth.trakt.tv/oauth/device/code و.../device/token
// و.../oauth/token للتجديد؛ Simkl V2: api.simkl.com/oauth2/
// device و/oauth2/token، وV1 PIN: GET /oauth/pin[/{code}].
// موج الأساسي: بطاقة verify-mawj لا توثق تدفق OAuth لهما
// (Trakt/Simkl مزوّدا تقدم فقط)، فلا ادعاء مطابقة هنا.

/// رموز OAuth مستلمة؛ Debug مقنّع عبر Secret.
#[derive(Clone, PartialEq)]
pub struct OAuthTokens {
    pub access_token: Secret,
    pub refresh_token: Option<Secret>,
    /// صلاحية رمز الوصول بالثواني كما أرسلتها الخدمة.
    pub expires_in_secs: Option<i64>,
    pub scope: Option<String>,
}

impl std::fmt::Debug for OAuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthTokens")
            .field("access_token", &self.access_token)
            .field("refresh_token", &self.refresh_token)
            .field("expires_in_secs", &self.expires_in_secs)
            .field("scope", &self.scope)
            .finish()
    }
}

/// تحليل رد رموز قياسي (Trakt وSimkl V2 وV1 PIN الناجح):
/// access_token إلزامي، والباقي اختياري دفاعياً.
pub fn parse_oauth_tokens(root: &Json) -> Option<OAuthTokens> {
    Some(OAuthTokens {
        access_token: Secret::new(&json_str(root.get("access_token"))?),
        refresh_token: json_str(root.get("refresh_token")).map(|t| Secret::new(&t)),
        expires_in_secs: json_i64(root.get("expires_in")).filter(|s| *s > 0),
        scope: json_str(root.get("scope")),
    })
}

/// رمز جهاز للعرض على المستخدم والاستطلاع به؛ device_code
/// سر استطلاع لا يُعرض ولا يُسجَّل (Debug مقنّع).
#[derive(Clone, PartialEq)]
pub struct DeviceCode {
    pub device_code: Secret,
    pub user_code: String,
    pub verification_url: String,
    /// رابط مكتمل بالرمز مدمجاً إن أرسلته الخدمة (Simkl V2).
    pub verification_url_complete: Option<String>,
    pub expires_in_secs: i64,
    pub interval_secs: i64,
}

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode")
            .field("device_code", &self.device_code)
            .field("user_code", &self.user_code)
            .field("verification_url", &self.verification_url)
            .field("expires_in_secs", &self.expires_in_secs)
            .field("interval_secs", &self.interval_secs)
            .finish()
    }
}

/// تحليل رد بدء تدفق جهاز (Trakt/Simkl V2/V1): يقبل
/// verification_url وverification_uri معاً، وقيم افتراضية
/// حذرة للمهلة/الفاصل إن غابت (900/5 كما توثق الخدمتان).
pub fn parse_device_code(root: &Json) -> Option<DeviceCode> {
    Some(DeviceCode {
        device_code: Secret::new(&json_str(root.get("device_code"))?),
        user_code: json_str(root.get("user_code"))?,
        verification_url: json_str(root.get("verification_url"))
            .or_else(|| json_str(root.get("verification_uri")))?,
        verification_url_complete: json_str(root.get("verification_uri_complete")),
        expires_in_secs: json_i64(root.get("expires_in"))
            .filter(|s| *s > 0)
            .unwrap_or(900),
        interval_secs: json_i64(root.get("interval"))
            .filter(|s| *s > 0)
            .unwrap_or(5),
    })
}

// ---------------------------------------------------------------- TMDB

pub mod tmdb {
    use super::*;

    pub const API_BASE: &str = "https://api.themoviedb.org/3";
    pub const IMAGE_BASE: &str = "https://image.tmdb.org/t/p";

    /// رابط صورة بمقاس (`w500` للبوستر، `w1280` للخلفية مثلاً).
    pub fn image_url(path: &str, size: &str) -> String {
        format!("{IMAGE_BASE}/{size}/{}", path.trim_start_matches('/'))
    }

    fn with_key(path: &str, api_key: &Secret, language: &str) -> RequestSpec {
        get(format!(
            "{API_BASE}{path}?api_key={}&language={}",
            percent_encode(api_key.expose()),
            percent_encode(language)
        ))
    }

    /// بحث أفلام/مسلسلات؛ اللغة عادة "ar-SA" أو "ar".
    /// TODO(تحقق): لغة موج وترتيب النتائج والتراجع عند غياب العربية.
    pub fn search(kind: MediaKind, query: &str, api_key: &Secret, language: &str) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "tv",
        };
        let mut spec = with_key(&format!("/search/{segment}"), api_key, language);
        spec.url.push_str("&query=");
        spec.url.push_str(&percent_encode(query));
        spec
    }

    pub fn details(kind: MediaKind, tmdb_id: i64, api_key: &Secret, language: &str) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "tv",
        };
        let mut spec = with_key(&format!("/{segment}/{tmdb_id}"), api_key, language);
        spec.url.push_str(
            "&append_to_response=credits,videos,external_ids,images,similar",
        );
        spec
    }

    pub fn season(
        tmdb_id: i64,
        season_number: u32,
        api_key: &Secret,
        language: &str,
    ) -> RequestSpec {
        with_key(
            &format!("/tv/{tmdb_id}/season/{season_number}"),
            api_key,
            language,
        )
    }

    pub fn person(person_id: i64, api_key: &Secret, language: &str) -> RequestSpec {
        let mut spec = with_key(&format!("/person/{person_id}"), api_key, language);
        spec.url.push_str("&append_to_response=combined_credits");
        spec
    }

    /// بحث أشخاص بالاسم (صفحة الممثل 1.6: طاقم العمل يصل
    /// بالاسم فقط من صفحة العمل، فيُحلّ المعرّف هنا أولاً).
    pub fn search_person(query: &str, api_key: &Secret, language: &str) -> RequestSpec {
        let mut spec = with_key("/search/person", api_key, language);
        spec.url.push_str("&query=");
        spec.url.push_str(&percent_encode(query));
        spec
    }

    /// بيانات شركة إنتاج (صفحة القناة/الشركة 1.7).
    pub fn company(company_id: i64, api_key: &Secret, language: &str) -> RequestSpec {
        with_key(&format!("/company/{company_id}"), api_key, language)
    }

    /// بيانات شبكة/قناة (صفحة القناة/الشركة 1.7).
    pub fn network(network_id: i64, api_key: &Secret, language: &str) -> RequestSpec {
        with_key(&format!("/network/{network_id}"), api_key, language)
    }

    /// اكتشاف أعمال شركة إنتاج (أفلام أو مسلسلات)؛
    /// `sort_by` من TMDB مثل popularity.desc أو
    /// vote_average.desc، و`min_votes` حد أدنى لعدد الأصوات
    /// حتى لا تتصدر أعمال بصوت واحد قائمة الأعلى تقييماً.
    pub fn discover_company(
        kind: MediaKind,
        company_id: i64,
        sort_by: &str,
        min_votes: i64,
        api_key: &Secret,
        language: &str,
    ) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "tv",
        };
        let mut spec = with_key(&format!("/discover/{segment}"), api_key, language);
        spec.url.push_str(&format!(
            "&with_companies={company_id}&sort_by={}&vote_count.gte={min_votes}",
            percent_encode(sort_by)
        ));
        spec
    }

    /// اكتشاف أعمال شبكة/قناة (مسلسلات فقط في TMDB).
    pub fn discover_network(
        network_id: i64,
        sort_by: &str,
        min_votes: i64,
        api_key: &Secret,
        language: &str,
    ) -> RequestSpec {
        let mut spec = with_key("/discover/tv", api_key, language);
        spec.url.push_str(&format!(
            "&with_networks={network_id}&sort_by={}&vote_count.gte={min_votes}",
            percent_encode(sort_by)
        ));
        spec
    }

    pub fn trending(kind: MediaKind, api_key: &Secret, language: &str) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "tv",
        };
        with_key(&format!("/trending/{segment}/week"), api_key, language)
    }

    /// بحث بمعرّف خارجي (IMDb/TVDB) لربط الخدمات ببعضها.
    pub fn find_by_external_id(
        external_id: &str,
        source: &str,
        api_key: &Secret,
        language: &str,
    ) -> RequestSpec {
        let mut spec = with_key(
            &format!("/find/{}", percent_encode(external_id)),
            api_key,
            language,
        );
        spec.url.push_str("&external_source=");
        spec.url.push_str(&percent_encode(source));
        spec
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Title {
        pub tmdb_id: i64,
        pub kind: Option<MediaKind>,
        pub title: String,
        pub original_title: Option<String>,
        pub overview: Option<String>,
        pub poster_path: Option<String>,
        pub backdrop_path: Option<String>,
        /// سنة الإصدار/أول عرض.
        pub year: Option<i64>,
        pub vote_average: Option<f64>,
        pub vote_count: Option<i64>,
        pub genre_ids: Vec<i64>,
        /// شعبية TMDB إن وُجدت (ترتيب «اشتهر بـ» للممثل).
        pub popularity: Option<f64>,
    }

    fn year_of(date: Option<&str>) -> Option<i64> {
        date.and_then(|d| d.get(..4)).and_then(|y| y.parse().ok())
    }

    /// تحليل عنصر من نتائج بحث/رائج (فيلم أو مسلسل بحقول مختلفة).
    pub fn parse_title(item: &Json) -> Option<Title> {
        let kind = match json_str(item.get("media_type")).as_deref() {
            Some("movie") => Some(MediaKind::Movie),
            Some("tv") => Some(MediaKind::Series),
            _ => None,
        };
        Some(Title {
            tmdb_id: json_i64(item.get("id"))?,
            kind,
            title: json_str(item.get("title"))
                .or_else(|| json_str(item.get("name")))
                .unwrap_or_default(),
            original_title: json_str(item.get("original_title"))
                .or_else(|| json_str(item.get("original_name"))),
            overview: json_str(item.get("overview")),
            poster_path: json_str(item.get("poster_path")),
            backdrop_path: json_str(item.get("backdrop_path")),
            year: year_of(
                json_str(item.get("release_date"))
                    .or_else(|| json_str(item.get("first_air_date")))
                    .as_deref(),
            ),
            vote_average: item.get("vote_average").and_then(Json::as_f64),
            vote_count: json_i64(item.get("vote_count")),
            popularity: item.get("popularity").and_then(Json::as_f64),
            genre_ids: item
                .get("genre_ids")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(Json::as_i64)
                .collect(),
        })
    }

    pub fn parse_results(root: &Json) -> Vec<Title> {
        root.get("results")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(parse_title)
            .collect()
    }

    /// نتائج /find بمعرّف خارجي: أفلام أو مسلسلات أيّهما وُجد.
    pub fn parse_find_results(root: &Json) -> Vec<Title> {
        for key in ["movie_results", "tv_results"] {
            let titles: Vec<Title> = root
                .get(key)
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(parse_title)
                .collect();
            if !titles.is_empty() {
                return titles;
            }
        }
        Vec::new()
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct CastMember {
        pub tmdb_id: i64,
        pub name: String,
        pub character: Option<String>,
        pub profile_path: Option<String>,
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Company {
        pub tmdb_id: i64,
        pub name: String,
        pub logo_path: Option<String>,
    }

    /// تفاصيل عمل كاملة للإثراء (رد details مع append).
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Details {
        pub tmdb_id: i64,
        pub title: String,
        pub overview: Option<String>,
        pub poster_path: Option<String>,
        pub backdrop_path: Option<String>,
        /// شعار من images.logos: عربي ثم إنجليزي ثم أيّاً كان.
        pub logo_path: Option<String>,
        pub year: Option<i64>,
        pub vote_average: Option<f64>,
        pub vote_count: Option<i64>,
        pub genres: Vec<String>,
        /// مدة الفيلم أو متوسط الحلقة بالدقائق.
        pub runtime_minutes: Option<i64>,
        pub status: Option<String>,
        pub imdb_id: Option<String>,
        pub cast: Vec<CastMember>,
        pub directors: Vec<String>,
        pub writers: Vec<String>,
        /// قنوات المسلسل (networks) وشركات الإنتاج.
        pub networks: Vec<Company>,
        pub companies: Vec<Company>,
        pub similar: Vec<Title>,
    }

    fn parse_companies(value: Option<&Json>) -> Vec<Company> {
        value
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                Some(Company {
                    tmdb_id: json_i64(item.get("id")).unwrap_or(0),
                    name: json_str(item.get("name"))?,
                    logo_path: json_str(item.get("logo_path")),
                })
            })
            .collect()
    }

    fn pick_logo(root: &Json) -> Option<String> {
        let logos = root
            .get("images")
            .and_then(|i| i.get("logos"))
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        for lang in ["ar", "en"] {
            if let Some(path) = logos
                .iter()
                .find(|l| json_str(l.get("iso_639_1")).as_deref() == Some(lang))
                .and_then(|l| json_str(l.get("file_path")))
            {
                return Some(path);
            }
        }
        logos.first().and_then(|l| json_str(l.get("file_path")))
    }

    pub fn parse_details(root: &Json) -> Option<Details> {
        let credits = root.get("credits");
        let cast = credits
            .and_then(|c| c.get("cast"))
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                Some(CastMember {
                    tmdb_id: json_i64(item.get("id")).unwrap_or(0),
                    name: json_str(item.get("name"))?,
                    character: json_str(item.get("character")),
                    profile_path: json_str(item.get("profile_path")),
                })
            })
            .collect();
        let crew = credits
            .and_then(|c| c.get("crew"))
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        let crew_names = |jobs: &[&str]| -> Vec<String> {
            let mut names: Vec<String> = Vec::new();
            for item in crew {
                let job = json_str(item.get("job")).unwrap_or_default();
                if jobs.contains(&job.as_str()) {
                    if let Some(name) = json_str(item.get("name")) {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
            }
            names
        };
        let runtime = json_i64(root.get("runtime")).filter(|r| *r > 0).or_else(|| {
            root.get("episode_run_time")
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(Json::as_i64)
                .filter(|r| *r > 0)
        });
        Some(Details {
            tmdb_id: json_i64(root.get("id"))?,
            title: json_str(root.get("title"))
                .or_else(|| json_str(root.get("name")))
                .unwrap_or_default(),
            overview: json_str(root.get("overview")),
            poster_path: json_str(root.get("poster_path")),
            backdrop_path: json_str(root.get("backdrop_path")),
            logo_path: pick_logo(root),
            year: year_of(
                json_str(root.get("release_date"))
                    .or_else(|| json_str(root.get("first_air_date")))
                    .as_deref(),
            ),
            vote_average: root.get("vote_average").and_then(Json::as_f64),
            vote_count: json_i64(root.get("vote_count")),
            genres: root
                .get("genres")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(|g| json_str(g.get("name")))
                .collect(),
            runtime_minutes: runtime,
            status: json_str(root.get("status")),
            imdb_id: json_str(root.get("imdb_id")).or_else(|| {
                json_str(
                    root.get("external_ids")
                        .and_then(|e| e.get("imdb_id")),
                )
            }),
            cast,
            directors: crew_names(&["Director"]),
            writers: crew_names(&["Writer", "Screenplay", "Creator"]),
            networks: parse_companies(root.get("networks")),
            companies: parse_companies(root.get("production_companies")),
            similar: root
                .get("similar")
                .map(parse_results)
                .unwrap_or_default(),
        })
    }

    // ------------------------------------------ الممثل 1.6 والشركة 1.7

    /// نتيجة بحث شخص واحد لحلّ معرّف الممثل من اسمه.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct PersonHit {
        pub tmdb_id: i64,
        pub name: String,
        pub known_for_department: Option<String>,
        pub profile_path: Option<String>,
        pub popularity: Option<f64>,
    }

    pub fn parse_person_search(root: &Json) -> Vec<PersonHit> {
        root.get("results")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                Some(PersonHit {
                    tmdb_id: json_i64(item.get("id"))?,
                    name: json_str(item.get("name"))?,
                    known_for_department: json_str(item.get("known_for_department")),
                    profile_path: json_str(item.get("profile_path")),
                    popularity: item.get("popularity").and_then(Json::as_f64),
                })
            })
            .collect()
    }

    /// عمل واحد في combined_credits للممثل (تمثيلاً أو طاقماً).
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct PersonCredit {
        pub title: Title,
        /// الشخصية (cast) أو الوظيفة (crew) إن وُجدت.
        pub role: Option<String>,
    }

    /// صفحة الممثل كاملة: سيرة + combined_credits.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct PersonDetails {
        pub tmdb_id: i64,
        pub name: String,
        pub biography: Option<String>,
        pub birthday: Option<String>,
        pub deathday: Option<String>,
        pub place_of_birth: Option<String>,
        pub known_for_department: Option<String>,
        pub profile_path: Option<String>,
        pub also_known_as: Vec<String>,
        pub popularity: Option<f64>,
        pub credits: Vec<PersonCredit>,
    }

    pub fn parse_person(root: &Json) -> Option<PersonDetails> {
        let combined = root.get("combined_credits");
        let mut credits: Vec<PersonCredit> = Vec::new();
        for (key, role_key) in [("cast", "character"), ("crew", "job")] {
            for item in combined
                .and_then(|c| c.get(key))
                .and_then(Json::as_array)
                .unwrap_or(&[])
            {
                let Some(title) = parse_title(item) else {
                    continue;
                };
                if title.title.is_empty() {
                    continue;
                }
                // عمل واحد قد يتكرر بأدوار متعددة؛ أول ظهور يكفي
                // لصف «اشتهر بـ» حتى لا يتكرر البوستر.
                let duplicate = credits.iter().any(|c: &PersonCredit| {
                    c.title.tmdb_id == title.tmdb_id && c.title.kind == title.kind
                });
                if !duplicate {
                    credits.push(PersonCredit {
                        role: json_str(item.get(role_key)),
                        title,
                    });
                }
            }
        }
        Some(PersonDetails {
            tmdb_id: json_i64(root.get("id"))?,
            name: json_str(root.get("name")).unwrap_or_default(),
            biography: json_str(root.get("biography")),
            birthday: json_str(root.get("birthday")),
            deathday: json_str(root.get("deathday")),
            place_of_birth: json_str(root.get("place_of_birth")),
            known_for_department: json_str(root.get("known_for_department")),
            profile_path: json_str(root.get("profile_path")),
            also_known_as: root
                .get("also_known_as")
                .map(Json::as_string_vec)
                .unwrap_or_default(),
            popularity: root.get("popularity").and_then(Json::as_f64),
            credits,
        })
    }

    /// بيانات شركة إنتاج أو شبكة/قناة (الحقول المشتركة؛
    /// الوصف للشركة فقط والشركة الأم للشركة فقط).
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct OrgDetails {
        pub tmdb_id: i64,
        pub name: String,
        pub description: Option<String>,
        pub headquarters: Option<String>,
        pub homepage: Option<String>,
        pub logo_path: Option<String>,
        pub origin_country: Option<String>,
        pub parent_company: Option<String>,
    }

    pub fn parse_company(root: &Json) -> Option<OrgDetails> {
        Some(OrgDetails {
            tmdb_id: json_i64(root.get("id"))?,
            name: json_str(root.get("name")).unwrap_or_default(),
            description: json_str(root.get("description")),
            headquarters: json_str(root.get("headquarters")),
            homepage: json_str(root.get("homepage")),
            logo_path: json_str(root.get("logo_path")),
            origin_country: json_str(root.get("origin_country")),
            parent_company: root
                .get("parent_company")
                .and_then(|p| json_str(p.get("name"))),
        })
    }

    pub fn parse_network(root: &Json) -> Option<OrgDetails> {
        Some(OrgDetails {
            tmdb_id: json_i64(root.get("id"))?,
            name: json_str(root.get("name")).unwrap_or_default(),
            description: None,
            headquarters: json_str(root.get("headquarters")),
            homepage: json_str(root.get("homepage")),
            logo_path: json_str(root.get("logo_path")),
            origin_country: json_str(root.get("origin_country")),
            parent_company: None,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn person_company_network_urls() {
            let key = Secret::new("k");
            assert!(search_person("Ji Chang-wook", &key, "ar")
                .url
                .contains("/search/person?api_key=k&language=ar&query=Ji%20Chang-wook"));
            assert!(person(42, &key, "ar")
                .url
                .contains("/person/42?api_key=k&language=ar&append_to_response=combined_credits"));
            assert!(company(7, &key, "ar").url.contains("/company/7"));
            assert!(network(8, &key, "ar").url.contains("/network/8"));
            let discover = discover_company(
                MediaKind::Movie,
                7,
                "vote_average.desc",
                100,
                &key,
                "ar",
            );
            assert!(discover.url.contains(
                "/discover/movie?api_key=k&language=ar&with_companies=7\
                 &sort_by=vote_average.desc&vote_count.gte=100"
            ));
            let discover_tv =
                discover_network(8, "popularity.desc", 0, &key, "ar");
            assert!(discover_tv
                .url
                .contains("/discover/tv?api_key=k&language=ar&with_networks=8"));
        }

        #[test]
        fn person_search_and_details_parse() {
            let search = Json::parse(
                r#"{"results":[{"id":11,"name":"Ji Chang-wook",
                "known_for_department":"Acting","profile_path":"/p.jpg",
                "popularity":12.5},{"name":"بلا معرّف"}]}"#,
            )
            .expect("JSON صالح");
            let hits = parse_person_search(&search);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].tmdb_id, 11);
            assert_eq!(hits[0].popularity, Some(12.5));

            let root = Json::parse(
                r#"{"id":11,"name":"Ji Chang-wook","biography":"سيرة",
                "birthday":"1987-07-05","place_of_birth":"Anyang, South Korea",
                "known_for_department":"Acting","profile_path":"/p.jpg",
                "also_known_as":["지창욱"],"popularity":12.5,
                "combined_credits":{
                  "cast":[{"id":1,"media_type":"tv","name":"المعالج",
                    "character":"Seo Jung-hoo","first_air_date":"2014-12-08",
                    "poster_path":"/h.jpg","vote_average":8.6,"vote_count":500,
                    "popularity":30.0,"genre_ids":[18,9648]},
                   {"id":1,"media_type":"tv","name":"المعالج",
                    "character":"دور ثانٍ"}],
                  "crew":[{"id":2,"media_type":"movie","title":"فيلم",
                    "job":"Director","release_date":"2020-01-01"}]}}"#,
            )
            .expect("JSON صالح");
            let person = parse_person(&root).expect("شخص");
            assert_eq!(person.biography.as_deref(), Some("سيرة"));
            assert_eq!(person.birthday.as_deref(), Some("1987-07-05"));
            // التكرار بأدوار متعددة يُدمج في ظهور واحد.
            assert_eq!(person.credits.len(), 2);
            assert_eq!(person.credits[0].role.as_deref(), Some("Seo Jung-hoo"));
            assert_eq!(person.credits[0].title.kind, Some(MediaKind::Series));
            assert_eq!(person.credits[0].title.vote_count, Some(500));
            assert_eq!(person.credits[1].role.as_deref(), Some("Director"));
            assert_eq!(person.credits[1].title.kind, Some(MediaKind::Movie));
        }

        #[test]
        fn company_and_network_parse() {
            let company_root = Json::parse(
                r#"{"id":7,"name":"Studio","description":"وصف",
                "headquarters":"Seoul","homepage":"https://example.com",
                "logo_path":"/l.png","origin_country":"KR",
                "parent_company":{"id":9,"name":"Parent"}}"#,
            )
            .expect("JSON صالح");
            let company = parse_company(&company_root).expect("شركة");
            assert_eq!(company.description.as_deref(), Some("وصف"));
            assert_eq!(company.parent_company.as_deref(), Some("Parent"));
            assert_eq!(company.origin_country.as_deref(), Some("KR"));

            let network_root = Json::parse(
                r#"{"id":8,"name":"KBS2","headquarters":"Seoul",
                "logo_path":"/n.png","origin_country":"KR"}"#,
            )
            .expect("JSON صالح");
            let network = parse_network(&network_root).expect("شبكة");
            assert_eq!(network.name, "KBS2");
            assert_eq!(network.description, None);

            // discover يُحلَّل بمحلل النتائج القائم نفسه.
            let discover = Json::parse(
                r#"{"results":[{"id":3,"title":"عمل","release_date":"1999-05-01",
                "vote_average":9.0,"vote_count":2000,"genre_ids":[18],
                "poster_path":"/x.jpg","popularity":5.0}]}"#,
            )
            .expect("JSON صالح");
            let titles = parse_results(&discover);
            assert_eq!(titles[0].year, Some(1999));
            assert_eq!(titles[0].vote_count, Some(2000));
        }
    }
}

// ------------------------------------------------------------- MDBList

pub mod mdblist {
    use super::*;

    pub const API_BASE: &str = "https://api.mdblist.com";

    /// تقييمات عمل من مصادر متعددة بمعرّف IMDb أو TMDB.
    /// TODO(تحقق): استخدام موج لـMDBList (تقييمات؟ قوائم؟) ومفتاحه.
    pub fn ratings_by_imdb(imdb_id: &str, api_key: &Secret) -> RequestSpec {
        get(format!(
            "{API_BASE}/?apikey={}&i={}",
            percent_encode(api_key.expose()),
            percent_encode(imdb_id)
        ))
    }

    pub fn ratings_by_tmdb(kind: MediaKind, tmdb_id: i64, api_key: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "show",
        };
        get(format!(
            "{API_BASE}/tmdb/{segment}/{tmdb_id}?apikey={}",
            percent_encode(api_key.expose())
        ))
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Rating {
        pub source: String,
        pub value: Option<f64>,
        pub score: Option<f64>,
        pub votes: Option<i64>,
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Ratings {
        pub title: Option<String>,
        pub ids: MediaIds,
        pub ratings: Vec<Rating>,
    }

    pub fn parse_ratings(root: &Json) -> Ratings {
        Ratings {
            title: json_str(root.get("title")),
            ids: MediaIds {
                tmdb: json_i64(root.get("tmdbid")),
                imdb: json_str(root.get("imdbid")),
                tvdb: json_i64(root.get("tvdbid")),
                trakt: json_i64(root.get("traktid")),
                ..MediaIds::default()
            },
            ratings: root
                .get("ratings")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(|item| {
                    Some(Rating {
                        source: json_str(item.get("source"))?,
                        value: item.get("value").and_then(Json::as_f64),
                        score: item.get("score").and_then(Json::as_f64),
                        votes: json_i64(item.get("votes")),
                    })
                })
                .collect(),
        }
    }
}

// ------------------------------------------------------------- AniList

pub mod anilist {
    use super::*;

    pub const GRAPHQL_URL: &str = "https://graphql.anilist.co";

    /// استعلام بحث أنمي (GraphQL). الحقول بقدر ما تحتاجه البطاقات.
    /// TODO(تحقق): حقول موج الفعلية وترتيب النتائج ولغة العناوين.
    pub const SEARCH_QUERY: &str = "query ($search: String, $page: Int) { \
        Page(page: $page, perPage: 25) { media(search: $search, type: ANIME, \
        sort: SEARCH_MATCH) { id idMal title { romaji english native } \
        coverImage { large } bannerImage seasonYear averageScore genres \
        episodes format status description(asHtml: false) } } }";

    pub const MEDIA_QUERY: &str = "query ($id: Int) { Media(id: $id, type: ANIME) { \
        id idMal title { romaji english native } coverImage { extraLarge } \
        bannerImage seasonYear averageScore genres episodes duration format \
        status description(asHtml: false) } }";

    fn graphql(query: &str, variables_json: &str, access_token: Option<&Secret>) -> RequestSpec {
        let body = format!(
            "{{\"query\":\"{}\",\"variables\":{variables_json}}}",
            json_escape(query)
        );
        let mut spec = post_json(GRAPHQL_URL.to_owned(), body);
        spec.headers
            .push(("Accept".to_owned(), "application/json".to_owned()));
        if let Some(token) = access_token {
            spec.headers.push((
                "Authorization".to_owned(),
                format!("Bearer {}", token.expose()),
            ));
        }
        spec
    }

    pub fn search(query: &str, page: u32) -> RequestSpec {
        search_with_token(query, page, None)
    }

    /// بحث برمز مستخدم اختياري؛ بلا رمز يعمل GraphQL العام.
    pub fn search_with_token(
        query: &str,
        page: u32,
        access_token: Option<&Secret>,
    ) -> RequestSpec {
        graphql(
            SEARCH_QUERY,
            &format!("{{\"search\":\"{}\",\"page\":{page}}}", json_escape(query)),
            access_token,
        )
    }

    pub fn media(anilist_id: i64) -> RequestSpec {
        media_with_token(anilist_id, None)
    }

    pub fn media_with_token(
        anilist_id: i64,
        access_token: Option<&Secret>,
    ) -> RequestSpec {
        graphql(
            MEDIA_QUERY,
            &format!("{{\"id\":{anilist_id}}}"),
            access_token,
        )
    }

    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct AnimeTitle {
        pub anilist_id: i64,
        pub mal_id: Option<i64>,
        pub title_romaji: Option<String>,
        pub title_english: Option<String>,
        pub title_native: Option<String>,
        pub cover_url: Option<String>,
        pub banner_url: Option<String>,
        pub year: Option<i64>,
        /// متوسط التقييم من 100 كما ترسله AniList.
        pub average_score: Option<i64>,
        pub genres: Vec<String>,
        pub episodes: Option<i64>,
        pub format: Option<String>,
        pub status: Option<String>,
        pub description: Option<String>,
    }

    impl AnimeTitle {
        /// العنوان المعروض: الإنجليزي ثم الروماجي ثم الأصلي.
        /// TODO(تحقق): أولوية عناوين الأنمي في موج.
        pub fn display_title(&self) -> &str {
            self.title_english
                .as_deref()
                .or(self.title_romaji.as_deref())
                .or(self.title_native.as_deref())
                .unwrap_or_default()
        }
    }

    pub fn parse_media(item: &Json) -> Option<AnimeTitle> {
        let title = item.get("title");
        Some(AnimeTitle {
            anilist_id: json_i64(item.get("id"))?,
            mal_id: json_i64(item.get("idMal")),
            title_romaji: json_str(title.and_then(|t| t.get("romaji"))),
            title_english: json_str(title.and_then(|t| t.get("english"))),
            title_native: json_str(title.and_then(|t| t.get("native"))),
            cover_url: json_str(
                item.get("coverImage")
                    .and_then(|c| c.get("extraLarge").or_else(|| c.get("large"))),
            ),
            banner_url: json_str(item.get("bannerImage")),
            year: json_i64(item.get("seasonYear")),
            average_score: json_i64(item.get("averageScore")),
            genres: item
                .get("genres")
                .map(Json::as_string_vec)
                .unwrap_or_default(),
            episodes: json_i64(item.get("episodes")),
            format: json_str(item.get("format")),
            status: json_str(item.get("status")),
            description: json_str(item.get("description")),
        })
    }

    /// عمل واحد من غلاف GraphQL (`data.Media`).
    pub fn parse_media_root(root: &Json) -> Option<AnimeTitle> {
        parse_media(root.get("data")?.get("Media")?)
    }

    /// نتائج بحث من غلاف GraphQL (`data.Page.media`).
    pub fn parse_search_results(root: &Json) -> Vec<AnimeTitle> {
        root.get("data")
            .and_then(|d| d.get("Page"))
            .and_then(|p| p.get("media"))
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(parse_media)
            .collect()
    }
}

// --------------------------------------------------------------- Trakt

pub mod trakt {
    use super::*;

    pub const API_BASE: &str = "https://api.trakt.tv";

    fn headers(client_id: &Secret, access_token: Option<&Secret>) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("trakt-api-version".to_owned(), "2".to_owned()),
            ("trakt-api-key".to_owned(), client_id.expose().to_owned()),
        ];
        if let Some(token) = access_token {
            headers.push((
                "Authorization".to_owned(),
                format!("Bearer {}", token.expose()),
            ));
        }
        headers
    }

    fn request(
        method: HttpMethod,
        path: &str,
        client_id: &Secret,
        access_token: Option<&Secret>,
        body: Option<String>,
    ) -> RequestSpec {
        RequestSpec {
            method,
            url: format!("{API_BASE}{path}"),
            headers: headers(client_id, access_token),
            body,
        }
    }

    pub fn search(kind: MediaKind, query: &str, client_id: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "show",
        };
        request(
            HttpMethod::Get,
            &format!("/search/{segment}?query={}", percent_encode(query)),
            client_id,
            None,
            None,
        )
    }

    /// مكتبة/سجل المستخدم (تتطلب رمز وصول OAuth).
    /// TODO(تحقق): تدفق OAuth في موج (جهاز؟ متصفح؟) وحفظ الرموز.
    pub fn sync_history(kind: MediaKind, client_id: &Secret, token: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movies",
            MediaKind::Series | MediaKind::Anime => "shows",
        };
        request(
            HttpMethod::Get,
            &format!("/sync/history/{segment}?limit=100"),
            client_id,
            Some(token),
            None,
        )
    }

    pub fn sync_watchlist(kind: MediaKind, client_id: &Secret, token: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movies",
            MediaKind::Series | MediaKind::Anime => "shows",
        };
        request(
            HttpMethod::Get,
            &format!("/sync/watchlist/{segment}"),
            client_id,
            Some(token),
            None,
        )
    }

    /// جسم scrobble لبدء/إيقاف/إنهاء مشاهدة (النسبة 0..100).
    pub fn scrobble_body(kind: MediaKind, ids: &MediaIds, progress_percent: f64) -> String {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "episode",
        };
        format!(
            "{{\"{segment}\":{{\"ids\":{}}},\"progress\":{:.2}}}",
            ids_json(ids),
            progress_percent.clamp(0.0, 100.0)
        )
    }

    pub fn scrobble_start(
        kind: MediaKind,
        ids: &MediaIds,
        progress_percent: f64,
        client_id: &Secret,
        token: &Secret,
    ) -> RequestSpec {
        request(
            HttpMethod::Post,
            "/scrobble/start",
            client_id,
            Some(token),
            Some(scrobble_body(kind, ids, progress_percent)),
        )
    }

    fn ids_json(ids: &MediaIds) -> String {
        let mut parts = Vec::new();
        if let Some(trakt) = ids.trakt {
            parts.push(format!("\"trakt\":{trakt}"));
        }
        if let Some(tmdb) = ids.tmdb {
            parts.push(format!("\"tmdb\":{tmdb}"));
        }
        if let Some(imdb) = &ids.imdb {
            parts.push(format!("\"imdb\":\"{}\"", json_escape(imdb)));
        }
        if let Some(tvdb) = ids.tvdb {
            parts.push(format!("\"tvdb\":{tvdb}"));
        }
        format!("{{{}}}", parts.join(","))
    }

    /// فعل scrobble: بدء/استئناف، إيقاف مؤقت، إيقاف/انتهاء.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ScrobbleAction {
        Start,
        Pause,
        Stop,
    }

    impl ScrobbleAction {
        pub fn segment(self) -> &'static str {
            match self {
                ScrobbleAction::Start => "start",
                ScrobbleAction::Pause => "pause",
                ScrobbleAction::Stop => "stop",
            }
        }
    }

    /// جسم scrobble كامل: فيلم بمعرّفاته، أو مسلسل/أنمي
    /// بمعرّفات العرض + موسم/رقم الحلقة إن عُرفا (بدونهما
    /// يرفض Trakt حلقة مجهولة؛ يُرسل العرض وحده محاولة أخيرة).
    pub fn scrobble_body_full(
        kind: MediaKind,
        ids: &MediaIds,
        season_episode: Option<(i64, i64)>,
        progress_percent: f64,
    ) -> String {
        let progress = progress_percent.clamp(0.0, 100.0);
        match (kind, season_episode) {
            (MediaKind::Movie, _) => format!(
                "{{\"movie\":{{\"ids\":{}}},\"progress\":{progress:.2}}}",
                ids_json(ids)
            ),
            (_, Some((season, number))) => format!(
                "{{\"show\":{{\"ids\":{}}},\"episode\":{{\"season\":{season},\"number\":{number}}},\"progress\":{progress:.2}}}",
                ids_json(ids)
            ),
            (_, None) => format!(
                "{{\"show\":{{\"ids\":{}}},\"progress\":{progress:.2}}}",
                ids_json(ids)
            ),
        }
    }

    pub fn scrobble(
        action: ScrobbleAction,
        kind: MediaKind,
        ids: &MediaIds,
        season_episode: Option<(i64, i64)>,
        progress_percent: f64,
        client_id: &Secret,
        token: &Secret,
    ) -> RequestSpec {
        request(
            HttpMethod::Post,
            &format!("/scrobble/{}", action.segment()),
            client_id,
            Some(token),
            Some(scrobble_body_full(kind, ids, season_episode, progress_percent)),
        )
    }

    /// جلسات تقدم محفوظة (استئناف عبر الأجهزة).
    pub fn sync_playback(kind: MediaKind, client_id: &Secret, token: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movies",
            MediaKind::Series | MediaKind::Anime => "episodes",
        };
        request(
            HttpMethod::Get,
            &format!("/sync/playback/{segment}"),
            client_id,
            Some(token),
            None,
        )
    }

    /// عنصر تقدم مقروء من sync/playback.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct PlaybackItem {
        pub kind: Option<MediaKind>,
        pub title: String,
        pub ids: MediaIds,
        pub season_episode: Option<(i64, i64)>,
        /// نسبة 0..100 كما أرسلها Trakt.
        pub progress_percent: f64,
        /// مدة بالدقائق إن وُجدت في الرد (extended)؛ غالباً غائبة.
        pub runtime_minutes: Option<i64>,
    }

    pub fn parse_playback(root: &Json) -> Vec<PlaybackItem> {
        root.as_array()
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                let progress = item.get("progress").and_then(Json::as_f64)?;
                if let Some(movie) = item.get("movie") {
                    return Some(PlaybackItem {
                        kind: Some(MediaKind::Movie),
                        title: json_str(movie.get("title")).unwrap_or_default(),
                        ids: parse_ids(movie),
                        season_episode: None,
                        progress_percent: progress,
                        runtime_minutes: json_i64(movie.get("runtime")),
                    });
                }
                let show = item.get("show")?;
                let episode = item.get("episode");
                Some(PlaybackItem {
                    kind: Some(MediaKind::Series),
                    title: json_str(show.get("title")).unwrap_or_default(),
                    ids: parse_ids(show),
                    season_episode: episode.and_then(|e| {
                        Some((json_i64(e.get("season"))?, json_i64(e.get("number"))?))
                    }),
                    progress_percent: progress,
                    runtime_minutes: episode
                        .and_then(|e| json_i64(e.get("runtime")))
                        .or_else(|| json_i64(show.get("runtime"))),
                })
            })
            .collect()
    }

    /// معرّفات من كائن `ids` في ردود Trakt.
    pub fn parse_ids(item: &Json) -> MediaIds {
        let ids = item.get("ids").unwrap_or(item);
        MediaIds {
            trakt: json_i64(ids.get("trakt")),
            tmdb: json_i64(ids.get("tmdb")),
            imdb: json_str(ids.get("imdb")),
            tvdb: json_i64(ids.get("tvdb")),
            ..MediaIds::default()
        }
    }

    // --- OAuth جهاز (وثائق Trakt العامة، تحقق 2026-12-18) ---
    // كل مسارات OAuth على auth.trakt.tv لا api.trakt.tv.
    // client_secret مهمل رسمياً لتسجيل دخول المستخدم واختياري
    // في الأجسام؛ يُرسل فقط إن أدخله المستخدم وحفظه (تسجيلات
    // قديمة قد تتوقعه)، ولا يُدمج في الكود أبداً.

    pub const AUTH_BASE: &str = "https://auth.trakt.tv";
    /// redirect_uri التقليدي لتطبيقات الجهاز؛ يُرسل مع التجديد
    /// كما في وثائق/عملاء Trakt التاريخيين (قد يلزم أن يطابق
    /// تسجيل تطبيق المستخدم؛ غير مؤكد للمسار الجديد).
    pub const DEVICE_REDIRECT_URI: &str = "urn:ietf:wg:oauth:2.0:oob";

    fn oauth_post(path: &str, body: String, client_id: &Secret) -> RequestSpec {
        RequestSpec {
            method: HttpMethod::Post,
            url: format!("{AUTH_BASE}{path}"),
            headers: headers(client_id, None),
            body: Some(body),
        }
    }

    fn secret_field(name: &str, secret: Option<&Secret>) -> String {
        match secret.filter(|s| !s.is_empty()) {
            Some(secret) => format!(",\"{name}\":\"{}\"", json_escape(secret.expose())),
            None => String::new(),
        }
    }

    /// بدء تدفق الجهاز: يعيد device/user code ورابط التحقق.
    pub fn device_code_request(client_id: &Secret) -> RequestSpec {
        oauth_post(
            "/oauth/device/code",
            format!(
                "{{\"client_id\":\"{}\"}}",
                json_escape(client_id.expose())
            ),
            client_id,
        )
    }

    /// استطلاع رمز الجهاز؛ النجاح 200 برموز، والانتظار 400.
    pub fn device_token_request(
        device_code: &Secret,
        client_id: &Secret,
        client_secret: Option<&Secret>,
    ) -> RequestSpec {
        oauth_post(
            "/oauth/device/token",
            format!(
                "{{\"code\":\"{}\",\"client_id\":\"{}\"{}}}",
                json_escape(device_code.expose()),
                json_escape(client_id.expose()),
                secret_field("client_secret", client_secret)
            ),
            client_id,
        )
    }

    /// تجديد رمز الوصول؛ refresh أحادي الاستعمال عند Trakt:
    /// الرد يحمل refresh جديداً يجب أن يحل محل المحفوظ فوراً.
    pub fn refresh_request(
        refresh_token: &Secret,
        client_id: &Secret,
        client_secret: Option<&Secret>,
    ) -> RequestSpec {
        oauth_post(
            "/oauth/token",
            format!(
                "{{\"refresh_token\":\"{}\",\"client_id\":\"{}\",\
                 \"grant_type\":\"refresh_token\",\
                 \"redirect_uri\":\"{DEVICE_REDIRECT_URI}\"{}}}",
                json_escape(refresh_token.expose()),
                json_escape(client_id.expose()),
                secret_field("client_secret", client_secret)
            ),
            client_id,
        )
    }

    /// تصنيف رمز HTTP لاستطلاع الجهاز كما توثقه Trakt.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DevicePollStatus {
        Pending,
        SlowDown,
        Expired,
        Denied,
        AlreadyUsed,
        InvalidCode,
        Other(u16),
    }

    pub fn classify_device_poll_status(code: u16) -> DevicePollStatus {
        match code {
            400 => DevicePollStatus::Pending,
            429 => DevicePollStatus::SlowDown,
            410 => DevicePollStatus::Expired,
            418 => DevicePollStatus::Denied,
            409 => DevicePollStatus::AlreadyUsed,
            404 => DevicePollStatus::InvalidCode,
            other => DevicePollStatus::Other(other),
        }
    }
}

// --------------------------------------------------------------- Simkl

pub mod simkl {
    use super::*;

    pub const API_BASE: &str = "https://api.simkl.com";

    fn with_client(path: &str, client_id: &Secret) -> String {
        let separator = if path.contains('?') { '&' } else { '?' };
        format!(
            "{API_BASE}{path}{separator}client_id={}",
            percent_encode(client_id.expose())
        )
    }

    pub fn search(kind: MediaKind, query: &str, client_id: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series => "tv",
            MediaKind::Anime => "anime",
        };
        get(with_client(
            &format!("/search/{segment}?q={}", percent_encode(query)),
            client_id,
        ))
    }

    /// كل عناصر مكتبة المستخدم (تتطلب رمز وصول).
    /// TODO(تحقق): تدفق OAuth في موج واستخدام قائمة مشاهدة Simkl
    /// كمصدر مكتبة (mawj-2: «قائمة مشاهدة Simkl»).
    pub fn sync_all_items(client_id: &Secret, token: &Secret) -> RequestSpec {
        let mut spec = get(with_client("/sync/all-items/", client_id));
        spec.headers.push((
            "Authorization".to_owned(),
            format!("Bearer {}", token.expose()),
        ));
        spec
    }

    /// جسم check-in عند بدء مشاهدة فيلم/حلقة.
    pub fn checkin_body(kind: MediaKind, ids: &MediaIds) -> String {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series | MediaKind::Anime => "show",
        };
        let mut parts = Vec::new();
        if let Some(simkl) = ids.simkl {
            parts.push(format!("\"simkl\":{simkl}"));
        }
        if let Some(tmdb) = ids.tmdb {
            parts.push(format!("\"tmdb\":{tmdb}"));
        }
        if let Some(imdb) = &ids.imdb {
            parts.push(format!("\"imdb\":\"{}\"", json_escape(imdb)));
        }
        if let Some(anilist) = ids.anilist {
            parts.push(format!("\"anilist\":{anilist}"));
        }
        format!("{{\"{segment}\":{{\"ids\":{{{}}}}}}}", parts.join(","))
    }

    pub fn checkin(
        kind: MediaKind,
        ids: &MediaIds,
        client_id: &Secret,
        token: &Secret,
    ) -> RequestSpec {
        let mut spec = post_json(
            with_client("/scrobble/checkin", client_id),
            checkin_body(kind, ids),
        );
        spec.headers.push((
            "Authorization".to_owned(),
            format!("Bearer {}", token.expose()),
        ));
        spec
    }

    /// جسم scrobble: فيلم، أو عرض/أنمي + حلقة (موسم/رقم).
    /// الأنمي عند Simkl مفتاحه `anime` لا `show`.
    pub fn scrobble_body(
        kind: MediaKind,
        ids: &MediaIds,
        season_episode: Option<(i64, i64)>,
        progress_percent: f64,
    ) -> String {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series => "show",
            MediaKind::Anime => "anime",
        };
        let mut parts = Vec::new();
        if let Some(simkl) = ids.simkl {
            parts.push(format!("\"simkl\":{simkl}"));
        }
        if let Some(tmdb) = ids.tmdb {
            parts.push(format!("\"tmdb\":{tmdb}"));
        }
        if let Some(imdb) = &ids.imdb {
            parts.push(format!("\"imdb\":\"{}\"", json_escape(imdb)));
        }
        if let Some(anilist) = ids.anilist {
            parts.push(format!("\"anilist\":{anilist}"));
        }
        if let Some(mal) = ids.mal {
            parts.push(format!("\"mal\":{mal}"));
        }
        let episode = match (kind, season_episode) {
            (MediaKind::Movie, _) | (_, None) => String::new(),
            (_, Some((season, number))) => {
                format!(",\"episode\":{{\"season\":{season},\"number\":{number}}}")
            }
        };
        format!(
            "{{\"{segment}\":{{\"ids\":{{{}}}}}{episode},\"progress\":{:.2}}}",
            parts.join(","),
            progress_percent.clamp(0.0, 100.0)
        )
    }

    /// scrobble بفعل start/pause/stop (نفس مقاطع Trakt).
    pub fn scrobble(
        action: super::trakt::ScrobbleAction,
        kind: MediaKind,
        ids: &MediaIds,
        season_episode: Option<(i64, i64)>,
        progress_percent: f64,
        client_id: &Secret,
        token: &Secret,
    ) -> RequestSpec {
        let mut spec = post_json(
            with_client(&format!("/scrobble/{}", action.segment()), client_id),
            scrobble_body(kind, ids, season_episode, progress_percent),
        );
        spec.headers.push((
            "Authorization".to_owned(),
            format!("Bearer {}", token.expose()),
        ));
        spec
    }

    /// جلسات تقدم محفوظة؛ النوع movies/shows/anime.
    pub fn sync_playback(kind: MediaKind, client_id: &Secret, token: &Secret) -> RequestSpec {
        let segment = match kind {
            MediaKind::Movie => "movies",
            MediaKind::Series => "shows",
            MediaKind::Anime => "anime",
        };
        let mut spec = get(with_client(&format!("/sync/playback/{segment}"), client_id));
        spec.headers.push((
            "Authorization".to_owned(),
            format!("Bearer {}", token.expose()),
        ));
        spec
    }

    /// قراءة دفاعية لرد sync/playback في Simkl: عناصر تحمل
    /// progress وكائن movie/show/anime بمعرّفاته وحلقة اختيارية.
    pub fn parse_playback(
        root: &Json,
        kind: MediaKind,
    ) -> Vec<super::trakt::PlaybackItem> {
        let segment = match kind {
            MediaKind::Movie => "movie",
            MediaKind::Series => "show",
            MediaKind::Anime => "anime",
        };
        root.as_array()
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                let progress = item.get("progress").and_then(Json::as_f64)?;
                let media = item.get(segment).or_else(|| item.get("show"))?;
                let episode = item.get("episode");
                Some(super::trakt::PlaybackItem {
                    kind: Some(kind),
                    title: json_str(media.get("title")).unwrap_or_default(),
                    ids: parse_ids(media),
                    season_episode: episode.and_then(|e| {
                        Some((
                            json_i64(e.get("season")).unwrap_or(1),
                            json_i64(e.get("number"))
                                .or_else(|| json_i64(e.get("episode")))?,
                        ))
                    }),
                    progress_percent: progress,
                    runtime_minutes: json_i64(media.get("runtime"))
                        .or_else(|| json_i64(item.get("runtime"))),
                })
            })
            .collect()
    }

    /// معرّفات من كائن `ids` في ردود Simkl.
    pub fn parse_ids(item: &Json) -> MediaIds {
        let ids = item.get("ids").unwrap_or(item);
        MediaIds {
            simkl: json_i64(ids.get("simkl")).or_else(|| json_i64(ids.get("simkl_id"))),
            tmdb: json_i64(ids.get("tmdb")),
            imdb: json_str(ids.get("imdb")),
            tvdb: json_i64(ids.get("tvdb")),
            anilist: json_i64(ids.get("anilist")),
            mal: json_i64(ids.get("mal")),
            ..MediaIds::default()
        }
    }

    // --- OAuth جهاز (وثائق Simkl العامة، تحقق 2026-12-18) ---
    // تسجيل المستخدم إما AUTH V2 (RFC 8628، refresh منزلق
    // 180 يوماً، وصول 7 أيام) أو V1 PIN (بلا refresh، رمز
    // طويل العمر ~5 سنوات، إيقاف V1 متوقع ~أبريل 2027)؛
    // التسجيل الواحد لا يعمل على المسارين، فالطبقة الأعلى
    // تجرّب V2 ثم تتراجع إلى PIN عند رفض التسجيل. لا سر
    // مدمجاً: client_secret اختياري لتسجيلات الخادم فقط
    // ويُرسل إن أدخله المستخدم. نطاق الكتابة إلزامي صراحة
    // وإلا جاء الرمز قراءة فقط وفشل scrobble لاحقاً.
    pub const OAUTH_SCOPE: &str = "media:read media:write";

    fn secret_field(name: &str, secret: Option<&Secret>) -> String {
        match secret.filter(|s| !s.is_empty()) {
            Some(secret) => format!(",\"{name}\":\"{}\"", json_escape(secret.expose())),
            None => String::new(),
        }
    }

    /// بدء جهاز V2: POST /oauth2/device (JSON مقبول كما في
    /// /oauth2/token الموثق؛ افتراض موثّق لنهاية الجهاز).
    pub fn device_code_request(client_id: &Secret) -> RequestSpec {
        post_json(
            format!("{API_BASE}/oauth2/device"),
            format!(
                "{{\"client_id\":\"{}\",\"scope\":\"{OAUTH_SCOPE}\"}}",
                json_escape(client_id.expose())
            ),
        )
    }

    /// استطلاع جهاز V2 عند /oauth2/token بمنحة device_code؛
    /// الانتظار/الإبطاء/الانتهاء كلها 400 بجسم error لا يصلنا
    /// عبر core-net (رمز HTTP فقط)، فالمهلة هي الحكم.
    pub fn device_token_request(
        device_code: &Secret,
        client_id: &Secret,
        client_secret: Option<&Secret>,
    ) -> RequestSpec {
        post_json(
            format!("{API_BASE}/oauth2/token"),
            format!(
                "{{\"grant_type\":\"urn:ietf:params:oauth:grant-type:device_code\",\
                 \"device_code\":\"{}\",\"client_id\":\"{}\"{}}}",
                json_escape(device_code.expose()),
                json_escape(client_id.expose()),
                secret_field("client_secret", client_secret)
            ),
        )
    }

    /// تجديد V2؛ refresh نفسه يُعاد بنافذة منزلقة، ورمز
    /// الوصول السابق يبطل فور نجاح التجديد.
    pub fn refresh_request(
        refresh_token: &Secret,
        client_id: &Secret,
        client_secret: Option<&Secret>,
    ) -> RequestSpec {
        post_json(
            format!("{API_BASE}/oauth2/token"),
            format!(
                "{{\"grant_type\":\"refresh_token\",\"refresh_token\":\"{}\",\
                 \"client_id\":\"{}\"{}}}",
                json_escape(refresh_token.expose()),
                json_escape(client_id.expose()),
                secret_field("client_secret", client_secret)
            ),
        )
    }

    /// بدء PIN لـV1: GET /oauth/pin?client_id=… (بلا سر).
    pub fn pin_code_request(client_id: &Secret) -> RequestSpec {
        get(with_client("/oauth/pin", client_id))
    }

    /// استطلاع PIN لـV1 برمز المستخدم نفسه.
    pub fn pin_poll_request(user_code: &str, client_id: &Secret) -> RequestSpec {
        get(with_client(
            &format!("/oauth/pin/{}", percent_encode(user_code)),
            client_id,
        ))
    }

    /// نتيجة استطلاع PIN دفاعية الصيغة: رمز وصول = نجاح؛
    /// رد يحمل device_code = الرمز الأصلي ذهب (انتهى/استُهلك،
    /// كما تحذّر الوثائق)؛ غير ذلك انتظار.
    #[derive(Debug, Clone, PartialEq)]
    pub enum PinPoll {
        Authorized(OAuthTokens),
        Pending,
        Gone,
    }

    pub fn parse_pin_poll(root: &Json) -> PinPoll {
        if let Some(tokens) = parse_oauth_tokens(root) {
            return PinPoll::Authorized(tokens);
        }
        if root.get("device_code").is_some() && root.get("user_code").is_some() {
            return PinPoll::Gone;
        }
        PinPoll::Pending
    }
}


/// Gemini بمفتاح المستخدم، مطفأ افتراضياً (المرحلة 8).
/// لا مفتاح مدمج أبداً؛ التفعيل قرار المستخدم بعد إدخال مفتاحه.
/// TODO(تحقق): نموذج موج ونهايته الدقيقة من كود موج؛ الافتراضي
/// هنا قابل للضبط ولا يُدّعى أنه نموذج موج.
pub mod gemini {
    use super::{json_escape, post_json, Json, RequestSpec, Secret};

    pub const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";
    pub const MODEL_CHAIN: &[&str] = &[
        "gemini-3.5-flash-lite",
        "gemini-flash-lite-latest",
        "gemini-flash-latest",
        "gemini-2.5-flash-lite",
    ];
    pub const ENABLED_BY_DEFAULT: bool = false;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GeminiConfig {
        pub enabled: bool,
        pub model: String,
    }

    impl Default for GeminiConfig {
        fn default() -> Self {
            GeminiConfig {
                enabled: ENABLED_BY_DEFAULT,
                model: DEFAULT_MODEL.to_owned(),
            }
        }
    }

    /// طلب توليد نص؛ يعيد None إن كانت الميزة مطفأة أو المفتاح فارغاً.
    pub fn generate(
        config: &GeminiConfig,
        api_key: &Secret,
        prompt: &str,
    ) -> Option<RequestSpec> {
        if !config.enabled || api_key.is_empty() || prompt.trim().is_empty() {
            return None;
        }
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
            config.model
        );
        let body = format!(
            "{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}}]}}]}}",
            json_escape(prompt)
        );
        let mut spec = post_json(url, body);
        spec.headers
            .push(("x-goog-api-key".to_owned(), api_key.expose().to_owned()));
        Some(spec)
    }

    /// استخراج نص الرد من candidates[0].content.parts[].text.
    pub fn parse_text(root: &Json) -> Option<String> {
        let parts = root
            .get("candidates")?
            .as_array()?
            .first()?
            .get("content")?
            .get("parts")?
            .as_array()?;
        let text: Vec<&str> = parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Json::as_str))
            .collect();
        if text.is_empty() {
            None
        } else {
            Some(text.concat())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_urls_are_redacted_in_debug() {
        let key = Secret::new("super-secret-key");
        assert_eq!(format!("{key:?}"), "Secret(***)");
        let spec = tmdb::search(MediaKind::Series, "المعالج", &key, "ar-SA");
        let debug = format!("{spec:?}");
        assert!(!debug.contains("super-secret-key"), "{debug}");
        assert!(spec.url.contains("api_key=super-secret-key"));
        assert!(spec.url.contains("/search/tv"));
        assert_eq!(
            redact_url("https://x/?apikey=abc&q=hi"),
            "https://x/?apikey=***&q=hi"
        );
    }

    #[test]
    fn tmdb_urls_and_parsing() {
        let key = Secret::new("k");
        assert_eq!(
            tmdb::image_url("/abc.jpg", "w500"),
            "https://image.tmdb.org/t/p/w500/abc.jpg"
        );
        let spec = tmdb::season(123, 1, &key, "ar");
        assert!(spec.url.contains("/tv/123/season/1"));
        let root = Json::parse(
            r#"{"results":[{"id":1,"media_type":"tv","name":"المعالج",
            "original_name":"Healer","first_air_date":"2014-12-08",
            "vote_average":8.4,"genre_ids":[18,9648],"poster_path":"/p.jpg"}]}"#,
        )
        .expect("JSON صالح");
        let titles = tmdb::parse_results(&root);
        assert_eq!(titles[0].title, "المعالج");
        assert_eq!(titles[0].year, Some(2014));
        assert_eq!(titles[0].kind, Some(MediaKind::Series));
        assert_eq!(titles[0].genre_ids, vec![18, 9648]);
    }

    #[test]
    fn mdblist_ratings_parse() {
        let key = Secret::new("k");
        assert!(mdblist::ratings_by_tmdb(MediaKind::Series, 9, &key)
            .url
            .contains("/tmdb/show/9"));
        let root = Json::parse(
            r#"{"title":"Healer","imdbid":"tt4008858","tmdbid":61462,
            "ratings":[{"source":"imdb","value":8.4,"score":84,"votes":1000},
            {"source":"tmdb","value":8.6}]}"#,
        )
        .expect("JSON صالح");
        let ratings = mdblist::parse_ratings(&root);
        assert_eq!(ratings.ids.imdb.as_deref(), Some("tt4008858"));
        assert_eq!(ratings.ratings.len(), 2);
        assert_eq!(ratings.ratings[0].votes, Some(1000));
    }

    #[test]
    fn anilist_graphql_and_parsing() {
        let spec = anilist::search("Healer \"x\"", 1);
        assert_eq!(spec.method, HttpMethod::Post);
        let body = spec.body.expect("جسم GraphQL");
        // الجسم نفسه JSON صالح رغم علامات التنصيص في الاستعلام.
        let parsed = Json::parse(&body).expect("جسم JSON صالح");
        assert!(parsed.get("query").and_then(Json::as_str).is_some());
        let root = Json::parse(
            r#"{"data":{"Page":{"media":[{"id":1,"idMal":2,
            "title":{"romaji":"X","english":"Y","native":"Z"},
            "seasonYear":2014,"averageScore":84,"genres":["Drama"],
            "episodes":20,"coverImage":{"large":"https://example.com/c.jpg"}}]}}}"#,
        )
        .expect("JSON صالح");
        let results = anilist::parse_search_results(&root);
        assert_eq!(results[0].display_title(), "Y");
        assert_eq!(results[0].mal_id, Some(2));
        assert_eq!(results[0].average_score, Some(84));
    }

    #[test]
    fn trakt_headers_scrobble_and_ids() {
        let client = Secret::new("client-id");
        let token = Secret::new("token");
        let spec = trakt::sync_watchlist(MediaKind::Series, &client, &token);
        assert!(spec.url.contains("/sync/watchlist/shows"));
        assert!(spec
            .headers
            .iter()
            .any(|(k, v)| k == "trakt-api-version" && v == "2"));
        assert!(!format!("{spec:?}").contains("token"));
        let ids = MediaIds {
            trakt: Some(5),
            tmdb: Some(6),
            imdb: Some("tt1".to_owned()),
            ..MediaIds::default()
        };
        let body = trakt::scrobble_body(MediaKind::Movie, &ids, 42.5);
        let parsed = Json::parse(&body).expect("جسم JSON صالح");
        assert_eq!(
            parsed
                .get("movie")
                .and_then(|m| m.get("ids"))
                .and_then(|i| i.get("trakt"))
                .and_then(Json::as_i64),
            Some(5)
        );
        let item = Json::parse(r#"{"ids":{"trakt":5,"tmdb":6,"imdb":"tt1"}}"#)
            .expect("JSON صالح");
        assert_eq!(trakt::parse_ids(&item).tmdb, Some(6));
    }

    #[test]
    fn tmdb_details_parse_full() {
        let root = Json::parse(
            r#"{"id":61462,"name":"المعالج","overview":"قصة","poster_path":"/p.jpg",
            "backdrop_path":"/b.jpg","first_air_date":"2014-12-08","vote_average":8.6,
            "vote_count":500,"episode_run_time":[60],"status":"Ended",
            "genres":[{"name":"دراما"}],
            "external_ids":{"imdb_id":"tt4008858"},
            "images":{"logos":[{"iso_639_1":"en","file_path":"/en.png"},
            {"iso_639_1":"ar","file_path":"/ar.png"}]},
            "credits":{"cast":[{"id":1,"name":"ممثل","character":"دور","profile_path":"/a.jpg"}],
            "crew":[{"name":"مخرج","job":"Director"},{"name":"كاتب","job":"Writer"}]},
            "networks":[{"id":2,"name":"KBS2","logo_path":"/n.png"}],
            "production_companies":[{"id":3,"name":"شركة"}],
            "similar":{"results":[{"id":9,"name":"مشابه","poster_path":"/s.jpg"}]}}"#,
        )
        .expect("JSON صالح");
        let d = tmdb::parse_details(&root).expect("تفاصيل");
        assert_eq!(d.imdb_id.as_deref(), Some("tt4008858"));
        assert_eq!(d.logo_path.as_deref(), Some("/ar.png"));
        assert_eq!(d.runtime_minutes, Some(60));
        assert_eq!(d.cast[0].character.as_deref(), Some("دور"));
        assert_eq!(d.directors, vec!["مخرج".to_owned()]);
        assert_eq!(d.networks[0].name, "KBS2");
        assert_eq!(d.similar[0].tmdb_id, 9);
        let find = Json::parse(
            r#"{"movie_results":[],"tv_results":[{"id":61462,"name":"المعالج"}]}"#,
        )
        .expect("JSON صالح");
        assert_eq!(tmdb::parse_find_results(&find)[0].tmdb_id, 61462);
    }

    #[test]
    fn scrobble_bodies_and_playback_parse() {
        let ids = MediaIds {
            imdb: Some("tt4008858".to_owned()),
            tmdb: Some(61462),
            anilist: Some(77),
            ..MediaIds::default()
        };
        let body = trakt::scrobble_body_full(
            MediaKind::Series,
            &ids,
            Some((1, 3)),
            42.5,
        );
        let parsed = Json::parse(&body).expect("جسم JSON صالح");
        assert_eq!(
            parsed
                .get("episode")
                .and_then(|e| e.get("number"))
                .and_then(Json::as_i64),
            Some(3)
        );
        let body = simkl::scrobble_body(MediaKind::Anime, &ids, Some((1, 3)), 42.5);
        let parsed = Json::parse(&body).expect("جسم JSON صالح");
        assert_eq!(
            parsed
                .get("anime")
                .and_then(|a| a.get("ids"))
                .and_then(|i| i.get("anilist"))
                .and_then(Json::as_i64),
            Some(77)
        );
        let client = Secret::new("cid");
        let token = Secret::new("tok");
        let spec = simkl::scrobble(
            trakt::ScrobbleAction::Pause,
            MediaKind::Series,
            &ids,
            Some((1, 3)),
            10.0,
            &client,
            &token,
        );
        assert!(spec.url.contains("/scrobble/pause?client_id=cid"));
        assert!(!format!("{spec:?}").contains("tok"));
        let root = Json::parse(
            r#"[{"progress":42.5,"show":{"title":"المعالج","ids":{"imdb":"tt4008858","tmdb":61462}},
            "episode":{"season":1,"number":3,"runtime":60}}]"#,
        )
        .expect("JSON صالح");
        let items = trakt::parse_playback(&root);
        assert_eq!(items[0].season_episode, Some((1, 3)));
        assert_eq!(items[0].runtime_minutes, Some(60));
        let items = simkl::parse_playback(&root, MediaKind::Series);
        assert_eq!(items[0].ids.imdb.as_deref(), Some("tt4008858"));
    }

    #[test]
    fn simkl_search_checkin_and_ids() {
        let client = Secret::new("cid");
        assert!(simkl::search(MediaKind::Anime, "x", &client)
            .url
            .contains("/search/anime?q=x"));
        let ids = MediaIds {
            simkl: Some(7),
            anilist: Some(8),
            ..MediaIds::default()
        };
        let body = simkl::checkin_body(MediaKind::Anime, &ids);
        let parsed = Json::parse(&body).expect("جسم JSON صالح");
        assert_eq!(
            parsed
                .get("show")
                .and_then(|s| s.get("ids"))
                .and_then(|i| i.get("anilist"))
                .and_then(Json::as_i64),
            Some(8)
        );
        let item = Json::parse(r#"{"ids":{"simkl":7,"mal":9}}"#).expect("JSON صالح");
        assert_eq!(simkl::parse_ids(&item).mal, Some(9));
    }

    #[test]
    fn oauth_device_and_token_parsing() {
        let root = Json::parse(
            r#"{"device_code":"dc-secret","user_code":"ABCD1234",
            "verification_url":"https://auth.trakt.tv/activate",
            "expires_in":600,"interval":5}"#,
        )
        .expect("JSON صالح");
        let code = parse_device_code(&root).expect("رمز جهاز");
        assert_eq!(code.user_code, "ABCD1234");
        assert_eq!(code.interval_secs, 5);
        assert!(!format!("{code:?}").contains("dc-secret"));
        // Simkl V2: verification_uri + complete.
        let root = Json::parse(
            r#"{"device_code":"dc","user_code":"BDWP-HQPK",
            "verification_uri":"https://simkl.com/pin",
            "verification_uri_complete":"https://simkl.com/pin?user_code=BDWP-HQPK",
            "expires_in":900,"interval":5}"#,
        )
        .expect("JSON صالح");
        let code = parse_device_code(&root).expect("رمز جهاز");
        assert_eq!(code.verification_url, "https://simkl.com/pin");
        assert!(code.verification_url_complete.is_some());
        let root = Json::parse(
            r#"{"access_token":"at-secret","refresh_token":"rt-secret",
            "expires_in":604800,"scope":"media:read media:write"}"#,
        )
        .expect("JSON صالح");
        let tokens = parse_oauth_tokens(&root).expect("رموز");
        assert_eq!(tokens.expires_in_secs, Some(604800));
        assert!(!format!("{tokens:?}").contains("at-secret"));
        assert!(parse_oauth_tokens(&Json::parse("{}").unwrap()).is_none());
    }

    #[test]
    fn oauth_request_bodies_carry_user_secrets_only() {
        let client = Secret::new("user-client-id");
        let spec = trakt::device_code_request(&client);
        assert_eq!(spec.url, "https://auth.trakt.tv/oauth/device/code");
        let body = Json::parse(spec.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body.get("client_id").and_then(Json::as_str),
            Some("user-client-id")
        );
        // بلا سر محفوظ: لا حقل client_secret أصلاً.
        let device = Secret::new("dc");
        let spec = trakt::device_token_request(&device, &client, None);
        assert!(!spec.body.as_deref().unwrap().contains("client_secret"));
        let user_secret = Secret::new("user-secret");
        let spec = trakt::refresh_request(
            &Secret::new("rt"),
            &client,
            Some(&user_secret),
        );
        let body = Json::parse(spec.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body.get("grant_type").and_then(Json::as_str),
            Some("refresh_token")
        );
        assert_eq!(
            body.get("client_secret").and_then(Json::as_str),
            Some("user-secret")
        );
        assert_eq!(
            trakt::classify_device_poll_status(418),
            trakt::DevicePollStatus::Denied
        );
        assert_eq!(
            trakt::classify_device_poll_status(400),
            trakt::DevicePollStatus::Pending
        );
        let spec = simkl::device_code_request(&client);
        assert_eq!(spec.url, "https://api.simkl.com/oauth2/device");
        let body = Json::parse(spec.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body.get("scope").and_then(Json::as_str),
            Some("media:read media:write")
        );
        let spec = simkl::device_token_request(&device, &client, None);
        let body = Json::parse(spec.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body.get("grant_type").and_then(Json::as_str),
            Some("urn:ietf:params:oauth:grant-type:device_code")
        );
        assert!(simkl::pin_code_request(&client)
            .url
            .contains("/oauth/pin?client_id=user-client-id"));
        assert!(simkl::pin_poll_request("ABCDE", &client)
            .url
            .contains("/oauth/pin/ABCDE?client_id="));
    }

    #[test]
    fn simkl_pin_poll_shapes() {
        let pending = Json::parse(r#"{"result":"KO"}"#).unwrap();
        assert_eq!(simkl::parse_pin_poll(&pending), simkl::PinPoll::Pending);
        let gone = Json::parse(
            r#"{"device_code":"DEVICE_CODE","user_code":"FGHIJ",
            "verification_uri":"https://simkl.com/pin","expires_in":900,"interval":5}"#,
        )
        .unwrap();
        assert_eq!(simkl::parse_pin_poll(&gone), simkl::PinPoll::Gone);
        let ok = Json::parse(r#"{"result":"OK","access_token":"at"}"#).unwrap();
        match simkl::parse_pin_poll(&ok) {
            simkl::PinPoll::Authorized(tokens) => {
                assert_eq!(tokens.access_token.expose(), "at");
                assert!(tokens.refresh_token.is_none());
            }
            other => panic!("متوقع نجاح: {other:?}"),
        }
    }
}
