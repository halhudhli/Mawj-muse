//! ربط تعديل الملف (4.4) وذوقي (4.5-4.6) والسنة في موج
//! (4.7) ومذكراتي (4.8) والتحكم بالشاشة (4.11). الأرقام
//! من حالة الحساب والمكتبة المعروضة؛ ما لا مصدر له يُصرَّح
//! به ولا يُخترع.

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    BadgeItem, JournalState, LibraryState, MainWindow, Phase1Nav,
    Phase1Screen, ProfileEditState, ProfilesState, RemoteState,
    SettingsState, StatItem, TasteState, YearState,
};

fn fill_taste(ui: &MainWindow) {
    let settings = ui.global::<SettingsState>();
    let taste = ui.global::<TasteState>();
    let name = settings.get_user_name();
    taste.set_user_name(if name.is_empty() {
        "ضيف".into()
    } else {
        name
    });
    taste.set_member_text("عضو موج".into());
    taste.set_tier_text("برونزية".into());
    taste.set_hours_text(settings.get_stats_text());
    let library = ui.global::<LibraryState>();
    taste.set_stats(ModelRc::new(VecModel::from(vec![
        StatItem {
            value: library.get_week_hours_text(),
            label: "ساعة هذا الأسبوع".into(),
        },
        StatItem {
            value: library.get_week_done_text(),
            label: "أعمال هذا الأسبوع".into(),
        },
        StatItem {
            value: library.get_watching_text(),
            label: "قيد المشاهدة".into(),
        },
        StatItem {
            value: library.get_in_library_text(),
            label: "محفوظ".into(),
        },
    ])));
    // أسماء أيقونات مرجع SVG (RefIcon) لا إيموجي: الإيموجي
    // غير موجود في الخطوط المضمّنة فيُرسم بخط النظام.
    let badges = [
        ("star", "أول تذكرة", "أول عمل"),
        ("clapper", "عشرة أفلام", "10 أفلام"),
        ("sparkles", "سينمائي", "50 فيلم"),
        ("tv", "حلقة ورا حلقة", "100 حلقة"),
        ("gauge", "مئة ساعة", "100 ساعة تقريباً"),
        ("chart", "أسبوع متواصل", "7 أيام ورا بعض"),
        ("sparkles", "سهرات", "مشاهدة بعد منتصف الليل"),
        ("shield", "بطل الشهر", "خلّص تحدي الشهر"),
        ("user", "أسطورة السينما", "100 فيلم"),
        ("refresh", "ماراثون", "500 حلقة"),
    ];
    taste.set_badges(ModelRc::new(VecModel::from(
        badges
            .into_iter()
            .map(|(icon, title, sub)| BadgeItem {
                icon: icon.into(),
                title: title.into(),
                sub_text: sub.into(),
                unlocked: false,
            })
            .collect::<Vec<_>>(),
    )));
    taste.set_badges_text("0/10".into());
    taste.set_state_text(
        "الأوسمة والأرقام الكاملة تُحسب من سجل الحساب عند اكتمال مزامنته.".into(),
    );
}

pub fn bind(ui: &MainWindow) {
    // تعديل الملف: يُفتح من إدارة الملفات.
    {
        let weak = ui.as_weak();
        ui.global::<ProfilesState>().on_manage_profiles(move || {
            if let Some(ui) = weak.upgrade() {
                let profiles = ui.global::<ProfilesState>().get_profiles();
                if let Some(first) = profiles.row_data(0) {
                    ui.global::<ProfileEditState>().set_name(first.name);
                }
                ui.global::<Phase1Nav>()
                    .set_screen(Phase1Screen::ProfileEdit);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Profiles);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_save(move |_name: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<ProfileEditState>().set_state_text(
                    "حفظ تعديل الملف على الخادم غير مربوط بعد؛ لم يُحفظ شيء.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_delete(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<ProfileEditState>().set_delete_confirm(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_delete_cancelled(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<ProfileEditState>().set_delete_confirm(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_delete_confirmed(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<ProfileEditState>();
                state.set_delete_confirm(false);
                state.set_state_text(
                    "حذف الملف على الخادم غير مربوط بعد؛ لم يُحذف شيء.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_bg_selected(move |custom: bool| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<ProfileEditState>().set_custom_bg(custom);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_biometric_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<ProfileEditState>();
                state.set_biometric(!state.get_biometric());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<ProfileEditState>().on_main_addons_toggled(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<ProfileEditState>();
                state.set_main_addons(!state.get_main_addons());
            }
        });
    }
    // ذوقي
    {
        let weak = ui.as_weak();
        ui.global::<TasteState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Settings);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<TasteState>().on_open_year(move || {
            if let Some(ui) = weak.upgrade() {
                fill_taste(&ui);
                let year = ui.global::<YearState>();
                year.set_year_text("2026".into());
                year.set_page_index(0);
                year.set_pages(ModelRc::new(VecModel::from(vec![
                    StatItem {
                        value: ui.global::<TasteState>().get_hours_text(),
                        label: "إجمالي المشاهدة هالسنة".into(),
                    },
                    StatItem {
                        value: ui.global::<LibraryState>().get_in_library_text(),
                        label: "عمل محفوظ في المكتبة".into(),
                    },
                    StatItem {
                        value: ui.global::<LibraryState>().get_watching_text(),
                        label: "عمل قيد المشاهدة".into(),
                    },
                ])));
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Year);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<TasteState>().on_open_journal(move || {
            if let Some(ui) = weak.upgrade() {
                let journal = ui.global::<JournalState>();
                journal.set_summary_text(
                    "مشاهدات مرتبة بالتاريخ مع التقييم والملاحظات".into(),
                );
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Journal);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<TasteState>().on_challenge(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<TasteState>().set_state_text(
                    "تحدي الشهر: حط هدف لهالشهر، مثل 6 أفلام. الحفظ غير مربوط بعد."
                        .into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<TasteState>().on_share(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<TasteState>()
                    .set_state_text("المشاركة غير مربوطة بعد.".into());
            }
        });
    }
    // السنة في موج
    {
        let weak = ui.as_weak();
        ui.global::<YearState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Taste);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<YearState>().on_next(move || {
            if let Some(ui) = weak.upgrade() {
                let year = ui.global::<YearState>();
                let max = year.get_pages().row_count() as i32 - 1;
                year.set_page_index((year.get_page_index() + 1).min(max.max(0)));
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<YearState>().on_prev(move || {
            if let Some(ui) = weak.upgrade() {
                let year = ui.global::<YearState>();
                year.set_page_index((year.get_page_index() - 1).max(0));
            }
        });
    }
    // مذكراتي
    {
        let weak = ui.as_weak();
        ui.global::<JournalState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Taste);
            }
        });
    }
    // التحكم بالشاشة
    {
        let weak = ui.as_weak();
        ui.global::<RemoteState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Settings);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<RemoteState>().on_discover(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<RemoteState>().set_state_text(
                    "اكتشاف الشاشات على الشبكة غير مربوط بعد.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<RemoteState>().on_connect(
            move |_screen: SharedString, _code: SharedString| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<RemoteState>().set_state_text(
                        "الاتصال بالشاشة غير مربوط بعد.".into(),
                    );
                }
            },
        );
    }
    // ملء ذوقي عند فتحه من الإعدادات يتم في fill_taste عبر
    // أول لمسة؛ هنا ملء ابتدائي حتى لا تظهر فارغة.
    fill_taste(ui);
}

