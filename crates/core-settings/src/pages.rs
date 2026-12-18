//! كتالوج صفحات الإعدادات وصفوفها حرفياً من المرجع mawj-3
//! (الأقسام 3.2–3.21). كل `default: None` يعني TODO(تحقق):
//! الافتراضي الحقيقي من كود موج ولم يُخترع هنا؛ `example` قيمة
//! معروضة في المرجع فقط («القيم المعروضة أمثلة» في التشغيل).
//! الافتراضيان المؤكدان من نص المرجع نفسه: Sentry مفعّل،
//! والتنزيل على Wi-Fi فقط (بيانات الجوال معطّلة).
//! معرّفات الصفوف (`id`) أسماء مؤقتة مقروءة — TODO(تحقق):
//! مفاتيح التخزين الحقيقية في موج قبل اعتمادها مفاتيح JSON نهائية.
//! الصفوف الديناميكية (بطاقات الإضافات/الملحقات، حسابات
//! debrid/التتبع، صفوف كتالوجات الرئيسية) لا تُثبَّت أمثلتها هنا؛
//! يبنيها Rust من البيانات الحية بنفس نموذج `RowDef`/`SettingRow`.

use crate::{DefaultValue, Layer, PageDef, PageId, RowDef, SettingKind};

const fn row(
    id: &'static str,
    section: &'static str,
    title: &'static str,
    description: &'static str,
    kind: SettingKind,
    options: &'static [&'static str],
    default: Option<DefaultValue>,
    example: Option<&'static str>,
) -> RowDef {
    RowDef { id, section, title, description, kind, options, default, example }
}

const APPEARANCE_ROWS: &[RowDef] = &[
    row("appearance.fonts", "موج", "الخطوط", "خط التطبيق بالعربي والإنجليزي، وإضافة خطوطك الخاصة", SettingKind::Navigation, &[], None, None),
    row("appearance.splash", "موج", "شاشة الدخول", "اختيار افتتاحية التطبيق من ست افتتاحيات، أو عشوائي", SettingKind::Navigation, &[], None, None),
    row("appearance.nav_movies", "موج", "قسم الأفلام في الشريط السفلي", "أقسام الأفلام من إضافاتك مثل Cinemata", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.nav_series", "موج", "قسم المسلسلات في الشريط السفلي", "أقسام المسلسلات من إضافاتك مثل Cinemata", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.nav_lists", "موج", "قسم «قوائمي» في الشريط السفلي", "القوائم الخاصة مثل «أفلام الويكند» والأعمال الأعلى تقييماً", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.poster_press_effect", "موج", "تأثير البوستر عند الضغط أو التحديد", "بدون أي إضاءة خلف البوستر: تكبير ناعم وظل أسود عميق وإطار زجاجي رفيع، والخلفية تبقى داكنة.", SettingKind::Choice, &["Harbor الصافي", "إضاءة محيطية", "تركيز سفلي"], None, None), // TODO(تحقق): الافتراضي
    row("appearance.spoiler_guard", "موج", "مانع الحرق", "يغبّش صورة وعنوان ووصف الحلقات التي لم تتم مشاهدتها بعد", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.auto_translate_subs", "موج", "ترجمة الترجمات للعربي تلقائياً ✨", "عند غياب ترجمة عربية للحلقة تُترجَم ترجمة بلغة أخرى (الإنجليزية أولاً) وتُضاف باسم «عربي ✨ ترجمة موج». يتطلب مفتاح Gemini", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.poster_colors", "موج", "ألوان من البوستر 🎨", "صفحة الفيلم أو المسلسل تاخذ لونها من البوستر نفسه", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.biometric_lock", "موج", "قفل التطبيق بالبصمة 🔒", "يطلب البصمة أو رمز الجوال عند فتح موج أو الرجوع له بعد 30 ثانية", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.hijri_date", "موج", "التاريخ الهجري", "تواريخ نزول الأفلام والحلقات بالهجري", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.arabic_numerals", "موج", "أرقام عربية (١٢٣)", "عرض أرقام التواريخ بالأرقام العربية", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.new_episode_alert", "موج", "تنبيه الحلقات الجديدة", "إشعار أول ما تنزل حلقة جديدة لأي مسلسل في المكتبة", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.month_in_mawj", "موج", "شهرك في موج ✨", "رفيق موج يلخّص مشاهدات آخر 30 يوم والذوق، ويقترح أعمال جديدة", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.theme", "العرض", "السمة", "", SettingKind::Choice, &["بحر موج"], None, Some("بحر موج")), // TODO(تحقق): الافتراضي
    row("appearance.amoled", "العرض", "أسود AMOLED", "استخدام خلفيات سوداء خالصة لشاشات OLED.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.dynamic_bg", "العرض", "لون خلفية متغيّر", "تلوين الرئيسية بتدرّج خفيف من ألوان الصورة المعروضة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.catalog_underline", "العرض", "خط ملوّن تحت عنوان الكتالوج", "خط صغير بلون الثيم تحت عنوان كل كتالوج في الرئيسية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.liquid_glass", "العرض", "تأثيرات الزجاج السائل", "زجاج على شريط التنقل والنوافذ وأزرار المشغل والشاشات السينمائية", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("appearance.app_icon", "العرض", "أيقونة التطبيق", "", SettingKind::Navigation, &[], None, None),
    row("appearance.language", "العرض", "لغة التطبيق", "", SettingKind::Choice, &["العربية"], None, Some("العربية")), // TODO(تحقق): الافتراضي
    row("appearance.nav_bar", "العرض", "شريط التنقل", "", SettingKind::Choice, &[], None, Some("الجانب · تلقائي")), // TODO(تحقق): الافتراضي
    row("appearance.switches", "العرض", "إضافات موج", "مفتاح تشغيل لكل ميزة", SettingKind::Navigation, &[], None, None),
    row("appearance.homescreen", "الرئيسية", "تنسيق الواجهة الرئيسية", "ضبط تنسيق الصفحة الرئيسية، وظهور المحتوى، وسلوك البطاقات", SettingKind::Navigation, &[], None, None),
    row("appearance.groups", "الرئيسية", "المجموعات", "أنشئ مجموعات كتالوجات مخصصة بمجلدات تظهر في الرئيسية.", SettingKind::Navigation, &[], None, None),
    row("appearance.continue_watching", "الرئيسية", "متابعة المشاهدة", "إعدادات قسم متابعة المشاهدة.", SettingKind::Navigation, &[], None, None),
    row("appearance.poster_style", "الرئيسية", "نمط بطاقات الملصقات", "ضبط عرض البطاقة وزوايا الانحناء.", SettingKind::Navigation, &[], None, None),
    row("appearance.streams", "الرئيسية", "مصادر البث", "طريقة عرض نتائج البث وقواعد روابط الشارات.", SettingKind::Navigation, &[], None, None),
    row("appearance.meta", "الرئيسية", "صفحة التفاصيل", "إعدادات شاشات التفاصيل والحلقات.", SettingKind::Navigation, &[], None, None),
];

const HOMESCREEN_ROWS: &[RowDef] = &[
    row("home.show_hero", "الواجهة", "إظهار القسم المميز", "عرض شريط القسم المميز في أعلى الرئيسية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("home.hero_shape", "الواجهة", "شكل الواجهة الرئيسية", "طريقة عرض الصورة المميزة أعلى الرئيسية.", SettingKind::Choice, &["بعرض الشاشة", "بطاقة"], None, None), // TODO(تحقق): الافتراضي
    row("home.hero_trailer", "الواجهة", "تشغيل الإعلان في الواجهة", "تشغيل الإعلانات تلقائياً في الواجهة، ولا تتقدم الشرائح إلا بالسحب.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("home.hero_trailer_sound", "الواجهة", "البدء بالصوت", "تشغيل الإعلان بالصوت، مع إمكانية كتمه من زر السماعة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("home.hero_trailer_delay", "الواجهة", "تأخير بدء الإعلان", "مدة الانتظار بعد ظهور الواجهة قبل بدء الإعلان.", SettingKind::Choice, &["فوري", "2 ث", "3 ث", "5 ث"], None, None), // TODO(تحقق): الافتراضي
    row("home.show_catalog_type", "الواجهة", "إظهار نوع الكتالوج", "إظهار نوع المحتوى بجانب اسم الكتالوج (أفلام/مسلسلات).", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("home.hide_unreleased", "الواجهة", "إخفاء المحتوى الذي لم يصدر بعد", "إخفاء الأفلام والمسلسلات التي لم تُعرض بعد.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("home.hero_catalogs", "الواجهة", "كتالوجات القسم المميز", "", SettingKind::Navigation, &[], None, Some("تم تحديد 3 من 12")),
    row("home.restore_default", "الكتالوجات والمجموعات", "استعادة الافتراضي", "", SettingKind::Action, &[], None, Some("استعادة")),
];

const META_ROWS: &[RowDef] = &[
    row("meta.backdrop_style", "المظهر", "نمط الخلفية", "اختر كيفية ظهور الصور خلف صفحات البيانات الوصفية.", SettingKind::Choice, &["عادي", "سينمائي", "اللون السائد"], None, None), // TODO(تحقق): الافتراضي
    row("meta.poster_transition", "المظهر", "انتقال البوستر", "تكبير البوستر وتمويهه عند فتح صفحة العمل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.icon_actions", "المظهر", "صف أزرار بالأيقونات", "إظهار الإجراءات أيقونات تحت زر التشغيل بدل إخفائها في قائمة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.hero_trailer", "المظهر", "تشغيل الإعلان في الواجهة البارزة", "تشغيل معاينات الإعلان في الواجهة البارزة للبيانات الوصفية عند توفر إعلان.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.hero_trailer_sound", "المظهر", "البدء بالصوت", "تشغيل الإعلان بالصوت، مع إمكانية كتمه من زر السماعة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.dim_unwatched", "المظهر", "تعتيم الحلقات غير المشاهدة", "تعتيم صور الحلقات حتى تشاهدها لتجنب حرق الأحداث.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.random_episode", "المظهر", "عشوائي", "حلقات عشوائية من أي مسلسل، وعند الإيقاف يتوقف الاختيار العشوائي.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.tab_layout", "الأقسام", "تخطيط علامات التبويب", "جمّع الأقسام ضمن علامات تبويب مثل تطبيق التلفاز.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("meta.section.episodes", "الأقسام", "الحلقات", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.section.why_like", "الأقسام", "لماذا قد يعجب", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.section.networks", "الأقسام", "القنوات والمنصات", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.section.cast", "الأقسام", "طاقم العمل", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.section.media", "الأقسام", "الوسائط", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.section.similar", "الأقسام", "مقترحات مشابهة", "", SettingKind::Toggle, &[], None, Some("ظاهر")), // TODO(تحقق): الافتراضي
    row("meta.restore_default", "الأقسام", "استعادة الافتراضي", "", SettingKind::Action, &[], None, Some("استعادة")),
];

const CONTINUEWATCHING_ROWS: &[RowDef] = &[
    row("cw.show", "الظهور", "إظهار متابعة المشاهدة", "عرض صف «متابعة المشاهدة» على الشاشة الرئيسية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.card_style", "الظهور", "نمط البطاقات", "", SettingKind::Choice, &["بطاقة", "عريض", "ملصق"], None, None), // TODO(تحقق): الافتراضي
    row("cw.prefer_episode_stills", "سلوك الحلقة التالية", "تفضيل صور الحلقات في متابعة المشاهدة", "تفضيل الصور المصغرة للحلقات عند توفرها.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.next_after_furthest", "سلوك الحلقة التالية", "الحلقة التالية بعد أبعد حلقة تمت مشاهدتها", "يحدد الحلقة التالية بناءً على أعلى رقم حلقة شاهدته سابقاً.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.show_unaired", "سلوك الحلقة التالية", "إظهار الحلقات غير المعروضة بعد", "إظهار الحلقات القادمة في متابعة المشاهدة قبل موعد عرضها.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.dim_unwatched", "سلوك الحلقة التالية", "تعتيم غير المشاهد في متابعة المشاهدة", "تعتيم صور الحلقات التالية في متابعة المشاهدة لتجنب حرق الأحداث.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.resume_prompt", "عند التشغيل", "طلب الاستئناف عند التشغيل", "إظهار نافذة منبثقة لمتابعة المشاهدة من حيث توقفت عند فتح التطبيق.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("cw.sort", "عند التشغيل", "الترتيب حسب", "", SettingKind::Choice, &["افتراضي", "فرز جميع العناصر حسب الأحدث", "نمط منصات المشاهدة"], None, None), // TODO(تحقق): الافتراضي
    row("cw.upcoming_layout", "عند التشغيل", "الحلقات المتوفرة أولًا، والحلقات القادمة في الأخير", "", SettingKind::Choice, &["مدمج", "صف منفصل للقادم"], None, None), // TODO(تحقق): الافتراضي
];

const POSTERSTYLE_ROWS: &[RowDef] = &[
    row("poster.width", "نمط البطاقات", "العرض", "", SettingKind::Choice, &["مدمج", "كثيف", "قياسي", "مريح", "كبير"], None, Some("العرض: 140dp")), // TODO(تحقق): الافتراضي
    row("poster.corner_radius", "نمط البطاقات", "نصف قطر الزاوية", "", SettingKind::Choice, &["حاد", "كلاسيكي", "مستدير", "كبسولة"], None, Some("استدارة الزوايا: 16dp")), // TODO(تحقق): الافتراضي
    row("poster.hide_labels", "نمط البطاقات", "إخفاء التسميات", "", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("poster.backdrop_logo", "نمط البطاقات", "خلفية مع الشعار دائماً للبوسترات العريضة", "", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("poster.horizontal_cards", "نمط البطاقات", "بطاقات أفقية", "", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("poster.depth_enabled", "تأثير عمق البطاقات", "تفعيل تأثير العمق", "يضيف حافة علوية مضاءة ولمعانًا خفيفًا إلى بطاقات الصور لمنحها إحساسًا بالعمق.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("poster.depth_strength", "تأثير عمق البطاقات", "القوة", "", SettingKind::Choice, &["معطل", "لطيف", "متوازن", "قوي"], None, None), // TODO(تحقق): الافتراضي
    row("poster.depth_edge", "تأثير عمق البطاقات", "امتداد الحافة", "", SettingKind::Choice, &["الأعلى فقط", "النصف", "الإطار كاملًا"], None, None), // TODO(تحقق): الافتراضي
    row("poster.depth_apply_to", "تأثير عمق البطاقات", "تطبيق على", "", SettingKind::Choice, &["الملصقات", "بطاقات الحلقات", "طاقم العمل", "الإعلانات"], None, None), // TODO(تحقق): الافتراضي
    row("poster.custom_source", "مصدر بوسترات مخصص", "نمط رابط بوستر من خدمة خارجية", "إذا لم تتوفر قيمة لعمل ما يُستخدم البوستر الافتراضي.", SettingKind::TextInput, &[], None, Some("https://example.com/poster?id={id}&id_type={id_type}&type={type}")),
    row("poster.custom_apply_to", "مصدر بوسترات مخصص", "تطبيق البوسترات المخصصة على", "", SettingKind::Choice, &["الرئيسية", "متابعة المشاهدة", "المجموعات", "المكتبة", "البحث", "صفحة العمل"], None, None), // TODO(تحقق): الافتراضي
];

const STREAMS_ROWS: &[RowDef] = &[
    row("streams.background", "العرض", "الخلفية", "اختيار خلفية صفحة المصادر.", SettingKind::Choice, &["سينمائي", "عادي"], None, None), // TODO(تحقق): الافتراضي
    row("streams.addon_logo", "العرض", "شعار الإضافة", "إظهار شعار الإضافة واسمها بجانب مصادر البث.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("streams.search_bar", "العرض", "شريط البحث", "حقل تصفية فوق قائمة المصادر للبحث باللغة أو الجودة أو الترميز أو مجموعة الإصدار.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("streams.size_badges", "العرض", "شارات الحجم", "إظهار شارات حجم الملف في نتائج البحث والمصادر داخل المشغل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("streams.in_player", "العرض", "العرض داخل المشغل", "شارات الفيديو والصوت المشغّلين تحت عنوان المشغل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("streams.fusion_position", "نمط Fusion", "موضع الشارة", "حدد مكان ظهور شارات البث على البطاقات.", SettingKind::Choice, &["أعلى", "أسفل"], None, None), // TODO(تحقق): الافتراضي
    row("streams.fusion_links", "نمط Fusion", "روابط شارات Fusion", "لا توجد روابط شارات مضافة حالياً.", SettingKind::TextInput, &[], None, None),
    row("streams.fusion_import", "نمط Fusion", "رابط Fusion", "", SettingKind::Action, &[], None, Some("استيراد")),
];

const CONTENTDISCOVERY_ROWS: &[RowDef] = &[
    row("content.recent_searches", "البحث", "عمليات البحث الأخيرة", "حفظ عمليات البحث الأخيرة وعرضها عند فتح شريط البحث.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("content.addons", "مصادر", "الإضافات", "أضف الإضافات التي تستخدمها مع موج وأدرها.", SettingKind::Navigation, &[], None, None),
    row("content.plugins", "مصادر", "الملحقات", "ثبّت مستودعات أدوات JavaScript لاستخراج المصادر واختبر المزوّدين داخل التطبيق.", SettingKind::Navigation, &[], None, None),
];

const ADDONS_ROWS: &[RowDef] = &[
    row("addons.install_url", "الإضافات", "https://…/manifest.json", "", SettingKind::TextInput, &[], None, Some("تثبيت")),
];

const PLUGINS_ROWS: &[RowDef] = &[
    row("plugins.repositories", "المستودعات المثبتة", "المستودعات المثبتة", "", SettingKind::Info, &[], None, None),
    row("plugins.providers", "المزوّدون", "المزوّدون", "", SettingKind::Info, &[], None, None),
    row("plugins.test_provider", "المزوّدون", "اختبار المزوّد", "", SettingKind::Action, &[], None, None),
];

const PLAYBACK_ROWS: &[RowDef] = &[
    row("playback.player_type", "المشغّل", "نوع المشغل", "", SettingKind::Choice, &["داخلي", "خارجي"], None, None), // TODO(تحقق): الافتراضي
    row("playback.legacy_ui", "المشغّل", "الشكل القديم للمشغل", "استخدام أزرار المشغل الأصلية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.loading_ui", "المشغّل", "واجهة التحميل", "إظهار شاشة التحميل حتى يظهر أول إطار للفيديو.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.loading_stages", "المشغّل", "إظهار مراحل التحميل", "عرض التقدم خطوة بخطوة أثناء تجهيز المشغل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.pause_details", "المشغّل", "تفاصيل عند الإيقاف المؤقت", "إظهار تفاصيل العمل بعد 5 ثوانٍ من الإيقاف المؤقت.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.content_warnings", "المشغّل", "تحذيرات المحتوى", "عرض تصنيف المحتوى عند بدء التشغيل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.after_movie", "المشغّل", "اقتراحات بعد الفيلم", "اقتراح أعمال مشابهة عند وصول الفيلم إلى شارة النهاية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.mini_player", "المشغّل", "المشغل المصغّر", "زر المشغل المصغّر داخل المشغل لمتابعة المشاهدة في نافذة عائمة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.private_watching", "المشغّل", "المشاهدة الخاصة", "عدم حفظ التقدم أو متابعة المشاهدة أو حالة المشاهدة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.buffering", "المشغّل", "التخزين المؤقت", "", SettingKind::Choice, &["خفيف", "متوازن", "سريع"], None, None), // TODO(تحقق): الافتراضي
    row("playback.seek_thumbnails", "اللمس", "صور مصغّرة في شريط التقدم", "إطار معاينة فوق شريط التقدم أثناء السحب.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.touch_gestures", "اللمس", "إيماءات اللمس", "السماح بالسحب والنقر المزدوج على سطح المشغّل للتقديم أو الترجيع وضبط الصوت والإضاءة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.swipe_seek", "اللمس", "السحب للتقديم", "السحب يميناً أو يساراً للتنقل في الفيديو.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.long_press_speed", "اللمس", "الضغط المطوّل للتسريع", "اضغط مطولًا في أي مكان على سطح المشغّل لزيادة سرعة التشغيل مؤقتًا.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.long_press_rate", "اللمس", "سرعة الضغط المطوّل", "", SettingKind::Choice, &[], None, Some("2.0x")), // TODO(تحقق): الافتراضي
    row("playback.skip_back", "اللمس", "التخطي للخلف", "", SettingKind::Choice, &[], None, Some("10 ثانية")), // TODO(تحقق): الافتراضي
    row("playback.skip_forward", "اللمس", "التخطي للأمام", "", SettingKind::Choice, &[], None, Some("10 ثانية")), // TODO(تحقق): الافتراضي
    row("playback.audio_lang", "الترجمة والصوت", "لغة الصوت المفضلة", "", SettingKind::Choice, &[], None, Some("اللغة الأصلية")), // TODO(تحقق): الافتراضي
    row("playback.audio_lang_secondary", "الترجمة والصوت", "لغة الصوت الثانوية", "", SettingKind::Choice, &[], None, Some("لا شيء")), // TODO(تحقق): الافتراضي
    row("playback.sub_lang", "الترجمة والصوت", "اللغة المفضلة", "", SettingKind::Choice, &[], None, Some("العربية")), // TODO(تحقق): الافتراضي
    row("playback.sub_lang_secondary", "الترجمة والصوت", "اللغة المفضلة الثانوية", "", SettingKind::Choice, &[], None, Some("الإنجليزية")), // TODO(تحقق): الافتراضي
    row("playback.remove_sdh", "الترجمة والصوت", "إزالة وصف الأصوات", "إخفاء وصف الأصوات وأسماء المتحدثين من الترجمات النصية.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.forced_subs", "الترجمة والصوت", "استخدام الترجمات الإجبارية", "تفضيل الترجمات الإجبارية عندما تتطابق لغة الصوت مع لغة الترجمة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.preferred_subs_only", "الترجمة والصوت", "إظهار اللغات المفضلة فقط", "إظهار الترجمات المطابقة للغات الترجمة المفضلة لديك فقط.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.subs_on_rewind", "الترجمة والصوت", "إظهار الترجمة عند الرجوع", "عند إيقاف الترجمة تظهر تلقائياً أثناء الرجوع.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.sub_size", "عرض الترجمة", "حجم الترجمة", "", SettingKind::Choice, &[], None, Some("26sp")), // TODO(تحقق): الافتراضي
    row("playback.sub_height", "عرض الترجمة", "الارتفاع", "", SettingKind::Choice, &[], None, Some("8%")), // TODO(تحقق): الافتراضي
    row("playback.sub_bold", "عرض الترجمة", "عريض", "استخدام وزن خط أثقل للترجمة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.sub_font", "عرض الترجمة", "الخط", "", SettingKind::Choice, &["الافتراضي", "Almarai", "Bakery Cake"], None, None), // TODO(تحقق): الافتراضي
    row("playback.sub_outline", "عرض الترجمة", "حدود النص", "إظهار حدود حول نص الترجمة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.sub_shadow", "عرض الترجمة", "الظل", "ظل خفيف خلف نص الترجمة ليبقى مقروءاً في المشاهد الساطعة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.libass", "عرض الترجمة", "استخدام libass لترجمات ASS/SSA", "تجريبي: عرض متقدم لترجمات ASS/SSA (الأنماط والمواضع والحركات)", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("playback.p2p", "التورنت P2P", "البث عبر P2P", "السماح بمصادر البث عبر الند للند (تورنت)", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
];

const INTEGRATIONS_ROWS: &[RowDef] = &[
    row("integrations.debrid", "الخدمات المرتبطة", "الحسابات المرتبطة", "ربط الحسابات للحصول على الروابط والوصول للمكتبات", SettingKind::Navigation, &[], None, None),
    row("integrations.tmdb", "الخدمات المرتبطة", "إثراء بيانات TMDB", "عناصر التحكم في إثراء البيانات الوصفية", SettingKind::Navigation, &[], None, None),
    row("integrations.mdblist", "الخدمات المرتبطة", "تقييمات MDBList", "مصادر التقييمات الخارجية", SettingKind::Navigation, &[], None, None),
    row("integrations.omdb", "الخدمات المرتبطة", "تقييمات OMDb", "مفتاح شخصي لتقييمات IMDb الدقيقة للحلقات", SettingKind::Navigation, &[], None, None),
    row("integrations.livetv", "الخدمات المرتبطة", "البث المباشر", "إضافة قوائم M3U للقنوات المباشرة.", SettingKind::Navigation, &[], None, None),
    // مفتاح Gemini: النص حرفياً من موج (verify-mawj §6، بلوك
    // «🔑 مفتاح Gemini» في الإعدادات ← «المزايا»)؛ موضعه هنا
    // في التكاملات مؤقت TODO(تحقق) حتى تُبنى صفحة المزايا.
    row("gemini.api_key", "الخدمات المرتبطة", "🔑 مفتاح Gemini", "يُنشأ مجاناً من aistudio.google.com ← Get API key، ويُحفظ على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("integrations.discord", "الخدمات المرتبطة", "Discord", "عرض ما يُشاهَد الآن في حالة Discord", SettingKind::Navigation, &[], None, None),
    row("integrations.media_servers", "الخدمات المرتبطة", "خوادم الوسائط", "Jellyfin و Plex و Emby", SettingKind::Navigation, &[], None, None),
];

const DEBRID_ROWS: &[RowDef] = &[
    // مفتاح عام واحد مؤقتاً؛ موج يحفظ لكل مزوّد (`debrid:<id>`).
    // TODO(تحقق): صفوف المزوّدين ونصوصها من كود موج.
    row("debrid.api_key", "الخدمات المرتبطة", "مفتاح خدمة الديبريد", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("debrid.cloud_library", "الخدمات المرتبطة", "المكتبة السحابية", "تصفّح وشغّل الملفات الموجودة بالفعل في حساباتك المرتبطة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("debrid.resolve_links", "الخدمات المرتبطة", "تجهيز الروابط القابلة للتشغيل", "اطلب من خدمة مرتبطة تجهيز رابط قابل للتشغيل عند الحاجة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("debrid.max_results", "إدارة النتائج", "الحد الأقصى للنتائج", "تحديد عدد النتائج التي تظهر.", SettingKind::Number, &[], None, Some("20")), // TODO(تحقق): الافتراضي
    row("debrid.sort", "إدارة النتائج", "ترتيب النتائج", "اختر كيفية ترتيب النتائج.", SettingKind::Choice, &[], None, Some("الجودة ثم الحجم")), // TODO(تحقق): الافتراضي
    row("debrid.max_per_quality", "إدارة النتائج", "الحد الأقصى لكل دقة", "حدّ من تكرار نتائج 2160p و1080p و720p بعد الفرز.", SettingKind::Number, &[], None, Some("3")), // TODO(تحقق): الافتراضي
    row("debrid.size_range", "إدارة النتائج", "نطاق الحجم", "تصفية النتائج حسب حجم الملف.", SettingKind::Choice, &[], None, Some("≤ 60 GB")), // TODO(تحقق): الافتراضي
];

const LIVETV_ROWS: &[RowDef] = &[
    row("livetv.show_in_nav", "التنقل", "إظهار البث المباشر في التنقل", "عرض تبويب البث المباشر في شريط التنقل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("livetv.xtream", "المزوّدون", "Xtream", "الاتصال برابط الخادم واسم المستخدم وكلمة المرور.", SettingKind::Navigation, &[], None, None),
    row("livetv.stalker", "المزوّدون", "بوابة Stalker", "الاتصال برابط البوابة وعنوان MAC، وبيانات الدخول اختيارية.", SettingKind::Navigation, &[], None, None),
    row("livetv.m3u_lists", "القوائم", "قوائم M3U", "تظهر قنوات كل القوائم المضبوطة في تبويب البث المباشر.", SettingKind::Navigation, &[], None, None),
    row("livetv.m3u_add_file", "القوائم", "إضافة ملف M3U", "", SettingKind::Action, &[], None, Some("اختيار ملف")),
    row("livetv.epg_auto", "دليل البرامج (EPG)", "اكتشاف الأدلة تلقائياً", "تحميل أدلة XMLTV المرتبطة بالقوائم ومن مزوّدي Xtream وStalker المتصلين.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("livetv.epg_urls", "دليل البرامج (EPG)", "أدلة XMLTV", "إضافة روابط أدلة XMLTV (.xml أو .xml.gz)، وتُطابَق القنوات بـ tvg-id أو باسم القناة.", SettingKind::TextInput, &[], None, None),
    row("livetv.epg_refresh", "دليل البرامج (EPG)", "تحديث الدليل", "إعادة التحميل يدوياً", SettingKind::Action, &[], None, Some("إعادة التحميل")),
    row("livetv.channels_refresh", "دليل البرامج (EPG)", "إعادة تحميل القنوات", "", SettingKind::Action, &[], None, Some("إعادة التحميل")),
    row("livetv.guide_refresh", "دليل البرامج (EPG)", "إعادة تحميل الدليل", "", SettingKind::Action, &[], None, Some("إعادة التحميل")),
];

const TMDB_ROWS: &[RowDef] = &[
    row("tmdb.enabled", "إثراء بيانات TMDB", "تفعيل تحسين TMDB", "استخدام TMDB كمصدر بيانات لتحسين معلومات الإضافات", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.language", "إثراء بيانات TMDB", "اللغة", "لغة بيانات TMDB للعناوين والشعارات والحقول المفعلة", SettingKind::Choice, &[], None, Some("العربية (ar)")), // TODO(تحقق): الافتراضي
    row("tmdb.api_key", "إثراء بيانات TMDB", "مفتاح API شخصي", "استخدام مفتاح TMDB شخصي، أو يُترك فارغاً لاستخدام الافتراضي.", SettingKind::TextInput, &[], None, None),
    row("tmdb.unit.artwork", "الوحدات", "الصور الفنية", "الشعارات وصور الخلفية من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.basic", "الوحدات", "معلومات أساسية", "الوصف، التصنيفات، والتقييم من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.details", "الوحدات", "التفاصيل", "مدة العرض، تاريخ الإصدار، الدولة، واللغة من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.cast", "الوحدات", "طاقم العمل", "الممثلون مع الصور، المخرج، والكاتب من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.episodes", "الوحدات", "الحلقات", "عناوين الحلقات، الملخصات، الصور، ومدة العرض من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.episode_ratings", "الوحدات", "تقييمات الحلقات", "تقييمات IMDb من OMDb على بطاقات الحلقات، وإن لم تتوفر فمن TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.networks", "الوحدات", "القنوات", "القنوات مع الشعارات من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.companies", "الوحدات", "شركات الإنتاج", "شركات الإنتاج من TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.collections", "الوحدات", "المجموعات", "سلاسل أفلام TMDB بترتيب الإصدار", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.trailers", "الوحدات", "الإعلانات", "العروض الدعائية المقترحة من فيديوهات TMDB", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.similar", "الوحدات", "مقترحات مشابهة", "خلفيات توصيات TMDB في صفحة التفاصيل", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("tmdb.unit.season_posters", "الوحدات", "ملصقات المواسم", "استخدام ملصقات مواسم TMDB في محدد المواسم.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
];

const MDBLIST_ROWS: &[RowDef] = &[
    row("mdblist.enabled", "تقييمات MDBList", "تفعيل تقييمات MDBList", "جلب التقييمات من مصادر خارجية في شاشة التفاصيل", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    // TODO(تحقق): موضع مفتاح MDBList ونصه في موج (بيانات
    // اعتماده تُزامَن في موج، verify-mawj §2).
    row("mdblist.api_key", "تقييمات MDBList", "مفتاح API شخصي", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("mdblist.sources", "تقييمات MDBList", "مصادر التقييمات الخارجية", "", SettingKind::Choice, &["IMDb", "TMDB", "Rotten Tomatoes", "Metacritic", "Trakt", "Letterboxd", "MyAnimeList"], None, None), // TODO(تحقق): الافتراضي
];

const OMDB_ROWS: &[RowDef] = &[
    row("omdb.api_key", "تقييمات OMDb", "مفتاح OMDb شخصي", "مفتاح من omdbapi.com/apikey.aspx لجلب تقييم IMDb لكل حلقة.", SettingKind::TextInput, &[], None, None),
];

const TRACKING_ROWS: &[RowDef] = &[
    row("tracking.library_source", "المصادر", "المكتبة", "استخدام قائمة مشاهدة Trakt وقوائمك الشخصية.", SettingKind::Choice, &["موج", "Trakt", "Simkl"], None, None), // TODO(تحقق): الافتراضي
    row("tracking.progress_source", "المصادر", "تقدم المشاهدة", "استئناف المشاهدة باستخدام تقدم التشغيل من Trakt.", SettingKind::Choice, &["موج", "Trakt", "Simkl"], None, None), // TODO(تحقق): الافتراضي
    row("tracking.suggestions_source", "المصادر", "الاقتراحات", "استخدام عناوين ذات صلة مخصصة من Trakt.", SettingKind::Choice, &["TMDB", "Trakt", "Simkl"], None, None), // TODO(تحقق): الافتراضي
    row("tracking.anime_id", "ميزات Simkl", "تفضيل معرّف الأنمي", "اختر المعرّف الخارجي الذي يُستخدم كمعرّف أساسي لإدخالات الأنمي.", SettingKind::Choice, &[], None, Some("IMDB")), // TODO(تحقق): الافتراضي
    row("tracking.in_app_rating", "التقييمات", "التقييم داخل التطبيق", "إظهار التقييم في صفحة العمل وزر تقييم في المشغل، ويُحفظ التقييم في خدمات التتبع المرتبطة.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    // مفاتيح إدخال يدوي بطلب دفعة الإدخال الآمن؛ TODO(تحقق):
    // تدفقات OAuth ومواضعها ونصوصها في موج لم تُتحقق من الكود.
    row("trakt.client_id", "مفاتيح الخدمات", "معرّف عميل Trakt", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("trakt.access_token", "مفاتيح الخدمات", "رمز وصول Trakt", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("simkl.client_id", "مفاتيح الخدمات", "معرّف عميل Simkl", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("simkl.access_token", "مفاتيح الخدمات", "رمز وصول Simkl", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
    row("anilist.access_token", "مفاتيح الخدمات", "رمز وصول AniList", "يُحفظ مشفّراً على هذا الجهاز فقط.", SettingKind::TextInput, &[], None, None),
];

const SWITCHES_ROWS: &[RowDef] = &[
];

const FONTS_ROWS: &[RowDef] = &[
    row("fonts.arabic", "الخطوط", "الخط العربي", "للحروف العربية", SettingKind::Choice, &["الخط الأصلي", "ثمانية", "ثمانية سيرف", "المراعي", "القاهرة", "تجوّل", "IBM Plex عربي"], None, None), // TODO(تحقق): الافتراضي
    row("fonts.english", "الخطوط", "الخط الإنجليزي", "للحروف الإنجليزية (العناوين والأرقام)", SettingKind::Choice, &["الخط الأصلي", "Barlow", "Poppins", "Lato", "Ubuntu", "Bebas", "Cinzel"], None, None), // TODO(تحقق): الافتراضي
    row("fonts.custom", "الخطوط المضافة", "الخطوط المضافة", "أضف أي خط ttf أو otf من جوالك.", SettingKind::Action, &[], None, Some("إضافة خط من الجوال")),
];

const SPLASH_ROWS: &[RowDef] = &[
    row("splash.ident", "شاشة الدخول", "الافتتاحية", "تُختار افتتاحية التطبيق، ويظهر الاختيار من التشغيل التالي.", SettingKind::Choice, &["المدّ", "المنارة", "الفجر", "الشراع", "اللؤلؤة", "الموجة", "عشوائي 🎲", "بدون افتتاحية"], None, None), // TODO(تحقق): الافتراضي
    row("splash.preview", "شاشة الدخول", "معاينة", "", SettingKind::Action, &[], None, Some("▶ معاينة")),
];

const NOTIFICATIONS_ROWS: &[RowDef] = &[
    row("notifications.episode_alerts", "الإشعارات · التنبيهات", "تنبيهات صدور الحلقات", "جدولة إشعارات محلية عند توفر حلقة جديدة من مسلسل محفوظ.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("notifications.test", "الإشعارات · التنبيهات", "إرسال إشعار تجريبي", "", SettingKind::Action, &[], None, None),
];

const DOWNLOADS_ROWS: &[RowDef] = &[
    row("downloads.allow_mobile_data", "التنزيلات", "السماح ببيانات الجوال", "التحميل يبدأ على Wi-Fi فقط افتراضياً، وهذا الخيار يسمح به على بيانات الجوال.", SettingKind::Toggle, &[], Some(DefaultValue::Bool(false)), None),
    row("downloads.show_button", "التنزيلات", "إظهار زر التحميل", "زر تحميل تحت زر التشغيل في صفحة العمل.", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("downloads.location", "التنزيلات", "مكان التحميل", "", SettingKind::Choice, &[], None, Some("التخزين الداخلي (خاص)")), // TODO(تحقق): الافتراضي
    row("downloads.restore_default", "التنزيلات", "إعادة إلى الافتراضي", "", SettingKind::Action, &[], None, Some("إعادة")),
];

const ACCOUNT_ROWS: &[RowDef] = &[
    row("account.status", "الحساب", "الحالة", "", SettingKind::Info, &[], None, Some("تم تسجيل الدخول")),
    row("account.email", "الحساب", "البريد الإلكتروني", "", SettingKind::Info, &[], None, None),
    row("account.sign_out", "الحساب", "تسجيل الخروج", "ستتم إعادتك إلى شاشة تسجيل الدخول.", SettingKind::Action, &[], None, None),
    row("account.delete", "الحساب", "حذف الحساب", "سيؤدي هذا إلى حذف حسابك وجميع البيانات المرتبطة به نهائيًا.", SettingKind::Action, &[], None, None),
];

const ADVANCED_ROWS: &[RowDef] = &[
    row("advanced.remember_user", "متقدم · بدء التشغيل", "تذكر آخر مستخدم", "تذكر آخر ملف مستخدم تم اختياره عند بدء التشغيل", SettingKind::Toggle, &[], None, None), // TODO(تحقق): الافتراضي
    row("advanced.dns", "الشبكة", "DNS", "يُستخدم لكل اتصالات موج على هذا الجهاز.", SettingKind::Choice, &[], None, Some("افتراضي النظام")), // TODO(تحقق): الافتراضي
    row("advanced.sentry", "التشخيصات", "تقارير الأعطال عبر Sentry", "إرسال تقارير الأعطال وANR مع سياق آمن. مفعّل افتراضيًا.", SettingKind::Toggle, &[], Some(DefaultValue::Bool(true)), None),
    row("advanced.diagnostic_logs", "التشخيصات", "سجلات التشخيص", "عرض سجلات التطبيق أو نسخها أو مسحها", SettingKind::Navigation, &[], None, None),
    row("advanced.clear_continue_cache", "ذاكرة التخزين المؤقت", "مسح ذاكرة التخزين المؤقت لقائمة المتابعة", "إزالة بيانات متابعة المشاهدة المخزنة مؤقتًا وتحديث تقدم المشاهدة", SettingKind::Action, &[], None, Some("مسح")),
    row("advanced.clear_data_cache", "ذاكرة التخزين المؤقت", "مسح ذاكرة البيانات المؤقتة", "حذف الأنواع والمدد وتقويم الإصدارات المخزّنة ثم جلبها من جديد", SettingKind::Action, &[], None, Some("مسح")),
    row("advanced.export", "النسخ الاحتياطي", "تصدير الإعدادات", "ملف واحد فيه كل الإعدادات والإضافات", SettingKind::Action, &[], None, Some("تصدير")),
    row("advanced.import", "النسخ الاحتياطي", "استيراد الإعدادات", "", SettingKind::Action, &[], None, Some("استيراد")),
];

const UPDATES_ROWS: &[RowDef] = &[
    row("updates.check", "التحديثات", "التحقق من التحديثات", "تحميل أحدث إصدار", SettingKind::Action, &[], None, Some("تحقق")),
    row("updates.whats_new", "التحديثات", "الجديد", "ما تغيّر في الإصدارات الأخيرة", SettingKind::Navigation, &[], None, None),
    row("updates.current_version", "التحديثات", "الإصدار الحالي", "", SettingKind::Info, &[], None, Some("v1.0.183")),
];

const ABOUT_ROWS: &[RowDef] = &[
    row("about.supporters", "حول", "الداعمون والمساهمون", "تقدير مفتوح وشكر للمساهمين في المشروع", SettingKind::Navigation, &[], None, None),
    row("about.licenses", "حول", "التراخيص والإسناد", "مصادر البيانات والإقرارات وتراخيص المنصة", SettingKind::Navigation, &[], None, None),
    row("about.privacy", "حول", "سياسة الخصوصية", "", SettingKind::Navigation, &[], None, None),
];

pub const PAGES: &[PageDef] = &[
    PageDef { id: PageId::Appearance, title: "التخطيط (المظهر)", layer: Some(Layer::Surface), source: "settings/AppearanceSettingsPage.kt", rows: APPEARANCE_ROWS },
    PageDef { id: PageId::Homescreen, title: "تنسيق الواجهة الرئيسية", layer: Some(Layer::Surface), source: "settings/HomescreenSettingsPage.kt", rows: HOMESCREEN_ROWS },
    PageDef { id: PageId::Meta, title: "صفحة التفاصيل", layer: Some(Layer::Surface), source: "settings/MetaScreenSettingsPage.kt", rows: META_ROWS },
    PageDef { id: PageId::ContinueWatching, title: "متابعة المشاهدة", layer: Some(Layer::Surface), source: "settings/ContinueWatchingSettingsPage.kt", rows: CONTINUEWATCHING_ROWS },
    PageDef { id: PageId::PosterStyle, title: "نمط بطاقات الملصقات", layer: Some(Layer::Surface), source: "settings/PosterCustomizationSettingsPage.kt", rows: POSTERSTYLE_ROWS },
    PageDef { id: PageId::Streams, title: "مصادر البث", layer: Some(Layer::Depth), source: "settings/StreamsSettingsPage.kt", rows: STREAMS_ROWS },
    PageDef { id: PageId::ContentDiscovery, title: "المحتوى والاستكشاف", layer: Some(Layer::Depth), source: "settings/ContentDiscoverySettingsPage.kt", rows: CONTENTDISCOVERY_ROWS },
    PageDef { id: PageId::Addons, title: "الإضافات", layer: Some(Layer::Depth), source: "settings/AddonsSettingsPage.kt", rows: ADDONS_ROWS },
    PageDef { id: PageId::Plugins, title: "الملحقات", layer: Some(Layer::Depth), source: "settings/PluginsSettingsPage.kt", rows: PLUGINS_ROWS },
    PageDef { id: PageId::Playback, title: "التشغيل", layer: Some(Layer::Depth), source: "settings/PlaybackSettingsPage.kt", rows: PLAYBACK_ROWS },
    PageDef { id: PageId::Integrations, title: "التكاملات", layer: Some(Layer::Depth), source: "settings/IntegrationsSettingsPage.kt", rows: INTEGRATIONS_ROWS },
    PageDef { id: PageId::Debrid, title: "الحسابات المرتبطة", layer: Some(Layer::Depth), source: "settings/DebridSettingsPage.kt", rows: DEBRID_ROWS },
    PageDef { id: PageId::LiveTv, title: "البث المباشر", layer: Some(Layer::Depth), source: "settings/LiveTvSettingsPage.kt", rows: LIVETV_ROWS },
    PageDef { id: PageId::Tmdb, title: "إثراء بيانات TMDB", layer: Some(Layer::Depth), source: "settings/TmdbSettings…", rows: TMDB_ROWS },
    PageDef { id: PageId::MdbList, title: "تقييمات MDBList", layer: Some(Layer::Depth), source: "settings/MdbListSettingsPage.kt", rows: MDBLIST_ROWS },
    PageDef { id: PageId::Omdb, title: "تقييمات OMDb", layer: Some(Layer::Depth), source: "settings/OmdbSettingsPage.kt", rows: OMDB_ROWS },
    PageDef { id: PageId::Tracking, title: "التتبع", layer: Some(Layer::Depth), source: "tracking/ · settings/SimklSyncInfoDialog.kt", rows: TRACKING_ROWS },
    PageDef { id: PageId::Switches, title: "إضافات موج", layer: Some(Layer::Surface), source: "settings/LuxoFeatureSwitches.kt · luxo/LuxoFeatures", rows: SWITCHES_ROWS },
    PageDef { id: PageId::Fonts, title: "الخطوط", layer: Some(Layer::Surface), source: "settings/LuxoFontsSettingsPage.kt", rows: FONTS_ROWS },
    PageDef { id: PageId::Splash, title: "شاشة الدخول", layer: Some(Layer::Surface), source: "settings/LuxoSplashSettingsPage.kt · splash/MawjIdents.kt", rows: SPLASH_ROWS },
    PageDef { id: PageId::Notifications, title: "الإشعارات", layer: Some(Layer::Surface), source: "settings/NotificationsSettingsPage.kt", rows: NOTIFICATIONS_ROWS },
    PageDef { id: PageId::Downloads, title: "التنزيلات", layer: Some(Layer::Bottom), source: "settings/DownloadsSettingsPage.kt", rows: DOWNLOADS_ROWS },
    PageDef { id: PageId::Account, title: "الحساب", layer: Some(Layer::Bottom), source: "settings/AccountSettingsPage.kt", rows: ACCOUNT_ROWS },
    PageDef { id: PageId::Advanced, title: "متقدم", layer: Some(Layer::Bottom), source: "settings/AdvancedSettingsPage.kt · SettingsConfigBackupSection.kt", rows: ADVANCED_ROWS },
    PageDef { id: PageId::Updates, title: "التحديثات", layer: Some(Layer::Bottom), source: "features/whatsnew", rows: UPDATES_ROWS },
    PageDef { id: PageId::About, title: "حول", layer: Some(Layer::Bottom), source: "settings/SupportersContributorsPage.kt · LicensesAttributionsPage.kt", rows: ABOUT_ROWS },
];
