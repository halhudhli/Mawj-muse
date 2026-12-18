//! محرّك المشغّل: خيط أحداث واحد مخصص يملك مقبض mpv، يستدعي
//! `mpv_wait_event` وينفّذ كل الأوامر القادمة عبر قناة. لا يلمس
//! خيط الواجهة mpv أبداً؛ التحديثات تخرج عبر ردّ النداء
//! (`PlayerEvent`) ومنه إلى Slint بـ`invoke_from_event_loop`.
//!
//! قواعد السطح (من الخطة، صارمة):
//! - `wid` يُضبط من `Surface` قبل `loadfile`؛ طلب تشغيل قبل وجود
//!   سطح يُعلَّق ويُنفَّذ عند وصول السطح.
//! - عند موت السطح: `vid=no` ثم `wid=0` متزامناً قبل عودة
//!   `surfaceDestroyed`، مع حفظ الموضع وعدم إعادة تحميل الملف.
//!   السطح التالي يعيد الربط (`wid` جديد ثم `vid=auto`) ويستأنف.
//! - لا تغيير `hwdec` أثناء العرض أبداً.

use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::ffi::{cstr_or_empty, end_reason, event_id, format, LibMpv, MpvEventEndFile,
                 MpvEventLogMessage, MpvEventProperty, MpvHandlePtr};
use crate::options::{self, PlayerConfig};
use crate::watchdog::{self, LeakDetector, SyncSample};

/// لقطة حالة المشغّل كما تراها الواجهة.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// `time-pos` بالثواني.
    pub position: f64,
    /// `duration` بالثواني (0 إن لم تُعرف بعد).
    pub duration: f64,
    pub paused: bool,
    /// `eof-reached`.
    pub eof: bool,
    pub loading: bool,
    pub loaded: bool,
    pub paused_for_cache: bool,
    /// `demuxer-cache-duration` بالثواني.
    pub cache_duration: f64,
    /// `current-vo` — المتوقع حرفياً `mediacodec_embed`.
    pub current_vo: String,
    /// `hwdec-current` — المتوقع حرفياً `mediacodec`. أي قيمة
    /// أخرى تعني سقوطاً برمجياً صامتاً يجب إظهاره لا إخفاؤه.
    pub hwdec_current: String,
    /// نص الترجمة الحالي (`sub-text`) ليرسم في Slint.
    pub sub_text: String,
    pub video_width: i32,
    pub video_height: i32,
    pub video_rotate: i32,
}

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    State(State),
    /// سطر سجل mpv (warn فأعلى) بعد إخفاء الروابط.
    Log(String),
    FileLoaded,
    /// أول إطار بعد التحميل وكم استغرق من طلب `loadfile`.
    FirstFrame { elapsed_ms: u64 },
    EndFile {
        reason: i32,
        error: i32,
        error_text: String,
        position: f64,
        duration: f64,
    },
    /// عيّنة مراقب sync_file كل 10 ثوانٍ + الأقصى منذ بدء التشغيل.
    SyncFile { sample: SyncSample, max_count: usize },
    /// بلوغ عتبات التسريب (≥1500 ونمو ≥200/فترة) مرة في الجلسة.
    /// القرار عندها للطبقة الأعلى؛ المحرّك لا يغيّر `hwdec` أبداً.
    LeakDetected { count: usize, growth: usize },
    Error(String),
}

type EventSink = Arc<dyn Fn(PlayerEvent) + Send + Sync>;

enum Command {
    Load { url: String, start_seconds: f64 },
    SetHeaders(Vec<(String, String)>),
    SetPaused(bool),
    SeekAbsolute(f64),
    SeekBy(f64),
    Stop,
    AddSubtitle(String),
    MpvCommand(Vec<String>),
    SetPropertyDouble(String, f64),
    AddAudio(String),
    SetSurface { wid: i64 },
    ClearSurface { ack: Sender<()> },
    Destroy { ack: Sender<()> },
}

/// مقبض المشغّل من جهة المستدعي. كل الدوال غير حاجبة عدا
/// `clear_surface_sync` و`destroy` (متزامنتان عمداً).
pub struct Player {
    tx: Sender<Command>,
    join: Option<JoinHandle<()>>,
}

impl Player {
    /// تحميل libmpv وإنشاء المقبض وضبط الخيارات والتهيئة —
    /// كلها متزامنة هنا حتى يعود فشلها خطأً نظيفاً للمستدعي
    /// («libmpv unavailable») بدل فشل صامت في خيط. بعدها ينتقل
    /// المقبض إلى خيط الأحداث وحده.
    pub fn new(cfg: PlayerConfig, sink: EventSink) -> Result<Self, String> {
        let lib = LibMpv::load()?;
        let handle = lib.create();
        if handle.is_null() {
            return Err("libmpv unavailable: mpv_create returned null".into());
        }
        let warnings = match options::apply(&lib, handle, &cfg) {
            Ok(w) => w,
            Err(e) => {
                lib.terminate_destroy(handle);
                return Err(format!("libmpv unavailable: {e}"));
            }
        };
        let rc = lib.initialize(handle);
        if rc < 0 {
            let msg = lib.error_string(rc);
            lib.terminate_destroy(handle);
            return Err(format!("libmpv unavailable: mpv_initialize: {msg}"));
        }
        let _ = lib.request_log_messages(handle, "warn");
        observe_all(&lib, handle);
        sink(PlayerEvent::Log(format!(
            "libmpv initialized (client API {:#x})",
            lib.api_version()
        )));
        for w in warnings {
            sink(PlayerEvent::Log(w));
        }

        let (tx, rx) = channel::<Command>();
        struct SendHandle(*mut crate::ffi::MpvHandle);
        unsafe impl Send for SendHandle {}
        let handle = SendHandle(handle);
        let join = std::thread::Builder::new()
            .name("mawj-mpv".into())
            .spawn(move || {
                let handle = handle;
                let mut inner = Inner {
                    lib,
                    handle: handle.0,
                    sink,
                    state: State::default(),
                    surface_wid: 0,
                    surface_cleared: false,
                    pending_load: None,
                    headers: Vec::new(),
                    load_started: None,
                    first_frame_reported: false,
                    last_state_emit: None,
                    last_watchdog: None,
                    leak: LeakDetector::new(),
                    sync_max: 0,
                };
                inner.run(rx);
            })
            .map_err(|e| format!("libmpv unavailable: cannot spawn event thread: {e}"))?;
        Ok(Self {
            tx,
            join: Some(join),
        })
    }

    fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    /// تشغيل ملف/رابط من موضع (استئناف). إن لم يوجد سطح بعد
    /// يُعلَّق الطلب حتى `set_surface`.
    pub fn load(&self, url: &str, start_seconds: f64) {
        self.send(Command::Load {
            url: url.to_owned(),
            start_seconds,
        });
    }

    /// ترويسات HTTP للتحميل التالي (مرحلة 2): تُضبط بنداً بنداً
    /// عبر `change-list ... append` لا دفعة واحدة، لأن القيم قد
    /// تحوي فواصل.
    pub fn set_headers(&self, headers: Vec<(String, String)>) {
        self.send(Command::SetHeaders(headers));
    }

    pub fn set_paused(&self, paused: bool) {
        self.send(Command::SetPaused(paused));
    }

    pub fn seek_absolute(&self, seconds: f64) {
        self.send(Command::SeekAbsolute(seconds));
    }

    pub fn seek_by(&self, delta_seconds: f64) {
        self.send(Command::SeekBy(delta_seconds));
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn add_subtitle(&self, url: &str) {
        self.send(Command::AddSubtitle(url.to_owned()));
    }

    pub fn add_audio(&self, url: &str) {
        self.send(Command::AddAudio(url.to_owned()));
    }

    /// أمر mpv عام (cycle sub/aid، add chapter 1...).
    pub fn command(&self, args: &[&str]) {
        self.send(Command::MpvCommand(
            args.iter().map(|s| s.to_string()).collect(),
        ));
    }

    /// خاصية رقمية (speed/volume/sub-delay/audio-delay).
    pub fn set_property_double(&self, name: &str, value: f64) {
        self.send(Command::SetPropertyDouble(name.to_owned(), value));
    }

    /// ربط سطح فيديو جديد. `wid` هو `(intptr_t)Surface` حيث
    /// Surface مرجع Java عالمي (GlobalRef) تملكه طبقة JNI وتبقيه
    /// حياً حتى `clear_surface_sync`.
    pub fn set_surface(&self, wid: i64) {
        self.send(Command::SetSurface { wid });
    }

    /// فصل السطح متزامناً: يعود فقط بعد `vid=no` و`wid=0`.
    /// يُستدعى من `surfaceDestroyed` قبل أن يموت السطح، وبعد
    /// عودته يجوز تحرير الـGlobalRef.
    pub fn clear_surface_sync(&self) -> bool {
        let (ack_tx, ack_rx) = channel();
        if self.tx.send(Command::ClearSurface { ack: ack_tx }).is_err() {
            return false;
        }
        ack_rx.recv_timeout(Duration::from_secs(2)).is_ok()
    }

    /// إيقاف نظيف: `mpv_terminate_destroy` على خيط الأحداث ثم
    /// انتظار انتهائه.
    pub fn destroy(mut self) {
        let (ack_tx, ack_rx) = channel();
        let _ = self.tx.send(Command::Destroy { ack: ack_tx });
        let _ = ack_rx.recv_timeout(Duration::from_secs(3));
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // بلا انتظار: لا نحجب خيطاً قد يكون خيط الواجهة. الخيط
        // ينفّذ terminate_destroy ثم ينتهي وحده.
        let (ack_tx, _ack_rx) = channel();
        let _ = self.tx.send(Command::Destroy { ack: ack_tx });
    }
}

fn observe_all(lib: &LibMpv, h: MpvHandlePtr) {
    let props: &[(&str, i32)] = &[
        ("pause", format::FLAG),
        ("duration", format::DOUBLE),
        ("time-pos", format::DOUBLE),
        ("eof-reached", format::FLAG),
        ("paused-for-cache", format::FLAG),
        ("demuxer-cache-duration", format::DOUBLE),
        ("current-vo", format::STRING),
        ("hwdec-current", format::STRING),
        ("sub-text", format::STRING),
        ("video-params/dw", format::INT64),
        ("video-params/dh", format::INT64),
        ("video-params/rotate", format::INT64),
    ];
    for (i, (name, fmt)) in props.iter().enumerate() {
        let _ = lib.observe(h, (i + 1) as u64, name, *fmt);
    }
}

struct Inner {
    lib: LibMpv,
    handle: MpvHandlePtr,
    sink: EventSink,
    state: State,
    surface_wid: i64,
    surface_cleared: bool,
    pending_load: Option<(String, f64)>,
    headers: Vec<(String, String)>,
    load_started: Option<Instant>,
    first_frame_reported: bool,
    last_state_emit: Option<Instant>,
    last_watchdog: Option<Instant>,
    leak: LeakDetector,
    sync_max: usize,
}

impl Inner {
    fn run(&mut self, rx: Receiver<Command>) {
        loop {
            // الأوامر أولاً: فصل السطح المتزامن لا ينتظر حدثاً.
            loop {
                match rx.try_recv() {
                    Ok(cmd) => {
                        if self.handle_command(cmd) {
                            return; // Destroy
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.lib.terminate_destroy(self.handle);
                        return;
                    }
                }
            }
            // مهلة قصيرة حتى تبقى الأوامر والمراقب مستجيبين
            // دون حلقة مشغولة (10 استيقاظات/ثانية في الخمول).
            let ev = self.lib.wait_event(self.handle, 0.1);
            if !ev.is_null() {
                let id = unsafe { (*ev).event_id };
                if id != event_id::NONE {
                    if self.handle_event(ev) {
                        return; // Shutdown
                    }
                }
            }
            self.watchdog_tick();
        }
    }

    /// يعيد true إن يجب إنهاء الخيط.
    fn handle_command(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Load { url, start_seconds } => {
                self.leak.reset_session();
                if self.surface_wid == 0 {
                    self.pending_load = Some((url, start_seconds));
                    self.state.loading = true;
                    self.emit_state(true);
                } else {
                    self.do_load(&url, start_seconds);
                }
            }
            Command::SetHeaders(headers) => self.headers = headers,
            Command::SetPaused(paused) => {
                self.lib.set_property_flag(self.handle, "pause", paused);
            }
            Command::SeekAbsolute(secs) => {
                let s = format!("{secs:.3}");
                self.lib.command(self.handle, &["seek", &s, "absolute+exact"]);
            }
            Command::SeekBy(delta) => {
                let s = format!("{delta:.3}");
                self.lib.command(self.handle, &["seek", &s, "relative+exact"]);
            }
            Command::Stop => {
                self.pending_load = None;
                self.lib.command(self.handle, &["stop"]);
                self.state.loaded = false;
                self.state.loading = false;
                self.state.position = 0.0;
                self.emit_state(true);
            }
            Command::AddSubtitle(url) => {
                self.lib.command(self.handle, &["sub-add", &url]);
            }
            Command::AddAudio(url) => {
                self.lib.command(self.handle, &["audio-add", &url]);
            }
            Command::MpvCommand(args) => {
                let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                self.lib.command(self.handle, &refs);
            }
            Command::SetPropertyDouble(name, value) => {
                let v = format!("{value:.3}");
                self.lib.set_property_string(self.handle, &name, &v);
            }
            Command::SetSurface { wid } => {
                if wid != 0 {
                    self.lib.set_property_int64(self.handle, "wid", wid);
                    self.surface_wid = wid;
                    if self.surface_cleared && self.state.loaded {
                        // إعادة ربط بعد موت سطح سابق: نفس الملف
                        // والموضع، بلا إعادة تحميل.
                        self.lib.set_property_string(self.handle, "vid", "auto");
                    }
                    self.surface_cleared = false;
                    if let Some((url, start)) = self.pending_load.take() {
                        self.do_load(&url, start);
                    }
                }
            }
            Command::ClearSurface { ack } => {
                if self.state.loaded || self.state.loading {
                    self.lib.set_property_string(self.handle, "vid", "no");
                }
                self.lib.set_property_int64(self.handle, "wid", 0);
                self.surface_wid = 0;
                self.surface_cleared = true;
                let _ = ack.send(());
            }
            Command::Destroy { ack } => {
                self.lib.terminate_destroy(self.handle);
                let _ = ack.send(());
                return true;
            }
        }
        false
    }

    fn do_load(&mut self, url: &str, start_seconds: f64) {
        // ترويسات بنداً بنداً (الفواصل داخل القيم).
        let _ = self.lib.command(
            self.handle,
            &["change-list", "http-header-fields", "clr", ""],
        );
        for (k, v) in &self.headers {
            let field = format!("{k}: {v}");
            let _ = self.lib.command(
                self.handle,
                &["change-list", "http-header-fields", "append", &field],
            );
        }
        if start_seconds > 0.0 {
            let s = format!("{start_seconds:.3}");
            self.lib.set_property_string(self.handle, "start", &s);
        }
        self.state.loading = true;
        self.state.loaded = false;
        self.state.eof = false;
        self.load_started = Some(Instant::now());
        self.first_frame_reported = false;
        let rc = self.lib.command(self.handle, &["loadfile", url, "replace"]);
        // start خاصية ملف واحد؛ إعادتها حتى لا ترثها ملفات لاحقة.
        self.lib.set_property_string(self.handle, "start", "none");
        if rc < 0 {
            self.state.loading = false;
            (self.sink)(PlayerEvent::Error(format!(
                "loadfile failed: {}",
                self.lib.error_string(rc)
            )));
        }
        self.emit_state(true);
    }

    /// يعيد true إن يجب إنهاء الخيط (Shutdown).
    fn handle_event(&mut self, ev: *mut crate::ffi::MpvEvent) -> bool {
        let (id, data) = unsafe { ((*ev).event_id, (*ev).data) };
        match id {
            event_id::SHUTDOWN => return true,
            event_id::LOG_MESSAGE => {
                if !data.is_null() {
                    let msg = data as *const MpvEventLogMessage;
                    let (level, prefix, text) = unsafe {
                        (
                            cstr_or_empty((*msg).level),
                            cstr_or_empty((*msg).prefix),
                            cstr_or_empty((*msg).text),
                        )
                    };
                    let line = format!("[{level}] {prefix}: {}", text.trim_end());
                    (self.sink)(PlayerEvent::Log(redact_urls(&line)));
                }
            }
            event_id::START_FILE => {
                self.state.loading = true;
                self.emit_state(true);
            }
            event_id::FILE_LOADED => {
                self.state.loading = false;
                self.state.loaded = true;
                if let Some(d) = self.lib.get_property_double(self.handle, "duration") {
                    self.state.duration = d;
                }
                if let Some(vo) = self.lib.get_property_string(self.handle, "current-vo") {
                    self.state.current_vo = vo;
                }
                if let Some(hw) = self.lib.get_property_string(self.handle, "hwdec-current") {
                    self.state.hwdec_current = hw;
                }
                (self.sink)(PlayerEvent::FileLoaded);
                self.emit_state(true);
            }
            event_id::PLAYBACK_RESTART => {
                if !self.first_frame_reported {
                    self.first_frame_reported = true;
                    if let Some(t0) = self.load_started {
                        (self.sink)(PlayerEvent::FirstFrame {
                            elapsed_ms: t0.elapsed().as_millis() as u64,
                        });
                    }
                }
                self.emit_state(true);
            }
            event_id::END_FILE => {
                let (reason, error) = if data.is_null() {
                    (end_reason::ERROR, 0)
                } else {
                    let ef = data as *const MpvEventEndFile;
                    unsafe { ((*ef).reason, (*ef).error) }
                };
                if reason == end_reason::EOF {
                    self.state.eof = true;
                }
                if reason != end_reason::REDIRECT {
                    self.state.loading = false;
                    if reason != end_reason::EOF {
                        // keep-open يبقي الملف عند EOF؛ غيره انتهى.
                        self.state.loaded = false;
                    }
                }
                (self.sink)(PlayerEvent::EndFile {
                    reason,
                    error,
                    error_text: if error < 0 {
                        self.lib.error_string(error)
                    } else {
                        String::new()
                    },
                    position: self.state.position,
                    duration: self.state.duration,
                });
                self.emit_state(true);
            }
            event_id::PROPERTY_CHANGE => {
                if !data.is_null() {
                    self.apply_property(data as *const MpvEventProperty);
                }
            }
            _ => {}
        }
        false
    }

    fn apply_property(&mut self, prop: *const MpvEventProperty) {
        let (name, fmt, data) = unsafe {
            (
                cstr_or_empty((*prop).name),
                (*prop).format,
                (*prop).data,
            )
        };
        let mut immediate = true;
        match name.as_str() {
            "time-pos" => {
                if let Some(v) = read_double(fmt, data) {
                    self.state.position = v;
                }
                // خنق تحديثات الموضع إلى ~4/ثانية نحو الواجهة.
                immediate = false;
            }
            "duration" => {
                self.state.duration = read_double(fmt, data).unwrap_or(0.0);
            }
            "demuxer-cache-duration" => {
                self.state.cache_duration = read_double(fmt, data).unwrap_or(0.0);
                immediate = false;
            }
            "pause" => {
                if let Some(v) = read_flag(fmt, data) {
                    self.state.paused = v;
                }
            }
            "eof-reached" => {
                if let Some(v) = read_flag(fmt, data) {
                    self.state.eof = v;
                }
            }
            "paused-for-cache" => {
                if let Some(v) = read_flag(fmt, data) {
                    self.state.paused_for_cache = v;
                }
            }
            "current-vo" => self.state.current_vo = read_string(fmt, data),
            "hwdec-current" => self.state.hwdec_current = read_string(fmt, data),
            "sub-text" => self.state.sub_text = read_string(fmt, data),
            "video-params/dw" => {
                self.state.video_width = read_int64(fmt, data).unwrap_or(0) as i32
            }
            "video-params/dh" => {
                self.state.video_height = read_int64(fmt, data).unwrap_or(0) as i32
            }
            "video-params/rotate" => {
                self.state.video_rotate = read_int64(fmt, data).unwrap_or(0) as i32
            }
            _ => return,
        }
        self.emit_state(immediate);
    }

    fn emit_state(&mut self, force: bool) {
        let now = Instant::now();
        if !force {
            if let Some(last) = self.last_state_emit {
                if now.duration_since(last) < Duration::from_millis(250) {
                    return;
                }
            }
        }
        self.last_state_emit = Some(now);
        (self.sink)(PlayerEvent::State(self.state.clone()));
    }

    fn watchdog_tick(&mut self) {
        let now = Instant::now();
        let due = match self.last_watchdog {
            None => true, // عيّنة أساس فورية عند بدء الخيط
            Some(last) => {
                now.duration_since(last)
                    >= Duration::from_secs(watchdog::WATCHDOG_PERIOD_SECS)
            }
        };
        if !due {
            return;
        }
        self.last_watchdog = Some(now);
        let sample = watchdog::sample();
        self.sync_max = self.sync_max.max(sample.sync_file_count);
        (self.sink)(PlayerEvent::SyncFile {
            sample,
            max_count: self.sync_max,
        });
        if let Some(growth) = self.leak.evaluate(sample.sync_file_count) {
            (self.sink)(PlayerEvent::LeakDetected {
                count: sample.sync_file_count,
                growth,
            });
        }
    }
}

fn read_double(fmt: i32, data: *mut c_void) -> Option<f64> {
    if fmt == format::DOUBLE && !data.is_null() {
        Some(unsafe { *(data as *const f64) })
    } else {
        None
    }
}

fn read_flag(fmt: i32, data: *mut c_void) -> Option<bool> {
    if fmt == format::FLAG && !data.is_null() {
        Some(unsafe { *(data as *const i32) } != 0)
    } else {
        None
    }
}

fn read_int64(fmt: i32, data: *mut c_void) -> Option<i64> {
    if fmt == format::INT64 && !data.is_null() {
        Some(unsafe { *(data as *const i64) })
    } else {
        None
    }
}

fn read_string(fmt: i32, data: *mut c_void) -> String {
    if fmt == format::STRING && !data.is_null() {
        let p = unsafe { *(data as *const *const std::ffi::c_char) };
        unsafe { cstr_or_empty(p) }
    } else {
        String::new()
    }
}

/// إخفاء الروابط في السجل: المضيف فقط، بلا مسار أو استعلام
/// (قد يحملان رموز وصول). من بطاقة موج.
pub(crate) fn redact_urls(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        let idx = ["http://", "https://"]
            .iter()
            .filter_map(|scheme| rest.find(scheme).map(|i| (i, scheme.len())))
            .min_by_key(|(i, _)| *i);
        let Some((i, scheme_len)) = idx else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..i + scheme_len]);
        let after = &rest[i + scheme_len..];
        let host_end = after
            .find(|c: char| c == '/' || c == '?' || c == '#' || c.is_whitespace())
            .unwrap_or(after.len());
        out.push_str(&after[..host_end]);
        // تخطَّ بقية الرابط حتى أول مسافة.
        let tail = &after[host_end..];
        let skip = tail.find(char::is_whitespace).unwrap_or(tail.len());
        if skip > 0 {
            out.push_str("/…");
        }
        rest = &tail[skip..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::redact_urls;

    #[test]
    fn redacts_path_and_query_keeps_host() {
        assert_eq!(
            redact_urls("Failed to open https://cdn.example.com/a/b.mkv?token=secret end"),
            "Failed to open https://cdn.example.com/… end"
        );
    }

    #[test]
    fn leaves_plain_lines_alone() {
        assert_eq!(redact_urls("[warn] vd: no frame"), "[warn] vd: no frame");
    }
}
