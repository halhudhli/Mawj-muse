//! ربط البحث بالوصف (2.3) وجدول المدّ (2.6) ودليل البرامج
//! (2.9): الواجهات موجودة في search/library/livetv، وهنا
//! توصيلها بالبيانات. البحث بالوصف عبر Gemini بمفتاح
//! المستخدم؛ جدول المدّ بأيام الأسبوع الحقيقية؛ الدليل يفتح
//! باسم القناة ويصرّح بغياب بيانات XMLTV إن لم تصل.

use std::sync::Mutex;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    DescribeItem, EpgProgramme, LibraryState, LiveTvState, MainWindow,
    PosterItem, SearchState, TideDay, TideEntry,
};

static TIDE_OFFSET: Mutex<i64> = Mutex::new(0);

fn arabic_num(n: i64) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0' => '٠',
            '1' => '١',
            '2' => '٢',
            '3' => '٣',
            '4' => '٤',
            '5' => '٥',
            '6' => '٦',
            '7' => '٧',
            '8' => '٨',
            '9' => '٩',
            other => other,
        })
        .collect()
}

/// أيام منذ 1970-01-01 إلى (سنة، شهر، يوم) بخوارزمية مدنية.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn fill_tide(ui: &MainWindow) {
    let state = ui.global::<LibraryState>();
    let month = state.get_calendar_month();
    let offset = *TIDE_OFFSET.lock().unwrap();
    let now_days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    // 1970-01-01 خميس؛ الأحد=0.
    let weekday = (now_days + 4).rem_euclid(7);
    let sunday = now_days - weekday + offset * 7;
    let names = ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"];
    let count = if month { 35 } else { 7 };
    let start = if month { sunday - 7 } else { sunday };
    let (_, cur_month, _) = civil(now_days);
    let days: Vec<TideDay> = (0..count)
        .map(|i| {
            let day = start + i;
            let (_, m, d) = civil(day);
            TideDay {
                day_name: names[(day + 4).rem_euclid(7) as usize].into(),
                date_text: arabic_num(d as i64).into(),
                is_today: day == now_days,
                in_period: !month || m == cur_month,
                entries: ModelRc::new(VecModel::from(Vec::<TideEntry>::new())),
            }
        })
        .collect();
    state.set_tide_days(ModelRc::new(VecModel::from(days)));
}

fn ask_describe(ui: &MainWindow, text: String) {
    let state = ui.global::<SearchState>();
    if text.trim().is_empty() {
        return;
    }
    let Some(key) = crate::secrets::gemini_key() else {
        state.set_describe_state_text(
            "البحث بالوصف يحتاج مفتاح Gemini من الإعدادات.".into(),
        );
        return;
    };
    state.set_describe_busy(true);
    state.set_describe_state_text("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let config = core_services::gemini::GeminiConfig {
            enabled: true,
            ..core_services::gemini::GeminiConfig::default()
        };
        let prompt = format!(
            "يُبحث عن عمل من وصفه: «{text}». أعد أقرب 6 أعمال، كل سطر بصيغة: العنوان بالعربية|نسبة التطابق رقماً فقط. بلا أي نص آخر."
        );
        let answer = core_services::gemini::generate(&config, &key, &prompt)
            .and_then(|spec| {
                let headers: Vec<(&str, &str)> = spec
                    .headers
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                let body = spec.body.clone().unwrap_or_default();
                core_net::post_json(&spec.url, &body, &headers).ok()
            })
            .and_then(|t| core_addons::json::Json::parse(&t).ok())
            .and_then(|root| core_services::gemini::parse_text(&root))
            .unwrap_or_default();
        let items: Vec<(String, String)> = answer
            .lines()
            .filter_map(|line| {
                let (title, pct) = line.split_once('|')?;
                let title = title.trim().trim_start_matches(['-', '*', ' ']).to_owned();
                let pct = pct.trim().trim_end_matches('%').trim().to_owned();
                if title.is_empty() {
                    None
                } else {
                    Some((title, format!("{pct}% تطابق")))
                }
            })
            .take(6)
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<SearchState>();
                state.set_describe_busy(false);
                if items.is_empty() {
                    state.set_describe_state_text(
                        "لم يُعثر على أعمال مطابقة، يمكن تجربة وصف آخر".into(),
                    );
                }
                let results: Vec<DescribeItem> = items
                    .into_iter()
                    .map(|(title, match_text)| DescribeItem {
                        item: PosterItem {
                            id: title.clone().into(),
                            title: title.into(),
                            poster: Default::default(),
                            rating_text: "".into(),
                            year_text: "".into(),
                            rank: 0,
                        },
                        match_text: match_text.into(),
                    })
                    .collect();
                state.set_describe_results(ModelRc::new(VecModel::from(results)));
            }
        });
    });
}

pub fn bind(ui: &MainWindow) {
    // البحث بالوصف 2.3
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_opened(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_closed(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_submitted(move |t: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_describe(&ui, t.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<SearchState>().on_describe_voice(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<SearchState>().set_describe_state_text(
                    "البحث بالصوت غير مربوط بعد؛ يُكتب الوصف في الحقل.".into(),
                );
            }
        });
    }
    // جدول المدّ 2.6
    {
        let weak = ui.as_weak();
        ui.global::<LibraryState>().on_calendar_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<LibraryState>();
                let open = !state.get_calendar_open();
                state.set_calendar_open(open);
                if open {
                    fill_tide(&ui);
                }
            }
        });
    }
    for (delta, which) in [(-1i64, 0), (0, 1), (1, 2)] {
        let weak = ui.as_weak();
        let handler = move || {
            if let Some(ui) = weak.upgrade() {
                let mut offset = TIDE_OFFSET.lock().unwrap();
                if which == 1 {
                    *offset = 0;
                } else {
                    *offset += delta;
                }
                drop(offset);
                fill_tide(&ui);
            }
        };
        match which {
            0 => ui.global::<LibraryState>().on_tide_prev_week(handler),
            1 => ui.global::<LibraryState>().on_tide_this_week(handler),
            _ => ui.global::<LibraryState>().on_tide_next_week(handler),
        }
    }
    {
        let weak = ui.as_weak();
        ui.global::<LibraryState>().on_tide_month_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<LibraryState>();
                state.set_calendar_month(!state.get_calendar_month());
                fill_tide(&ui);
            }
        });
    }
    // دليل البرامج 2.9
    {
        let weak = ui.as_weak();
        ui.global::<LiveTvState>().on_channel_epg(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let state = ui.global::<LiveTvState>();
            let channels = state.get_channels();
            let mut name = String::new();
            for i in 0..channels.row_count() {
                if let Some(ch) = channels.row_data(i) {
                    if ch.id == id {
                        name = ch.name.to_string();
                    }
                }
            }
            state.set_epg_channel_name(name.into());
            state.set_epg_programmes(ModelRc::new(VecModel::from(vec![
                EpgProgramme {
                    id: "none".into(),
                    time_text: "".into(),
                    title: "لا دليل برامج لهذه القناة بعد".into(),
                    is_now: false,
                    now_text: "".into(),
                },
            ])));
            state.set_epg_open(true);
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<LiveTvState>().on_epg_closed(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<LiveTvState>().set_epg_open(false);
            }
        });
    }
}
