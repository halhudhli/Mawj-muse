//! مفاتيح «إضافات موج» الـ136 حرفياً من المرجع mawj-3
//! (القسم 3.17 «إضافات موج — كل المفاتيح»،
//! `settings/LuxoFeatureSwitches.kt · luxo/LuxoFeatures`).
//! وُلّد هذا الملف آلياً من HTML حتى لا يضيع حرف؛ الترتيب كما
//! في المرجع (عمودان للاختصار هناك، وعمود واحد بوصف كامل في موج).
//!
//! TODO(تحقق): أسماء الحقول/المفاتيح الحقيقية في LuxoFeatures
//! وافتراضي كل مفتاح — ملاحظة المرجع: «حالة التشغيل/الإيقاف هنا
//! للتوضيح فقط، والافتراضي الحقيقي من LuxoFeatures». لذلك
//! `default_on: None` للجميع و`id` مؤقت بالترتيب (`luxo-001`…)
//! لا يُستخدم مفتاحَ تخزين نهائياً قبل مطابقة الكود، وإلا ضاعت
//! إعدادات المستخدم عند تصحيح الأسماء.

use crate::SwitchDef;

/// عدد مفاتيح إضافات موج (غير مفاتيح التلفزيون).
pub const SWITCH_COUNT: usize = 136;

pub const SWITCHES: [SwitchDef; SWITCH_COUNT] = [
    SwitchDef { index: 1, id: "luxo-001", name: "السلاسل 🎞️", description: "فهرس الأعمال ذات الأجزاء المتعددة: أفلام ومسلسلات وأنمي، بترتيب المشاهدة مع علامة على ما تمت مشاهدته", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 2, id: "luxo-002", name: "القنوات وشركات الإنتاج بتصميم موج 🏢", description: "بطاقات داكنة بشعارات واضحة، وصفحة جديدة لكل شركة فيها الأفلام والمسلسلات مع ترتيب وفلتر تقييم", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 3, id: "luxo-003", name: "ترجمة الترجمة للعربي 🌐", description: "زر في قائمة المشغل يترجم ترجمة إنجليزية (أو غيرها) للعربي بـ Gemini بنفس التوقيت، وتنحفظ للمرة الجاية", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 4, id: "luxo-004", name: "علامات داخل الحلقة 🔖", description: "حفظ لحظة مع ملاحظة من قائمة المشغل، والرجوع لها بضغطة، وتظهر في صفحة العمل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 5, id: "luxo-005", name: "توضيح الحوار + صوت ليلي 🗣️🌙", description: "في قائمة المشغل: رفع صوت الكلام، وتهدئة الأصوات العالية ورفع الهادئة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 6, id: "luxo-006", name: "شارك المشهد مع الترجمة 🎬", description: "بطاقة فيها لقطة المشهد وسطر الترجمة واسم العمل، جاهزة للمشاركة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 7, id: "luxo-007", name: "نبهني لما ينزل ⏰", description: "للأفلام التي لم تُطرح رقمياً بعد، ولأعمال الممثلين المتابَعين: يصل إشعار عند النزول", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 8, id: "luxo-008", name: "البحث بالوصف والصوت 🔎🎙️", description: "يُكتب أو يُقال وصف العمل (مثل «رجل عالق في المريخ») فيظهر العمل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 9, id: "luxo-009", name: "قارن بين عملين ⚖️", description: "جنباً إلى جنب: التقييم والمدة والمواسم والإخراج والبطولة ورأي رفيق موج", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 10, id: "luxo-010", name: "أغاني البداية والنهاية للأنمي 🎌", description: "في الموسيقى: الأوبننق والإندنق الرسمية بالصوت والفيديو من AnimeThemes", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 11, id: "luxo-011", name: "لوحة الذوق (Bento) 🍱", description: "في «ذوقي»: اللقب، خريطة العالم، ساعة المشاهدة، العقود، الممثلون والمخرجون والاستوديوهات، توأم الذوق ومزاج كل شهر، مع المشاركة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 12, id: "luxo-012", name: "الوقت المتبقي وخطة الإنهاء ⏳", description: "في صفحة المسلسل: كم حلقة وساعة متبقية، ومتى يُنتهى منه حسب عدد الحلقات يومياً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 13, id: "luxo-013", name: "ذاكرة إعدادات كل مسلسل 🧠", description: "لغة الصوت والترجمة وسرعة التشغيل تُحفظ لكل مسلسل وتُطبَّق تلقائياً في حلقاته", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 14, id: "luxo-014", name: "الوضع الخاص 🕶️", description: "زر في «حسابي»: عند تشغيله لا يُسجَّل التقدم ولا السجل ولا يُرسل شيء إلى Trakt", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 15, id: "luxo-015", name: "تقدّمك في أعمال الممثل 📊", description: "في صفحة الممثل: دائرة بعدد ما شوهد من أعماله، وبالضغط تظهر قائمتا ما شوهد وما لم يُشاهَد", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 16, id: "luxo-016", name: "من أين أبدأ؟ 🧭", description: "ثلاثة اختيارات من أعمال الممثل غير المشاهَدة: الأعلى تقييماً، والأشهر، وجوهرة مخفية", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 17, id: "luxo-017", name: "ماراثون الممثل 🍿", description: "أفضل أعماله غير المشاهَدة مرتبة زمنياً، مع إضافتها كلها إلى المكتبة بضغطة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 18, id: "luxo-018", name: "صوره عبر السنين 📸", description: "صور الممثل من أعماله مرتبة بالسنة من بداياته إلى اليوم", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 19, id: "luxo-019", name: "الأدوار الصوتية 🎙️", description: "قسم للأعمال التي أدّى فيها الممثل بصوته", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 20, id: "luxo-020", name: "قارن ممثلين ⚖️", description: "مقارنة الممثل بآخر: عدد الأعمال والتقييم وسنوات المسيرة والأعمال التي جمعتهما", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 21, id: "luxo-021", name: "لعبة الدرجات الست 🔗", description: "أقصر طريق بين ممثلَين عبر الأعمال المشتركة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 22, id: "luxo-022", name: "من أي عمل هذه اللقطة؟ 🎯", description: "لعبة: تظهر لقطة من أعمال الممثل ويُخمَّن العمل من ثلاثة خيارات", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 23, id: "luxo-023", name: "مسيرته حول العالم 🌍", description: "الدول التي صُنعت فيها أشهر أعمال الممثل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 24, id: "luxo-024", name: "حقائق سريعة عن الممثل 💡", description: "معلومات موثوقة عن مسيرته (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 25, id: "luxo-025", name: "تذكير بعيد ميلاد الممثل 🎂", description: "تنبيه في يوم ميلاده مع اقتراح عمل من أعماله", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 26, id: "luxo-026", name: "تفاصيل الممثل في «ذوقي» 🎭", description: "بالضغط على ممثل في «الممثلون الأكثر حضوراً» تظهر الأعمال التي شوهدت له", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 27, id: "luxo-027", name: "قاعة العرض لصفحة الشركة 🎭", description: "صفحة شركة الإنتاج كقاعة سينما: شاشة وستائر وشريط فيلم للعصور والأعمال الأيقونية والجوائز", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 28, id: "luxo-028", name: "عرض مختصر لبيانات المصدر 🧾", description: "تختصر بطاقة المصدر نص الإضافة في أربعة أسطر: الدقة، والصورة، والصوت، والحجم. عند الإيقاف يظهر نص الإضافة كاملاً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 29, id: "luxo-029", name: "حركة البوسترات ✨", description: "البوسترات الظاهرة على الشاشة تقترب وتبتعد بهدوء وتعبرها لمعة خفيفة، وتتوقف الحركة أثناء التمرير", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 30, id: "luxo-030", name: "تحسين الصورة في المشغل 🎬", description: "في قائمة المشغل: مطابقة سرعة الشاشة مع الفيلم، ونعومة الحركة، وتحسين الدقة (Anime4K)، وإزالة التكتل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 31, id: "luxo-031", name: "تحسين الصوت في المشغل 🎧", description: "في قائمة المشغل: صوت محيطي للسماعات، وتوحيد مستوى الصوت بين المصادر، وتعويض تأخير سماعات البلوتوث لكل سماعة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 32, id: "luxo-032", name: "تبديل البوسترات", description: "إذا كان للعمل أكثر من بوستر تتناوب بهدوء، العربية أولاً ثم غيرها", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 33, id: "luxo-033", name: "حفظ توقيت الترجمة لكل عمل", description: "عند تعديل توقيت الترجمة في حلقة يُحفظ لباقي حلقات المسلسل وللفيلم، ويعود تلقائياً في المرة القادمة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 34, id: "luxo-034", name: "إصلاح ترميز الترجمة 🔤", description: "تُقرأ كل ملفات الترجمة بقاعدة واحدة: ملف UTF-8 السليم يبقى كما هو، والعربي المحفوظ بترميز ويندوز يُصلَح تلقائياً، مع خيار يدوي في قائمة المشغل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 35, id: "luxo-035", name: "فتح العمل بلا انتظار 🖼️", description: "عند فتح عمل من الرئيسية تظهر صورته وشعاره وقصته فوراً بدل شاشة سوداء، إلى أن تكتمل صفحته", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 36, id: "luxo-036", name: "التقييم بأطوار القمر", description: "هلال للتقييم المنخفض يكبر حتى يصير بدراً عند 9 فأعلى، بدل النجمة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 37, id: "luxo-037", name: "التحميل بأطوار القمر", description: "علامة التحميل قمر يمر من هلال إلى بدر بدل الدائرة الدوّارة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 38, id: "luxo-038", name: "خط الأفق", description: "خط ذهبي رفيع تقف عليه عناوين الأقسام", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 39, id: "luxo-039", name: "ختم موج", description: "ختم ذهبي صغير على بوستر العمل المكتمل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 40, id: "luxo-040", name: "الجزر خريطة بحرية", description: "بطاقات «الجزر» على شكل جزر، مع طرق بحرية ووردة بوصلة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 41, id: "luxo-041", name: "بطاقات التذاكر", description: "الأعمال القادمة على شكل تذكرة سينما بخط قطع وتاريخ", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 42, id: "luxo-042", name: "ملمس الفيلم", description: "حبيبات ثابتة خفيفة جداً فوق الخلفية", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 43, id: "luxo-043", name: "دفتر الرحلة", description: "«مذكراتي» بشكل دفتر ربان: أسطر مخططة والتاريخ في الهامش", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 44, id: "luxo-044", name: "رسومات الصفحات الفارغة", description: "قارب للقوائم الفارغة، ومنارة لانقطاع الاتصال، وشبكة فارغة للبحث بلا نتائج", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 45, id: "luxo-045", name: "اسم العمل بخط الشعار", description: "الاسم العربي في صفحة العمل بخط ثمانية سيرف ديسبلاي سواش", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 46, id: "luxo-046", name: "عوالم موج", description: "كل ثيم من ثيمات موج يرسم خلفيته الحية: الفجر، والكثبان، والشفق، والمرجان، والمجرة، والسدو", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 47, id: "luxo-047", name: "الثيم حسب الوقت", description: "«الفجر» من السادسة صباحاً إلى السادسة مساءً، والثيم المختار في الليل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 48, id: "luxo-048", name: "تصميم مشغّل موج", description: "الاسم أعلى الشاشة، وحلقة ذهبية حول زر التشغيل، ورصيف زجاجي واحد بالأدوات بأسمائها، و«المزيد» بكل الأدوات في مجموعات", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 49, id: "luxo-049", name: "خلفية فيديو", description: "بحر حقيقي مصوَّر خلف الصفحات في «بحر موج»، ويتوقف في وضع الخفة وأثناء التشغيل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 50, id: "luxo-050", name: "فك ترميز آمن", description: "يمنع إغلاق التطبيق في منتصف المشاهدة على بعض أجهزة كوالكوم؛ يُطبَّق عند تشغيل الفيديو التالي", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 51, id: "luxo-051", name: "أيقونات متحركة", description: "أيقونات الشريط والإعدادات تتحرك مرة واحدة عند اختيارها أو ظهورها ثم تهدأ", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 52, id: "luxo-052", name: "أصوات التنقل", description: "موجة قصيرة عند فتح الصفحات، وانسحاب الماء عند الرجوع، ولمعة عند الإضافة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 53, id: "luxo-053", name: "بحر هادئ في الخلفية", description: "صوت بحر خافت في الصفحة الرئيسية، يتوقف عند التشغيل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 54, id: "luxo-054", name: "واجهة موج الجديدة 🌊", description: "مسرح سينمائي أعلى الصفحات، وموجة ذهبية متحركة، وألوان «بحر موج». تُختار ألوان أخرى من قائمة الثيمات", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 55, id: "luxo-055", name: "غلاف الملف الشخصي 🖼️", description: "أعلى صفحة الملف الشخصي: غلاف عريض من الأعمال المشاهدة، والصورة والاسم، وأرقام المشاهدة، وصفوف «قوائمي»", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 56, id: "luxo-056", name: "أفضل 10 بالأرقام 🔟", description: "صفوف الأكثر شعبية والرائج تعرض أول عشرة أعمال برقم كبير خلف كل بوستر", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 57, id: "luxo-057", name: "ترجمة من ملف 📄", description: "زر في قائمة المشغل لاختيار ملف ترجمة من الجهاز (srt أو vtt أو ass)، ويُكتشف ترميز الملف تلقائياً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 58, id: "luxo-058", name: "الكتالوج المتحرك 🎞️", description: "بطاقات التصنيفات والمنصات والشبكات تتحرك: صور تتقلب ولمعة تعبر الشعار", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 59, id: "luxo-059", name: "بطاقة عضوية موج 💳", description: "أعلى صفحة الملف: بطاقة عضوية تلمع وتميل مع الجهاز، ودرجتها ترتقي بساعات المشاهدة (برونزية، فضية، ذهبية، ماسية)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 60, id: "luxo-060", name: "تحميل متعدد الاتصالات ⚡", description: "يُقسَّم الملف الكبير إلى أجزاء تُحمَّل معاً (8 اتصالات، و4 على الشاشة)، فيتضاعف التحميل من TorBox وReal-Debrid وأمثالهما. ويُستأنف كل جزء من حيث توقف", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 61, id: "luxo-061", name: "«أكمل المشاهدة» في واجهة Google TV 📺", description: "ما بدأته يظهر في صف «أكمل المشاهدة» في الشاشة الرئيسية للتلفزيون ويُفتح مباشرة (على الشاشة فقط)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 62, id: "luxo-062", name: "أقرب حلقة في الويدجت ⏳", description: "يُضاف إلى ويدجت «تابع المشاهدة» سطر بأقرب حلقة قادمة من متابعاتك وموعدها", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 63, id: "luxo-063", name: "الشاشة الثانية 📱", description: "أثناء المشاهدة على التلفزيون: يعرض التابلت ما يُعرض الآن وممثلي الحلقة ومعلومات «هل تعلم؟» بلا حرق", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 64, id: "luxo-064", name: "خلفية من المشهد 🖼️", description: "من قائمة المشغّل: تُجعل اللقطة الحالية خلفية للجهاز", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 65, id: "luxo-065", name: "اقتراح المساء 🌙", description: "تنبيه واحد كل مساء باقتراح مبني على الذوق: أعمال تشبه ما شوهد مؤخراً ولم تُشاهَد بعد", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 66, id: "luxo-066", name: "ذكريات المشاهدة 🎞️", description: "تنبيه لطيف عندما يوافق اليوم تاريخ بدء مشاهدة عمل في سنة سابقة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 67, id: "luxo-067", name: "كم عندي وقت؟ ⏳", description: "قاعة في «حسابي»: يُختار الوقت المتاح فتظهر أعمال تنتهي خلاله", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 68, id: "luxo-068", name: "التقييم بعد المشاهدة ⭐", description: "بعد انتهاء فيلم أو آخر حلقة من مسلسل يُسأل عن رأيك بالإيموجي، ويُرسل إلى Trakt إن كان مربوطاً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 69, id: "luxo-069", name: "تقويم الأنمي الموسمي 🌸", description: "أنميات الموسم الحالي مرتبة بأيام العرض وأوقاتها بتوقيت جهازك (من AniList)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 70, id: "luxo-070", name: "ماذا نشاهد معاً؟ 👨‍👩‍👧", description: "تُختار الملفات الحاضرة فتظهر الأعمال المشتركة في قوائمهم ولم يشاهدها أحد", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 71, id: "luxo-071", name: "اختبار الحلقة 🧠", description: "من قائمة المشغّل: ثلاثة أسئلة خفيفة عن الحلقة التي انتهت (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 72, id: "luxo-072", name: "ترتيبي الخاص 🏆", description: "قاعة في «حسابي» لترتيب ما شوهد في مراتب S وA وB وC وD", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 73, id: "luxo-073", name: "الموسيقى التصويرية 🎵", description: "أغاني العمل ومتى تُسمع، مع فتحها في أنغامي أو سبوتيفاي أو يوتيوب (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 74, id: "luxo-074", name: "مواقع التصوير 📍", description: "الأماكن الحقيقية التي صُوّر فيها العمل، وكل موقع يُفتح على الخريطة (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 75, id: "luxo-075", name: "هل تعلم؟ 💡", description: "معلومات من خلف الكواليس عن العمل بلا حرق (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 76, id: "luxo-076", name: "بين الرواية والشاشة 📖", description: "إن كان العمل مقتبساً من كتاب: أهم الفروق بينهما، بعد تنبيه الحرق (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 77, id: "luxo-077", name: "أين يُعرض رسمياً؟ 📺", description: "المنصات الرسمية التي يتوفر فيها العمل في السعودية (من TMDB)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 78, id: "luxo-078", name: "دليل المحتوى للأهل 👪", description: "التصنيف العمري ومستوى العنف والألفاظ والمشاهد غير اللائقة قبل المشاهدة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 79, id: "luxo-079", name: "ملاحظاتي 📝", description: "ملاحظة خاصة لكل عمل لا يراها غيرك", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 80, id: "luxo-080", name: "شاهدته خارج موج 🎟️", description: "تسجيل ما شوهد في السينما أو على منصة أخرى ليكتمل السجل و«ذوقي»", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 81, id: "luxo-081", name: "دليل الحلقات الحشو 🏷️", description: "في الأنمي الطويل (كونان، ون بيس، ناروتو…) تظهر شارة «حشو» أو «مختلط» بجانب رقم الحلقة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 82, id: "luxo-082", name: "تخطّي الحشو تلقائياً ⏭️", description: "عند الانتقال إلى الحلقة التالية تُتخطّى حلقات الحشو وتُشغَّل أول حلقة من القصة الأصلية", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 83, id: "luxo-083", name: "شرح النهاية 🎬", description: "زر في رفيق موج يشرح نهاية العمل ومعناها، ويُطلب تأكيد قبل عرض الحرق", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 84, id: "luxo-084", name: "خريطة تقييم الحلقات 🟩", description: "في صفحة المسلسل: مربع لكل حلقة ملوّن بحسب تقييمها، موسماً بموسم", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 85, id: "luxo-085", name: "ما بدأته ولم يكتمل ⏸️", description: "قاعة في «حسابي» تجمع الأعمال المتوقفة منذ أكثر من ثلاثة أسابيع، مع الإكمال أو الإخفاء", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 86, id: "luxo-086", name: "من في المشهد؟ 👤", description: "من قائمة المشغّل: تُلتقط الصورة الحالية ويُتعرَّف على الممثلين الظاهرين فيها وشخصياتهم (عبر Gemini)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 87, id: "luxo-087", name: "حد يومي لملف الأطفال ⏱️", description: "مدة مشاهدة يومية لملف الأطفال، يتوقف بعدها التشغيل ويُطلب الرمز للزيادة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 88, id: "luxo-088", name: "التحدث مع الرفيق 🎙️", description: "سؤال الرفيق بالصوت، وتُقرأ الإجابة بصوت مسموع", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 89, id: "luxo-089", name: "حجب إعلانات يوتيوب 🚫", description: "في صفحة يوتيوب داخل موج: تُحجب طلبات الإعلانات، ويُتخطّى أي إعلان يظهر في الفيديو تلقائياً، وتُخفى بطاقات الإعلانات من الصفحات", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 90, id: "luxo-090", name: "يوتيوب ▶️", description: "قاعة في «حسابي» تفتح يوتيوب الرسمي داخل التطبيق، على التابلت والشاشة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 91, id: "luxo-091", name: "لعبة «خمّن العمل» 🎯", description: "تظهر لقطة مموّهة من عمل تمت مشاهدته، ويُختار اسمه من أربعة خيارات", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 92, id: "luxo-092", name: "شاشة التوقف 🌌", description: "بعد مدة بدون استخدام: خلفيات الأعمال تتحرك ببطء مع الساعة (أي لمسة أو زر يُعيد التطبيق)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 93, id: "luxo-093", name: "صفوف «لأنه تمت مشاهدة…» 🧩", description: "في الرئيسية: اقتراحات مبنية على آخر الأعمال التي تمت مشاهدتها", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 94, id: "luxo-094", name: "دليل الشخصيات بدون حرق 👥", description: "في صفحة العمل: الشخصيات الرئيسية ومن يؤديها، حتى الحلقة التي تمت مشاهدتها فقط", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 95, id: "luxo-095", name: "سابقًا في… 📺", description: "عند العودة إلى مسلسل بعد انقطاع، يُعرض قبل الحلقة ملخص قصير للحلقة السابقة دون كشف للأحداث", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 96, id: "luxo-096", name: "أين قيلت هذه العبارة؟ 🔎", description: "تُكتب عبارة من عمل، فيُحدَّد الموسم والحلقة والدقيقة التي قيلت فيها تقريبًا", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 97, id: "luxo-097", name: "العبارات المحفوظة 💬", description: "من قائمة المشغّل تُحفظ عبارة الترجمة الظاهرة، وتُجمع في صفحة العمل وتُشارك كبطاقة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 98, id: "luxo-098", name: "مقطع متحرك 🎞️", description: "من قائمة المشغّل يُسجَّل مقطع متحرك (GIF) مدته أربع ثوانٍ ويُحفظ في الصور", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 99, id: "luxo-099", name: "المصدر الذكي 🎯", description: "تُحدَّد الجودة والحجم والكلمات المفضلة مرة واحدة، فيُختار أفضل مصدر ويبدأ التشغيل مباشرة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 100, id: "luxo-100", name: "التحكم بالشاشة 📱", description: "يصبح الجوال أو التابلت جهاز تحكم للشاشة على الشبكة نفسها، مع زر «أكمل على الشاشة»", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 101, id: "luxo-101", name: "حالة المسلسلات 📣", description: "يصل إشعار عند تجديد مسلسل في المكتبة لموسم جديد أو إلغائه، أو حين تكون الحلقة القادمة ختام الموسم", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 102, id: "luxo-102", name: "الإضافة إلى التقويم 📅", description: "في صفحة العد التنازلي: زر يضيف موعد الحلقة إلى تقويم الجهاز", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 103, id: "luxo-103", name: "البحث بصورة 🖼️", description: "تُختار صورة أو لقطة شاشة، فيتعرّف رفيق موج على العمل ويعرضه", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 104, id: "luxo-104", name: "عجلة الاختيار 🎡", description: "يختار كل فرد من العائلة عملًا، ثم تدور العجلة وتحسم ما يُشاهَد", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 105, id: "luxo-105", name: "ملف الأطفال 🧸", description: "عند تفعيله للملف الحالي لا تُفتح إلا الأعمال المناسبة للأطفال حسب التصنيف العمري، ويُطلب رمز لغيرها", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 106, id: "luxo-106", name: "بكرة الفيلم 🎞️", description: "عند سحب شريط الوقت: ٥ لقطات مثل بكرة فيلم مع الوقت والفرق واسم الفصل، والرفع فوق الشريط يبطّئ السحب للدقة، واهتزاز خفيف كل ١٠ ثواني. الإيقاف يرجّع تصميم نوفيو", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 107, id: "luxo-107", name: "حفظ الصور ⬇", description: "زر في عارض الخلفيات والملصقات يحفظ الصورة بدقتها الأصلية في الاستوديو", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 108, id: "luxo-108", name: "ألوان الصورة في المشغل 🎨", description: "تعديلات جاهزة (ذكي، زاهي، طبيعي، سينما، إنقاذ HDR…) وتعديل يدوي للإضاءة والتباين والتشبع، للشاشات التي لا تدعم HDR", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 109, id: "luxo-109", name: "منع تعليق الفيديو 🛟", description: "لو الصورة وقفت والتحميل يلف وهو محمّل أصلاً (مثل بعد الترجيع)، يرجّعه يشتغل لحاله", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 110, id: "luxo-110", name: "الوسائط في صفحة العمل 🎞️", description: "كل الخلفيات والملصقات والشعارات من TMDB، كل أنواع الفيديو، والموسيقى التصويرية مع تشغيل مقاطع منها", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 111, id: "luxo-111", name: "صفحة الممثل بتصميم موج 🎭", description: "صورة كاملة كبيرة، اشتهر بـ، أفضل المتعاونين، والأعمال بترتيب وفلتر تقييم والأفلام والمسلسلات منفصلة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 112, id: "luxo-112", name: "ترجمة للعربي 🌐", description: "تُترجم القصص والسير غير العربية، وتُكتب أسماء الممثلين بالحروف العربية (مرة واحدة ثم تُحفظ)", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 113, id: "luxo-113", name: "تصميم موج الكامل ✨", description: "كروت زجاجية وعناوين متدرجة ومفاتيح متوهجة في كل الصفحات. إيقافه يرجع شكل نوفيو", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 114, id: "luxo-114", name: "شريط موج Dock 🚀", description: "الشريط العائم الجديد: القسم المفتوح يتمدد بتدرج متوهج وحلقة ضوء عند التنقل", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 115, id: "luxo-115", name: "صفحة الملف الشخصي بتصميم موج 🎟️", description: "بطاقة موج Pass والقاعات بدل قائمة الإعدادات العادية", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 116, id: "luxo-116", name: "لمعة البطاقة مع ميلان الجهاز", description: "اللمعة الهولوغرامية تتحرك لما يميل الجهاز", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 117, id: "luxo-117", name: "قسم الأنمي 🌸", description: "تبويب مستقل لأقسام الأنمي من الإضافات مثل Anime Kitsu", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 118, id: "luxo-118", name: "طابور الاستكشاف 🧭", description: "كروت تُسحب يميناً للإعجاب ويساراً للتخطي، والمعجَب به ينحفظ في قائمة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 119, id: "luxo-119", name: "الاهتزاز الخفيف", description: "لمسة اهتزاز عند السحب والتقييم والإضافة للقوائم", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 120, id: "luxo-120", name: "ثيمات المواسم 🌙", description: "زينة وتهنئة في رمضان والعيدين واليوم الوطني ويوم التأسيس", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 121, id: "luxo-121", name: "الأوسمة 🏅", description: "إنجازات تنفتح مع المشاهدة في صفحة «ذوقي»", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 122, id: "luxo-122", name: "خريطة المشاهدة", description: "مربعات آخر ستة أشهر، وكلما زادت المشاهدة صار المربع أغمق", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 123, id: "luxo-123", name: "بطاقة المشاركة", description: "زر في صفحة العمل يصنع صورة أنيقة فيها البوستر والتقييم للستوري", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 124, id: "luxo-124", name: "ترتيب المصادر حسب الجودة", description: "داخل كل إضافة: الدقة الأعلى والجاهز على خدمة التخزين (⚡) والنسخ النظيفة أولاً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 125, id: "luxo-125", name: "إخفاء نسخ الكام", description: "يشيل نسخ CAM و TS المصوّرة من السينما", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 126, id: "luxo-126", name: "لقطة شاشة في المشغل 📸", description: "زر في قائمة المشغل يحفظ المشهد في الصور", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 127, id: "luxo-127", name: "تكرار مقطع (A-B)", description: "تحديد بداية ونهاية مقطع ليتكرر تلقائياً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 128, id: "luxo-128", name: "إضاءة حول الفيديو", description: "وهج خفيف على أطراف الشاشة بألوان المشهد", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 129, id: "luxo-129", name: "العد التنازلي للحلقات ⏳", description: "في الرئيسية، وصفحة كاملة مقسّمة: كيدراما، أجنبي، أنمي، وأقسام مخصصة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 130, id: "luxo-130", name: "مذكراتي 📔", description: "كل المشاهدات بالتاريخ مع التقييم والملاحظة، في صفحة «ذوقي»", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 131, id: "luxo-131", name: "تحدي الشهر 🎯", description: "هدف لعدد الأفلام أو الحلقات بالشهر مع حلقة تقدم ووسام", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 132, id: "luxo-132", name: "السنة في موج 🎬", description: "ملخص السنة على شكل ستوريز قابلة للمشاركة", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 133, id: "luxo-133", name: "الإعلان كامل بدون قص", description: "إعلان صفحة الفيلم يظهر كامل بدل ما يتكبّر ويقص نص الفيديو", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 134, id: "luxo-134", name: "خلفية الرئيسية تتحرك مع الميلان", description: "تتحرك الصورة الكبيرة في الأعلى قليلاً مع ميلان الجهاز", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 135, id: "luxo-135", name: "ألوان حسب الوقت 🌅", description: "تدفأ الإضاءة أعلى الشاشات وقت الغروب وتهدأ ليلاً", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
    SwitchDef { index: 136, id: "luxo-136", name: "استوديو الثيمات", description: "ألوان موج الجاهزة وتركيب ألوان خاصة ومشاركتها بكود", default_on: None }, // TODO(تحقق): الافتراضي من LuxoFeatures
];
