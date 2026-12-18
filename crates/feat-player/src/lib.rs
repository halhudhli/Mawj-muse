//! مشغّل libmpv بالمسار الآمن المفروض على التابلت (بطاقة
//! `parity/mpv-safe-player.md` وخطة `mpv-plan.md`):
//!
//! - `vo=mediacodec_embed` + `hwdec=mediacodec` حرفياً، بلا أي مسار
//!   بديل وبلا تغيير `hwdec` أثناء العرض.
//! - `wid` هو مؤشر `Surface` (GlobalRef من Java) لسطح فيديو مستقل،
//!   وواجهة Slint شفافة فوقه ترسم الترجمة والتحكّم.
//! - الربط بـlibmpv عبر dlopen/dlsym وقت التشغيل: غياب المكتبة أو
//!   فشل التهيئة يعود خطأً نظيفاً («libmpv unavailable») لا انهياراً
//!   عند إقلاع التطبيق، وشاشات غير المشغّل لا تدفع كلفة التحميل.
//! - خيط أحداث واحد مخصص يستدعي `mpv_wait_event` وينفّذ كل أوامر
//!   mpv؛ لا استدعاءات mpv من خيط الواجهة.
//! - مراقب `sync_file` كل 10 ثوانٍ على الخيط نفسه (عدّ رخيص من
//!   `/proc/self/fd`) مع عتبات البطاقة: العدد ≥1500 والنمو ≥200.

mod engine;
mod ffi;
mod options;
mod select;
mod watchdog;

pub use engine::{Player, PlayerEvent, State};
pub use select::{
    fallback_engine, start_engine, Engine, EngineSetting, ImageEnhancements,
};
pub use ffi::init_ffmpeg_jni;
pub use options::PlayerConfig;
pub use watchdog::SyncSample;
