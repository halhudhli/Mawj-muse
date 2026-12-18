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
 * التهيئة غير متزامنة (توليد حزمة CA في الخلفية) بينما قد يولد
 * سطح الفيديو قبلها؛ لذلك نحتفظ بالسطح المعلّق ونعيد تمريره
 * فور نجاح التهيئة. طلب تشغيل قبل التهيئة يعيده Rust خطأً
 * واضحاً، وطلب تشغيل قبل السطح يُعلَّق داخل Rust نفسه.
 */
public final class PlayerBridge {
    private static final String TAG = "MawjPlayer";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private static boolean initialized;
    private static Surface pendingSurface;
    private static WeakReference<VideoSurface> videoViewRef;

    private PlayerBridge() {
    }

    static void attachVideoView(VideoSurface view) {
        videoViewRef = new WeakReference<>(view);
    }

    /**
     * تهيئة مرة واحدة: JavaVM/سياق/مجلدات/CA تمر إلى Rust.
     * يعيد false عند غياب libmpv («libmpv unavailable») دون انهيار.
     * يجوز استدعاؤها من خيط خلفي.
     */
    public static synchronized boolean init(Context appContext, String filesDir,
                                            String cacheDir, String caFile) {
        if (initialized) {
            return true;
        }
        boolean ok;
        try {
            ok = nativeInit(appContext, filesDir, cacheDir, caFile);
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "libmpv unavailable: native library not loaded", e);
            return false;
        }
        initialized = ok;
        if (ok && pendingSurface != null) {
            nativeSurfaceCreated(pendingSurface);
        }
        return ok;
    }

    // --- دورة حياة السطح: من SurfaceHolder.Callback على الخيط الرئيسي ---

    static synchronized void onSurfaceCreated(Surface surface) {
        pendingSurface = surface;
        if (initialized) {
            nativeSurfaceCreated(surface);
        }
    }

    static synchronized void onSurfaceDestroyed() {
        pendingSurface = null;
        if (initialized) {
            // متزامنة في Rust: تفصل wid قبل عودتها، أي قبل موت
            // السطح وتحرير مرجعه العالمي.
            nativeSurfaceDestroyed();
        }
    }

    static void onSurfaceSize(int width, int height) {
        if (initialized) {
            nativeSurfaceSize(width, height);
        }
    }

    // --- استدعاءات عكسية يطلبها Rust ---

    /** إظهار/إخفاء سطح الفيديو؛ keepScreenOn أثناء الظهور. */
    public static void setVideoVisible(final boolean visible) {
        MAIN.post(() -> {
            VideoSurface view = videoViewRef != null ? videoViewRef.get() : null;
            if (view != null) {
                view.setVisibility(visible ? View.VISIBLE : View.GONE);
                view.setKeepScreenOn(visible);
            }
        });
    }

    /** أبعاد الفيديو من Rust لضبط مستطيل السطح بنسبة العرض. */
    public static void onVideoSize(final int width, final int height, final int rotate) {
        MAIN.post(() -> {
            VideoSurface view = videoViewRef != null ? videoViewRef.get() : null;
            if (view != null) {
                view.setVideoSize(width, height, rotate);
            }
        });
    }

    /** صورة داخل صورة (يطلبها Rust من زر المشغّل). */
    public static void enterPip() {
        MAIN.post(() -> {
            VideoSurface view = videoViewRef != null ? videoViewRef.get() : null;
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
