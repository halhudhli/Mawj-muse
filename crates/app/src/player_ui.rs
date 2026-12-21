//! ربط شاشة تجربة المشغّل في Slint (`player-test.slint`)
//! بالمحرّك عبر `jni_player`. الأحداث تأتي من خيط mpv وتُمرَّر
//! إلى خيط الواجهة بـ`invoke_from_event_loop`؛ لا حظر لخيط
//! الواجهة أبداً.

use std::sync::Arc;

use feat_player::PlayerEvent;
use slint::ComponentHandle;

use crate::{jni_player, MainWindow, PlayerPanelsState, PlayerState};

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
            state.set_progress(if s.duration > 0.0 {
                (s.position / s.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            });
            state.set_remaining_text(if s.duration > s.position {
                format!("يتبقى {}", fmt_time(s.duration - s.position)).into()
            } else {
                "".into()
            });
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
            if reason == 0 {
                // انتهاء طبيعي: scrobble stop بنسبة كاملة.
                crate::data_ui::scrobble_stop(100.0);
            }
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

/// اختيار المحرّك: 0=Auto (افتراضي موج) 1=ExoPlayer 2=libmpv.
static ENGINE_IDX: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn engine_setting() -> feat_player::EngineSetting {
    match ENGINE_IDX.load(std::sync::atomic::Ordering::Relaxed) {
        1 => feat_player::EngineSetting::ExoPlayer,
        2 => feat_player::EngineSetting::LibMpv,
        _ => feat_player::EngineSetting::Auto,
    }
}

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

    state.on_play_sample(move || {
        // العيّنة في filesDir/sample.mp4 (تُنسخ من الأصول عند
        // الدمج أو تُوضع يدوياً للتجربة؛ انظر README الدمج).
        jni_player::set_video_visible(true);
        let path = format!("{}/sample.mp4", jni_player::files_dir());
        jni_player::play_source(
            &path,
            0.0,
            engine_setting(),
            feat_player::ImageEnhancements::default(),
        );
    });
    state.on_pick_file(|| jni_player::open_file_picker());
    state.on_toggle_pause(|| {
        // بث التحكم للمشاهدة الجماعية إن وُجدت غرفة (party_ui
        // يتجاهل بلا جلسة، ويحترم قصر التحكم على المضيف).
        let before = jni_player::last_state();
        jni_player::toggle_pause();
        if let Some(before) = &before {
            // Trakt/Simkl: إيقاف مؤقت أو استئناف؛ صامت بلا مفاتيح.
            crate::data_ui::scrobble_pause_resume(
                before.paused,
                before.position,
                before.duration,
            );
        }
        if let Some(before) = before {
            crate::party_ui::on_local_control(
                if before.paused { "resume" } else { "pause" },
                Some(!before.paused),
                Some((before.position * 1000.0) as i64),
                None,
            );
        }
    });
    state.on_seek_by(|seconds| {
        let before = jni_player::last_state();
        jni_player::seek_by(seconds as f64);
        if let Some(before) = before {
            crate::party_ui::on_local_control(
                "seek",
                Some(before.paused),
                Some(((before.position + seconds as f64) * 1000.0) as i64),
                None,
            );
        }
    });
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
        crate::party_ui::on_local_control("rate", None, None, Some(speeds[i]));
    });
    let weak = ui.as_weak();
    state.on_toggle_engine(move || {
        let idx = (ENGINE_IDX.load(std::sync::atomic::Ordering::Relaxed) + 1) % 3;
        ENGINE_IDX.store(idx, std::sync::atomic::Ordering::Relaxed);
        if let Some(ui) = weak.upgrade() {
            ui.global::<PlayerState>().set_engine_text(
                ["Auto", "ExoPlayer", "mpv"][idx].into(),
            );
        }
    });
    state.on_stop(|| {
        if let Some(state) = jni_player::last_state() {
            if state.duration > 0.0 {
                crate::data_ui::scrobble_stop(
                    state.position / state.duration * 100.0,
                );
            }
        }
        jni_player::stop();
        jni_player::stop_exo();
    });
    state.on_close_player(|| {
        crate::data_ui::save_progress();
        jni_player::stop();
        jni_player::set_video_visible(false);
    });
    // لوحات المشغّل الحقيقية 1.11-1.12 وجماعية 4.10.
    let panels = ui.global::<PlayerPanelsState>();
    let weak = ui.as_weak();
    panels.on_close_panel(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<PlayerPanelsState>().set_panel(0);
        }
    });
    panels.on_subtitle_selected(|_| jni_player::cycle_subtitle());
    panels.on_audio_selected(|_| jni_player::cycle_audio());
    let weak = ui.as_weak();
    panels.on_episode_selected(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.global::<PlayerPanelsState>().set_panel(0);
        }
    });
    let weak = ui.as_weak();
    panels.on_party_tab_selected(move |tab| {
        if let Some(ui) = weak.upgrade() {
            ui.global::<PlayerPanelsState>().set_party_tab(tab);
        }
    });
    let weak = ui.as_weak();
    panels.on_only_host_toggled(move || {
        if let Some(ui) = weak.upgrade() {
            let p = ui.global::<PlayerPanelsState>();
            p.set_only_host_controls(!p.get_only_host_controls());
        }
    });
}
