package com.luxo.stream.rust;

import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.drawable.ColorDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognizerIntent;
import android.util.Log;
import android.view.Display;
import android.view.Gravity;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewGroup.LayoutParams;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.IOException;
import java.lang.ref.WeakReference;
import java.util.ArrayList;

/**
 * طبقة Java رقيقة: تقرأ سبب الإغلاق ومعلومات البناء وتكتبها في
 * diagnostics.txt قبل أن تحمّل NativeActivity مكتبة Rust،
 * ثم تسلّم كل شيء لواجهة Slint. لا منطق تطبيق هنا.
 *
 * إقلاع آمن: النافذة وسطح Slint معتمان تماماً عند البدء، ولا
 * شفافية ولا ZOrder إلا عند إظهار الفيديو فعلاً
 * (PlayerBridge.setVideoVisible(true) ← applyVideoTransparency)
 * وتُعاد المعتمة عند إخفائه؛ فرض الشفافية من onCreate كان
 * مرشّح الشاشة السوداء الأول. تهيئة libmpv كسولة أيضاً:
 * تُحفظ المعاملات فقط هنا (PlayerBridge.prepare).
 *
 * حارس إقلاع: Rust يكتب مرحلته في boot-stage.txt عند كل خطوة
 * (دخول، تهيئة، نافذة، كل bind، run) وpanic.txt عند أي panic.
 * بعد 8 ثوانٍ إن لم تصل المرحلة إلى run أو وُجد panic حديث
 * يظهر Overlay عربي بالمرحلة وسبب الإغلاق والإصدار وزر إعادة
 * محاولة، بدل شاشة سوداء صامتة. لا أسرار في أي من ذلك.
 */
public class MainActivity extends NativeActivity {
    private static final String TAG = "MawjBoot";
    private static final long WATCHDOG_MS = 8000;
    /** طلب التعرف الصوتي لرفيق موج (FilePicker يستخدم 4101). */
    private static final int REQUEST_VOICE = 4102;
    private static WeakReference<MainActivity> voiceActivityRef;

    /**
     * تخزين كلاس MainActivity في Rust (person_ui) على خيط Java
     * حتى يستدعي startVoiceRecognition لاحقاً بلا FindClass من
     * خيط أصلي (فخ classloader الموثق في jni_player.rs).
     */
    private static native void nativeVoiceAttach();

    /** نتيجة الصوت إلى Rust: نص معرَّف أو رمز خطأ قصير. */
    private static native void nativeVoiceResult(String text, String error);

    private VideoSurface videoSurface;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private long bootStartMillis;
    private boolean overlayShown;

    private final Runnable watchdog = this::checkBootStage;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        bootStartMillis = System.currentTimeMillis();
        ExitReader.writeDiagnostics(this);
        // مرحلة ابتدائية من Java: إن فشل تحميل مكتبة Rust أصلاً
        // بقيت هذه المرحلة فالتقطها الحارس، ولا تخدعه مرحلة
        // run قديمة من تشغيل سابق.
        writeBootStage("java-oncreate");
        // سياق الحفظ الآمن (Keystore) قبل تحميل مكتبة Rust حتى
        // تجده جاهزاً عند أول قراءة مفتاح/رابط بث.
        SecureStore.attach(getApplicationContext());
        super.onCreate(savedInstanceState);

        // المكتبة محمّلة الآن: خزّن JavaVM وكلاسات التطبيق في
        // Rust قبل أي استدعاء عكسي من خيط أصلي (فخ FindClass).
        try {
            PlayerBridge.nativeAttach(getFilesDir().getAbsolutePath());
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "nativeAttach unavailable: native library not loaded", e);
        }
        voiceActivityRef = new WeakReference<>(this);
        try {
            nativeVoiceAttach();
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "nativeVoiceAttach unavailable", e);
        }

        // نافذة معتمة عند الإقلاع؛ الشفافية عند إظهار الفيديو فقط.
        getWindow().setBackgroundDrawable(new ColorDrawable(Color.BLACK));

        // سلاسة التنقل: اطلب أعلى معدل تحديث متاح بنفس الدقة
        // (شاشة التابلت 165Hz؛ بلا هذا الطلب يبقى التطبيق على
        // 60Hz افتراضياً فيبدو التمرير ثقيلاً مهما سرع الرسم).
        requestHighestRefreshRate();

        videoSurface = new VideoSurface(this);
        addContentView(videoSurface,
                new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        PlayerBridge.attachActivity(this);
        PlayerBridge.attachVideoView(videoSurface);
        FilePicker.attach(this);
        ExoBridge.attach(this, videoSurface);

        // حفظ معاملات المشغّل فقط؛ CA والعيّنة وlibmpv/FFmpeg
        // عند أول طلب تشغيل/إظهار فيديو على خيط خلفي.
        PlayerBridge.prepare(
                getApplicationContext(),
                getFilesDir().getAbsolutePath(),
                getCacheDir().getAbsolutePath());

        mainHandler.postDelayed(watchdog, WATCHDOG_MS);
    }

    /** أعلى وضع عرض بنفس الدقة الحالية، أو لا شيء عند الفشل. */
    private void requestHighestRefreshRate() {
        try {
            Display display = getWindowManager().getDefaultDisplay();
            Display.Mode current = display.getMode();
            Display.Mode best = current;
            for (Display.Mode mode : display.getSupportedModes()) {
                if (mode.getPhysicalWidth() == current.getPhysicalWidth()
                        && mode.getPhysicalHeight() == current.getPhysicalHeight()
                        && mode.getRefreshRate() > best.getRefreshRate()) {
                    best = mode;
                }
            }
            WindowManager.LayoutParams params = getWindow().getAttributes();
            params.preferredDisplayModeId = best.getModeId();
            params.preferredRefreshRate = best.getRefreshRate();
            getWindow().setAttributes(params);
            Log.i(TAG, "refresh rate requested: " + best.getRefreshRate());
        } catch (Exception e) {
            Log.w(TAG, "refresh rate request failed", e);
        }
    }

    /**
     * سؤال رفيق موج بالصوت عبر RecognizerIntent: نشاط التعرف
     * في النظام/خدمة Google يملك إذن الميكروفون، فلا يحتاج
     * التطبيق RECORD_AUDIO في المانيفست (SpeechRecognizer
     * المباشر يحتاجه، وهو غير معلن حالياً). يستدعيها Rust من
     * زر «سؤال بالصوت» عبر الكلاس المخزّن في nativeVoiceAttach.
     */
    public static void startVoiceRecognition() {
        MainActivity activity =
                voiceActivityRef != null ? voiceActivityRef.get() : null;
        if (activity == null || activity.isFinishing()
                || activity.isDestroyed()) {
            reportVoiceResult(null, "unavailable");
            return;
        }
        activity.runOnUiThread(() -> {
            Intent intent =
                    new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL,
                    RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "ar-SA");
            intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "اسأل رفيق موج");
            intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1);
            try {
                activity.startActivityForResult(intent, REQUEST_VOICE);
            } catch (ActivityNotFoundException e) {
                Log.e(TAG, "no speech recognition activity", e);
                reportVoiceResult(null, "no-recognizer");
            }
        });
    }

    private static void reportVoiceResult(String text, String error) {
        try {
            nativeVoiceResult(text, error);
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "nativeVoiceResult unavailable", e);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQUEST_VOICE) {
            String text = null;
            if (resultCode == RESULT_OK && data != null) {
                ArrayList<String> results = data.getStringArrayListExtra(
                        RecognizerIntent.EXTRA_RESULTS);
                if (results != null) {
                    for (String candidate : results) {
                        if (candidate != null && !candidate.trim().isEmpty()) {
                            text = candidate.trim();
                            break;
                        }
                    }
                }
            }
            if (text != null) {
                reportVoiceResult(text, null);
            } else {
                reportVoiceResult(null,
                        resultCode == RESULT_OK ? "empty" : "cancelled");
            }
            return;
        }
        FilePicker.onResult(this, requestCode, resultCode, data);
    }

    @Override
    protected void onDestroy() {
        mainHandler.removeCallbacks(watchdog);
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
     * شفافية سطح Slint فوق سطح الفيديو عند إظهار الفيديو فقط،
     * وإعادة المعتمة عند إخفائه. يستدعيها PlayerBridge على
     * الخيط الرئيسي؛ لا تُستدعى عند الإقلاع ولا في onResume.
     */
    void applyVideoTransparency(boolean visible) {
        SurfaceView slintSurface = findSlintSurface(getWindow().getDecorView());
        if (visible) {
            getWindow().setBackgroundDrawable(
                    new ColorDrawable(Color.TRANSPARENT));
            if (slintSurface != null) {
                slintSurface.getHolder().setFormat(PixelFormat.TRANSLUCENT);
                slintSurface.setZOrderMediaOverlay(true);
            }
        } else {
            getWindow().setBackgroundDrawable(new ColorDrawable(Color.BLACK));
            if (slintSurface != null) {
                slintSurface.getHolder().setFormat(PixelFormat.OPAQUE);
                slintSurface.setZOrderMediaOverlay(false);
            }
        }
    }

    /**
     * العثور على SurfaceView الخاص بـNativeActivity/Slint في شجرة
     * الـdecor (كل SurfaceView ليس سطح الفيديو).
     */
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

    // --- حارس الإقلاع وOverlay الفشل ---

    private void writeBootStage(String stage) {
        try (FileWriter writer = new FileWriter(
                new File(getFilesDir(), "boot-stage.txt"))) {
            writer.write(stage);
            writer.write('\n');
        } catch (IOException ignored) {
            // التشخيص لا يعطّل بدء التشغيل.
        }
    }

    private String readFirstLine(String name) {
        File file = new File(getFilesDir(), name);
        try (BufferedReader reader = new BufferedReader(new FileReader(file))) {
            String line = reader.readLine();
            return line == null ? "" : line.trim();
        } catch (IOException e) {
            return "";
        }
    }

    private String readDiagnosticsValue(String key) {
        File file = new File(getFilesDir(), "diagnostics.txt");
        try (BufferedReader reader = new BufferedReader(new FileReader(file))) {
            String line;
            while ((line = reader.readLine()) != null) {
                if (line.startsWith(key + "=")) {
                    return line.substring(key.length() + 1).trim();
                }
            }
        } catch (IOException ignored) {
            // غياب التشخيص لا يمنع عرض الـOverlay.
        }
        return "";
    }

    private void checkBootStage() {
        if (overlayShown || isFinishing() || isDestroyed()) {
            return;
        }
        String stage = readFirstLine("boot-stage.txt");
        File panicFile = new File(getFilesDir(), "panic.txt");
        boolean recentPanic = panicFile.isFile()
                && panicFile.lastModified() >= bootStartMillis - 1000;
        boolean reachedRun = stage.equals("run") || stage.equals("first-frame");
        if (reachedRun && !recentPanic) {
            return;
        }
        showBootFailureOverlay(stage, recentPanic);
    }

    private void showBootFailureOverlay(String stage, boolean recentPanic) {
        overlayShown = true;

        String exitReason = readDiagnosticsValue("exit_description");
        if (exitReason.isEmpty()) {
            String code = readDiagnosticsValue("exit_reason");
            exitReason = code.isEmpty() ? "لا يوجد تقرير إغلاق سابق"
                    : "رمز سبب الإغلاق: " + code;
        }
        String version = "";
        try {
            PackageInfo info = getPackageManager()
                    .getPackageInfo(getPackageName(), 0);
            long code = android.os.Build.VERSION.SDK_INT >= 28
                    ? info.getLongVersionCode() : info.versionCode;
            version = info.versionName + " (" + code + ")";
        } catch (Exception ignored) {
            // الإصدار يظهر من diagnostics إن وُجد.
            version = readDiagnosticsValue("version_name");
        }

        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        column.setGravity(Gravity.CENTER);
        column.setBackgroundColor(Color.rgb(11, 22, 32));
        int pad = Math.round(32 * getResources().getDisplayMetrics().density);
        column.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText("تعذّر بدء موج");
        title.setTextColor(Color.rgb(232, 220, 195));
        title.setTextSize(28);
        title.setGravity(Gravity.CENTER);
        column.addView(title);

        StringBuilder details = new StringBuilder();
        details.append("مرحلة الإقلاع: ")
                .append(stage.isEmpty() ? "غير معروفة" : stage).append('\n');
        if (recentPanic) {
            // موضع العطل فقط من panic.txt (سطر location=)؛
            // لا نص رسالة قد يحمل بيانات.
            String location = "";
            File panicFile = new File(getFilesDir(), "panic.txt");
            try (BufferedReader reader =
                         new BufferedReader(new FileReader(panicFile))) {
                String line;
                while ((line = reader.readLine()) != null) {
                    if (line.startsWith("location=")) {
                        location = line.substring("location=".length()).trim();
                        break;
                    }
                }
            } catch (IOException ignored) {
                // يكفي ذكر حدوث العطل.
            }
            details.append("حدث عطل داخلي أثناء البدء");
            if (!location.isEmpty()) {
                details.append(" (").append(location).append(')');
            }
            details.append('\n');
        }
        details.append("سبب الإغلاق السابق: ").append(exitReason).append('\n');
        if (!version.isEmpty()) {
            details.append("الإصدار: ").append(version);
        }

        TextView body = new TextView(this);
        body.setText(details.toString());
        body.setTextColor(Color.rgb(200, 210, 220));
        body.setTextSize(16);
        body.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams bodyParams = new LinearLayout.LayoutParams(
                LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        bodyParams.topMargin = pad / 2;
        bodyParams.bottomMargin = pad / 2;
        column.addView(body, bodyParams);

        Button retry = new Button(this);
        retry.setText("إعادة المحاولة");
        retry.setOnClickListener(v -> recreate());
        column.addView(retry, new LinearLayout.LayoutParams(
                LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT));

        ScrollView scroll = new ScrollView(this);
        scroll.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        scroll.setBackgroundColor(Color.rgb(11, 22, 32));
        scroll.setFillViewport(true);
        scroll.addView(column, new LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        addContentView(scroll,
                new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        scroll.bringToFront();
    }
}
