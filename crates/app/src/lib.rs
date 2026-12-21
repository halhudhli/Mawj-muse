//! ربط الواجهة: شاشة المرحلة 0 الأولى بثيم بحر موج وشاشة البداية،
//! مع معلومات البناء وقارئ سبب الإغلاق (بطاقتا theme-sea وdiagnostics).
//!
//! إقلاع لا يبتلع الفشل: كل مرحلة تُكتب في `boot-stage.txt`
//! داخل filesDir (دخول، تهيئة، نافذة، كل bind، run)، وpanic
//! hook يكتب `panic.txt` مع المرحلة والموضع، و`catch_unwind`
//! حول كل bind وحول run، وأخطاء init/run تُسجَّل في ملف
//! المرحلة نفسه. حارس Java بعد 8 ثوانٍ يعرض Overlay عربياً إن
//! لم تصل المرحلة إلى run أو وُجد panic حديث، بدل شاشة سوداء
//! صامتة. لا أسرار في أي ملف تشخيص.

mod auth_ui;
mod data_ui;
mod images;
mod jni_player;
mod party_ui;
mod perf;
mod person_ui;
mod screens_ui;
mod taste_ui;
mod player_ui;
mod secrets;
mod services_ui;

slint::include_modules!();

use std::path::PathBuf;
use std::sync::Mutex;

/// مجلد ملفات تشخيص الإقلاع (filesDir على أندرويد).
static BOOT_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
/// آخر مرحلة إقلاع؛ يقرأها panic hook.
static BOOT_STAGE: Mutex<String> = Mutex::new(String::new());

fn set_boot_dir(dir: PathBuf) {
    *BOOT_DIR.lock().unwrap() = Some(dir);
}

/// تسجيل مرحلة إقلاع في الذاكرة وفي boot-stage.txt (سطر واحد؛
/// خطأ كتابة لا يعطّل البدء).
fn boot_stage(stage: &str) {
    *BOOT_STAGE.lock().unwrap() = stage.to_owned();
    let dir = BOOT_DIR.lock().unwrap().clone();
    if let Some(dir) = dir {
        let _ = std::fs::write(dir.join("boot-stage.txt"), format!("{stage}\n"));
    }
}

/// panic hook يكتب panic.txt (مرحلة + موضع + رسالة) ثم يستدعي
/// الـhook السابق. الرسالة من كودنا؛ لا تُكتب قيم أسرار هنا
/// لأن لا مسار أسرار يpanic بقيمته.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stage = BOOT_STAGE.lock().unwrap().clone();
        let location = info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_default();
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_owned()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            "panic بلا رسالة نصية".to_owned()
        };
        let dir = BOOT_DIR.lock().unwrap().clone();
        if let Some(dir) = dir {
            let _ = std::fs::write(
                dir.join("panic.txt"),
                format!("stage={stage}\nlocation={location}\nmessage={message}\n"),
            );
        }
        previous(info);
    }));
}

/// bind واحد داخل catch_unwind مع مرحلته؛ panic فيه يوقف
/// الإقلاع بخطأ واضح بدل ابتلاعه أو إسقاط العملية صامتاً.
fn bind_stage(
    name: &str,
    bind: impl FnOnce(),
) -> Result<(), slint::PlatformError> {
    boot_stage(&format!("bind:{name}"));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(bind)) {
        Ok(()) => Ok(()),
        Err(_) => {
            boot_stage(&format!("bind-panic:{name}"));
            Err(slint::PlatformError::Other(format!(
                "panic أثناء ربط {name}؛ التفاصيل في panic.txt"
            )))
        }
    }
}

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

/// خطوط موج نفسها من composeResources/font عند 28fa0ca،
/// مسجلة من الذاكرة (استيراد الخط في .slint لا يقبله مترجم
/// 1.19 هنا). فشل تسجيل خط لا يعطّل الإقلاع.
fn register_mawj_fonts() {
    use slint::fontique_012::fontique;
    let fonts: [&[u8]; 6] = [
        include_bytes!("../ui/fonts/luxo_thmanyahdisplay_regular.otf"),
        include_bytes!("../ui/fonts/luxo_thmanyahdisplay_bold.otf"),
        include_bytes!("../ui/fonts/luxo_thmanyah.otf"),
        include_bytes!("../ui/fonts/mawj_swash.otf"),
        include_bytes!("../ui/fonts/luxo_barlow_regular.ttf"),
        include_bytes!("../ui/fonts/luxo_barlow_bold.ttf"),
    ];
    let mut collection = slint::fontique_012::shared_collection();
    for data in fonts {
        let blob = fontique::Blob::new(std::sync::Arc::new(data.to_vec()));
        let _ = collection.register_fonts(blob, None);
    }
}

fn run(diag: core_store::Diagnostics, data_dir: PathBuf) -> Result<(), slint::PlatformError> {
    if BOOT_DIR.lock().unwrap().is_none() {
        set_boot_dir(data_dir.clone());
    }
    boot_stage("fonts");
    register_mawj_fonts();
    boot_stage("window");
    let ui = match MainWindow::new() {
        Ok(ui) => ui,
        Err(error) => {
            boot_stage(&format!("window-error: {error}"));
            return Err(error);
        }
    };
    secrets::init(data_dir.clone());
    perf::init(data_dir.clone());
    // أول إطار مرسوم فعلاً لا أول دورة حدث: به يُقاس زمن
    // الإقلاع الحقيقي على التابلت في perf.txt.
    // مقاس النافذة الفيزيائي وعامل القياس عند أول إطار:
    // به يُعرف المقاس المنطقي الذي تُرسم به الواجهة فعلاً
    // (محاكي 1280×800 بكثافة 240 كان يعطي منطقياً أصغر إن
    // تبع Slint الكثافة، فلا تقارن اللقطات بمرجع 1280×800).
    let window_weak = ui.as_weak();
    let _ = ui.window().set_rendering_notifier(move |state, _api| {
        if matches!(state, slint::RenderingState::AfterRendering) {
            crate::perf::first("أول إطار");
            static LOGGED: std::sync::Once = std::sync::Once::new();
            LOGGED.call_once(|| {
                if let Some(ui) = window_weak.upgrade() {
                    let size = ui.window().size();
                    let scale = ui.window().scale_factor();
                    crate::perf::note(&format!(
                        "مقاس النافذة: فيزيائي {}×{} عامل قياس {scale:.3} منطقي {:.0}×{:.0}",
                        size.width,
                        size.height,
                        size.width as f32 / scale,
                        size.height as f32 / scale,
                    ));
                }
            });
        }
    });
    #[cfg(target_os = "android")]
    {
        boot_stage("attach");
        let _ = jni_player::wait_for_attach();
    }
    bind_stage("player", || player_ui::bind(&ui))?;
    bind_stage("auth", || auth_ui::bind(&ui, data_dir.clone()))?;
    bind_stage("party", || party_ui::bind(&ui, data_dir.clone()))?;
    bind_stage("person", || person_ui::bind(&ui))?;
    bind_stage("screens", || screens_ui::bind(&ui))?;
    bind_stage("taste", || taste_ui::bind(&ui))?;
    bind_stage("data", || data_ui::bind(&ui, data_dir))?;
    ui.set_build_info(build_info_text(&diag).into());
    let summary = diag.exit_summary();
    ui.set_exit_summary(if summary.is_empty() {
        "لا يوجد تقرير إغلاق سابق".into()
    } else {
        summary.into()
    });
    boot_stage("run");
    match ui.run() {
        Ok(()) => {
            boot_stage("run-returned");
            Ok(())
        }
        Err(error) => {
            boot_stage(&format!("run-error: {error}"));
            Err(error)
        }
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    perf::mark_process_start();
    // طبقة Java كتبت diagnostics.txt قبل تحميل هذه المكتبة.
    let data_dir = app
        .internal_data_path()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    set_boot_dir(data_dir.clone());
    install_panic_hook();
    boot_stage("entry");
    let diag = app
        .internal_data_path()
        .map(|dir| dir.join("diagnostics.txt"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| core_store::Diagnostics::parse(&text))
        .unwrap_or_default();
    boot_stage("init");
    match slint::android::init(app) {
        Ok(()) => {
            boot_stage("init-ok");
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(diag, data_dir)
            })) {
                Ok(Ok(())) => {}
                // خطأ run سجّل مرحلته بنفسه (window/bind/run-error).
                Ok(Err(_)) => {}
                Err(_) => boot_stage("panic:run"),
            }
        }
        Err(error) => boot_stage(&format!("init-error: {error}")),
    }
}

#[cfg(not(target_os = "android"))]
pub fn main() -> Result<(), slint::PlatformError> {
    perf::mark_process_start();
    set_boot_dir(std::env::temp_dir());
    install_panic_hook();
    boot_stage("entry");
    run(core_store::Diagnostics::default(), std::env::temp_dir())
}
