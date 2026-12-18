//! ربط شاشة تجربة المشغّل في Slint (`player-test.slint`)
//! بالمحرّك عبر `jni_player`. الأحداث تأتي من خيط mpv وتُمرَّر
//! إلى خيط الواجهة بـ`invoke_from_event_loop`؛ لا حظر لخيط
//! الواجهة أبداً.

use std::sync::Arc;

use feat_player::PlayerEvent;
use slint::ComponentHandle;

use crate::{jni_player, MainWindow, PlayerState};

fn fmt_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".into();
    }
    let total = seconds as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn apply(ui: &MainWindow, event: PlayerEvent) {
    let state = ui.global::<PlayerState>();
    match event {
        PlayerEvent::State(s) => {
            state.set_position_text(fmt_time(s.position).into());
            state.set_duration_text(fmt_time(s.duration).into());
            state.set_paused(s.paused);
            state.set_loading(s.loading);
            state.set_current_vo(s.current_vo.into());
            state.set_hwdec_current(s.hwdec_current.into());
            state.set_subtitle_text(s.sub_text.into());
        }
        PlayerEvent::SyncFile { sample, max_count } => {
            state.set_sync_file_count(sample.sync_file_count as i32);
            state.set_sync_file_max(max_count as i32);
            state.set_rss_mb((sample.rss_kb / 1024) as i32);
        }
        PlayerEvent::FirstFrame { elapsed_ms } => {
            state.set_status_text(format!("أول إطار بعد {elapsed_ms}ms").into());
            state.set_error_text("".into());
        }
        PlayerEvent::FileLoaded => {
            state.set_status_text("تم تحميل الملف".into());
        }
        PlayerEvent::EndFile {
            reason,
            error_text,
            position,
            duration,
            ..
        } => {
            // END_FILE المبكر يُسجَّل مع الموضع والمدة والسبب.
            state.set_log_tail(
                format!(
                    "end-file reason={reason} at {} / {} {error_text}",
                    fmt_time(position),
                    fmt_time(duration)
                )
                .into(),
            );
            if reason == 4 {
                // MPV_END_FILE_REASON_ERROR
                state.set_error_text(
                    format!("تعذّر التشغيل: {error_text}").into(),
                );
            }
        }
        PlayerEvent::LeakDetected { count, growth } => {
            // نص مقترح الخطة (قسم 8) بانتظار حسم المالكة؛
            // الإيقاف المؤقت نُفّذ في jni_player.
            state.set_error_text(
                format!(
                    "أُوقف التشغيل حمايةً للاستقرار (sync_file: {count}، نمو {growth}). \
                     اضغط استئناف للمحاولة من الموضع نفسه."
                )
                .into(),
            );
        }
        PlayerEvent::Error(msg) => {
            state.set_error_text(msg.into());
        }
        PlayerEvent::Log(line) => {
            state.set_log_tail(line.into());
        }
    }
}

static USE_EXO: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn bind(ui: &MainWindow) {
    let weak = ui.as_weak();
    jni_player::set_event_sink(Arc::new(move |event| {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                apply(&ui, event);
            }
        });
    }));

    let state = ui.global::<PlayerState>();

    let weak = ui.as_weak();
    state.on_play_sample(move || {
        // العيّنة في filesDir/sample.mp4 (تُنسخ من الأصول عند
        // الدمج أو تُوضع يدوياً للتجربة؛ انظر README الدمج).
        jni_player::set_video_visible(true);
        let path = format!("{}/sample.mp4", jni_player::files_dir());
        if USE_EXO.load(std::sync::atomic::Ordering::Relaxed) {
            jni_player::play_exo(&path, 0.0);
        } else if !jni_player::load(&path, 0.0) {
            if let Some(ui) = weak.upgrade() {
                ui.global::<PlayerState>().set_error_text(
                    "المشغّل غير مهيأ بعد (libmpv unavailable)".into(),
                );
            }
        }
    });
    state.on_pick_file(|| jni_player::open_file_picker());
    state.on_toggle_pause(|| jni_player::toggle_pause());
    state.on_seek_by(|seconds| jni_player::seek_by(seconds as f64));
    state.on_cycle_subtitle(|| jni_player::cycle_subtitle());
    state.on_cycle_audio(|| jni_player::cycle_audio());
    state.on_next_chapter(|| jni_player::next_chapter());
    state.on_enter_pip(|| jni_player::enter_pip());
    state.on_cycle_speed(|| {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static IDX: AtomicUsize = AtomicUsize::new(0);
        let speeds = [1.25_f64, 1.5, 2.0, 0.75, 1.0];
        let i = IDX.fetch_add(1, Ordering::Relaxed) % speeds.len();
        jni_player::set_speed(speeds[i]);
    });
    let weak = ui.as_weak();
    state.on_toggle_engine(move || {
        let exo = !USE_EXO.load(std::sync::atomic::Ordering::Relaxed);
        USE_EXO.store(exo, std::sync::atomic::Ordering::Relaxed);
        if let Some(ui) = weak.upgrade() {
            ui.global::<PlayerState>()
                .set_engine_text(if exo { "ExoPlayer" } else { "mpv" }.into());
        }
    });
    state.on_stop(|| {
        jni_player::stop();
        jni_player::stop_exo();
    });
    state.on_close_player(|| {
        jni_player::stop();
        jni_player::set_video_visible(false);
    });
}
