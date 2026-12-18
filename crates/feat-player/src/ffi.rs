//! FFI يدوي صغير إلى واجهة libmpv العامة (`mpv/client.h`) عبر
//! dlopen/dlsym من libc. لا تبعيات خارجية، ولا ربط وقت البناء:
//! المكتبة تأتي من AAR مثبّت البصمة (`ci/fetch-mpv.sh`) وتُحمَّل
//! أول مرة يُطلب فيها المشغّل فقط.
//!
//! لا نستدعي `dlclose` أبداً: libmpv يملك خيوطاً داخلية، وتفريغ
//! المكتبة أثناء حياة العملية مصدر انهيارات. التسريب مقصود ومحدود
//! بمقبض واحد لكل مكتبة.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_longlong, c_ulonglong, c_void, CStr, CString};
use std::ptr;

#[cfg(target_os = "android")]
#[link(name = "dl")]
extern "C" {}

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *mut c_char;
}

const RTLD_NOW: c_int = 2;
const RTLD_GLOBAL: c_int = 0x100;

pub struct MpvHandle {
    _private: [u8; 0],
}
pub type MpvHandlePtr = *mut MpvHandle;

/// `mpv_event` من client.h. المؤشر صالح حتى استدعاء
/// `mpv_wait_event` التالي على المقبض نفسه؛ ننسخ ما نحتاجه فوراً.
#[repr(C)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: c_ulonglong,
    pub data: *mut c_void,
}

/// `mpv_event_property` من client.h.
#[repr(C)]
pub struct MpvEventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

/// `mpv_event_end_file` من client.h.
#[repr(C)]
pub struct MpvEventEndFile {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: c_longlong,
    pub playlist_insert_id: c_longlong,
    pub playlist_insert_num_entries: c_int,
}

/// `mpv_event_log_message` من client.h.
#[repr(C)]
pub struct MpvEventLogMessage {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

/// صيغ `mpv_format` المستعملة فقط.
pub mod format {
    pub const NONE: i32 = 0;
    pub const STRING: i32 = 1;
    pub const FLAG: i32 = 3;
    pub const INT64: i32 = 4;
    pub const DOUBLE: i32 = 5;
}

/// معرّفات `mpv_event_id` المستعملة فقط.
pub mod event_id {
    pub const NONE: i32 = 0;
    pub const SHUTDOWN: i32 = 1;
    pub const LOG_MESSAGE: i32 = 2;
    pub const START_FILE: i32 = 6;
    pub const END_FILE: i32 = 7;
    pub const FILE_LOADED: i32 = 8;
    pub const SEEK: i32 = 19;
    pub const PLAYBACK_RESTART: i32 = 20;
    pub const PROPERTY_CHANGE: i32 = 21;
}

/// أسباب `mpv_end_file_reason`.
pub mod end_reason {
    pub const EOF: i32 = 0;
    pub const STOP: i32 = 2;
    pub const QUIT: i32 = 3;
    pub const ERROR: i32 = 4;
    pub const REDIRECT: i32 = 5;
}

type FnCreate = unsafe extern "C" fn() -> MpvHandlePtr;
type FnInitialize = unsafe extern "C" fn(MpvHandlePtr) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(MpvHandlePtr);
type FnSetOptionString =
    unsafe extern "C" fn(MpvHandlePtr, *const c_char, *const c_char) -> c_int;
type FnSetProperty = unsafe extern "C" fn(MpvHandlePtr, *const c_char, c_int, *mut c_void) -> c_int;
type FnGetProperty = unsafe extern "C" fn(MpvHandlePtr, *const c_char, c_int, *mut c_void) -> c_int;
type FnGetPropertyString = unsafe extern "C" fn(MpvHandlePtr, *const c_char) -> *mut c_char;
type FnCommand = unsafe extern "C" fn(MpvHandlePtr, *const *const c_char) -> c_int;
type FnObserveProperty =
    unsafe extern "C" fn(MpvHandlePtr, c_ulonglong, *const c_char, c_int) -> c_int;
type FnRequestLogMessages = unsafe extern "C" fn(MpvHandlePtr, *const c_char) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(MpvHandlePtr, f64) -> *mut MpvEvent;
type FnWakeup = unsafe extern "C" fn(MpvHandlePtr);
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type FnClientApiVersion = unsafe extern "C" fn() -> c_ulonglong;
type FnFree = unsafe extern "C" fn(*mut c_void);

fn dlerror_string() -> String {
    unsafe {
        let p = dlerror();
        if p.is_null() {
            "unknown dlopen error".to_owned()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn cs(s: &str) -> CString {
    // أسماء الخيارات والخصائص ثابتة في الكود؛ الروابط من الخارج قد
    // تحوي NUL نظرياً، فنسقطها بدل الانهيار.
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "")).unwrap_or_default())
}

unsafe fn sym<T>(lib: *mut c_void, name: &str) -> Result<T, String> {
    let cname = cs(name);
    let p = dlsym(lib, cname.as_ptr());
    if p.is_null() {
        return Err(format!("libmpv: missing symbol {name}: {}", dlerror_string()));
    }
    // مؤشرات الدوال بحجم المؤشر؛ نسخ البتات هو الطريقة القياسية.
    Ok(std::mem::transmute_copy::<*mut c_void, T>(&p))
}

/// جدول دوال libmpv المحمّلة. آمن للإرسال بين الخيوط: كل الحقول
/// مؤشرات دوال ومقبض dlopen لا يُغلق أبداً.
pub struct LibMpv {
    _lib: *mut c_void,
    create: FnCreate,
    initialize: FnInitialize,
    terminate_destroy: FnTerminateDestroy,
    set_option_string: FnSetOptionString,
    set_property_string: FnSetOptionString,
    set_property: FnSetProperty,
    get_property: FnGetProperty,
    get_property_string: FnGetPropertyString,
    command: FnCommand,
    observe_property: FnObserveProperty,
    request_log_messages: FnRequestLogMessages,
    wait_event: FnWaitEvent,
    wakeup: FnWakeup,
    error_string: FnErrorString,
    client_api_version: FnClientApiVersion,
    free: FnFree,
}

// SAFETY: انظر تعليق البنية؛ لا حالة قابلة للتعديل هنا.
unsafe impl Send for LibMpv {}
unsafe impl Sync for LibMpv {}

impl LibMpv {
    pub fn load() -> Result<Self, String> {
        unsafe {
            let name = cs("libmpv.so");
            let lib = dlopen(name.as_ptr(), RTLD_NOW | RTLD_GLOBAL);
            if lib.is_null() {
                return Err(format!("libmpv unavailable: {}", dlerror_string()));
            }
            Ok(Self {
                _lib: lib,
                create: sym(lib, "mpv_create")?,
                initialize: sym(lib, "mpv_initialize")?,
                terminate_destroy: sym(lib, "mpv_terminate_destroy")?,
                set_option_string: sym(lib, "mpv_set_option_string")?,
                set_property_string: sym(lib, "mpv_set_property_string")?,
                set_property: sym(lib, "mpv_set_property")?,
                get_property: sym(lib, "mpv_get_property")?,
                get_property_string: sym(lib, "mpv_get_property_string")?,
                command: sym(lib, "mpv_command")?,
                observe_property: sym(lib, "mpv_observe_property")?,
                request_log_messages: sym(lib, "mpv_request_log_messages")?,
                wait_event: sym(lib, "mpv_wait_event")?,
                wakeup: sym(lib, "mpv_wakeup")?,
                error_string: sym(lib, "mpv_error_string")?,
                client_api_version: sym(lib, "mpv_client_api_version")?,
                free: sym(lib, "mpv_free")?,
            })
        }
    }

    pub fn api_version(&self) -> u64 {
        unsafe { (self.client_api_version)() }
    }

    pub fn create(&self) -> MpvHandlePtr {
        unsafe { (self.create)() }
    }

    pub fn initialize(&self, h: MpvHandlePtr) -> i32 {
        unsafe { (self.initialize)(h) }
    }

    pub fn terminate_destroy(&self, h: MpvHandlePtr) {
        unsafe { (self.terminate_destroy)(h) }
    }

    pub fn set_option(&self, h: MpvHandlePtr, name: &str, value: &str) -> i32 {
        let (n, v) = (cs(name), cs(value));
        unsafe { (self.set_option_string)(h, n.as_ptr(), v.as_ptr()) }
    }

    pub fn set_property_string(&self, h: MpvHandlePtr, name: &str, value: &str) -> i32 {
        let (n, v) = (cs(name), cs(value));
        unsafe { (self.set_property_string)(h, n.as_ptr(), v.as_ptr()) }
    }

    pub fn set_property_flag(&self, h: MpvHandlePtr, name: &str, value: bool) -> i32 {
        let n = cs(name);
        let mut v: c_int = if value { 1 } else { 0 };
        unsafe {
            (self.set_property)(
                h,
                n.as_ptr(),
                format::FLAG,
                &mut v as *mut c_int as *mut c_void,
            )
        }
    }

    pub fn set_property_int64(&self, h: MpvHandlePtr, name: &str, value: i64) -> i32 {
        let n = cs(name);
        let mut v: c_longlong = value;
        unsafe {
            (self.set_property)(
                h,
                n.as_ptr(),
                format::INT64,
                &mut v as *mut c_longlong as *mut c_void,
            )
        }
    }

    pub fn get_property_double(&self, h: MpvHandlePtr, name: &str) -> Option<f64> {
        let n = cs(name);
        let mut v: f64 = 0.0;
        let rc = unsafe {
            (self.get_property)(
                h,
                n.as_ptr(),
                format::DOUBLE,
                &mut v as *mut f64 as *mut c_void,
            )
        };
        if rc < 0 {
            None
        } else {
            Some(v)
        }
    }

    pub fn get_property_string(&self, h: MpvHandlePtr, name: &str) -> Option<String> {
        let n = cs(name);
        unsafe {
            let p = (self.get_property_string)(h, n.as_ptr());
            if p.is_null() {
                None
            } else {
                let s = CStr::from_ptr(p).to_string_lossy().into_owned();
                (self.free)(p as *mut c_void);
                Some(s)
            }
        }
    }

    pub fn command(&self, h: MpvHandlePtr, args: &[&str]) -> i32 {
        let cargs: Vec<CString> = args.iter().map(|a| cs(a)).collect();
        let mut ptrs: Vec<*const c_char> = cargs.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(ptr::null());
        unsafe { (self.command)(h, ptrs.as_ptr()) }
    }

    pub fn observe(&self, h: MpvHandlePtr, id: u64, name: &str, fmt: i32) -> i32 {
        let n = cs(name);
        unsafe { (self.observe_property)(h, id, n.as_ptr(), fmt) }
    }

    pub fn request_log_messages(&self, h: MpvHandlePtr, level: &str) -> i32 {
        let l = cs(level);
        unsafe { (self.request_log_messages)(h, l.as_ptr()) }
    }

    /// يحجب حتى حدث أو انقضاء المهلة بالثواني. المؤشر المعاد
    /// صالح حتى الاستدعاء التالي على المقبض نفسه.
    pub fn wait_event(&self, h: MpvHandlePtr, timeout_secs: f64) -> *mut MpvEvent {
        unsafe { (self.wait_event)(h, timeout_secs) }
    }

    #[allow(dead_code)]
    pub fn wakeup(&self, h: MpvHandlePtr) {
        unsafe { (self.wakeup)(h) }
    }

    pub fn error_string(&self, code: i32) -> String {
        unsafe {
            let p = (self.error_string)(code);
            if p.is_null() {
                format!("mpv error {code}")
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }
}

/// تهيئة FFmpeg بـJavaVM وسياق التطبيق، وهي ما كان غلاف المكتبة
/// الأصلي يفعله عنا. بدونهما يفشل MediaCodec/الصوت بصمت أو
/// بانهيار. يجب أن تُستدعى من خيط Java أثناء صلاحية `env`
/// (FFmpeg يأخذ GlobalRef للسياق داخلياً).
///
/// المؤشرات `usize` حتى تعبر طبقة JNI دون أن يعرف هذا الـcrate
/// شيئاً عن JNI.
pub fn init_ffmpeg_jni(java_vm: usize, jni_env: usize, app_context: usize) -> Result<(), String> {
    type FnSetJavaVm = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    type FnSetAppCtx = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    unsafe {
        let name = cs("libavcodec.so");
        let lib = dlopen(name.as_ptr(), RTLD_NOW | RTLD_GLOBAL);
        if lib.is_null() {
            return Err(format!("libavcodec unavailable: {}", dlerror_string()));
        }
        let set_vm: FnSetJavaVm = sym(lib, "av_jni_set_java_vm")?;
        let set_ctx: FnSetAppCtx = sym(lib, "av_jni_set_android_app_ctx")?;
        let rc = set_vm(java_vm as *mut c_void, ptr::null_mut());
        if rc < 0 {
            return Err(format!("av_jni_set_java_vm failed: {rc}"));
        }
        let rc = set_ctx(jni_env as *mut c_void, app_context as *mut c_void);
        if rc < 0 {
            return Err(format!("av_jni_set_android_app_ctx failed: {rc}"));
        }
        Ok(())
    }
}

/// قراءة سلسلة C قد تكون فارغة المؤشر.
pub unsafe fn cstr_or_empty(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
