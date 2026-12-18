package com.luxo.stream.rust;

import android.content.Context;
import android.util.Base64;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.cert.Certificate;
import java.util.Enumeration;
import java.util.function.Consumer;

/**
 * توليد حزمة CA بصيغة PEM من AndroidCAStore لخيار mpv
 * ‏tls-ca-file مع tls-verify=yes: mpv يتحقق افتراضياً ولا يحمل
 * حزمة CA. أحدث من أي حزمة مضمّنة، وتُجدَّد إن قدمت عن 30 يوماً.
 */
final class CaBundle {
    private static final String TAG = "MawjPlayer";
    private static final long MAX_AGE_MS = 30L * 24 * 60 * 60 * 1000;

    private CaBundle() {
    }

    /** توليد في خيط خلفي ثم ردّ النداء بمسار الملف أو null. */
    static void generateAsync(Context context, Consumer<String> done) {
        Context app = context.getApplicationContext();
        new Thread(() -> done.accept(generate(app)), "mawj-ca-bundle").start();
    }

    private static String generate(Context context) {
        File out = new File(context.getFilesDir(), "cacert.pem");
        if (out.isFile() && out.length() > 0
                && System.currentTimeMillis() - out.lastModified() < MAX_AGE_MS) {
            return out.getAbsolutePath();
        }
        File tmp = new File(context.getFilesDir(), "cacert.pem.tmp");
        try {
            KeyStore store = KeyStore.getInstance("AndroidCAStore");
            store.load(null, null);
            try (Writer w = new OutputStreamWriter(
                    new FileOutputStream(tmp), StandardCharsets.US_ASCII)) {
                Enumeration<String> aliases = store.aliases();
                while (aliases.hasMoreElements()) {
                    Certificate cert = store.getCertificate(aliases.nextElement());
                    if (cert == null) {
                        continue;
                    }
                    w.write("-----BEGIN CERTIFICATE-----\n");
                    String b64 = Base64.encodeToString(cert.getEncoded(), Base64.NO_WRAP);
                    for (int i = 0; i < b64.length(); i += 64) {
                        w.write(b64, i, Math.min(64, b64.length() - i));
                        w.write('\n');
                    }
                    w.write("-----END CERTIFICATE-----\n");
                }
            }
            if (tmp.length() == 0 || !tmp.renameTo(out)) {
                Log.w(TAG, "CA bundle generation produced no file");
                return out.isFile() ? out.getAbsolutePath() : null;
            }
            return out.getAbsolutePath();
        } catch (Exception e) {
            Log.w(TAG, "CA bundle generation failed; HTTPS may fail verification", e);
            return out.isFile() ? out.getAbsolutePath() : null;
        }
    }
}
