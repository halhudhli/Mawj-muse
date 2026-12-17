# PARITY.md — المرحلة 0

المرجع: `halhudhli/mawj@28fa0ca` (v1.0.183). الحالة: card = بطاقة مكتوبة،
built = مبني، verified = قُبل على التابلت. الدفعة الأولى من المرحلة 0 (هيكل وشاشة وتشخيص) على فرع phase-0 بموافقة المالكة؛
مشغّل mpv دفعة لاحقة داخل المرحلة 0. الحالة تُحدَّث إلى built بعد بناء أخضر.

| الميزة | ملف موج | المفتاح | crate | الحالة | جُرّبت على التابلت |
|---|---|---|---|---|---|
| ثيم بحر موج والبحر المتحرك | DESIGN.md، core/ui/ThemeColors.kt، core/ui/MawjStage.kt | mawjStage «واجهة موج الجديدة» (مفعّل) | app (ui/theme.slint) | card | لا |
| شاشة البداية والافتتاحية | features/splash/MawjIdents.kt، androidMain/MainActivity.kt، res/values*/themes.xml | mawj_ident_style (افتراضي «طلوع القمر») | app | card | لا |
| هوية التطبيق (اسم/أيقونة/معرّف) | androidApp/build.gradle.kts، AndroidManifest.xml، res/values/strings.xml | — (معرّف معتمد com.luxo.stream.rust) | app (Java) | card | لا |
| مشغّل mpv بالمسار الآمن + مراقب sync_file | features/player/PlayerEngine.android.kt، MawjFenceGuard.android.kt | safeHwdec «فك ترميز آمن» (مفعّل) — بصيغة المسار المفروض لا صيغة موج الحالية | feat-player + Java | card | لا |
| قارئ سبب الإغلاق ومعلومات البناء | features/luxo/LuxoCrashReport.kt، LuxoPrefsStorage.android.kt، core/logging/InAppLogger.kt | crashReader «قارئ الأعطال» (مفعّل) | core-store + Java | card | لا |
| البناء والتوقيع وCI ورابط latest-build | .github/workflows/build-apk.yml، androidApp/build.gradle.kts | — | ci/ | card | لا |

ملاحظات:
- مسار الفيديو يتبع الطريقة الآمنة المفروضة (mediacodec_embed) لا مسار
  موج الحالي (gpu-next/mediacodec-copy) — فرق مقصود موثّق في بطاقة المشغّل.
- نصوص المشاهدة الجماعية تُترجم للعربية عند مرحلتها (استثناء معتمد من
  طبق الأصل) — ليست من المرحلة 0.
- نسبة التقدم تُحسب من صفوف هذا الجدول بحالاتها عند كل إصدار.
