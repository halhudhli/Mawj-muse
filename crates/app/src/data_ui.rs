//! ربط الواجهات بالبيانات الحية: إضافات وكتالوجات رئيسية.
//!
//! الجلب على خيوط خلفية محدودة، والكاش على القرص يُعرض أولاً،
//! والنتائج تعود لخيط الواجهة بـinvoke_from_event_loop. روابط
//! الإضافات قد تحمل سراً في query: تُحفظ في مجلد التطبيق الخاص
//! فقط ولا تُسجَّل أبداً.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core_addons::{parse_catalog_response, AddonEndpoint, InstalledAddon, Manifest};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    AddonItem, AddonsState, AuthState, CatalogRow, HomeState, MainWindow, Phase1Nav,
    Phase1Screen, PosterItem,
};

#[derive(Default)]
struct Store {
    addons: Vec<InstalledAddon>,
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
    let mut rows: Vec<(String, String, Vec<(String, String, String, String)>)> = Vec::new();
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
                            .map(|(id, title, rating, year)| PosterItem {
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

pub fn bind(ui: &MainWindow, data_dir: PathBuf) {
    let shared: Shared = Arc::new(Mutex::new(Store::default()));

    // تنقّل الشريط الجانبي والدخول كضيف.
    let weak = ui.as_weak();
    ui.global::<Phase1Nav>().on_nav_selected(move |id| {
        if let Some(ui) = weak.upgrade() {
            let nav = ui.global::<Phase1Nav>();
            nav.set_nav_id(id.clone());
            nav.set_screen(if id.as_str() == "addons" {
                Phase1Screen::Addons
            } else {
                Phase1Screen::Home
            });
        }
    });
    let weak = ui.as_weak();
    ui.global::<AuthState>().on_continue_guest(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<Phase1Nav>().set_screen(Phase1Screen::Home);
        }
    });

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
