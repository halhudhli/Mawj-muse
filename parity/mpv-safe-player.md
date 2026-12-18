# mpv-safe-player — مشغّل mpv بالمسار الآمن ومراقب sync_file

Source: `composeApp/src/androidMain/kotlin/com/nuvio/app/features/player/PlayerEngine.android.kt`
(اختيار المحرك، `LibmpvPlayerSurface`، `NuvioLibmpvView.initOptions`، الأحداث،
مراقب sync_file)؛ `features/player/MawjFenceGuard.android.kt`؛
`composeApp/src/commonMain/kotlin/com/nuvio/app/features/player/PlayerModels.kt`؛
`features/player/PlayerSettingsRepository.kt` (القيم الافتراضية)؛
`features/luxo/LuxoFeatures.kt` (`safeHwdec`)؛ `gradle/libs.versions.toml`
(Media3 ‏1.8.0، mpv-android-lib ‏0.1.12)
(عند `halhudhli/mawj@28fa0ca`)

Switch: `safeHwdec` — «فك ترميز آمن» — افتراضي مفعّل (في موج الحالي).
إعدادات المحرك: `androidPlaybackEngine` افتراضي Auto،
`androidLibmpvVideoOutput` افتراضي GpuNext،
`androidLibmpvHardwareDecodingEnabled` افتراضي مفعّل،
`androidLibmpvYuv420pEnabled` افتراضي مطفأ.

## تنبيه مطابقة — مسار موج الحالي ليس المسار المفروض

في موج عند 28fa0ca: خيارات إخراج الفيديو `gpu-next` (افتراضي) و`gpu` فقط،
و«فك ترميز آمن» يعني `hwdec=mediacodec-copy`، وإطفاؤه يعني `hwdec=auto`،
والملف المحلي يُفرض على `vo=gpu` مع `hwdec=no`.
خطة mawj-rust ومهارة mpv-android تفرضان عكس ذلك على هذا التابلت، والخطة
تنص: «مسار الفيديو يتبع الطريقة الآمنة التي ثبتت على التابلت، حتى لو كان
في موج القديم مسار آخر في مكان ما». إذن:

- **المفروض في mawj-rust**: `vo=mediacodec_embed` + `hwdec=mediacodec` على
  SurfaceView مستقل مخصص، وواجهة Slint على سطح شفاف فوقه، والترجمة تُرسم
  في الواجهة لأن هذا المسار لا يرسمها.
- **ممنوع**: `vo=gpu` و`vo=gpu-next` و`hwdec=mediacodec-copy` وTextureView
  وSurfaceTexture وImageReader، وتغيير `hwdec` أثناء العرض (صورة بنفسجية).
- إعدادا «إخراج الفيديو» و«فك ترميز آمن» بصيغتهما الحالية لا يُنقلان كما هما؛
  ما يراه المستخدم منهما في الإعدادات يُحسم عند مرحلة الإعدادات بموافقة
  المالكة، لأن إبقاء خيار ممنوع على الجهاز خطأ.

## قواعد اختيار المحرك (تُنقل كما هي، مرحلة 2 للكامل)

- Auto: يبدأ بـExoPlayer، إلا إن طلبت خيارات «تحسين الصورة» libmpv وحده
  فيبدأ بـlibmpv. فشل ExoPlayer في Auto يحوّل تلقائياً إلى libmpv بنفس المصدر.
- ExoPlayer أو libmpv صراحة: يبقى المختار، والخطأ يظهر للمستخدم.
- المرحلة 0 تثبت libmpv بالمسار الآمن فقط؛ ExoPlayer الكامل مرحلة 2.

## تهيئة mpv في موج (ما يُنقل منها وما لا يُنقل)

يُنقل (سلوك لا كود): `profile=fast`، `sub-codepage=cp1256` (ترجمات عربية
غير UTF-8)، `msg-level=all=warn`، `tls-verify=yes` مع ملف CA،
قائمة بروتوكولات demuxer ‏`file,crypto,data,http,https,tcp,tls`،
حدود كاش demuxer، `vd-lavc-film-grain=cpu`، `keep-open=yes`،
`audio-fallback-to-null=yes`، مجلد خطوط الترجمة، مراقبة خصائص
(pause، duration، time-pos، track-list، hwdec-current…)،
`loadfile … replace` ثم `audio-add`/`sub-add`، إخفاء الروابط في السجل.
لا يُنقل: قيم `vo`/`hwdec` الحالية (أعلاه)، وخيارات التلفاز
(`tvFastStart`) خارج نطاق التابلت الآن.
تهيئة المكتبة: نسخ الأصول ثم `initialize(filesDir, cacheDir)`؛ فشلها
يظهر خطأ «libmpv unavailable» ويُسجَّل. العمل على خيط واحد مخصص للمشغّل،
و`keepScreenOn` أثناء التشغيل أو التحميل.

## مراقب sync_file (MawjFenceGuard)

- يعدّ واصفات `sync_file` المفتوحة من `/proc/self/fd` كل 10 ثوانٍ.
- عتبة الفعل: العدد ≥ 1500 والنمو ≥ 200 في الفترة الواحدة
  (نحو 20/ثانية = تسريب بمعدل إطار).
- في موج: عند التسريب في mpv يُطفأ فك الترميز العتادي لبقية الجلسة ويُعاد
  فتح الملف برمجياً من الموضع نفسه (لا تغيير hwdec حياً)، مع تنبيه حرفي:
  «حُوّل فك الترميز إلى البرمجي في هذه الجلسة حفاظًا على استقرار التطبيق.»
  وفي ExoPlayer تُطفأ مؤثرات اللون أولاً.
- في mawj-rust المرحلة 0: المراقب يعرض العدد في شاشة التشخيص/التجربة
  ويسجّله؛ القبول ثبات العدد طوال 60 دقيقة. سلوك التحويل البرمجي عند
  التسريب يُبقى كشبكة أمان بنفس العتبات والنص.

## حالات الخطأ

- فشل تهيئة libmpv: رسالة خطأ للمستخدم وسجل داخلي، لا انهيار.
- `END_FILE` قبل النهاية المتوقعة: يُسجَّل مع الموضع والمدة وبيانات الحدث.
- تسريب sync_file: التحويل البرمجي أعلاه مرة واحدة في الجلسة.
- ملف تجريبي غير مدعوم الترميز: خطأ واضح لا شاشة سوداء صامتة.

## النصوص حرفياً

«فك ترميز آمن»، «تحسين الصورة»،
«حُوّل فك الترميز إلى البرمجي في هذه الجلسة حفاظًا على استقرار التطبيق.»

## الفروق المسموحة داخلياً فقط

ربط JNI/Java الرقيقة، إدارة السطح، رسم الترجمة في Slint. المسار الآمن
نفسه غير قابل للتفاوض على هذا الجهاز.

## معايير قبول المرحلة 0 ذات الصلة

- يشغّل الفيديو التجريبي 60 دقيقة بلا انهيار، صورة وصوت، إيقاف واستئناف.
- عدد `sync_file` ثابت (في العشرات عادة) من البداية إلى النهاية، ويُعرض
  للمالكة في خطوات التجربة.
- لا صورة بنفسجية ولا شاشة سوداء عند التدوير أو الخروج والعودة.


## تحديث لاحق
- عيّنة فيديو مضمّنة (60 ثانية، 960x540) تُنسخ إلى filesDir/sample.mp4 عند أول إقلاع، وزر «اختيار ملف» يفتح منتقي SAF وينسخ الملف المختار ويشغّله بالمحرّك نفسه، لتجربة المشغّل فعلياً على التابلت بملف طويل. ما تجرّب على التابلت بعد.
