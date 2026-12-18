package com.luxo.stream.rust;

import android.app.Activity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.ref.WeakReference;

/**
 * اختيار ملف فيديو من الجهاز (SAF) ونسخه إلى filesDir ثم
 * تشغيله بالمشغّل نفسه. Java رقيقة: انتقاء ونسخ وتمرير فقط.
 */
final class FilePicker {
    private static final String TAG = "MawjPlayer";
    static final int REQUEST_PICK_VIDEO = 4101;
    private static WeakReference<Activity> activityRef;

    private FilePicker() {
    }

    static void attach(Activity activity) {
        activityRef = new WeakReference<>(activity);
    }

    /** يستدعيها Rust من زر «اختيار ملف» في شاشة المشغّل. */
    static void open() {
        Activity activity = activityRef != null ? activityRef.get() : null;
        if (activity == null) {
            return;
        }
        activity.runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("video/*");
            intent.putExtra(Intent.EXTRA_MIME_TYPES,
                    new String[]{"video/*", "application/x-matroska"});
            try {
                activity.startActivityForResult(intent, REQUEST_PICK_VIDEO);
            } catch (Exception e) {
                Log.e(TAG, "picker open failed", e);
            }
        });
    }

    static void onResult(Activity activity, int requestCode, int resultCode, Intent data) {
        if (requestCode != REQUEST_PICK_VIDEO
                || resultCode != Activity.RESULT_OK
                || data == null || data.getData() == null) {
            return;
        }
        Uri uri = data.getData();
        new Thread(() -> copyAndPlay(activity, uri), "mawj-file-copy").start();
    }

    private static void copyAndPlay(Activity activity, Uri uri) {
        String ext = extensionOf(activity, uri);
        File out = new File(activity.getFilesDir(), "picked-video" + ext);
        try (InputStream in = activity.getContentResolver().openInputStream(uri);
             OutputStream os = new FileOutputStream(out)) {
            if (in == null) {
                return;
            }
            byte[] buf = new byte[128 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                os.write(buf, 0, n);
            }
        } catch (Exception e) {
            Log.e(TAG, "picked file copy failed", e);
            return;
        }
        PlayerBridge.setVideoVisible(true);
        try {
            PlayerBridge.nativeLoad(out.getAbsolutePath(), 0.0);
        } catch (UnsatisfiedLinkError e) {
            Log.e(TAG, "libmpv unavailable", e);
        }
    }

    private static String extensionOf(Activity activity, Uri uri) {
        String name = null;
        try (Cursor c = activity.getContentResolver().query(
                uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                name = c.getString(0);
            }
        } catch (Exception ignored) {
        }
        if (name != null) {
            int dot = name.lastIndexOf('.');
            if (dot > 0 && name.length() - dot <= 6) {
                return name.substring(dot).toLowerCase();
            }
        }
        return ".mp4";
    }
}
