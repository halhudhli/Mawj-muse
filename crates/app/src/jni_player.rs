//! تنفيذ `PlayerBridge` (Java) في Rust وطلبات Java العكسية.
//!
//! Java رقيقة: سطح وملفات وتمرير. هنا تملك الطبقة:
//! - مثيل `feat_player::Player` الوحيد ومرجع `Surface` العالمي
//!   الذي يُمرَّر مؤشره إلى mpv كـ`wid` ويبقى حياً حتى فصل
//!   السطح متزامناً، ثم يُحرَّر فقط بعد تأكيد الفصل.
//! - تمرير JavaVM/السياق إلى FFmpeg أثناء صلاحية `JNIEnv`.
//! - تحويل أحداث المشغّل إلى مصرف الواجهة (`set_event_sink`)
//!   واستدعاءات Java العكسية (حجم الفيديو، إظهار السطح).

use std::sync::{Arc, Mutex};

use feat_player::{
    fallback_engine, start_engine, Engine, EngineSetting, ImageEnhancements,
    Player, PlayerConfig, PlayerEvent, State,
};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jdouble, jint, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);
static SURFACE: Mutex<Option<GlobalRef>> = Mutex::new(None);
static VM: Mutex<Option<Arc<JavaVM>>> = Mutex::new(None);
static FILES_DIR: Mutex<String> = Mutex::new(String::new());
static LAST_STATE: Mutex<Option<State>> = Mutex::new(None);
static LAST_VIDEO_SIZE: Mutex<(i32, i32, i32)> = Mutex::new((0, 0, 0));
type EventSink = Arc<dyn Fn(PlayerEvent) + Send + Sync>;
static SINK: Mutex<Option<EventSink>> = Mutex::new(None);

/// مصرف أحداث الواجهة؛ يسجّله `player_ui::bind` مرة عند الإقلاع.
pub fn set_event_sink(sink: EventSink) {
    *SINK.lock().unwrap() = Some(sink);
}

/// JavaVM لاستدعاءات Java الرقيقة الأخرى (SecureStore في
/// secrets.rs)؛ تُضبط في nativeInit وتبقى بعدها.
pub fn java_vm() -> Option<Arc<JavaVM>> {
    VM.lock().unwrap().clone()
}

pub fn files_dir() -> String {
    FILES_DIR.lock().unwrap().clone()
}

pub fn last_state() -> Option<State> {
    LAST_STATE.lock().unwrap().clone()
}

// --- واجهة Rust الداخلية لشاشة المشغّل في Slint ---

pub fn load(url: &str, start_seconds: f64) -> bool {
    match PLAYER.lock().unwrap().as_ref() {
        Some(player) => {
            player.load(url, start_seconds);
            true
        }
        None => false,
    }
}

pub fn toggle_pause() {
    let paused = last_state().map(|s| s.paused).unwrap_or(false);
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.set_paused(!paused);
    }
}

pub fn seek_by(delta_seconds: f64) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.seek_by(delta_seconds);
    }
}

/// إيقاف/تشغيل صريح لمزامنة المشاهدة الجماعية: mpv وExoPlayer
/// معاً (العامل وحده يستجيب؛ الآخر بلا مصدر).
pub fn set_paused(paused: bool) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.set_paused(paused);
    }
    call_exo_bool("setPaused", paused);
}

/// قفز مطلق لمزامنة المشاهدة الجماعية: mpv مباشرة، وExoPlayer
/// بدلتا من آخر موضع معروف (لا واجهة قفز مطلق في ExoBridge).
pub fn seek_to(seconds: f64) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.seek_absolute(seconds.max(0.0));
    }
    if let Some(state) = last_state() {
        if state.loaded {
            call_exo_double("seekBy", seconds - state.position);
        }
    }
}

fn call_exo_bool(name: &str, value: bool) {
    let vm = VM.lock().unwrap().clone();
    let Some(vm) = vm else { return };
    if let Ok(mut env) = vm.attach_current_thread_as_daemon() {
        let _ = env.call_static_method(
            "com/luxo/stream/rust/ExoBridge",
            name,
            "(Z)V",
            &[JValue::Bool(value as jboolean)],
        );
        let _ = env.exception_clear();
    }
}

fn call_exo_double(name: &str, value: f64) {
    let vm = VM.lock().unwrap().clone();
    let Some(vm) = vm else { return };
    if let Ok(mut env) = vm.attach_current_thread_as_daemon() {
        let _ = env.call_static_method(
            "com/luxo/stream/rust/ExoBridge",
            name,
            "(D)V",
            &[JValue::Double(value)],
        );
        let _ = env.exception_clear();
    }
}

pub fn stop() {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.stop();
    }
}

pub fn cycle_subtitle() {
    if let Some(p) = PLAYER.lock().unwrap().as_ref() {
        p.command(&["cycle", "sub"]);
    }
}

pub fn cycle_audio() {
    if let Some(p) = PLAYER.lock().unwrap().as_ref() {
        p.command(&["cycle", "aid"]);
    }
}

pub fn next_chapter() {
    if let Some(p) = PLAYER.lock().unwrap().as_ref() {
        p.command(&["add", "chapter", "1"]);
    }
}

pub fn set_speed(speed: f64) {
    if let Some(p) = PLAYER.lock().unwrap().as_ref() {
        p.set_property_double("speed", speed.clamp(0.25, 3.0));
    }
}

/// آخر مصدر واختيار محرّك، لتحويل Auto عند فشل ExoPlayer.
static CURRENT: Mutex<Option<(String, f64, EngineSetting, Engine)>> =
    Mutex::new(None);

/// تشغيل مصدر بقاعدة موج: Auto يبدأ ExoPlayer (أو mpv إن فُعّلت
/// تحسينات تتطلبه)، والاختيار الصريح كما هو. يعيد المحرّك البادئ.
pub fn play_source(
    url_or_path: &str,
    start_seconds: f64,
    setting: EngineSetting,
    enh: ImageEnhancements,
) -> Engine {
    let engine = start_engine(setting, enh);
    *CURRENT.lock().unwrap() =
        Some((url_or_path.to_string(), start_seconds, setting, engine));
    match engine {
        Engine::ExoPlayer => play_exo(url_or_path, start_seconds),
        Engine::LibMpv => {
            if !load(url_or_path, start_seconds) {
                dispatch(PlayerEvent::Error(
                    "المشغّل غير مهيأ بعد (libmpv unavailable)".into(),
                ));
            }
        }
    }
    engine
}

/// فشل ExoPlayer من Java: في Auto فقط يتحوّل إلى mpv لنفس
/// المصدر والموضع؛ غير ذلك يظهر الخطأ ولا تحويل.
fn on_exo_error(message: String) {
    let current = CURRENT.lock().unwrap().clone();
    if let Some((url, start, setting, engine)) = current {
        if let Some(next) = fallback_engine(setting, engine) {
            dispatch(PlayerEvent::Log(format!(
                "ExoPlayer failed ({message}); Auto fallback to libmpv"
            )));
            *CURRENT.lock().unwrap() = Some((url.clone(), start, setting, next));
            if !load(&url, start) {
                dispatch(PlayerEvent::Error(
                    "المشغّل غير مهيأ بعد (libmpv unavailable)".into(),
                ));
            }
            return;
        }
    }
    dispatch(PlayerEvent::Error(format!("تعذّر التشغيل: {message}")));
}

/// تشغيل عبر ExoPlayer/Media3 (Java رقيقة على السطح نفسه).
pub fn play_exo(url_or_path: &str, start_seconds: f64) {
    let vm = VM.lock().unwrap().clone();
    let Some(vm) = vm else { return };
    if let Ok(mut env) = vm.attach_current_thread_as_daemon() {
        if let Ok(jurl) = env.new_string(url_or_path) {
            let _ = env.call_static_method(
                "com/luxo/stream/rust/ExoBridge",
                "play",
                "(Ljava/lang/String;D)V",
                &[
                    JValue::Object(&JObject::from(jurl)),
                    JValue::Double(start_seconds),
                ],
            );
            let _ = env.exception_clear();
        }
    }
}

pub fn stop_exo() {
    let vm = VM.lock().unwrap().clone();
    let Some(vm) = vm else { return };
    if let Ok(mut env) = vm.attach_current_thread_as_daemon() {
        let _ = env.call_static_method(
            "com/luxo/stream/rust/ExoBridge",
            "stop",
            "()V",
            &[],
        );
        let _ = env.exception_clear();
    }
}

pub fn enter_pip() {
    call_bridge_static("enterPip", "()V", &[]);
}

/// فتح منتقي ملف فيديو (SAF) من Java.
pub fn open_file_picker() {
    call_bridge_static("openFilePicker", "()V", &[]);
}

/// طلب إظهار/إخفاء سطح الفيديو من Java (مع keepScreenOn).
pub fn set_video_visible(visible: bool) {
    call_bridge_static(
        "setVideoVisible",
        "(Z)V",
        &[JValue::Bool(visible as jboolean)],
    );
}

fn call_bridge_static(name: &str, sig: &str, args: &[JValue]) {
    let vm = VM.lock().unwrap().clone();
    let Some(vm) = vm else { return };
    match vm.attach_current_thread_as_daemon() {
        Ok(mut env) => {
            let _ = env.call_static_method(
                "com/luxo/stream/rust/PlayerBridge",
                name,
                sig,
                args,
            );
            let _ = env.exception_clear();
        }
        Err(_) => {}
    }
}

/// توزيع أحداث المحرّك: حفظ آخر حالة، إبلاغ Java بحجم الفيديو
/// عند تغيّره، فعل التسريب، ثم مصرف الواجهة.
fn dispatch(event: PlayerEvent) {
    match &event {
        PlayerEvent::State(state) => {
            *LAST_STATE.lock().unwrap() = Some(state.clone());
            let size = (state.video_width, state.video_height, state.video_rotate);
            let mut last = LAST_VIDEO_SIZE.lock().unwrap();
            if size != *last && size.0 > 0 && size.1 > 0 {
                *last = size;
                drop(last);
                call_bridge_static(
                    "onVideoSize",
                    "(III)V",
                    &[
                        JValue::Int(size.0 as jint),
                        JValue::Int(size.1 as jint),
                        JValue::Int(size.2 as jint),
                    ],
                );
            }
        }
        PlayerEvent::LeakDetected { .. } => {
            // فعل التسريب المقترح في الخطة (قسم 8) بانتظار حسم
            // المالكة: إيقاف مؤقت وتنبيه واضح وإعادة محاولة من
            // الموضع نفسه بالمسار الآمن. لا تغيير hwdec ولا
            // تحويل برمجي صامت على مسار لا يرسم البرمجي.
            if let Some(player) = PLAYER.lock().unwrap().as_ref() {
                player.set_paused(true);
            }
        }
        _ => {}
    }
    let sink = SINK.lock().unwrap().clone();
    if let Some(sink) = sink {
        sink(event);
    }
}

fn jstring_to_string(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s)
        .map(|v| -> String { v.into() })
        .unwrap_or_default()
}

// --- دوال PlayerBridge الأصلية ---

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    app_context: JObject,
    files_dir: JString,
    cache_dir: JString,
    ca_file: JString,
) -> jboolean {
    let files = jstring_to_string(&mut env, &files_dir);
    let cache = jstring_to_string(&mut env, &cache_dir);
    let ca = jstring_to_string(&mut env, &ca_file);
    *FILES_DIR.lock().unwrap() = files.clone();

    // تهيئة FFmpeg بـJavaVM والسياق أثناء صلاحية env؛ FFmpeg
    // يأخذ مرجعه العالمي داخلياً. فشلها يُسجَّل ولا يُخفي: قد
    // يعني صوتاً بلا صورة، فيجب أن يظهر في التشخيص.
    match env.get_java_vm() {
        Ok(vm) => {
            let vm_ptr = vm.get_java_vm_pointer() as usize;
            let env_ptr = env.get_raw() as usize;
            let ctx_ptr = app_context.as_raw() as usize;
            *VM.lock().unwrap() = Some(Arc::new(vm));
            if let Err(e) = feat_player::init_ffmpeg_jni(vm_ptr, env_ptr, ctx_ptr) {
                dispatch(PlayerEvent::Error(format!("FFmpeg JNI init: {e}")));
            }
        }
        Err(e) => dispatch(PlayerEvent::Error(format!("get_java_vm: {e}"))),
    }

    let cfg = PlayerConfig {
        files_dir: files,
        cache_dir: cache,
        ca_file: if ca.is_empty() { None } else { Some(ca) },
        ..PlayerConfig::default()
    };
    match Player::new(cfg, Arc::new(dispatch)) {
        Ok(player) => {
            // سطح وُلد قبل التهيئة: Java يعيد تمريره أيضاً،
            // لكن الربط هنا يجعل الترتيب غير مهم.
            if let Some(surface) = SURFACE.lock().unwrap().as_ref() {
                player.set_surface(surface.as_obj().as_raw() as i64);
            }
            let old = PLAYER.lock().unwrap().replace(player);
            if let Some(old) = old {
                old.destroy();
            }
            JNI_TRUE
        }
        Err(e) => {
            dispatch(PlayerEvent::Error(e));
            JNI_FALSE
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeSurfaceCreated(
    mut env: JNIEnv,
    _class: JClass,
    surface: JObject,
) {
    let Ok(global) = env.new_global_ref(&surface) else {
        dispatch(PlayerEvent::Error(
            "surface: cannot create global reference".into(),
        ));
        return;
    };
    // wid = (intptr_t)Surface حيث Surface هو المرجع العالمي.
    let wid = global.as_obj().as_raw() as i64;
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.set_surface(wid);
    }
    // استبدال المرجع القديم بعد ربط الجديد؛ القديم كان مفصولاً
    // أصلاً عبر nativeSurfaceDestroyed في المسار الطبيعي.
    *SURFACE.lock().unwrap() = Some(global);
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeSurfaceDestroyed(
    _env: JNIEnv,
    _class: JClass,
) {
    // فصل متزامن أولاً (vid=no ثم wid=0 قبل موت السطح)، وبعد
    // تأكيده فقط تحرير المرجع العالمي.
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.clear_surface_sync();
    }
    *SURFACE.lock().unwrap() = None;
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeSurfaceSize(
    _env: JNIEnv,
    _class: JClass,
    _width: jint,
    _height: jint,
) {
    // mediacodec_embed يمدّ الإطارات على كامل السطح؛ هندسة
    // المستطيل في Java (VideoSurface) ولا حاجة لحجم هنا الآن.
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeLoad(
    mut env: JNIEnv,
    _class: JClass,
    url_or_path: JString,
    start_seconds: jdouble,
) -> jboolean {
    let url = jstring_to_string(&mut env, &url_or_path);
    if load(&url, start_seconds) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeSetPaused(
    _env: JNIEnv,
    _class: JClass,
    paused: jboolean,
) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.set_paused(paused != JNI_FALSE);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeSeek(
    _env: JNIEnv,
    _class: JClass,
    seconds: jdouble,
) {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.seek_absolute(seconds);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeStop(
    _env: JNIEnv,
    _class: JClass,
) {
    stop();
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_ExoBridge_nativeOnExoError(
    mut env: JNIEnv,
    _class: JClass,
    message: JString,
) {
    let message = jstring_to_string(&mut env, &message);
    on_exo_error(message);
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeDestroy(
    _env: JNIEnv,
    _class: JClass,
) {
    let player = PLAYER.lock().unwrap().take();
    if let Some(player) = player {
        player.destroy();
    }
    *SURFACE.lock().unwrap() = None;
}
