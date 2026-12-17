package com.luxo.stream.rust;

import android.app.NativeActivity;
import android.os.Bundle;

/**
 * طبقة Java رقيقة: تقرأ سبب الإغلاق ومعلومات البناء وتكتبها في
 * diagnostics.txt قبل أن تحمّل NativeActivity مكتبة Rust،
 * ثم تسلّم كل شيء لواجهة Slint. لا منطق تطبيق هنا.
 */
public class MainActivity extends NativeActivity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        ExitReader.writeDiagnostics(this);
        super.onCreate(savedInstanceState);
    }
}
