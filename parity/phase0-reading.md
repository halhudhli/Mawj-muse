# قراءة المرحلة 0 — mawj-rust

قراءة وتوثيق فقط. لم يُعدَّل أي شيء في GitHub، ولم يُبنَ أي كود.
المرجع: `halhudhli/mawj` عند الالتزام `28fa0ca` (v1.0.183)، قُرئ عبر GitHub connector
بأداة `get_file_contents` مع `sha=28fa0ca` في كل قراءة. بحث الكود (`search_code`)
لم يُعد نتائج (فهرس غير مكتمل)، فكان التنقّل بقوائم المجلدات عند الالتزام نفسه.

## ما قُرئ فعلاً (عند 28fa0ca)

محلياً أولاً: `~/memory/topics/mawj-rust.md`، خطة `mawj-rust.txt`، ومهارات
`mawj-parity` و`mawj-rust` و`mawj-rust-design` و`mpv-android`.

من المستودع:

- الهوية والتصميم: `DESIGN.md`، قائمة `design/` (خمسة ملفات HTML لشاشات التلفاز
  والريموت — ليست مرجع المرحلة 0)،
  `composeApp/src/commonMain/kotlin/com/nuvio/app/core/ui/` (قائمة المجلد) ومنه:
  `ThemeColors.kt`، `MawjStage.kt`، `AppTheme.kt`، `Theme.kt`، `Tokens.kt`،
  `TypeScale.kt`، `LuxoDesign.kt` (مسح)، `background/AppBackground.kt` (مسح).
- شاشة البداية: `composeApp/src/commonMain/kotlin/com/nuvio/app/features/splash/MawjIdents.kt`،
  `composeApp/src/androidMain/kotlin/com/nuvio/app/MainActivity.kt`،
  `composeApp/src/androidMain/res/values/themes.xml` و`values-v31/themes.xml`
  و`values/colors.xml` و`values/strings.xml`.
- التطبيق: `androidApp/build.gradle.kts`، `androidApp/src/main/AndroidManifest.xml`،
  `composeApp/src/androidMain/res/mipmap-anydpi-v26/ic_launcher.xml` وقوائم
  `mipmap-xxxhdpi` و`drawable` و`drawable-nodpi`.
- المشغّل: قائمتا `features/player` (commonMain: ‏103 ملفات، androidMain: ‏46 ملفاً) ومنهما
  `PlayerEngine.android.kt` (‏4104 أسطر — قُرئت أجزاء التهيئة واختيار المحرك ومراقب
  sync_file والأحداث)، `PlayerEngine.kt`، `PlayerModels.kt`،
  `PlayerSettingsRepository.kt` (قيم افتراضية)، `MawjFenceGuard.android.kt`.
- التشخيص: `core/logging/InAppLogger.kt`، `core/startup/StartupPreloader.kt`،
  `features/luxo/LuxoCrashReport.kt`،
  `features/luxo/LuxoPrefsStorage.android.kt` (مسجّل الأعطال وقارئ سبب الإغلاق)،
  `features/luxo/LuxoFeatures.kt` (قيم المفاتيح الافتراضية ذات الصلة)،
  `features/luxo/LuxoFonts.kt`، `MawjPerfMeter.kt` (مسح)، `NuvioApplication.kt` (مسح).
- البناء: `.github/workflows/build-apk.yml` كاملاً، `mobile-release.yml` (مسح)،
  `build.gradle.kts`، `settings.gradle.kts`، `gradle.properties`،
  `gradle/wrapper/gradle-wrapper.properties`، `gradle/libs.versions.toml`،
  `composeApp/build.gradle.kts` (مسح تبعيات)، `iosApp/Configuration/Version.xcconfig`.

مرجع بصري: ملفات HTML الأربعة (55 شاشة). لا شاشة بداية فيها؛ ذات الصلة بالمرحلة 0
شاشات المشغّل الأربع في الملف الأول، و«الخطوط وشاشة الدخول» و«الحساب ومتقدم»
في الثالث. شاشة «المسارات الصوتية ولوحة الحلقات» معلّمة «تقريبي» وتُطابَق مع الكود
قبل بنائها (مرحلة 2).

## أهم النتائج

1. **المعرّف الحالي مزدوج**: `applicationId = "com.luxo.stream"` في `defaultConfig`،
   لكن متغيرات debug تُستبدل بـ`com.nuviodebug.com`، وبناء CI اليومي debug —
   أي أن المثبّت على التابلت غالباً `com.nuviodebug.com`. أي معرّف جديد يجب أن
   يختلف عن الاثنين.
2. **مسار mpv في موج الحالي ليس المسار الآمن المفروض**: الافتراضي `vo=gpu-next`
   (والبديل `gpu` فقط)، و`hwdec=mediacodec-copy` عند تفعيل «فك ترميز آمن»
   (افتراضي مفعّل)، والملفات المحلية تُفرض على `vo=gpu` مع فك برمجي.
   خطة mawj-rust تفرض `vo=mediacodec_embed` + `hwdec=mediacodec` على SurfaceView
   مستقل وتمنع `gpu`/`gpu-next`/`mediacodec-copy`، والخطة تنص على أن مسار الفيديو
   يتبع الطريقة الآمنة «حتى لو كان في موج القديم مسار آخر». هذا أهم فرق مقصود
   في المرحلة 0 ويجب ألا يُنسخ سلوك موج الحالي هنا.
3. **بحر موج في الكود مطابق لـDESIGN.md**: `ThemeColors.MawjSea` بنفس القيم
   (#070D14، #0D1620، #121C26، ذهبي #D6B36A، تدرّج #A9843F→#D6B36A→#F1DDA6)،
   والبحر خمس طبقات موج في `MawjSea` بدورة 24 ثانية وخط ذهبي على القمم.
4. **شاشة البداية طبقتان**: SplashScreen النظام (خلفية #0D0D0D وشعار
   `ic_splash_logo`) ثم افتتاحية متحركة من ستة أنماط (الافتراضي «طلوع القمر»
   5 ثوانٍ، تُتخطى باللمس).
5. **التشخيص موجود أصلاً في موج**: «قارئ الأعطال» (مفعّل افتراضياً) يقرأ
   `ApplicationExitInfo` ويسجّل سبب الإغلاق بالعربية، وسجل داخلي 3000 سطر.
6. **التوقيع اليومي**: مفتاح debug ثابت داخل المستودع (`luxo-debug.keystore`)
   حتى يثبّت كل APK فوق سابقه؛ الإصدار `1.0.<رقم التشغيل>` ورابط إصدار لكل بناء
   على main، لا `latest-build` ثابتاً بعد.

## ما لم يُقرأ ولماذا

- بقية الميزات (الرئيسية، التفاصيل، الإعدادات، الحسابات…): خارج نطاق المرحلة 0،
  تُقرأ عند مرحلتها.
- `PlayerEngine.android.kt` كاملاً سطراً سطراً (ExoPlayer وتفاصيل الترجمات والصوت):
  مرحلة 2؛ قُرئ منه ما يخص التهيئة واختيار المحرك وsync_file فقط.
- `LuxoFeatureSwitches.kt` ونصوص الإعدادات: مرحلة 4؛ أُخذت قيم المفاتيح
  الافتراضية ذات الصلة من `LuxoFeatures.kt` فقط.
- ملفات `design/*.html`: شاشات تلفاز وريموت، خارج النطاق.
- `androidApp/luxo-debug.keystore`: لم يُفتح ولم يُنسخ؛ ذُكر وجوده فقط.
- قيم الأسرار في workflows: لم تُنسخ؛ ذُكرت أسماء المتغيرات فقط عند الحاجة.
- الثيم الافتراضي عند أول تشغيل (هل هو MAWJ_SEA؟): لم يُتحقق منه في هذه القراءة؛
  `LocalAppTheme` الافتراضي في الكود WHITE وقيمة التخزين لم تُقرأ. يُحسم قبل
  بناء شاشة المرحلة 0 أو يُعتمد «بحر موج» افتراضياً بقرار المالكة.

## قرارات مفتوحة للمرحلة 0

1. **قيمة applicationId الجديد** — مقترح: `com.luxo.stream.rust` (يختلف عن
   `com.luxo.stream` وعن `com.nuviodebug.com` فيثبّت بجانبهما، ويبقي صلة الاسم).
   بديل: `com.mawj.rust`. القرار للمالكة؛ الاسم الظاهر يبقى «موج» في الحالتين،
   فسيظهر أيقونتان باسم «موج» على التابلت.
2. **نسخة مفتاح التوقيع الاحتياطية** — مفتاح ثابت من البداية في GitHub Secrets،
   ونسخة احتياطية خارج GitHub عند المالكة. لم يُحسم: من يولّد المفتاح، وأين
   تحفظ المالكة النسخة (لا كمبيوتر عندها)، وكلمة مروره. فقدانه يعني حذف
   التطبيق وإعادة تثبيته وفقدان بياناته المحلية.
3. **مصدر فيديو تجريبي 60 دقيقة** — ملف محلي على التابلت أم رابط شبكي؟ ونوعه
   (H.264/H.265، دقة، HDR؟) وحجمه وطريقة إيصاله. تنبيه: الملف المحلي في موج
   الحالي يأخذ مسار gpu/برمجي، لكن في mawj-rust سيمر بالمسار الآمن نفسه —
   وهذا هو الاختبار المقصود.
4. **الرفع لتشغيل CI**: لا رفع إلى main إلا بطلب المالكة؛ يُحسم عند اعتماد
   خطة المرحلة 0 هل يكون أول رفع على فرع أم بطلب صريح إلى main.
5. **الاسم الظاهر أثناء التجربة**: «موج» حرفياً (طبق الأصل) أم تمييز مؤقت؟
   التوصية: «موج» كما هو، والتمييز بالأيقونة/الموضع على الشاشة.

قرار سابق مدوّن: نصوص المشاهدة الجماعية تُترجم للعربية لاحقاً (استثناء معتمد
من طبق الأصل) — ليست من نطاق المرحلة 0.
