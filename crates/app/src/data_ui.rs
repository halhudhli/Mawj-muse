//! ربط الواجهات بالبيانات الحية: إضافات وكتالوجات رئيسية.
//!
//! الجلب على خيوط خلفية محدودة، والكاش على القرص يُعرض أولاً،
//! والنتائج تعود لخيط الواجهة بـinvoke_from_event_loop. روابط
//! الإضافات قد تحمل سراً في query: تُحفظ في مجلد التطبيق الخاص
//! فقط ولا تُسجَّل أبداً.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core_addons::{parse_catalog_response, AddonEndpoint, InstalledAddon, Manifest};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::images::{load_images, ImageRequest, PixelBuffer};
use crate::{
    AddonItem, AddonsState, AuthState, CatalogRow, HeroItem, HomeState, MainWindow,
    Phase1Nav, Phase1Screen, PosterItem,
};

/// عنصر صف رئيسية ببياناته الخام؛ الصورة تُطلب برابطها وتُركَّب
/// من كاش الذاكرة عند كل إعادة بناء نموذج.
struct HomeItemData {
    id: String,
    title: String,
    rating: String,
    year: String,
    poster_url: Option<String>,
}

struct HomeRowData {
    id: String,
    title: String,
    items: Vec<HomeItemData>,
}

struct HeroData {
    id: String,
    title: String,
    kicker: String,
    meta: String,
    overview: String,
    backdrop_url: Option<String>,
}

#[derive(Default)]
struct Store {
    addons: Vec<InstalledAddon>,
    home_rows: Vec<HomeRowData>,
    hero: Vec<HeroData>,
    /// كاش ذاكرة للصور المفكوكة بمفتاح ImageRequest::key.
    images: HashMap<String, PixelBuffer>,
}

impl Store {
    fn image(&self, request: &ImageRequest) -> slint::Image {
        self.images
            .get(&request.key())
            .map(|buffer| slint::Image::from_rgba8(buffer.clone()))
            .unwrap_or_default()
    }

    fn insert_images(&mut self, batch: HashMap<String, PixelBuffer>) {
        // سقف ذاكرة تقريبي: عند التجاوز نفرّغ الكل (النماذج الحالية
        // تحمل نسخها عبر Slint) بدل نمو بلا حد عبر التحديثات.
        if self.images.len() + batch.len() > 384 {
            self.images.clear();
        }
        self.images.extend(batch);
    }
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
        .map(|a| {
            // has_logo فقط إن فُكّ اللوجو فعلاً؛ وإلا حرف بديل في
            // الواجهة (لوجو SVG مثلاً لا يفكّه image فيبقى حرفاً).
            let logo_request = a.manifest.logo.clone().map(ImageRequest::logo);
            let has_logo = logo_request
                .as_ref()
                .is_some_and(|r| store.images.contains_key(&r.key()));
            AddonItem {
                id: a.manifest.id.clone().into(),
                name: a.manifest.name.clone().into(),
                description: a.manifest.description.clone().unwrap_or_default().into(),
                version: a.manifest.version.clone().into(),
                logo: logo_request
                    .as_ref()
                    .map(|r| store.image(r))
                    .unwrap_or_default(),
                has_logo,
                enabled: a.enabled,
                configurable: a.manifest.behavior_hints.configurable,
                resources_count: a.manifest.resources.len() as i32,
                catalogs_count: a.manifest.catalogs.len() as i32,
            }
        })
        .collect()
}

fn refresh_addons_ui(ui: &MainWindow, store: &Store) {
    let state = ui.global::<AddonsState>();
    state.set_active_count(store.addons.iter().filter(|a| a.enabled).count() as i32);
    state.set_addons(ModelRc::new(VecModel::from(addon_items(store))));
}

/// إعادة بناء نماذج الرئيسية (Hero + صفوف) من البيانات وكاش
/// الذاكرة؛ تُستدعى مرة لكل دفعة صور لا مرة لكل صورة.
fn refresh_home_ui(ui: &MainWindow, store: &Store) {
    let home = ui.global::<HomeState>();
    home.set_loading(false);
    let hero: Vec<HeroItem> = store
        .hero
        .iter()
        .map(|h| HeroItem {
            id: h.id.clone().into(),
            title: h.title.clone().into(),
            kicker_text: h.kicker.clone().into(),
            meta_text: h.meta.clone().into(),
            overview: h.overview.clone().into(),
            backdrop: h
                .backdrop_url
                .clone()
                .map(|url| store.image(&ImageRequest::backdrop(url)))
                .unwrap_or_default(),
        })
        .collect();
    home.set_hero_items(ModelRc::new(VecModel::from(hero)));
    let rows: Vec<CatalogRow> = store
        .home_rows
        .iter()
        .map(|row| CatalogRow {
            id: row.id.clone().into(),
            title: row.title.clone().into(),
            show_view_all: true,
            items: ModelRc::new(VecModel::from(
                row.items
                    .iter()
                    .map(|item| PosterItem {
                        id: item.id.clone().into(),
                        title: item.title.clone().into(),
                        poster: item
                            .poster_url
                            .clone()
                            .map(|url| store.image(&ImageRequest::poster(url)))
                            .unwrap_or_default(),
                        rating_text: item.rating.clone().into(),
                        year_text: item.year.clone().into(),
                        rank: 0,
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    home.set_catalog_rows(ModelRc::new(VecModel::from(rows)));
}

/// طلب صور غير موجودة في كاش الذاكرة؛ كل دفعة (كاش قرص ثم شبكة)
/// تصل مرة واحدة فتُدخل وتعيد بناء النموذج مرة واحدة.
fn request_images(
    dir: PathBuf,
    shared: Shared,
    weak: slint::Weak<MainWindow>,
    requests: Vec<ImageRequest>,
    rebuild: fn(&MainWindow, &Store),
) {
    let requests: Vec<ImageRequest> = {
        let store = shared.lock().unwrap();
        requests
            .into_iter()
            .filter(|r| !store.images.contains_key(&r.key()))
            .collect()
    };
    if requests.is_empty() {
        return;
    }
    load_images(dir, requests, move |batch| {
        let shared = shared.clone();
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let mut store = shared.lock().unwrap();
                store.insert_images(batch);
                rebuild(&ui, &store);
            }
        });
    });
}

/// لوجوهات الإضافات الحالية (كاش أولاً عبر request_images).
fn request_addon_logos(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let requests: Vec<ImageRequest> = {
        let store = shared.lock().unwrap();
        store
            .addons
            .iter()
            .filter_map(|a| a.manifest.logo.clone())
            .map(ImageRequest::logo)
            .collect()
    };
    request_images(dir, shared, weak, requests, refresh_addons_ui);
}

/// جلب صفوف كتالوج الرئيسية من الإضافات المفعّلة (كاش أولاً)،
/// واشتقاق Hero من أوائل الأعمال ذات خلفية (أو بوستر عند غيابها).
/// الصور تُطلب بعد عرض النصوص: كاش قرص فوراً ثم تحديث خلفي،
/// وكل دفعة تعيد بناء النموذج مرة واحدة.
fn fetch_home_rows(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.addons.iter().filter(|a| a.enabled).cloned().collect()
    };
    let mut rows: Vec<HomeRowData> = Vec::new();
    let mut hero: Vec<HeroData> = Vec::new();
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
            for m in metas.iter().take(24) {
                if hero.len() >= 5 || hero.iter().any(|h| h.id == m.id) {
                    continue;
                }
                let Some(backdrop_url) = m.background.clone().or_else(|| m.poster.clone())
                else {
                    continue;
                };
                let mut meta_parts: Vec<String> = Vec::new();
                if let Some(rating) = m.imdb_rating {
                    meta_parts.push(format!("\u{2605} {rating:.1}"));
                }
                if let Some(year) = m.year {
                    meta_parts.push(year.to_string());
                }
                meta_parts.push(match m.type_.as_str() {
                    "movie" => "فيلم".to_owned(),
                    "series" => "مسلسل".to_owned(),
                    other => other.to_owned(),
                });
                hero.push(HeroData {
                    id: m.id.clone(),
                    title: m.name.clone(),
                    kicker: m.genres.iter().take(3).cloned().collect::<Vec<_>>().join(" · "),
                    meta: meta_parts.join(" • "),
                    overview: m.description.clone().unwrap_or_default(),
                    backdrop_url: Some(backdrop_url),
                });
            }
            let items = metas
                .iter()
                .take(24)
                .map(|m| HomeItemData {
                    id: m.id.clone(),
                    title: m.name.clone(),
                    rating: m.imdb_rating.map(|r| format!("{r:.1}")).unwrap_or_default(),
                    year: m.year.map(|y| y.to_string()).unwrap_or_default(),
                    poster_url: m.poster.clone(),
                })
                .collect();
            rows.push(HomeRowData {
                id: format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                title,
                items,
            });
        }
    }
    // طلبات الصور: Hero أولاً (أولوية العرض)، ثم بوسترات الصفوف.
    let mut requests: Vec<ImageRequest> = hero
        .iter()
        .filter_map(|h| h.backdrop_url.clone())
        .map(ImageRequest::backdrop)
        .collect();
    for row in &rows {
        for item in &row.items {
            if let Some(url) = &item.poster_url {
                requests.push(ImageRequest::poster(url.clone()));
            }
        }
    }
    {
        let mut store = shared.lock().unwrap();
        store.home_rows = rows;
        store.hero = hero;
    }
    let weak2 = weak.clone();
    let shared2 = shared.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak2.upgrade() {
            let store = shared2.lock().unwrap();
            refresh_home_ui(&ui, &store);
        }
    });
    request_images(dir, shared, weak, requests, refresh_home_ui);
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
                                request_addon_logos(
                                    dir2.clone(),
                                    shared2.clone(),
                                    ui.as_weak(),
                                );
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
            request_addon_logos(dir.clone(), shared.clone(), weak.clone());
            fetch_home_rows(dir, shared, weak);
        });
    }
}
