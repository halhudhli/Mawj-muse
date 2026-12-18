//! تنفيذ `PlayerBridge` (Java) في Rust وطلبات Java العكسية.
//!
//! Java رقيقة: سطح وملفات وتمرير. هنا تملك الطبقة:
//! - مثيل `feat_player::Player` الوحيد ومرجع `Surface` العالمي
//!   الذي يُمرَّر مؤشره إلى mpv كـ`wid` ويبقى حياً حتى فصل
//!   السطح متزامناً، ثم يُحرَّر فقط بعد تأكيد الفصل.
//! - تمرير JavaVM/السياق إلى FFmpeg أثناء صلاحية `JNIEnv`.
//! - تحويل أحداث المشغّل إلى مصرف الواجهة (`set_event_sink`)
//!   واستدعاءات Java العكسية (حجم الفيديو، إظهار السطح).
//!
//! فخ FindClass: استدعاء Java بالاسم من خيط أصلي لا يجد
//! كلاسات التطبيق (لا classloader تطبيق للخيط). لذلك
//! `nativeAttach` — تُستدعى من MainActivity بعد super.onCreate
//! على خيط Java — تخزّن JavaVM ومراجع عالمية لكلاسات
//! PlayerBridge/ExoBridge/SecureStore، وكل استدعاء ثابت لاحق
//! يمر بالكلاس المخزّن (`with_stored_class`) لا بالاسم.
//!
//! التهيئة كسولة من جهة Java؛ طلب تحميل قبل اكتمالها يُعلَّق
//! هنا (`PENDING_LOAD`) ويُطلب بدؤها، ويُنفَّذ فور نجاح
//! `nativeInit` بدل خطأ «غير مهيأ» عند أول تشغيل.

use std::sync::{Arc, Mutex};

use feat_player::{
    fallback_engine, start_engine, Engine, EngineSetting, ImageEnhancements,
    Player, PlayerConfig, PlayerEvent, State,
};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jdouble, jint, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);
/// طلب تحميل وصل قبل اكتمال التهيئة الكسولة؛ يُنفَّذ في nativeInit.
static PENDING_LOAD: Mutex<Option<(String, f64)>> = Mutex::new(None);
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
/// secrets.rs)؛ تُضبط في nativeAttach عند الإقلاع وتبقى بعدها.
pub fn java_vm() -> Option<Arc<JavaVM>> {
    VM.lock().unwrap().clone()
}

pub fn files_dir() -> String {
    FILES_DIR.lock().unwrap().clone()
}

pub fn last_state() -> Option<State> {
    LAST_STATE.lock().unwrap().clone()
}

// --- كلاسات Java المخزّنة (بديل FindClass من خيوط أصلية) ---

/// كلاسات التطبيق التي يستدعيها Rust؛ مراجعها العالمية تُخزَّن
/// في nativeAttach/nativeInit على خيط Java.
#[derive(Clone, Copy)]
pub enum JavaClass {
    PlayerBridge,
    ExoBridge,
    SecureStore,
}

static CLASSES: Mutex<[Option<GlobalRef>; 3]> = Mutex::new([None, None, None]);

fn class_index(which: JavaClass) -> usize {
    match which {
        JavaClass::PlayerBridge => 0,
        JavaClass::ExoBridge => 1,
        JavaClass::SecureStore => 2,
    }
}

/// تخزين مراجع الكلاسات العالمية؛ يُستدعى فقط من دوال native
/// على خيط Java حيث FindClass يرى classloader التطبيق.
/// `bridge_class` هو كلاس PlayerBridge نفسه (وسيط الدالة
/// الثابتة) فلا يحتاج بحثاً أصلاً.
fn store_classes(env: &mut JNIEnv, bridge_class: &JClass) {
    let bridge = env.new_global_ref(&**bridge_class).ok();
    let exo = match env.find_class("com/luxo/stream/rust/ExoBridge") {
        Ok(class) => env.new_global_ref(&*class).ok(),
        Err(_) => None,
    };
    let secure = match env.find_class("com/luxo/stream/rust/SecureStore") {
        Ok(class) => env.new_global_ref(&*class).ok(),
        Err(_) => None,
    };
    let found = [bridge, exo, secure];
    let _ = env.exception_clear();
    let mut classes = CLASSES.lock().unwrap();
    for (slot, global) in classes.iter_mut().zip(found) {
        if global.is_some() {
            *slot = global;
        }
    }
}

/// تنفيذ إغلاق مع JNIEnv مرفق وكلاس مخزّن كمرجع محلي؛ يعيد
/// None إن لم يُخزَّن الكلاس بعد أو تعذّر الرفع. الاستثناءات
/// المعلّقة مسؤولية الإغلاق (exception_clear) كما الأنماط القائمة.
pub fn with_stored_class<R>(
    which: JavaClass,
    f: impl for<'local> FnOnce(&mut JNIEnv<'local>, JClass<'local>) -> R,
) -> Option<R> {
    let global = CLASSES.lock().unwrap()[class_index(which)].clone()?;
    let vm = java_vm()?;
    let mut env = vm.attach_current_thread_as_daemon().ok()?;
    let local = env.new_local_ref(&*global).ok()?;
    Some(f(&mut env, JClass::from(local)))
}

/// انتظار وصول nativeAttach (JavaVM + الكلاسات المخزّنة) حتى
/// ثانيتين؛ android_main يعمل على خيط موازٍ لـonCreate فقد
/// تسبق الـbinds تخزين الكلاسات فتقرأ الأسرار غائبة. يعيد
/// false عند المهلة وتكمل الواجهة بلا حفظ آمن بدل التعليق.
pub fn wait_for_attach() -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let attached = java_vm().is_some()
            && CLASSES.lock().unwrap()[class_index(JavaClass::SecureStore)].is_some();
        if attached {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// طلب بدء التهيئة الكسولة من Java؛ true إن بدأت أو جارية أو
/// اكتملت، وfalse إن لم تُحفظ معاملاتها أو غاب الكلاس المخزّن.
fn request_player_init() -> bool {
    with_stored_class(JavaClass::PlayerBridge, |env, class| {
        let result = env.call_static_method(class, "ensureInitialized", "()Z", &[]);
        let _ = env.exception_clear();
        result.ok().and_then(|value| value.z().ok()).unwrap_or(false)
    })
    .unwrap_or(false)
}

// --- واجهة Rust الداخلية لشاشة المشغّل في Slint ---

/// تحميل مصدر؛ قبل اكتمال التهيئة الكسولة يُعلَّق الطلب
/// ويُطلب بدء التهيئة ويُعاد true (يُنفَّذ في nativeInit،
/// وفشل التهيئة يبلّغ خطأه عبر dispatch هناك). false فقط إن
/// تعذّر حتى طلب التهيئة.
pub fn load(url: &str, start_seconds: f64) -> bool {
    if let Some(player) = PLAYER.lock().unwrap().as_ref() {
        player.load(url, start_seconds);
        return true;
    }
    *PENDING_LOAD.lock().unwrap() = Some((url.to_owned(), start_seconds));
    if request_player_init() {
        true
    } else {
        *PENDING_LOAD.lock().unwrap() = None;
        false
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
    let _ = with_stored_class(JavaClass::ExoBridge, |env, class| {
        let _ = env.call_static_method(
            class,
            name,
            "(Z)V",
            &[JValue::Bool(value as jboolean)],
        );
        let _ = env.exception_clear();
    });
}

fn call_exo_double(name: &str, value: f64) {
    let _ = with_stored_class(JavaClass::ExoBridge, |env, class| {
        let _ = env.call_static_method(
            class,
            name,
            "(D)V",
            &[JValue::Double(value)],
        );
        let _ = env.exception_clear();
    });
}

pub fn stop() {
    *PENDING_LOAD.lock().unwrap() = None;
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
    let _ = with_stored_class(JavaClass::ExoBridge, |env, class| {
        if let Ok(jurl) = env.new_string(url_or_path) {
            let _ = env.call_static_method(
                class,
                "play",
                "(Ljava/lang/String;D)V",
                &[
                    JValue::Object(&JObject::from(jurl)),
                    JValue::Double(start_seconds),
                ],
            );
            let _ = env.exception_clear();
        }
    });
}

pub fn stop_exo() {
    let _ = with_stored_class(JavaClass::ExoBridge, |env, class| {
        let _ = env.call_static_method(class, "stop", "()V", &[]);
        let _ = env.exception_clear();
    });
}

pub fn enter_pip() {
    call_bridge_void("enterPip");
}

/// فتح منتقي ملف فيديو (SAF) من Java.
pub fn open_file_picker() {
    call_bridge_void("openFilePicker");
}

/// طلب إظهار/إخفاء سطح الفيديو من Java (مع keepScreenOn).
/// الإظهار يبدأ أيضاً التهيئة الكسولة في Java.
pub fn set_video_visible(visible: bool) {
    let _ = with_stored_class(JavaClass::PlayerBridge, |env, class| {
        let _ = env.call_static_method(
            class,
            "setVideoVisible",
            "(Z)V",
            &[JValue::Bool(visible as jboolean)],
        );
        let _ = env.exception_clear();
    });
}

fn call_bridge_void(name: &str) {
    let _ = with_stored_class(JavaClass::PlayerBridge, |env, class| {
        let _ = env.call_static_method(class, name, "()V", &[]);
        let _ = env.exception_clear();
    });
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
                let _ = with_stored_class(JavaClass::PlayerBridge, |env, class| {
                    let _ = env.call_static_method(
                        class,
                        "onVideoSize",
                        "(III)V",
                        &[
                            JValue::Int(size.0 as jint),
                            JValue::Int(size.1 as jint),
                            JValue::Int(size.2 as jint),
                        ],
                    );
                    let _ = env.exception_clear();
                });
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

/// تُستدعى من MainActivity بعد super.onCreate مباشرة: تخزّن
/// JavaVM ومراجع كلاسات التطبيق العالمية ومجلد الملفات، قبل
/// أي bind أو استدعاء عكسي من خيط أصلي. لا تهيئة مشغّل هنا.
#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeAttach(
    mut env: JNIEnv,
    class: JClass,
    files_dir: JString,
) {
    let files = jstring_to_string(&mut env, &files_dir);
    if !files.is_empty() {
        *FILES_DIR.lock().unwrap() = files;
    }
    match env.get_java_vm() {
        Ok(vm) => *VM.lock().unwrap() = Some(Arc::new(vm)),
        Err(e) => dispatch(PlayerEvent::Error(format!("get_java_vm: {e}"))),
    }
    store_classes(&mut env, &class);
}

#[no_mangle]
pub extern "system" fn Java_com_luxo_stream_rust_PlayerBridge_nativeInit(
    mut env: JNIEnv,
    class: JClass,
    app_context: JObject,
    files_dir: JString,
    cache_dir: JString,
    ca_file: JString,
) -> jboolean {
    let files = jstring_to_string(&mut env, &files_dir);
    let cache = jstring_to_string(&mut env, &cache_dir);
    let ca = jstring_to_string(&mut env, &ca_file);
    *FILES_DIR.lock().unwrap() = files.clone();
    // احتياط إن فات nativeAttach: هذا خيط Java أيضاً فيرى
    // FindClass كلاسات التطبيق.
    store_classes(&mut env, &class);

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
            // طلب تحميل معلّق من قبل التهيئة الكسولة يُنفَّذ الآن
            // (بعد نسخ العيّنة وحزمة CA في خيط Java الخلفي).
            if let Some((url, start)) = PENDING_LOAD.lock().unwrap().take() {
                if let Some(player) = PLAYER.lock().unwrap().as_ref() {
                    player.load(&url, start);
                }
            }
            JNI_TRUE
        }
        Err(e) => {
            *PENDING_LOAD.lock().unwrap() = None;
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
    *PENDING_LOAD.lock().unwrap() = None;
    let player = PLAYER.lock().unwrap().take();
    if let Some(player) = player {
        player.destroy();
    }
    *SURFACE.lock().unwrap() = None;
}
