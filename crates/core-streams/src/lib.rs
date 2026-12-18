//! المصادر: تجميعها وشرائحها و«اختيار موج لهذا الجهاز»
//! والمصدر الذكي (بطاقتا parity 02 و03، مرحلة 2، موج عند
//! 28fa0ca). النصوص العربية حرفياً من البطاقتين. لا جلب ولا
//! تجهيز روابط debrid هنا: الطبقة الأعلى تجلب من كل إضافة
//! وتجهّز الرابط، وهذا الكريت يجمع ويرتّب ويختار.
//!
//! قلب البطاقتين [تحقق]: خوارزمية «اختيار موج» ومعايير المصدر
//! الذكي وترتيب أولوياتهما لم تُقرأ من الكود. لذلك الأوزان
//! والحدود هنا معاملات إلزامية بلا قيم افتراضية مخترعة،
//! ومواضع [تحقق] معلّمة TODO ومجموعة في README.

use core_addons::Stream;

/// نصوص صفحة المصادر حرفياً من بطاقتي 02 و03.
pub mod strings {
    pub const ALL: &str = "الكل";
    pub const ACTIVE_EXTRACTORS: &str = "أدوات الاستخراج النشطة";
    pub const MAWJ_CHOICE: &str = "اختيار موج لهذا الجهاز";
    pub const SMART_SOURCE: &str = "المصدر الذكي 🎯";
    pub const SMART_SOURCE_DESC: &str =
        "تُحدَّد الجودة والحجم والكلمات المفضلة مرة واحدة، فيُختار أفضل مصدر ويبدأ التشغيل مباشرة";
    pub const COMPACT_DISPLAY: &str = "عرض مختصر لبيانات المصدر 🧾";
    pub const COMPACT_DISPLAY_DESC: &str =
        "تختصر بطاقة المصدر نص الإضافة في أربعة أسطر: الدقة، والصورة، والصوت، والحجم. عند الإيقاف يظهر نص الإضافة كاملاً";
    pub const SORT_BY_QUALITY: &str = "ترتيب المصادر حسب الجودة";
    pub const SORT_BY_QUALITY_DESC: &str =
        "داخل كل إضافة: الدقة الأعلى والجاهز على خدمة التخزين (⚡) والنسخ النظيفة أولاً";
    pub const HIDE_CAM: &str = "إخفاء نسخ الكام";
    pub const HIDE_CAM_DESC: &str = "يشيل نسخ CAM و TS المصوّرة من السينما";
    pub const STREAMS_PAGE: &str = "مصادر البث";
    pub const BACKGROUND: &str = "الخلفية";
    pub const BACKGROUND_DESC: &str = "اختيار خلفية صفحة المصادر.";
    pub const BACKGROUND_CINEMATIC: &str = "سينمائي";
    pub const BACKGROUND_NORMAL: &str = "عادي";
    pub const ADDON_LOGO: &str = "شعار الإضافة";
    pub const ADDON_LOGO_DESC: &str = "إظهار شعار الإضافة واسمها بجانب مصادر البث.";
    pub const SEARCH_BAR: &str = "شريط البحث";
    pub const SEARCH_BAR_DESC: &str =
        "حقل تصفية فوق قائمة المصادر للبحث باللغة أو الجودة أو الترميز أو مجموعة الإصدار.";
    pub const SIZE_BADGES: &str = "شارات الحجم";
    pub const SIZE_BADGES_DESC: &str =
        "إظهار شارات حجم الملف في نتائج البحث والمصادر داخل المشغل.";
    // «إدارة النتائج» في إعدادات debrid (بطاقة 03)؛ القيم في
    // HTML أمثلة فقط فلا افتراضيات هنا.
    pub const MAX_RESULTS: &str = "الحد الأقصى للنتائج";
    pub const MAX_RESULTS_DESC: &str = "تحديد عدد النتائج التي تظهر.";
    pub const RESULTS_ORDER: &str = "ترتيب النتائج";
    pub const RESULTS_ORDER_DESC: &str = "اختر كيفية ترتيب النتائج.";
    pub const RESULTS_ORDER_QUALITY_SIZE: &str = "الجودة ثم الحجم";
    pub const MAX_PER_RESOLUTION: &str = "الحد الأقصى لكل دقة";
    pub const MAX_PER_RESOLUTION_DESC: &str =
        "حدّ من تكرار نتائج 2160p و1080p و720p بعد الفرز.";
    pub const SIZE_RANGE: &str = "نطاق الحجم";
    pub const SIZE_RANGE_DESC: &str = "تصفية النتائج حسب حجم الملف.";
    // TODO(تحقق): نصوص الحالات حرفياً (لا مصادر/كلها فشلت/
    // تصفية بلا نتائج/مؤشر تحميل كل إضافة) من strings.
}

/// حالة رد إضافة واحدة؛ النتائج تصل تباعاً وفشل إضافة لا
/// يحجب البقية ولا الشاشة (بطاقة 02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddonState {
    Loading,
    Ready,
    Failed,
}

/// مصادر إضافة واحدة كما وصلت، بترتيب وصولها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonStreams {
    pub addon_id: String,
    pub addon_name: String,
    pub state: AddonState,
    pub streams: Vec<Stream>,
}

impl AddonStreams {
    pub fn loading(addon_id: &str, addon_name: &str) -> AddonStreams {
        AddonStreams {
            addon_id: addon_id.to_owned(),
            addon_name: addon_name.to_owned(),
            state: AddonState::Loading,
            streams: Vec::new(),
        }
    }
}

/// لوحة المصادر كلها: مجموعة لكل إضافة بترتيب الإضافات.
/// TODO(تحقق): تجميع وترتيب المصادر وحدّ العدد وإزالة المكرر
/// في موج؛ هنا التجميع باسم الإضافة كما في البطاقة، وإزالة
/// المكرر دالة صريحة اختيارية لا سلوك ضمني.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamsBoard {
    pub groups: Vec<AddonStreams>,
}

impl StreamsBoard {
    /// تسجيل الإضافات المتوقعة قبل وصول أي رد (شرائحها تظهر
    /// من البداية؛ شكل مؤشر التحميل [تحقق]).
    pub fn expect(&mut self, addon_id: &str, addon_name: &str) {
        if !self.groups.iter().any(|g| g.addon_id == addon_id) {
            self.groups.push(AddonStreams::loading(addon_id, addon_name));
        }
    }

    /// وصول رد إضافة: يستبدل مجموعتها وحدها.
    pub fn apply_result(&mut self, addon_id: &str, addon_name: &str, streams: Vec<Stream>) {
        self.expect(addon_id, addon_name);
        if let Some(group) = self.groups.iter_mut().find(|g| g.addon_id == addon_id) {
            group.state = AddonState::Ready;
            group.streams = streams;
        }
    }

    /// فشل إضافة: تُعلَّم وحدها وبقية المجموعات كما هي.
    pub fn apply_failure(&mut self, addon_id: &str, addon_name: &str) {
        self.expect(addon_id, addon_name);
        if let Some(group) = self.groups.iter_mut().find(|g| g.addon_id == addon_id) {
            group.state = AddonState::Failed;
            group.streams.clear();
        }
    }

    /// شرائح الإضافات أعلى الصفحة: «الكل» ثم أسماء الإضافات
    /// كما هي بترتيبها (بطاقة 02).
    pub fn chips(&self) -> Vec<String> {
        let mut chips = vec![strings::ALL.to_owned()];
        chips.extend(self.groups.iter().map(|g| g.addon_name.clone()));
        chips
    }

    pub fn total_streams(&self) -> usize {
        self.groups.iter().map(|g| g.streams.len()).sum()
    }

    pub fn any_loading(&self) -> bool {
        self.groups.iter().any(|g| g.state == AddonState::Loading)
    }

    /// كل المصادر مع إضافتها، بترتيب المجموعات ثم ترتيب الوصول.
    pub fn flat(&self) -> Vec<(&AddonStreams, usize, &Stream)> {
        let mut out = Vec::new();
        for group in &self.groups {
            for (index, stream) in group.streams.iter().enumerate() {
                out.push((group, index, stream));
            }
        }
        out
    }
}

/// مرشحات عرض القائمة من إعدادات بطاقة 02.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamFilters {
    /// شريحة مختارة: `None` يعني «الكل».
    pub addon_id: Option<String>,
    /// «إخفاء نسخ الكام».
    pub hide_cam: bool,
    /// نص «شريط البحث» (لغة/جودة/ترميز/مجموعة إصدار).
    pub search: String,
}

impl StreamFilters {
    pub fn matches(&self, group: &AddonStreams, stream: &Stream) -> bool {
        if let Some(addon_id) = &self.addon_id {
            if &group.addon_id != addon_id {
                return false;
            }
        }
        if self.hide_cam && is_cam(stream) {
            return false;
        }
        let query = self.search.trim().to_lowercase();
        if !query.is_empty() && !stream_text(stream).to_lowercase().contains(&query) {
            return false;
        }
        true
    }
}

/// نص المصدر القابل للبحث والتحليل: name وtitle وdescription
/// واسم الملف. نص الإضافة نفسه لا يُعاد صياغته للعرض (بطاقة 02).
pub fn stream_text(stream: &Stream) -> String {
    [
        stream.name.as_deref(),
        stream.title.as_deref(),
        stream.description.as_deref(),
        stream.behavior_hints.filename.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

/// دقة مصدر كما تُقرأ من نصه («4k»/«4K» في البطاقة).
/// TODO(تحقق): تحليل نص المصدر الدقيق في موج (الشارات/Fusion
/// والعرض المختصر) — هذا تحليل رموز شائعة فقط حتى يُقرأ الكود.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resolution {
    Unknown,
    P480,
    P720,
    P1080,
    P2160,
}

impl Resolution {
    pub fn label(&self) -> Option<&'static str> {
        match self {
            Resolution::Unknown => None,
            Resolution::P480 => Some("480p"),
            Resolution::P720 => Some("720p"),
            Resolution::P1080 => Some("1080p"),
            Resolution::P2160 => Some("2160p"),
        }
    }
}

fn has_token(text_upper: &str, token: &str) -> bool {
    text_upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == token)
}

pub fn resolution_of(stream: &Stream) -> Resolution {
    let text = stream_text(stream).to_uppercase();
    if has_token(&text, "2160P") || has_token(&text, "4K") || has_token(&text, "UHD") {
        Resolution::P2160
    } else if has_token(&text, "1080P") || has_token(&text, "FHD") {
        Resolution::P1080
    } else if has_token(&text, "720P") {
        Resolution::P720
    } else if has_token(&text, "480P") {
        Resolution::P480
    } else {
        Resolution::Unknown
    }
}

/// جاهز فوراً على خدمة التخزين: شارة ⚡ في نص الإضافة
/// (مثال البطاقة «[TB] ⚡»). معنى [TB] من نص الإضافة لا من موج.
pub fn is_cached(stream: &Stream) -> bool {
    stream_text(stream).contains('⚡')
}

/// نسخة كام/TS مصوّرة من السينما (مفتاح «إخفاء نسخ الكام»).
/// الرموز كلمات كاملة حتى لا يُحذف مصدر فيه TS داخل كلمة.
pub fn is_cam(stream: &Stream) -> bool {
    let text = stream_text(stream).to_uppercase();
    ["CAM", "HDCAM", "TS", "HDTS", "TELESYNC"]
        .iter()
        .any(|token| has_token(&text, token))
}

/// حجم المصدر بالبايت: من `videoSize` إن وُجد، وإلا من نصه
/// («📦 GB 152» و«15.2 GB» صيغتان في أمثلة الإضافات).
/// TODO(تحقق): صيغ الحجم التي يقرأها موج ووحداته (GB/GiB).
pub fn size_bytes(stream: &Stream) -> Option<i64> {
    if let Some(size) = stream.behavior_hints.video_size {
        if size > 0 {
            return Some(size);
        }
    }
    parse_size_from_text(&stream_text(stream))
}

fn parse_size_from_text(text: &str) -> Option<i64> {
    let upper = text.to_uppercase();
    for (unit, factor) in [("GB", 1_000_000_000f64), ("MB", 1_000_000f64)] {
        // «15.2 GB»: الرقم قبل الوحدة.
        if let Some(pos) = upper.find(unit) {
            let before: String = upper[..pos]
                .chars()
                .rev()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(value) = before.parse::<f64>() {
                if value > 0.0 {
                    return Some((value * factor) as i64);
                }
            }
            // «GB 152»: الرقم بعد الوحدة كما في مثال البطاقة.
            let after: String = upper[pos + unit.len()..]
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(value) = after.parse::<f64>() {
                if value > 0.0 {
                    return Some((value * factor) as i64);
                }
            }
        }
    }
    None
}

/// ترتيب داخل كل إضافة عند مفتاح «ترتيب المصادر حسب الجودة»:
/// «الدقة الأعلى والجاهز على خدمة التخزين (⚡) والنسخ النظيفة
/// أولاً» — مفاتيح الفرز بهذا الترتيب المذكور في نص الإعداد.
/// TODO(تحقق): أولوية المفاتيح الفعلية في كود موج وحسم التعادل؛
/// التعادل هنا بترتيب الوصول (فرز ثابت).
pub fn sort_by_quality(streams: &mut [Stream]) {
    streams.sort_by(|a, b| {
        resolution_of(b)
            .cmp(&resolution_of(a))
            .then(is_cached(b).cmp(&is_cached(a)))
            .then(is_cam(a).cmp(&is_cam(b)))
    });
}

/// إزالة مكرر صريحة: نفس الرابط، أو نفس infoHash+fileIdx.
/// TODO(تحقق): هل يزيل موج المكرر وبأي مفتاح — لذلك لا تُستدعى
/// ضمنياً في أي مكان هنا.
pub fn dedupe(streams: Vec<Stream>) -> Vec<Stream> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for stream in streams {
        let key = match (&stream.url, &stream.info_hash) {
            (Some(url), _) => format!("url:{url}"),
            (None, Some(hash)) => {
                format!("hash:{hash}:{}", stream.file_idx.unwrap_or(-1))
            }
            (None, None) => continue,
        };
        if !seen.contains(&key) {
            seen.push(key);
            out.push(stream);
        }
    }
    out
}

/// حدود «إدارة النتائج» (بطاقة 03): كلها اختيارية لأن قيم
/// HTML أمثلة حتى تُتحقق افتراضياتها.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DebridLimits {
    pub max_results: Option<usize>,
    pub max_per_resolution: Option<usize>,
    pub max_size_bytes: Option<i64>,
}

/// اتجاه الحجم في «الجودة ثم الحجم».
/// TODO(تحقق): الأصغر أولاً أم الأكبر في موج — معامل صريح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeOrder {
    SmallerFirst,
    LargerFirst,
}

/// تطبيق «إدارة النتائج»: تصفية الحجم، فرز «الجودة ثم الحجم»،
/// حدّ لكل دقة بعد الفرز (نص الإعداد حرفياً)، ثم الحد الأقصى.
pub fn apply_debrid_limits(
    mut streams: Vec<Stream>,
    limits: &DebridLimits,
    size_order: SizeOrder,
) -> Vec<Stream> {
    if let Some(max_size) = limits.max_size_bytes {
        streams.retain(|s| size_bytes(s).map(|size| size <= max_size).unwrap_or(true));
    }
    streams.sort_by(|a, b| {
        resolution_of(b).cmp(&resolution_of(a)).then_with(|| {
            let (sa, sb) = (size_bytes(a), size_bytes(b));
            match (sa, sb, size_order) {
                (Some(x), Some(y), SizeOrder::SmallerFirst) => x.cmp(&y),
                (Some(x), Some(y), SizeOrder::LargerFirst) => y.cmp(&x),
                (Some(_), None, _) => std::cmp::Ordering::Less,
                (None, Some(_), _) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            }
        })
    });
    if let Some(per_resolution) = limits.max_per_resolution {
        let mut counts: Vec<(Resolution, usize)> = Vec::new();
        streams.retain(|s| {
            let resolution = resolution_of(s);
            let entry = counts
                .iter_mut()
                .find(|(r, _)| *r == resolution)
                .map(|(_, count)| count);
            match entry {
                Some(count) => {
                    *count += 1;
                    *count <= per_resolution
                }
                None => {
                    counts.push((resolution, 1));
                    per_resolution >= 1
                }
            }
        });
    }
    if let Some(max_results) = limits.max_results {
        streams.truncate(max_results);
    }
    streams
}

/// أسطر «عرض مختصر لبيانات المصدر»: الدقة، والصورة، والصوت،
/// والحجم (نص الإعداد حرفياً). الغائب `None` فيُحذف سطره.
/// TODO(تحقق): تحليل موج الدقيق لرموز الصورة/الصوت وصيغة
/// سطر الحجم — هنا رموز ظاهرة في أمثلة البطاقة فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactLines {
    pub resolution: Option<String>,
    pub picture: Option<String>,
    pub audio: Option<String>,
    pub size: Option<String>,
}

pub fn compact_lines(stream: &Stream) -> CompactLines {
    let text = stream_text(stream);
    let upper = text.to_uppercase();
    let picture_tokens = ["REMUX", "BLURAY", "WEB-DL", "WEBRIP", "HEVC", "X265", "X264", "AV1", "DV", "HDR"];
    let picture: Vec<&str> = picture_tokens
        .iter()
        .filter(|token| upper.contains(**token))
        .copied()
        .collect();
    let audio_tokens = ["TRUEHD", "ATMOS", "DTS", "AAC", "7.1", "5.1"];
    let audio: Vec<&str> = audio_tokens
        .iter()
        .filter(|token| upper.contains(**token))
        .copied()
        .collect();
    CompactLines {
        resolution: resolution_of(stream).label().map(str::to_owned),
        picture: if picture.is_empty() {
            None
        } else {
            Some(picture.join(" "))
        },
        audio: if audio.is_empty() {
            None
        } else {
            Some(audio.join(" "))
        },
        size: size_bytes(stream).map(|bytes| {
            format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
        }),
    }
}

/// حدود الجهاز لترشيح «اختيار موج لهذا الجهاز».
/// TODO(تحقق): قواعد الترشيح كاملة من الكود (الدقة، الحجم،
/// الترميز، DV/HDR، الجاهزية ⚡، حدود الجهاز) — قلب بطاقة 02.
/// الحقول هنا ما تذكره البطاقة فقط، وكلها بيد المستدعي.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceProfile {
    pub max_resolution: Resolution,
    pub max_size_bytes: Option<i64>,
    pub exclude_cam: bool,
    pub allow_not_web_ready: bool,
}

/// أوزان تقييم المصدر للاختيار.
/// TODO(تحقق): أوزان موج وأولوياته — لا افتراضيات هنا إطلاقاً.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreWeights {
    pub per_resolution_step: f64,
    pub cached_bonus: f64,
    /// عقوبة لكل GB؛ صفر يعني لا أثر للحجم.
    pub size_penalty_per_gb: f64,
    /// مكافأة لكل كلمة مفضلة حاضرة (المصدر الذكي).
    pub preferred_keyword_bonus: f64,
}

/// مصدر مختار: إضافته وموضعه فيها ودرجته، حتى ترسمه الواجهة
/// بإطار ذهبي أعلى القائمة أو تشغّله مباشرة.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub addon_id: String,
    pub index: usize,
    pub score: f64,
}

fn eligible(stream: &Stream, profile: &DeviceProfile) -> bool {
    if resolution_of(stream) > profile.max_resolution {
        return false;
    }
    if profile.exclude_cam && is_cam(stream) {
        return false;
    }
    if !profile.allow_not_web_ready && stream.behavior_hints.not_web_ready {
        return false;
    }
    if let (Some(max_size), Some(size)) = (profile.max_size_bytes, size_bytes(stream)) {
        if size > max_size {
            return false;
        }
    }
    true
}

fn score(stream: &Stream, weights: &ScoreWeights, preferred_keywords: &[String]) -> f64 {
    let mut total = resolution_of(stream) as u8 as f64 * weights.per_resolution_step;
    if is_cached(stream) {
        total += weights.cached_bonus;
    }
    if let Some(size) = size_bytes(stream) {
        total -= size as f64 / 1_000_000_000.0 * weights.size_penalty_per_gb;
    }
    let text = stream_text(stream).to_lowercase();
    for keyword in preferred_keywords {
        let keyword = keyword.trim().to_lowercase();
        if !keyword.is_empty() && text.contains(&keyword) {
            total += weights.preferred_keyword_bonus;
        }
    }
    total
}

/// أفضل مصدر مؤهل على اللوحة كلها بعد مرشحات العرض؛ التعادل
/// للأسبق (إضافة أسبق ثم موضع أسبق) حتى لا يتقلب الاختيار
/// مع وصول ردود لاحقة متساوية.
fn best_choice(
    board: &StreamsBoard,
    filters: &StreamFilters,
    profile: &DeviceProfile,
    weights: &ScoreWeights,
    preferred_keywords: &[String],
) -> Option<Choice> {
    let mut best: Option<Choice> = None;
    for (group, index, stream) in board.flat() {
        if !filters.matches(group, stream) || !eligible(stream, profile) {
            continue;
        }
        let candidate = Choice {
            addon_id: group.addon_id.clone(),
            index,
            score: score(stream, weights, preferred_keywords),
        };
        if best
            .as_ref()
            .map(|current| candidate.score > current.score)
            .unwrap_or(true)
        {
            best = Some(candidate);
        }
    }
    best
}

/// «اختيار موج لهذا الجهاز»: أفضل مصدر مرشّح أعلى القائمة.
pub fn mawj_choice(
    board: &StreamsBoard,
    filters: &StreamFilters,
    profile: &DeviceProfile,
    weights: &ScoreWeights,
) -> Option<Choice> {
    best_choice(board, filters, profile, weights, &[])
}

/// تفضيلات «المصدر الذكي» كما يصفها نص المفتاح: الجودة
/// والحجم والكلمات المفضلة تُحدَّد مرة واحدة.
/// TODO(تحقق): أين تُحدَّد ونصوصها وافتراضياتها، واسم حقل
/// المفتاح (الخطة تسمّيه مثالاً luxoSmartSource).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartSourcePrefs {
    pub profile: DeviceProfile,
    pub preferred_keywords: Vec<String>,
    /// اشتراط الجاهزية ⚡ للتشغيل المباشر.
    /// TODO(تحقق): هل يشترطها المصدر الذكي في موج.
    pub require_cached: bool,
}

/// نتيجة المصدر الذكي: تشغيل مباشر أو رجوع للقائمة.
#[derive(Debug, Clone, PartialEq)]
pub enum SmartOutcome {
    Play(Choice),
    /// لا مصدر مطابق/لا مصادر: تُعرض القائمة كما هي.
    /// TODO(تحقق): متى يرجع موج للقائمة بالضبط، وسلوكه عند
    /// فشل تشغيل المختار (بطاقة 02).
    ShowList,
}

/// المصدر الذكي: يختار أفضل مصدر ويبدأ التشغيل مباشرة،
/// وإلا يرجع للقائمة بدل تشغيل مصدر غير مطابق.
pub fn smart_pick(
    board: &StreamsBoard,
    filters: &StreamFilters,
    prefs: &SmartSourcePrefs,
    weights: &ScoreWeights,
) -> SmartOutcome {
    if prefs.require_cached {
        return smart_pick_cached(board, filters, prefs, weights);
    }
    match best_choice(
        board,
        filters,
        &prefs.profile,
        weights,
        &prefs.preferred_keywords,
    ) {
        Some(choice) => SmartOutcome::Play(choice),
        None => SmartOutcome::ShowList,
    }
}

fn smart_pick_cached(
    board: &StreamsBoard,
    filters: &StreamFilters,
    prefs: &SmartSourcePrefs,
    weights: &ScoreWeights,
) -> SmartOutcome {
    let mut best: Option<Choice> = None;
    for (group, index, stream) in board.flat() {
        if !is_cached(stream)
            || !filters.matches(group, stream)
            || !eligible(stream, &prefs.profile)
        {
            continue;
        }
        let candidate = Choice {
            addon_id: group.addon_id.clone(),
            index,
            score: score(stream, weights, &prefs.preferred_keywords),
        };
        if best
            .as_ref()
            .map(|current| candidate.score > current.score)
            .unwrap_or(true)
        {
            best = Some(candidate);
        }
    }
    match best {
        Some(choice) => SmartOutcome::Play(choice),
        None => SmartOutcome::ShowList,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_addons::StreamHints;

    fn stream(name: &str, title: &str) -> Stream {
        Stream {
            name: Some(name.to_owned()),
            title: Some(title.to_owned()),
            description: None,
            url: Some(format!("https://cdn.example.com/{name}.mkv")),
            info_hash: None,
            file_idx: None,
            sources: Vec::new(),
            behavior_hints: StreamHints::default(),
        }
    }

    fn board() -> StreamsBoard {
        let mut board = StreamsBoard::default();
        board.expect("a", "StremThru Torz");
        board.expect("b", "Torrentio TB");
        board.apply_result(
            "a",
            "StremThru Torz",
            vec![
                stream("Torz", "BluRay REMUX 🎞️ HEVC 💿 2160p 📦 GB 152"),
                stream("Torz", "WEB-DL 1080p 12.5 GB"),
            ],
        );
        board
    }

    // أوزان اختبار فقط، ليست أوزان موج ([تحقق]).
    fn weights() -> ScoreWeights {
        ScoreWeights {
            per_resolution_step: 10.0,
            cached_bonus: 5.0,
            size_penalty_per_gb: 0.01,
            preferred_keyword_bonus: 3.0,
        }
    }

    fn profile() -> DeviceProfile {
        DeviceProfile {
            max_resolution: Resolution::P2160,
            max_size_bytes: None,
            exclude_cam: true,
            allow_not_web_ready: false,
        }
    }

    #[test]
    fn board_collects_incrementally_and_failure_is_isolated() {
        let mut board = board();
        assert_eq!(board.chips(), vec!["الكل", "StremThru Torz", "Torrentio TB"]);
        assert!(board.any_loading());
        board.apply_failure("b", "Torrentio TB");
        assert!(!board.any_loading());
        assert_eq!(board.total_streams(), 2);
        assert_eq!(board.groups[1].state, AddonState::Failed);
    }

    #[test]
    fn parsing_resolution_cached_cam_and_size() {
        let remux = stream("[TB] ⚡", "DV HDR 🎧 TrueHD | 7.1 📺 4K 📦 GB 152");
        assert_eq!(resolution_of(&remux), Resolution::P2160);
        assert!(is_cached(&remux));
        assert_eq!(size_bytes(&remux), Some(152_000_000_000));
        let cam = stream("X", "HDTS 720p");
        assert!(is_cam(&cam));
        assert_eq!(resolution_of(&cam), Resolution::P720);
        // TS داخل كلمة لا تُعدّ نسخة كام.
        assert!(!is_cam(&stream("X", "ARTS 1080p")));
        let mut sized = stream("X", "1080p");
        sized.behavior_hints.video_size = Some(42);
        assert_eq!(size_bytes(&sized), Some(42));
    }

    #[test]
    fn filters_chip_cam_and_search() {
        let board = board();
        let all = StreamFilters::default();
        assert_eq!(
            board.flat().iter().filter(|(g, _, s)| all.matches(g, s)).count(),
            2
        );
        let chip_b = StreamFilters {
            addon_id: Some("b".to_owned()),
            ..StreamFilters::default()
        };
        assert_eq!(
            board.flat().iter().filter(|(g, _, s)| chip_b.matches(g, s)).count(),
            0
        );
        let search = StreamFilters {
            search: "remux".to_owned(),
            ..StreamFilters::default()
        };
        assert_eq!(
            board.flat().iter().filter(|(g, _, s)| search.matches(g, s)).count(),
            1
        );
    }

    #[test]
    fn sort_by_quality_resolution_then_cached_then_clean() {
        let mut streams = vec![
            stream("A", "1080p ⚡"),
            stream("B", "2160p CAM"),
            stream("C", "2160p"),
            stream("D", "2160p ⚡"),
        ];
        sort_by_quality(&mut streams);
        let names: Vec<&str> = streams.iter().map(|s| s.name.as_deref().unwrap()).collect();
        assert_eq!(names, vec!["D", "C", "B", "A"]);
    }

    #[test]
    fn dedupe_by_url_and_hash() {
        let mut hash = stream("H", "1080p");
        hash.url = None;
        hash.info_hash = Some("abc".to_owned());
        hash.file_idx = Some(1);
        let out = dedupe(vec![
            stream("A", "1080p"),
            stream("A", "1080p"),
            hash.clone(),
            hash,
        ]);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn debrid_limits_size_per_resolution_and_total() {
        let streams = vec![
            stream("A", "2160p 50 GB"),
            stream("B", "2160p 40 GB"),
            stream("C", "2160p 30 GB"),
            stream("D", "1080p 90 GB"),
            stream("E", "1080p 10 GB"),
        ];
        let limits = DebridLimits {
            max_results: Some(3),
            max_per_resolution: Some(2),
            max_size_bytes: Some(60_000_000_000),
        };
        let out = apply_debrid_limits(streams, &limits, SizeOrder::SmallerFirst);
        let names: Vec<&str> = out.iter().map(|s| s.name.as_deref().unwrap()).collect();
        assert_eq!(names, vec!["C", "B", "E"]);
    }

    #[test]
    fn compact_lines_four_rows() {
        let lines = compact_lines(&stream(
            "[TB] ⚡",
            "BluRay REMUX HEVC DV HDR TrueHD 7.1 2160p 60 GB",
        ));
        assert_eq!(lines.resolution.as_deref(), Some("2160p"));
        assert!(lines.picture.as_deref().unwrap().contains("REMUX"));
        assert!(lines.audio.as_deref().unwrap().contains("TRUEHD"));
        assert_eq!(lines.size.as_deref(), Some("60.0 GB"));
        assert_eq!(compact_lines(&stream("X", "بلا رموز")).resolution, None);
    }

    #[test]
    fn mawj_choice_respects_device_limits() {
        let board = board();
        let choice = mawj_choice(&board, &StreamFilters::default(), &profile(), &weights())
            .expect("يوجد مرشح");
        assert_eq!((choice.addon_id.as_str(), choice.index), ("a", 0));
        // حدّ حجم يستبعد الـ152GB فيُختار الأصغر.
        let small = DeviceProfile {
            max_size_bytes: Some(60_000_000_000),
            ..profile()
        };
        let choice = mawj_choice(&board, &StreamFilters::default(), &small, &weights())
            .expect("يوجد مرشح");
        assert_eq!(choice.index, 1);
        // سقف دقة 720p: لا مرشح.
        let low = DeviceProfile {
            max_resolution: Resolution::P720,
            ..profile()
        };
        assert_eq!(
            mawj_choice(&board, &StreamFilters::default(), &low, &weights()),
            None
        );
    }

    #[test]
    fn smart_pick_plays_or_falls_back_to_list() {
        let board = board();
        let prefs = SmartSourcePrefs {
            profile: profile(),
            preferred_keywords: vec!["remux".to_owned()],
            require_cached: false,
        };
        assert!(matches!(
            smart_pick(&board, &StreamFilters::default(), &prefs, &weights()),
            SmartOutcome::Play(_)
        ));
        // اشتراط ⚡ ولا جاهز على اللوحة: رجوع للقائمة.
        let cached_only = SmartSourcePrefs {
            require_cached: true,
            ..prefs.clone()
        };
        assert_eq!(
            smart_pick(&board, &StreamFilters::default(), &cached_only, &weights()),
            SmartOutcome::ShowList
        );
        // لوحة فارغة: قائمة لا تشغيل.
        assert_eq!(
            smart_pick(
                &StreamsBoard::default(),
                &StreamFilters::default(),
                &prefs,
                &weights()
            ),
            SmartOutcome::ShowList
        );
    }

    #[test]
    fn arabic_strings_are_verbatim() {
        assert_eq!(strings::MAWJ_CHOICE, "اختيار موج لهذا الجهاز");
        assert_eq!(strings::ACTIVE_EXTRACTORS, "أدوات الاستخراج النشطة");
        assert_eq!(
            strings::SORT_BY_QUALITY_DESC,
            "داخل كل إضافة: الدقة الأعلى والجاهز على خدمة التخزين (⚡) والنسخ النظيفة أولاً"
        );
        assert_eq!(strings::HIDE_CAM_DESC, "يشيل نسخ CAM و TS المصوّرة من السينما");
        assert_eq!(strings::MAX_PER_RESOLUTION, "الحد الأقصى لكل دقة");
    }
}
