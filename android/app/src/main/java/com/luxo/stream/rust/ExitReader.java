package com.luxo.stream.rust;

import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.Context;
import android.content.pm.PackageInfo;
import android.os.Build;

import java.io.File;
import java.io.FileWriter;
import java.util.List;

/**
 * قارئ سبب الإغلاق (بطاقة diagnostics): يقرأ آخر سجل خروج من النظام
 * ويكتبه خاماً بصيغة key=value؛ تحويله إلى نص موج العربي في Rust
 * (core-store) حتى تبقى النصوص في مكان واحد. لا أسرار ولا روابط هنا.
 */
final class ExitReader {
    private ExitReader() {
    }

    static void writeDiagnostics(Context context) {
        StringBuilder out = new StringBuilder();
        try {
            PackageInfo info = context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0);
            out.append("version_name=").append(info.versionName).append('\n');
            out.append("version_code=").append(Build.VERSION.SDK_INT >= 28
                    ? info.getLongVersionCode() : info.versionCode).append('\n');
        } catch (Exception ignored) {
            // معلومات البناء تظهر من Rust احتياطياً.
        }
        out.append("sdk_int=").append(Build.VERSION.SDK_INT).append('\n');
        out.append("abi=").append(Build.SUPPORTED_ABIS.length > 0
                ? Build.SUPPORTED_ABIS[0] : "").append('\n');
        out.append("device=").append(Build.MANUFACTURER).append(' ')
                .append(Build.MODEL).append('\n');

        if (Build.VERSION.SDK_INT >= 30) {
            try {
                ActivityManager am = context.getSystemService(ActivityManager.class);
                List<ApplicationExitInfo> exits = am.getHistoricalProcessExitReasons(
                        context.getPackageName(), 0, 8);
                for (ApplicationExitInfo exit : exits) {
                    int reason = exit.getReason();
                    if (isReportable(reason)) {
                        out.append("exit_reason=").append(reason).append('\n');
                        String description = exit.getDescription();
                        out.append("exit_description=")
                                .append(description == null ? "" : description.replace('\n', ' '))
                                .append('\n');
                        long rssKb = exit.getRss();
                        if (rssKb > 0) {
                            out.append("exit_memory_mb=").append(rssKb / 1024).append('\n');
                        }
                        break;
                    }
                }
            } catch (Exception ignored) {
                // غياب التقرير لا يمنع الفتح أبداً.
            }
        }

        try {
            File file = new File(context.getFilesDir(), "diagnostics.txt");
            try (FileWriter writer = new FileWriter(file)) {
                writer.write(out.toString());
            }
        } catch (Exception ignored) {
            // التشخيص لا يعطّل بدء التشغيل.
        }
    }

    // نفس أسباب موج المستحقة لتقرير: إشارة، نفاد ذاكرة، انهيار،
    // انهيار أصلي، ANR، فشل بدء، استهلاك زائد.
    private static boolean isReportable(int reason) {
        return reason == ApplicationExitInfo.REASON_SIGNALED
                || reason == ApplicationExitInfo.REASON_LOW_MEMORY
                || reason == ApplicationExitInfo.REASON_CRASH
                || reason == ApplicationExitInfo.REASON_CRASH_NATIVE
                || reason == ApplicationExitInfo.REASON_ANR
                || reason == ApplicationExitInfo.REASON_INITIALIZATION_FAILURE
                || reason == ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE;
    }
}
