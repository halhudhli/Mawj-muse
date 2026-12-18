//! ربط الواجهة: شاشة المرحلة 0 الأولى بثيم بحر موج وشاشة البداية،
//! مع معلومات البناء وقارئ سبب الإغلاق (بطاقتا theme-sea وdiagnostics).

mod jni_player;
mod player_ui;

slint::include_modules!();

fn build_info_text(diag: &core_store::Diagnostics) -> String {
    let version = if diag.version_name.is_empty() {
        env!("CARGO_PKG_VERSION").to_owned()
    } else {
        diag.version_name.clone()
    };
    let code = if diag.version_code.is_empty() {
        "-".to_owned()
    } else {
        diag.version_code.clone()
    };
    let abi = if diag.abi.is_empty() { "arm64-v8a" } else { &diag.abi };
    let sdk = if diag.sdk_int.is_empty() { "-" } else { &diag.sdk_int };
    format!(
        "الإصدار {version} ({code})\nالمعرّف {}\nالمعمارية {abi} · أندرويد SDK {sdk}",
        core_model::APPLICATION_ID
    )
}

fn run(diag: core_store::Diagnostics) -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    player_ui::bind(&ui);
    ui.set_build_info(build_info_text(&diag).into());
    let summary = diag.exit_summary();
    ui.set_exit_summary(if summary.is_empty() {
        "لا يوجد تقرير إغلاق سابق".into()
    } else {
        summary.into()
    });
    ui.run()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    // طبقة Java كتبت diagnostics.txt قبل تحميل هذه المكتبة.
    let diag = app
        .internal_data_path()
        .map(|dir| dir.join("diagnostics.txt"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| core_store::Diagnostics::parse(&text))
        .unwrap_or_default();
    if slint::android::init(app).is_ok() {
        let _ = run(diag);
    }
}

#[cfg(not(target_os = "android"))]
pub fn main() -> Result<(), slint::PlatformError> {
    run(core_store::Diagnostics::default())
}
