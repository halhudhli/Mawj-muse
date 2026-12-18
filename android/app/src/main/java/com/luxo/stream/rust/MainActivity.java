package com.luxo.stream.rust;

import android.app.NativeActivity;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.drawable.ColorDrawable;
import android.content.Intent;
import android.os.Bundle;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;

/**
 * طبقة Java رقيقة: تقرأ سبب الإغلاق ومعلومات البناء وتكتبها في
 * diagnostics.txt قبل أن تحمّل NativeActivity مكتبة Rust،
 * ثم تسلّم كل شيء لواجهة Slint. لا منطق تطبيق هنا.
 *
 * إضافة المشغّل (المرحلة 0): SurfaceView فيديو مستقل خلف سطح
 * Slint. سطح Slint يُضبط شفاف الصيغة وفوق سطح الفيديو
 * (setZOrderMediaOverlay) وشاشة المشغّل في Slint بخلفية شفافة،
 * فتظهر الصورة من تحتها وتبقى الترجمة والتحكّم فوقها. نجاح
 * الشفافية على التابلت هو التجربة الحاسمة في الخطة؛ إن فشلت
 * فالبديل نشاط مشغّل Java مستقل بنفس PlayerBridge.
 */
public class MainActivity extends NativeActivity {
    private VideoSurface videoSurface;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        ExitReader.writeDiagnostics(this);
        // سياق الحفظ الآمن (Keystore) قبل تحميل مكتبة Rust حتى
        // تجده جاهزاً عند أول قراءة مفتاح/رابط بث.
        SecureStore.attach(getApplicationContext());
        super.onCreate(savedInstanceState);

        // خلفية نافذة شفافة حتى لا تحجب سطح الفيديو خلفها.
        getWindow().setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));

        videoSurface = new VideoSurface(this);
        addContentView(videoSurface,
                new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        PlayerBridge.attachVideoView(videoSurface);
        FilePicker.attach(this);
        ExoBridge.attach(this, videoSurface);

        makeSlintSurfaceTransparent();
        // سطح NativeActivity قد يُضاف بعد onCreate؛ إعادة المحاولة
        // بعد أول تخطيط.
        getWindow().getDecorView().post(this::makeSlintSurfaceTransparent);

        // حزمة CA في الخلفية ثم تهيئة المشغّل؛ سطح فيديو يولد
        // قبلها يحتفظ به PlayerBridge ويعيد تمريره.
        CaBundle.generateAsync(this, caFile -> {
            SampleVideo.ensureCopied(getApplicationContext());
            PlayerBridge.init(
                getApplicationContext(),
                getFilesDir().getAbsolutePath(),
                getCacheDir().getAbsolutePath(),
                caFile);
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        FilePicker.onResult(this, requestCode, resultCode, data);
    }

    @Override
    protected void onResume() {
        super.onResume();
        getWindow().getDecorView().post(this::makeSlintSurfaceTransparent);
    }

    @Override
    protected void onDestroy() {
        if (isFinishing()) {
            try {
                PlayerBridge.nativeDestroy();
            } catch (UnsatisfiedLinkError ignored) {
                // المكتبة الأصلية لم تُحمَّل أصلاً؛ لا شيء لإيقافه.
            }
        }
        super.onDestroy();
    }

    /**
     * العثور على SurfaceView الخاص بـNativeActivity/Slint في شجرة
     * الـdecor (كل SurfaceView ليس سطح الفيديو) وضبطه شفافاً فوق
     * سطح الفيديو وتحت النافذة.
     */
    private void makeSlintSurfaceTransparent() {
        SurfaceView slintSurface = findSlintSurface(getWindow().getDecorView());
        if (slintSurface != null) {
            slintSurface.getHolder().setFormat(PixelFormat.TRANSLUCENT);
            slintSurface.setZOrderMediaOverlay(true);
        }
    }

    private SurfaceView findSlintSurface(View view) {
        if (view instanceof SurfaceView && view != videoSurface) {
            return (SurfaceView) view;
        }
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                SurfaceView found = findSlintSurface(group.getChildAt(i));
                if (found != null) {
                    return found;
                }
            }
        }
        return null;
    }
}
