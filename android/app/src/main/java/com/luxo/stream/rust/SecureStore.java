package com.luxo.stream.rust;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.util.Log;

import java.nio.charset.StandardCharsets;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * حفظ آمن رقيق: مفتاح AES-256 داخل AndroidKeyStore لا يغادر
 * الجهاز، وكل قيمة تُشفَّر AES-GCM بمتجه تهيئة عشوائي جديد،
 * ويُحفظ (IV + النص المشفر) Base64 في SharedPreferences خاصة
 * بالتطبيق. اسم القيمة بيانات مصاحبة (AAD) فلا تُبدَّل القيم
 * بين الأسماء. لا منطق تطبيق هنا: get/set/delete بالاسم فقط،
 * وتستدعيها Rust عبر JNI (crates/app/src/secrets.rs).
 *
 * لا تُسجَّل أي قيمة ولا طولها هنا؛ عند الفشل يُسجَّل اسم
 * الاستثناء واسم المفتاح فقط. فشل فك التشفير (مفتاح Keystore
 * أُبطل أو بيانات تالفة) يعيد null فيُعامل غياباً ويُعاد
 * إدخال القيمة، ولا يُولَّد مفتاح جديد فوق بيانات قائمة إلا
 * عند set صريح لقيمة جديدة.
 */
public final class SecureStore {
    private static final String TAG = "MawjSecureStore";
    private static final String PREFS = "mawj_secure_store";
    private static final String KEY_ALIAS = "mawj-rust.secure-store.v1";
    private static final String TRANSFORMATION = "AES/GCM/NoPadding";
    private static final int GCM_TAG_BITS = 128;

    private static Context appContext;

    private SecureStore() {
    }

    /** يُستدعى من MainActivity قبل تحميل مكتبة Rust. */
    public static synchronized void attach(Context context) {
        if (context != null) {
            appContext = context.getApplicationContext();
        }
    }

    /** هل السياق جاهز؟ (لا يولّد مفتاحاً ولا يلمس التفضيلات) */
    public static synchronized boolean available() {
        return appContext != null;
    }

    /**
     * القيمة المفكوكة أو null إن غابت أو تعذّر فكّها. القيم
     * الفارغة لا تُحفظ أصلاً (set يرفضها) فلا التباس.
     */
    public static synchronized String get(String name) {
        if (!validName(name) || appContext == null) {
            return null;
        }
        try {
            String stored = prefs().getString(name, null);
            if (stored == null) {
                return null;
            }
            int dot = stored.indexOf('.');
            if (dot <= 0 || dot == stored.length() - 1) {
                return null;
            }
            byte[] iv = Base64.decode(stored.substring(0, dot), Base64.NO_WRAP);
            byte[] cipherText = Base64.decode(stored.substring(dot + 1), Base64.NO_WRAP);
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.DECRYPT_MODE, existingKey(),
                    new GCMParameterSpec(GCM_TAG_BITS, iv));
            cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
            return new String(cipher.doFinal(cipherText), StandardCharsets.UTF_8);
        } catch (Exception e) {
            // الاسم واسم الاستثناء فقط؛ لا قيمة ولا طول.
            Log.w(TAG, "get failed for " + name + ": " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** تشفير وحفظ؛ false عند أي فشل دون كتابة جزئية. */
    public static synchronized boolean set(String name, String value) {
        if (!validName(name) || value == null || value.isEmpty() || appContext == null) {
            return false;
        }
        try {
            Cipher cipher = Cipher.getInstance(TRANSFORMATION);
            cipher.init(Cipher.ENCRYPT_MODE, keyOrCreate());
            cipher.updateAAD(name.getBytes(StandardCharsets.UTF_8));
            byte[] cipherText = cipher.doFinal(value.getBytes(StandardCharsets.UTF_8));
            String stored = Base64.encodeToString(cipher.getIV(), Base64.NO_WRAP)
                    + "." + Base64.encodeToString(cipherText, Base64.NO_WRAP);
            return prefs().edit().putString(name, stored).commit();
        } catch (Exception e) {
            Log.w(TAG, "set failed for " + name + ": " + e.getClass().getSimpleName());
            return false;
        }
    }

    /** حذف القيمة المشفرة؛ غيابها نجاح. */
    public static synchronized boolean delete(String name) {
        if (!validName(name) || appContext == null) {
            return false;
        }
        return prefs().edit().remove(name).commit();
    }

    private static boolean validName(String name) {
        if (name == null || name.isEmpty() || name.length() > 64) {
            return false;
        }
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')
                    || c == '.' || c == '_' || c == '-';
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    private static SharedPreferences prefs() {
        return appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    private static SecretKey existingKey() throws Exception {
        KeyStore keyStore = KeyStore.getInstance("AndroidKeyStore");
        keyStore.load(null);
        KeyStore.Entry entry = keyStore.getEntry(KEY_ALIAS, null);
        if (entry instanceof KeyStore.SecretKeyEntry) {
            return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
        }
        throw new IllegalStateException("secure store key missing");
    }

    private static SecretKey keyOrCreate() throws Exception {
        try {
            return existingKey();
        } catch (Exception missing) {
            // أول حفظ فقط: توليد مفتاح AES-256 داخل Keystore.
            // randomizedEncryptionRequired افتراضياً true فيبقى
            // IV من النظام عشوائياً لكل تشفير.
            KeyGenerator generator = KeyGenerator.getInstance(
                    KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            generator.init(new KeyGenParameterSpec.Builder(
                    KEY_ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build());
            return generator.generateKey();
        }
    }
}
