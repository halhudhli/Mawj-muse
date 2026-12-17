# app-identity — الاسم والأيقونة والمعرّف والإصدار

Source: `androidApp/build.gradle.kts`؛ `androidApp/src/main/AndroidManifest.xml`؛
`composeApp/src/androidMain/res/values/strings.xml`؛
`composeApp/src/androidMain/res/values/colors.xml`؛
`composeApp/src/androidMain/res/mipmap-anydpi-v26/ic_launcher.xml`؛
قوائم `composeApp/src/androidMain/res/mipmap-xxxhdpi` و`drawable` و`drawable-nodpi`؛
`gradle/libs.versions.toml`؛ `iosApp/Configuration/Version.xcconfig`؛
`.github/workflows/build-apk.yml`
(عند `halhudhli/mawj@28fa0ca`)

Switch: لا مفتاح؛ هوية التطبيق. أيقونات بديلة (أزرق قطبي، زمردي، وردي ذهبي،
نحاسي، غرافيتي) عبر نشاطات إطلاق بديلة — تُبنى مع إعدادات المظهر لاحقاً.

## ما يراه المستخدم

- الاسم الظاهر: «موج» (`app_name` حرفياً).
- الأيقونة التكيفية: خلفية `#08090D` (`app_icon_background`) ومقدمة
  `ic_launcher_foreground` وأحادية اللون `ic_launcher_monochrome`، وبنسخ
  webp لكل كثافة. الشعار قمر ذهبي فوق البحر (كما في الافتتاحية).
- أيقونة إشعارات صغيرة `ic_notification_small`.

## المعرّف والإصدار في موج الحالي

- `namespace = "com.nuvio.android"`.
- `applicationId = "com.luxo.stream"` في الإعداد الافتراضي.
- **متغيرات debug تستبدل المعرّف بـ`com.nuviodebug.com`**، وبناء CI اليومي
  `assembleFullDebug` — فالمثبّت على التابلت من هذا المسار معرّفه
  `com.nuviodebug.com` غالباً. (يُتحقق على الجهاز عند أول تسليم.)
- الإصدار في CI: `versionName = 1.0.<رقم تشغيل Actions>` و
  `versionCode = 1000 + <رقم التشغيل>` (منه v1.0.183). ملف
  `Version.xcconfig` فيه `MARKETING_VERSION=0.6.3` و`CURRENT_PROJECT_VERSION=146`
  وهو الأساس عند غياب خصائص Gradle.
- `minSdk 24`، `targetSdk 36`، `compileSdk 37`. نكهتان: `full` و`playstore`
  (المتجر خارج النطاق). ABI التابلت `arm64-v8a`.

## الأذونات الأساسية (AndroidManifest)

`INTERNET`، `ACCESS_NETWORK_STATE`، `ACCESS_WIFI_STATE`،
`CHANGE_WIFI_MULTICAST_STATE`، `POST_NOTIFICATIONS`، `USE_BIOMETRIC`،
`SET_WALLPAPER`، `FOREGROUND_SERVICE`، `FOREGROUND_SERVICE_MEDIA_PLAYBACK`.
خصائص: `supportsRtl=true`، `usesCleartextTraffic=true` مع
`networkSecurityConfig`، `allowBackup=false`، `largeHeap=true`،
ميزات اختيارية: leanback ولمس وميكروفون (`required=false`).
النشاط الرئيسي `MainActivity` بثيم البداية و`configChanges` تشمل الحجم
والاتجاه ولوحة المفاتيح (لا إعادة إنشاء عند التدوير).

## قرار المعرّف الجديد (mawj-rust)

معرّف جديد يثبّت بجانب نسخة Kotlin (قرار محسوم). المقترح:
**`com.luxo.stream.rust`** — يختلف عن `com.luxo.stream` وعن
`com.nuviodebug.com`، ويبقي الصلة بالاسم الحالي. بديل: `com.mawj.rust`.
القيمة النهائية قرار المالكة قبل أول بناء.
الاسم الظاهر يبقى «موج» حرفياً، فستظهر أيقونتان بالاسم نفسه؛ التمييز
بموضع الأيقونة على الشاشة ما لم تقرر المالكة غير ذلك.

## الحالات والحالات الطرفية

- تثبيت فوق نسخة بتوقيع مختلف: يرفض أندرويد التثبيت؛ يُذكر حذف القديمة
  أولاً في خطوات التجربة.
- ترقية فوق نفس المعرّف والتوقيع: تبقى البيانات المحلية.
- أيقونة أحادية اللون للثيمات الملوّنة في أندرويد.

## الفروق المسموحة داخلياً فقط

`namespace`/حزمة Java الداخلية، بنية الموارد. الاسم والأيقونة والمعرّف
المختار ثابتة بعد أول تثبيت عند المالكة.

## معايير قبول المرحلة 0 ذات الصلة

- يثبّت APK بجانب موج الحالي دون حذف أو استبدال، ويظهر باسم «موج» وأيقونته.
- رقم الإصدار ظاهر في معلومات البناء داخل التطبيق (بطاقة diagnostics).
