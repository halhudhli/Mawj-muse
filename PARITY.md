# PARITY.md — المرحلة 0

المرجع: `halhudhli/mawj@28fa0ca` (v1.0.183). الحالة: card = بطاقة مكتوبة،
built = مبني، verified = قُبل على التابلت. الدفعة الأولى من المرحلة 0 (هيكل وشاشة وتشخيص) على فرع phase-0 بموافقة المالكة؛
بناء أخضر ونشر latest-build تحققا (تشغيلات 10 و12 و16)؛ مشغّل mpv: مكتبته الأصلية مضمّنة وبوابتها خضراء، وكود التشغيل دفعة تالية. ما تجرّب على التابلت بعد.

| الميزة | ملف موج | المفتاح | crate | الحالة | جُرّبت على التابلت |
|---|---|---|---|---|---|
| ثيم بحر موج والبحر المتحرك | DESIGN.md، core/ui/ThemeColors.kt، core/ui/MawjStage.kt | mawjStage «واجهة موج الجديدة» (مفعّل) | app (ui/theme.slint) | built | لا |
| شاشة البداية والافتتاحية | features/splash/MawjIdents.kt، androidMain/MainActivity.kt، res/values*/themes.xml | mawj_ident_style (افتراضي «طلوع القمر») | app | built | لا |
| هوية التطبيق (اسم/أيقونة/معرّف) | androidApp/build.gradle.kts، AndroidManifest.xml، res/values/strings.xml | — (معرّف معتمد com.luxo.stream.rust) | app (Java) | built | لا |
| مشغّل mpv بالمسار الآمن + مراقب sync_file | features/player/PlayerEngine.android.kt، MawjFenceGuard.android.kt | safeHwdec «فك ترميز آمن» (مفعّل) — بصيغة المسار المفروض لا صيغة موج الحالية | feat-player + Java | card | لا |
| قارئ سبب الإغلاق ومعلومات البناء | features/luxo/LuxoCrashReport.kt، LuxoPrefsStorage.android.kt، core/logging/InAppLogger.kt | crashReader «قارئ الأعطال» (مفعّل) | core-store + Java | built | لا |
| البناء والتوقيع وCI ورابط latest-build | .github/workflows/build-apk.yml، androidApp/build.gradle.kts | — | ci/ | built | لا |

ملاحظات:
- مسار الفيديو يتبع الطريقة الآمنة المفروضة (mediacodec_embed) لا مسار
  موج الحالي (gpu-next/mediacodec-copy) — فرق مقصود موثّق في بطاقة المشغّل.
- نصوص المشاهدة الجماعية تُترجم للعربية عند مرحلتها (استثناء معتمد من
  طبق الأصل) — ليست من المرحلة 0.
- نسبة التقدم تُحسب من صفوف هذا الجدول بحالاتها عند كل إصدار.
