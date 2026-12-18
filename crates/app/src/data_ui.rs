//! ربط الواجهات بالبيانات الحية: إضافات وكتالوجات رئيسية.
//!
//! الجلب على خيوط خلفية محدودة، والكاش على القرص يُعرض أولاً،
//! والنتائج تعود لخيط الواجهة بـinvoke_from_event_loop. روابط
//! الإضافات قد تحمل سراً في query: تُحفظ في مجلد التطبيق الخاص
//! فقط ولا تُسجَّل أبداً.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core_addons::{
    parse_catalog_response, parse_meta_response, parse_stream_response,
    AddonEndpoint, InstalledAddon, Manifest, Resource,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    AddonItem, AddonsState, AuthState, CatalogRow, CastItem, DetailsState,
    EpisodeItem, ExtraRow, HomeState, MainWindow, Phase1Nav, Phase1Screen,
    PosterItem, SourceGroup, SourceItem, StreamsState,
};

#[derive(Default)]
struct Store {
    addons: Vec<InstalledAddon>,
    /// id العمل -> (النوع، العنوان) كما ظهر في الكتالوجات.
    work_types: std::collections::HashMap<String, (String, String)>,
    /// العمل المفتوح حالياً (النوع، id، العنوان).
    current_work: Option<(String, String, String)>,
    /// مصادر قابلة للتشغيل: id المعروض -> رابط مباشر.
    stream_urls: std::collections::HashMap<String, String>,
}

type Shared = Arc<Mutex<Store>>;

fn store_path(dir: &PathBuf) -> PathBuf {
    dir.join("addons-store.txt")
}

/// صيغة الحفظ: سطر لكل إضافة `enabled\tmanifest_url`.
fn save(dir: &PathBuf, store: &Store) {
    let mut text = String::new();
    for addon in &store.addons {
        text.push_str(if addon.enabled { "1\t" } else { "0\t" });
        text.push_str(&addon.endpoint.manifest_url());
        text.push('\n');
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(store_path(dir), text);
}

fn load_saved(dir: &PathBuf) -> Vec<(bool, String)> {
    std::fs::read_to_string(store_path(dir))
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let (flag, url) = line.split_once('\t')?;
                    Some((flag == "1", url.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn addon_items(store: &Store) -> Vec<AddonItem> {
    store
        .addons
        .iter()
        .map(|a| AddonItem {
            id: a.manifest.id.clone().into(),
            name: a.manifest.name.clone().into(),
            description: a.manifest.description.clone().unwrap_or_default().into(),
            version: a.manifest.version.clone().into(),
            logo: Default::default(),
            has_logo: a.manifest.logo.is_some(),
            enabled: a.enabled,
            configurable: a.manifest.behavior_hints.configurable,
            resources_count: a.manifest.resources.len() as i32,
            catalogs_count: a.manifest.catalogs.len() as i32,
        })
        .collect()
}

fn refresh_addons_ui(ui: &MainWindow, store: &Store) {
    let state = ui.global::<AddonsState>();
    state.set_active_count(store.addons.iter().filter(|a| a.enabled).count() as i32);
    state.set_addons(ModelRc::new(VecModel::from(addon_items(store))));
}

/// جلب صفوف كتالوج الرئيسية من الإضافات المفعّلة (كاش أولاً).
fn fetch_home_rows(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.addons.iter().filter(|a| a.enabled).cloned().collect()
    };
    let mut rows: Vec<(String, String, Vec<(String, String, String, String, String)>)> = Vec::new();
    for addon in &addons {
        for catalog in addon.manifest.catalogs.iter().filter(|c| !c.is_search_only()).take(4) {
            if rows.len() >= 8 {
                break;
            }
            let url = addon.endpoint.catalog_url(&catalog.type_, &catalog.id, &[]);
            let Ok((body, _)) = core_net::get_cached(&dir, &url, 6 * 3600) else {
                continue;
            };
            let Ok(metas) = parse_catalog_response(&body) else {
                continue;
            };
            if metas.is_empty() {
                continue;
            }
            let title = if catalog.name.is_empty() {
                addon.manifest.name.clone()
            } else {
                catalog.name.clone()
            };
            let items = metas
                .iter()
                .take(24)
                .map(|m| {
                    (
                        m.id.clone(),
                        if m.type_.is_empty() { catalog.type_.clone() } else { m.type_.clone() },
                        m.name.clone(),
                        m.imdb_rating.map(|r| format!("{r:.1}")).unwrap_or_default(),
                        m.year.map(|y| y.to_string()).unwrap_or_default(),
                    )
                })
                .collect();
            rows.push((
                format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                title,
                items,
            ));
        }
    }
    {
        let mut store = shared.lock().unwrap();
        for (_, _, items) in &rows {
            for (id, type_, title, _, _) in items {
                store
                    .work_types
                    .insert(id.clone(), (type_.clone(), title.clone()));
            }
        }
    }
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            let home = ui.global::<HomeState>();
            home.set_loading(false);
            let rows: Vec<CatalogRow> = rows
                .into_iter()
                .map(|(id, title, items)| CatalogRow {
                    id: id.into(),
                    title: title.into(),
                    show_view_all: true,
                    items: ModelRc::new(VecModel::from(
                        items
                            .into_iter()
                            .map(|(id, _type, title, rating, year)| PosterItem {
                                id: id.into(),
                                title: title.into(),
                                poster: Default::default(),
                                rating_text: rating.into(),
                                year_text: year.into(),
                                rank: 0,
                            })
                            .collect::<Vec<_>>(),
                    )),
                })
                .collect();
            home.set_catalog_rows(ModelRc::new(VecModel::from(rows)));
        }
    });
}

/// فتح صفحة العمل: جلب meta حي من أول إضافة مفعّلة تدعم meta،
/// كاش أولاً، ثم ملء المسرح والحلقات والطاقم.
fn open_work(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>, id: String) {
    let (type_, title, addons) = {
        let mut store = shared.lock().unwrap();
        let (type_, title) = store
            .work_types
            .get(&id)
            .cloned()
            .unwrap_or_else(|| ("movie".into(), String::new()));
        store.current_work = Some((type_.clone(), id.clone(), title.clone()));
        let addons: Vec<InstalledAddon> = store
            .addons
            .iter()
            .filter(|a| a.enabled && a.manifest.has_resource(&Resource::Meta))
            .cloned()
            .collect();
        (type_, title, addons)
    };
    if let Some(ui) = weak.upgrade() {
        let d = ui.global::<DetailsState>();
        d.set_work_id(id.clone().into());
        d.set_title(title.into());
        d.set_loading(true);
        d.set_state_text("".into());
        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
    }
    std::thread::spawn(move || {
        let mut found = None;
        for addon in &addons {
            let url = addon.endpoint.meta_url(&type_, &id);
            if let Ok((body, _)) = core_net::get_cached(&dir, &url, 6 * 3600) {
                if let Ok(meta) = parse_meta_response(&body) {
                    found = Some(meta);
                    break;
                }
            }
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let d = ui.global::<DetailsState>();
                d.set_loading(false);
                match found {
                    Some(meta) => {
                        let p = &meta.preview;
                        d.set_title(p.name.clone().into());
                        d.set_overview(p.description.clone().unwrap_or_default().into());
                        let mut meta_text = String::new();
                        if let Some(r) = p.imdb_rating {
                            meta_text.push_str(&format!("IMDb {r:.1}"));
                        }
                        if !p.genres.is_empty() {
                            if !meta_text.is_empty() { meta_text.push_str(" · "); }
                            meta_text.push_str(&p.genres.join(" · "));
                        }
                        d.set_meta_text(meta_text.into());
                        d.set_kicker_text(
                            p.release_info.clone().unwrap_or_default().into(),
                        );
                        let episodes: Vec<EpisodeItem> = meta
                            .videos
                            .iter()
                            .take(200)
                            .map(|v| EpisodeItem {
                                id: v.id.clone().into(),
                                title: if v.title.is_empty() {
                                    match (v.season, v.episode) {
                                        (Some(s), Some(e)) => format!("S{s} E{e}"),
                                        _ => v.id.clone(),
                                    }
                                } else {
                                    v.title.clone()
                                }
                                .into(),
                                overview: v.overview.clone().unwrap_or_default().into(),
                                meta_text: match (v.season, v.episode) {
                                    (Some(s), Some(e)) => format!("S{s} E{e}"),
                                    _ => String::new(),
                                }
                                .into(),
                                date_text: v.released.clone().unwrap_or_default().into(),
                                still: Default::default(),
                                watched: false,
                                dimmed: !v.available,
                                badge_text: "".into(),
                            })
                            .collect();
                        d.set_show_episodes(!episodes.is_empty());
                        d.set_episodes(ModelRc::new(VecModel::from(episodes)));
                        let cast: Vec<CastItem> = meta
                            .cast
                            .iter()
                            .take(30)
                            .map(|name| CastItem {
                                id: name.clone().into(),
                                name: name.clone().into(),
                                role: "".into(),
                                avatar: Default::default(),
                                has_avatar: false,
                                initial: name.chars().next().unwrap_or('؟').to_string().into(),
                            })
                            .collect();
                        d.set_show_cast(!cast.is_empty());
                        d.set_cast(ModelRc::new(VecModel::from(cast)));
                        let mut extra = Vec::new();
                        if !meta.director.is_empty() {
                            extra.push(ExtraRow {
                                label: "الإخراج".into(),
                                value: meta.director.join("، ").into(),
                            });
                        }
                        if !meta.writer.is_empty() {
                            extra.push(ExtraRow {
                                label: "الكتابة".into(),
                                value: meta.writer.join("، ").into(),
                            });
                        }
                        if let Some(runtime) = &p.runtime {
                            extra.push(ExtraRow {
                                label: "المدة".into(),
                                value: runtime.clone().into(),
                            });
                        }
                        d.set_show_extra(!extra.is_empty());
                        d.set_extra_rows(ModelRc::new(VecModel::from(extra)));
                    }
                    None => d.set_state_text(
                        "تعذّر تحميل بيانات العمل من الإضافات المفعّلة.".into(),
                    ),
                }
            }
        });
    });
}

/// فتح المصادر لعمل/حلقة: جلب stream من كل إضافة مفعّلة تدعمه،
/// مجمّعة باسم الإضافة، والروابط المباشرة قابلة للتشغيل.
fn open_streams(
    dir: PathBuf,
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    type_: String,
    id: String,
    title: String,
) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store
            .addons
            .iter()
            .filter(|a| a.enabled && a.manifest.has_resource(&Resource::Stream))
            .cloned()
            .collect()
    };
    if let Some(ui) = weak.upgrade() {
        let s = ui.global::<StreamsState>();
        s.set_title(title.into());
        s.set_loading(true);
        s.set_state_text("".into());
        s.set_groups(ModelRc::new(VecModel::from(Vec::<SourceGroup>::new())));
        ui.global::<Phase1Nav>().set_screen(Phase1Screen::Streams);
    }
    std::thread::spawn(move || {
        let mut groups: Vec<SourceGroup> = Vec::new();
        let mut urls: Vec<(String, String)> = Vec::new();
        for addon in &addons {
            let url = addon.endpoint.stream_url(&type_, &id);
            let items = core_net::get_text(&url)
                .ok()
                .and_then(|body| parse_stream_response(&body).ok())
                .unwrap_or_default();
            let mut source_items = Vec::new();
            for (i, stream) in items.iter().enumerate() {
                let item_id = format!("{}:{i}", addon.manifest.id);
                if let Some(direct) = &stream.url {
                    urls.push((item_id.clone(), direct.clone()));
                }
                let text = stream
                    .title
                    .clone()
                    .or_else(|| stream.description.clone())
                    .or_else(|| stream.name.clone())
                    .unwrap_or_default();
                source_items.push(SourceItem {
                    id: item_id.into(),
                    badge_text: stream.name.clone().unwrap_or_default().into(),
                    resolution_text: "".into(),
                    lines: ModelRc::new(VecModel::from(
                        text.lines().take(4).map(SharedString::from).collect::<Vec<_>>(),
                    )),
                    ready: stream.url.is_some(),
                });
            }
            if !source_items.is_empty() {
                groups.push(SourceGroup {
                    id: addon.manifest.id.clone().into(),
                    title: addon.manifest.name.clone().into(),
                    loading: false,
                    state_text: "".into(),
                    items: ModelRc::new(VecModel::from(source_items)),
                });
            }
        }
        {
            let mut store = shared.lock().unwrap();
            store.stream_urls = urls.into_iter().collect();
        }
        let empty = groups.is_empty();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let s = ui.global::<StreamsState>();
                s.set_loading(false);
                if empty {
                    s.set_state_text("لا توجد مصادر متاحة من الإضافات المفعّلة.".into());
                }
                s.set_groups(ModelRc::new(VecModel::from(groups)));
            }
        });
    });
}

pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    let shared: Shared = Arc::new(Mutex::new(Store::default()));

    // تنقّل الشريط الجانبي والدخول كضيف.
    let weak = ui.as_weak();
    ui.global::<Phase1Nav>().on_nav_selected(move |id| {
        if let Some(ui) = weak.upgrade() {
            let nav = ui.global::<Phase1Nav>();
            nav.set_nav_id(id.clone());
            nav.set_screen(match id.as_str() {
                "addons" => Phase1Screen::Addons,
                "library" | "lists" => Phase1Screen::Library,
                "search" => Phase1Screen::Search,
                "livetv" => Phase1Screen::Livetv,
                "settings" => Phase1Screen::Settings,
                _ => Phase1Screen::Home,
            });
        }
    });
    let weak = ui.as_weak();
    ui.global::<AuthState>().on_continue_guest(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
        }
    });


    // فتح عمل من الرئيسية والمصادر والتشغيل الفعلي.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        let open = move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        };
        let open2 = open.clone();
        ui.global::<HomeState>().on_poster_opened(open);
        ui.global::<HomeState>().on_hero_opened(open2);
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_back(move || {
            if let Some(ui) = weak2.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_play(move || {
            let current = shared2.lock().unwrap().current_work.clone();
            if let Some((type_, id, title)) = current {
                open_streams(dir2.clone(), shared2.clone(), weak2.clone(), type_, id, title);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_episode_opened(move |episode_id: SharedString| {
            let current = shared2.lock().unwrap().current_work.clone();
            if let Some((_, _, title)) = current {
                open_streams(
                    dir2.clone(),
                    shared2.clone(),
                    weak2.clone(),
                    "series".into(),
                    episode_id.to_string(),
                    title,
                );
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<StreamsState>().on_back(move || {
            if let Some(ui) = weak2.upgrade() {
                ui.global::<Phase1Nav>().set_screen(Phase1Screen::Details);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let weak2 = ui.as_weak();
        ui.global::<StreamsState>().on_source_opened(move |id: SharedString| {
            let url = shared2.lock().unwrap().stream_urls.get(id.as_str()).cloned();
            if let Some(url) = url {
                crate::jni_player::set_video_visible(true);
                crate::jni_player::play_source(
                    &url,
                    0.0,
                    feat_player::EngineSetting::Auto,
                    feat_player::ImageEnhancements::default(),
                );
                if let Some(ui) = weak2.upgrade() {
                    ui.set_show_player(true);
                }
            }
        });
    }

    // تثبيت إضافة: جلب مانيفست حي ثم حفظ وتحديث رئيسية.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>().on_install(move |url: SharedString| {
            let shared = shared.clone();
            let dir = dir.clone();
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = (|| -> Result<InstalledAddon, String> {
                    let endpoint = AddonEndpoint::normalize(url.as_str())
                        .map_err(|e| e.to_string())?;
                    let body = core_net::get_text(&endpoint.manifest_url())
                        .map_err(|e| e.to_string())?;
                    let manifest = Manifest::parse(&body).map_err(|e| e.to_string())?;
                    Ok(InstalledAddon {
                        endpoint,
                        manifest,
                        enabled: true,
                    })
                })();
                let weak2 = weak.clone();
                let shared2 = shared.clone();
                let dir2 = dir.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak2.upgrade() {
                        let state = ui.global::<AddonsState>();
                        state.set_installing(false);
                        match result {
                            Ok(addon) => {
                                {
                                    let mut store = shared2.lock().unwrap();
                                    store
                                        .addons
                                        .retain(|a| a.manifest.id != addon.manifest.id);
                                    store.addons.push(addon);
                                    save(&dir2, &store);
                                    refresh_addons_ui(&ui, &store);
                                }
                                state.set_error_text("".into());
                                state.set_install_url("".into());
                                let shared3 = shared2.clone();
                                let dir3 = dir2.clone();
                                let weak3 = ui.as_weak();
                                std::thread::spawn(move || {
                                    fetch_home_rows(dir3, shared3, weak3)
                                });
                            }
                            Err(msg) => state.set_error_text(msg.into()),
                        }
                    }
                });
            });
        });
    }

    // تفعيل/تعطيل وحذف.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>()
            .on_toggle_addon(move |id: SharedString, enabled: bool| {
                let mut store = shared.lock().unwrap();
                for addon in store.addons.iter_mut() {
                    if addon.manifest.id == id.as_str() {
                        addon.enabled = enabled;
                    }
                }
                save(&dir, &store);
                if let Some(ui) = weak.upgrade() {
                    refresh_addons_ui(&ui, &store);
                }
            });
    }
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        ui.global::<AddonsState>()
            .on_delete_addon(move |id: SharedString| {
                let mut store = shared.lock().unwrap();
                store.addons.retain(|a| a.manifest.id != id.as_str());
                save(&dir, &store);
                if let Some(ui) = weak.upgrade() {
                    refresh_addons_ui(&ui, &store);
                }
            });
    }

    // إقلاع: استعادة الإضافات المحفوظة من الكاش/الشبكة بالخلفية.
    {
        let shared = shared.clone();
        let dir = data_dir.clone();
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let mut saved = load_saved(&dir);
            if saved.is_empty() {
                // افتراضيات موج: Cinemeta تُزرع مرة، وOpenSubtitles
                // v3 Pro عربي دائماً (بطاقة تحقق موج).
                saved = vec![
                    (true, "https://v3-cinemeta.strem.io/manifest.json".to_owned()),
                    (true, "https://opensubtitlesv3-pro.dexter21767.com/eyJsYW5ncyI6WyJhcmFiaWMiXSwic291cmNlIjoiYWxsIiwiYWlUcmFuc2xhdGVkIjp0cnVlLCJhdXRvQWRqdXN0bWVudCI6ZmFsc2V9/manifest.json".to_owned()),
                ];
            }
            // مزامنة: إضافات الحساب إن وُجدت جلسة.
            for item in crate::auth_ui::pull_addon_urls() {
                if !saved.iter().any(|(_, u)| u == &item.1) {
                    saved.push(item);
                }
            }
            for (enabled, url) in saved {
                let Ok(endpoint) = AddonEndpoint::normalize(&url) else {
                    continue;
                };
                let Ok((body, _)) =
                    core_net::get_cached(&dir, &endpoint.manifest_url(), 24 * 3600)
                else {
                    continue;
                };
                let Ok(manifest) = Manifest::parse(&body) else {
                    continue;
                };
                shared.lock().unwrap().addons.push(InstalledAddon {
                    endpoint,
                    manifest,
                    enabled,
                });
            }
            let weak2 = weak.clone();
            let shared2 = shared.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak2.upgrade() {
                    let store = shared2.lock().unwrap();
                    refresh_addons_ui(&ui, &store);
                }
            });
            fetch_home_rows(dir, shared, weak);
        });
    }
}
