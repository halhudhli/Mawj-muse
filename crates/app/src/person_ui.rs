//! ربط رفيق موج (1.5) وصفحة الممثل (1.6) وصفحة القناة (1.7).
//! الرفيق يسأل Gemini بمفتاح المستخدم المحفوظ مشفّراً؛ بلا
//! مفتاح يوجّه إلى الإعدادات ولا يُخترع جواب.

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    CompanyState, CompanionState, DetailsState, MainWindow, PersonState,
    Phase1Nav, Phase1Screen, PosterItem,
};

fn ask_companion(ui: &MainWindow, question: String) {
    let title = ui.global::<DetailsState>().get_title().to_string();
    let state = ui.global::<CompanionState>();
    if question.trim().is_empty() {
        return;
    }
    let Some(key) = crate::secrets::gemini_key() else {
        state.set_answer(
            "رفيق موج يحتاج مفتاح Gemini. يُدخل المفتاح من الإعدادات ثم يُعاد السؤال."
                .into(),
        );
        return;
    };
    state.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let config = core_services::gemini::GeminiConfig {
            enabled: true,
            ..core_services::gemini::GeminiConfig::default()
        };
        let prompt = format!(
            "أنت رفيق موج، مساعد داخل صفحة العمل «{title}». أجب بالعربية الفصحى بصيغة المجهول، باختصار، ودون حرق للأحداث إلا إذا طُلب شرح النهاية صراحة. السؤال: {question}"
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
            .and_then(|text| core_addons::json::Json::parse(&text).ok())
            .and_then(|root| core_services::gemini::parse_text(&root))
            .unwrap_or_else(|| {
                "تعذّر الاتصال بـ Gemini. يُرجى التأكد من الإنترنت ومن صحة المفتاح."
                    .to_owned()
            });
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let state = ui.global::<CompanionState>();
                state.set_busy(false);
                state.set_answer(answer.into());
            }
        });
    });
}

pub fn bind(ui: &MainWindow) {
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_companion(move || {
            if let Some(ui) = weak.upgrade() {
                let title = ui.global::<DetailsState>().get_title();
                let state = ui.global::<CompanionState>();
                state.set_work_title(title);
                state.set_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_close(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanionState>().set_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_chip(move |label: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_companion(&ui, label.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_submit(move |q: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ask_companion(&ui, q.to_string());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_voice(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanionState>().set_answer(
                    "السؤال بالصوت غير مربوط بعد؛ يُكتب السؤال في الحقل.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanionState>().on_change_key(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanionState>().set_open(false);
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Settings);
            }
        });
    }
    // صفحة الممثل من طاقم العمل.
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_cast_opened(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let details = ui.global::<DetailsState>();
            let cast = details.get_cast();
            let mut found = None;
            for i in 0..cast.row_count() {
                if let Some(item) = cast.row_data(i) {
                    if item.id == id {
                        found = Some(item);
                        break;
                    }
                }
            }
            let Some(item) = found else { return };
            let person = ui.global::<PersonState>();
            person.set_name(item.name.clone());
            person.set_latin_name("".into());
            person.set_photo(item.avatar);
            person.set_has_photo(item.has_avatar);
            person.set_initial(item.initial);
            let mut chips = vec!["🎭 ممثل".to_owned()];
            if !item.role.is_empty() {
                chips.push(format!("بدور {}", item.role));
            }
            person.set_chips(ModelRc::new(VecModel::from(
                chips.into_iter().map(SharedString::from).collect::<Vec<_>>(),
            )));
            person.set_bio("".into());
            person.set_following(false);
            person.set_state_text(
                "السيرة والأعمال الكاملة تصل من TMDB عند حفظ مفتاحه في الإعدادات.".into(),
            );
            let known = if details.get_has_poster() {
                vec![PosterItem {
                    id: details.get_work_id(),
                    title: details.get_title(),
                    poster: details.get_poster(),
                    rating_text: "".into(),
                    year_text: "".into(),
                    rank: 0,
                }]
            } else {
                Vec::new()
            };
            person.set_known_for(ModelRc::new(VecModel::from(known)));
            person.set_collaborators(ModelRc::new(VecModel::from(
                Vec::<SharedString>::new(),
            )));
            person.set_moods(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Person);
        });
    }
    // صفحة القناة/الشركة.
    {
        let weak = ui.as_weak();
        ui.global::<DetailsState>().on_company_opened(move |id: SharedString| {
            let Some(ui) = weak.upgrade() else { return };
            let details = ui.global::<DetailsState>();
            let mut found = None;
            for model in [details.get_channels(), details.get_production()] {
                for i in 0..model.row_count() {
                    if let Some(item) = model.row_data(i) {
                        if item.id == id {
                            found = Some(item);
                        }
                    }
                }
            }
            let Some(item) = found else { return };
            let company = ui.global::<CompanyState>();
            company.set_name(item.name);
            company.set_chips(ModelRc::new(VecModel::from(vec![SharedString::from(
                item.kind_text,
            )])));
            company.set_progress(0.0);
            company.set_progress_text(
                "من بين أشهر 60 عملاً لها — يُضغط لعرض ما شوهد وما لم يُشاهَد".into(),
            );
            company.set_state_text(
                "الحمض النووي والحقب والأيقونات تصل من TMDB عند حفظ مفتاحه في الإعدادات."
                    .into(),
            );
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Company);
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_follow(move || {
            if let Some(ui) = weak.upgrade() {
                let person = ui.global::<PersonState>();
                person.set_following(!person.get_following());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_poster_opened(move |_id: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<PersonState>().on_twin(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<PersonState>().set_state_text(
                    "توأم الذوق يحتاج سجل مشاهدة مكتملاً من الحساب.".into(),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_era_opened(move |_id: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<CompanyState>()
                    .set_state_text("تصفية الحقبة تصل مع بيانات TMDB.".into());
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.global::<CompanyState>().on_poster_opened(move |_id: SharedString| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
}
