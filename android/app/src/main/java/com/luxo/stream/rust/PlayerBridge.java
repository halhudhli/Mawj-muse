package com.luxo.stream.rust;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.Surface;
import android.view.View;

import java.lang.ref.WeakReference;

/**
 * جسر Java رقيق إلى مشغّل libmpv في Rust (crates/feat-player).
 * لا منطق تشغيل هنا: سطح وملفات وتمرير فقط. كل الدوال native
 * منفّذة في crates/app/src/jni_player.rs.
 *
 * التهيئة كسولة: عند الإقلاع تُحفظ المعاملات فقط (prepare)،
 * ولا تُولَّد حزمة CA ولا تُنسخ العيّنة ولا يُهيَّأ libmpv/FFmpeg
 * إلا عند أول طلب تشغيل أو إظهار فيديو (ensureInitialized،
 * ويستدعيها setVideoVisible(true) وRust عند أول تحميل). كل
 * ذلك على خيط خلفي، ولا يُمسك أي قفل أثناء nativeInit حتى لا
 * تتعطّل ردود سطح الفيديو على الخيط الرئيسي.
 *
 * سطح فيديو يولد قبل اكتمال التهيئة يُحتفظ به معلّقاً ويُعاد
 * تمريره فور نجاحها؛ تسلسل استدعاءات السطح الأصلية بقفل خاص
 * (SURFACE_LOCK) يمنع تمرير سطح مات أثناء التهيئة.
 */
public final class PlayerBridge {
    private static final String TAG = "MawjPlayer";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    /** يحرس الحالة فقط؛ لا يُمسك أبداً أثناء استدعاء أصلي. */
    private static final Object LOCK = new Object();
    /** يسلّسل استدعاءات السطح الأصلية (إنشاء/تدمير) فقط. */
    private static final Object SURFACE_LOCK = new Object();

    // معاملات محفوظة عند الإقلاع لتهيئة كسولة لاحقة.
    private static Context appContext;
    private static String filesDir;
    private static String cacheDir;
    private static boolean prepared;

    private static boolean initializing;
    private static boolean initialized;
    private static Surface pendingSurface;

    private static WeakReference<VideoSurface> videoViewRef;
    private static WeakReference<MainActivity> activityRef;

    private PlayerBridge() {
    }

    static void attachVideoView(VideoSurface view) {
        synchronized (LOCK) {
            videoViewRef = new WeakReference<>(view);
        }
    }

    /** مرجع ضعيف للنشاط لضبط شفافية نافذته عند إظهار الفيديو فقط. */
    static void attachActivity(MainActivity activity) {
        synchronized (LOCK) {
            activityRef = new WeakReference<>(activity);
        }
    }

    /**
     * حفظ معاملات التهيئة عند الإقلاع دون أي عمل ثقيل: لا CA
     * ولا عيّنة ولا libmpv. التهيئة الفعلية في ensureInitialized.
     */
    static void prepare(Context context, String files, String cache) {
        synchronized (LOCK) {
            appContext = context.getApplicationContext();
            filesDir = files;
            cacheDir = cache;
            prepared = true;
        }
    }

    /**
     * توافق خلفي: كانت تهيئة فورية متزامنة؛ صارت حفظاً وبدء
     * تهيئة كسولة غير متزامنة. يعيد true إن بدأت التهيئة أو
     * اكتملت، وfalse إن لم تُحفظ معاملات بعد.
     */
    public static boolean init(Context context, String files, String cache,
                               String caFile) {
        prepare(context, files, cache);
        return ensureInitialized();
    }

    /**
     * بدء تهيئة libmpv/FFmpeg مرة واحدة على خيط خلفي عند أول
     * طلب تشغيل/إظهار فيديو. يعيد true إن كانت مهيأة أو جارية
     * (طلب التحميل المعلّق في Rust يُنفَّذ فور اكتمالها)،
     * وfalse إن لم تُستدعَ prepare بعد. فشل سابق لا يمنع إعادة
     * المحاولة عند طلب جديد.
     */
    public static boolean ensureInitialized() {
        final Context context;
        final String files;
        final String cache;
        synchronized (LOCK) {
            if (initialized || initializing) {
                return true;
            }
            if (!prepared) {
                Log.e(TAG, "player init requested before prepare");
                return false;
            }
            initializing = true;
            context = appContext;
            files = filesDir;
            cache = cacheDir;
        }
        // خارج القفل: نسخ العيّنة وتوليد CA ثم nativeInit، كلها
        // في الخلفية ولا تحجب ردود السطح ولا أول إطار.
        new Thread(() -> {
            SampleVideo.ensureCopied(context);
            CaBundle.generateAsync(context,
                    caFile -> finishInit(context, files, cache, caFile));
        }, "mawj-player-init").start();
        return true;
    }

    /** إتمام التهيئة على خيط حزمة CA الخلفي، بلا قفل أثناء nativeInit. */
    private static void finishInit(Context context, String files, String cache,
                                   String caFile) {
        boolean ok;
        try {
            ok = nativeInit(context, files, cache, caFile);
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "libmpv unavailable: native library not loaded", e);
            ok = false;
        }
        final Surface surface;
        synchronized (LOCK) {
            initializing = false;
            initialized = ok;
            surface = ok ? pendingSurface : null;
        }
        if (surface != null) {
            // إعادة تمرير السطح المعلّق؛ إعادة التحقق داخل قفل
            // السطح تمنع تمرير سطح دُمّر أثناء التهيئة.
            synchronized (SURFACE_LOCK) {
                boolean stillPending;
                synchronized (LOCK) {
                    stillPending = initialized && pendingSurface == surface;
                }
                if (stillPending) {
                    nativeSurfaceCreated(surface);
                }
            }
        }
    }

    // --- دورة حياة السطح: من SurfaceHolder.Callback على الخيط الرئيسي ---

    static void onSurfaceCreated(Surface surface) {
        final boolean ready;
        synchronized (LOCK) {
            pendingSurface = surface;
            ready = initialized;
        }
        if (ready) {
            synchronized (SURFACE_LOCK) {
                boolean stillPending;
                synchronized (LOCK) {
                    stillPending = initialized && pendingSurface == surface;
                }
                if (stillPending) {
                    nativeSurfaceCreated(surface);
                }
            }
        }
        // غير مهيأ بعد: يبقى معلّقاً ويعيد finishInit تمريره.
    }

    static void onSurfaceDestroyed() {
        final boolean ready;
        synchronized (LOCK) {
            pendingSurface = null;
            ready = initialized;
        }
        if (ready) {
            synchronized (SURFACE_LOCK) {
                // متزامنة في Rust: تفصل wid قبل عودتها، أي قبل موت
                // السطح وتحرير مرجعه العالمي.
                nativeSurfaceDestroyed();
            }
        }
    }

    static void onSurfaceSize(int width, int height) {
        final boolean ready;
        synchronized (LOCK) {
            ready = initialized;
        }
        if (ready) {
            nativeSurfaceSize(width, height);
        }
    }

    // --- استدعاءات عكسية يطلبها Rust ---

    /**
     * إظهار/إخفاء سطح الفيديو؛ keepScreenOn أثناء الظهور.
     * الشفافية وZOrder تُطبَّقان هنا فقط عند الإظهار وتُعاد
     * المعتمة عند الإخفاء؛ عند الإقلاع النافذة معتمة تماماً
     * حتى لا تظهر شاشة سوداء قبل أول إطار.
     */
    public static void setVideoVisible(final boolean visible) {
        if (visible) {
            // أول إظهار فيديو = أول طلب تشغيل: تهيئة كسولة.
            ensureInitialized();
        }
        MAIN.post(() -> {
            final VideoSurface view;
            final MainActivity activity;
            synchronized (LOCK) {
                view = videoViewRef != null ? videoViewRef.get() : null;
                activity = activityRef != null ? activityRef.get() : null;
            }
            if (visible) {
                if (activity != null) {
                    activity.applyVideoTransparency(true);
                }
                if (view != null) {
                    view.setVisibility(View.VISIBLE);
                    view.setKeepScreenOn(true);
                }
            } else {
                if (view != null) {
                    view.setVisibility(View.GONE);
                    view.setKeepScreenOn(false);
                }
                if (activity != null) {
                    activity.applyVideoTransparency(false);
                }
            }
        });
    }

    /** أبعاد الفيديو من Rust لضبط مستطيل السطح بنسبة العرض. */
    public static void onVideoSize(final int width, final int height, final int rotate) {
        MAIN.post(() -> {
            final VideoSurface view;
            synchronized (LOCK) {
                view = videoViewRef != null ? videoViewRef.get() : null;
            }
            if (view != null) {
                view.setVideoSize(width, height, rotate);
            }
        });
    }

    /** صورة داخل صورة (يطلبها Rust من زر المشغّل). */
    public static void enterPip() {
        MAIN.post(() -> {
            final VideoSurface view;
            synchronized (LOCK) {
                view = videoViewRef != null ? videoViewRef.get() : null;
            }
            if (view != null && view.getContext() instanceof android.app.Activity) {
                android.app.Activity activity =
                        (android.app.Activity) view.getContext();
                try {
                    activity.enterPictureInPictureMode(
                            new android.app.PictureInPictureParams.Builder()
                                    .setAspectRatio(new android.util.Rational(16, 9))
                                    .build());
                } catch (Exception e) {
                    Log.e(TAG, "pip failed", e);
                }
            }
        });
    }

    /** فتح منتقي ملف فيديو من الجهاز (يطلبه Rust). */
    public static void openFilePicker() {
        FilePicker.open();
    }

    /** أحداث نصية للتشخيص/بديل النشاط المستقل إن لزم. */
    public static void onPlayerEvent(String json) {
        Log.i(TAG, json);
    }

    // --- الدوال الأصلية (Rust) ---

    /**
     * تُستدعى من MainActivity بعد super.onCreate مباشرة (المكتبة
     * محمّلة): تخزّن في Rust ‏JavaVM ومراجع عالمية لكلاسات
     * PlayerBridge/ExoBridge/SecureStore حتى لا تعتمد استدعاءات
     * Rust→Java من خيوط أصلية على FindClass (لا يجد كلاسات
     * التطبيق من خيط بلا classloader التطبيق).
     */
    public static native void nativeAttach(String filesDir);

    public static native boolean nativeInit(Context appContext,
                                            String filesDir, String cacheDir, String caFile);

    public static native void nativeSurfaceCreated(Surface surface);

    /** متزامنة: تفصل wid قبل العودة. */
    public static native void nativeSurfaceDestroyed();

    public static native void nativeSurfaceSize(int width, int height);

    public static native boolean nativeLoad(String urlOrPath, double startSeconds);

    public static native void nativeSetPaused(boolean paused);

    public static native void nativeSeek(double seconds);

    public static native void nativeStop();

    public static native void nativeDestroy();
}
