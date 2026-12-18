fn main() {
    slint_build::compile("ui/main.slint").expect("Slint UI must compile");
    // مكتبة Rust تحمل رمز C++ غير معرّف
    // (std::__ndk1::__hash_memory من كود Slint الأصلي)؛ دون ربط
    // libc++_shared صراحة لا يدخل DT_NEEDED فيفشل dlopen عند
    // الإقلاع بـUnsatisfiedLinkError رغم وجود المكتبة في APK.
    // أثبتته بوابة المحاكي في CI (تشغيل 127).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-lib=c++_shared");
    }
}
