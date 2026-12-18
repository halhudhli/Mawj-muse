package com.luxo.stream.rust;

import android.content.Context;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/** نسخ عيّنة الفيديو المضمّنة إلى filesDir/sample.mp4 مرة واحدة. */
final class SampleVideo {
    private static final String TAG = "MawjPlayer";

    private SampleVideo() {
    }

    static void ensureCopied(Context context) {
        File out = new File(context.getFilesDir(), "sample.mp4");
        if (out.isFile() && out.length() > 100_000) {
            return;
        }
        try (InputStream in = context.getAssets().open("sample.mp4");
             OutputStream os = new FileOutputStream(out)) {
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                os.write(buf, 0, n);
            }
        } catch (Exception e) {
            Log.e(TAG, "sample copy failed", e);
        }
    }
}
