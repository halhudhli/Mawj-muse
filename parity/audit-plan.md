# خطة إصلاح حسب claude/AUDIT.md (أُرسلت قبل متابعة الكود)

المهارات الـ29 في claude/skills مثبتة كلها في custom-skills:
accessibility-engineering, android-adaptive, android-anr-audit,
android-jni-security, android-release-verification,
animation-performance, animation-vocabulary, code-review,
diagnosing-bugs, documentation-and-adrs,
git-workflow-and-versioning, github-actions-triage,
incremental-implementation, iptv-live, mawj-parity,
mawj-rust-design, mawj-rust-implementer, mawj-rust,
mpv-android, observability-and-instrumentation,
performance-optimization, planning-and-task-breakdown,
review-animations, rust-skills, security-and-hardening,
skill-creator, slint, spec-driven-development,
verification-before-completion.
(زائد android_native_startup_gate محلياً؛ ومرجع
motion-icons-and-openers موجود في guidance وغائب من المثبتة.)

الترتيب الملزم:
1. أ٢ دخول Nuvio: أُصلح في 130 (بادئة مكررة) مع سطر تشخيص
   سبب الرفض؛ تحقق فقط ولا إعادة كسر. أ١ التوقيع: نُفّذ
   بقرار abonoura في 133، لا تغيير آخر ولا إعادة القديم.
2. و١-و٤ البطء: وكيل اتصال واحد مشترك، كتالوجات ومانيفستات
   بالتوازي، كاش فوري وتحديث خلفي، لقطة رئيسية، صور تُسلَّم
   تدريجياً وتحدّث بطاقتها، بحر واحد خفيف، قوائم ظاهر فقط.
3. أ٣ PARITY.md صف لكل شاشة من الـ55 بحالة صادقة.
4. ب١ الشريط + ب٢ الخطوط + ب٣ البحر + هـ الأيقونات المتحركة
   الـ33 والافتتاحيات الـ6 حسب motion-icons-and-openers.
5. شاشات ج بالترتيب: 1.1 ثم 1.3-1.4 ثم 1.8 ثم 1.9-1.12 ثم
   البحث/المكتبة/البث ثم الإعدادات ثم الحسابات وذوقي.
كل شاشة: لقطة محاكي بجانب مرجعها، رابط latest-build، خطوات
تجربة تابلت، وجملة «لم يُجرَّب على الجهاز».

إضافات abonoura (فيديوهات التجربة 2026-12-19):
- الجلسة لا تُستعاد ظاهرياً: إصلاح الانتقال للرئيسية عند
  استعادة جلسة محفوظة + تجديدها، بلا طلب دخول كل إقلاع.
- صفحة الدخول تُطابق مرجع 4.1 وكود موج، وموجاتها الضخمة
  تُخفَّف (الخلفية النهائية يجلبها abonoura بنفسه ويعلّمنا؛
  لا استبدال نهائي للخلفية ولا للافتتاحية قبل وصول مرجعه).
- الهلال الأصفر عند الإقلاع يُزال نهائياً من كل المواضع
  (كان في ic_splash_logo؛ استُبدل بشعار 8 شمس ومثلث وموجات).
- أيقونات الشريط غير ظاهرة، بطاقات متابعة فارغة، عنوان بطل
  مقصوص، بلاطات مكتبة فارغة: تُصلح ضمن و٤/ب١.
