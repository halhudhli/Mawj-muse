//! ربط الواجهات بالبيانات الحية: إضافات وكتالوجات رئيسية.
//!
//! الجلب على خيوط خلفية محدودة، والكاش على القرص يُعرض أولاً،
//! والنتائج تعود لخيط الواجهة بـinvoke_from_event_loop. روابط
//! الإضافات قد تحمل سراً في query: تُحفظ في مجلد التطبيق الخاص
//! فقط ولا تُسجَّل أبداً.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use core_addons::{
    parse_catalog_response, parse_meta_response, parse_stream_response,
    AddonEndpoint, InstalledAddon, Manifest, Resource,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::images::{load_images, ImageRequest, PixelBuffer};
use crate::{
    AddonItem, AddonsState, AuthState, CatalogRow, CastItem, ChannelItem,
    ContinueItem, DetailsState, EpisodeItem, ExtraRow, HeroItem, HomeState,
    HubEntryItem,
    LibraryState, LiveTvState, MainWindow, ModeItem, PartyState, Phase1Nav,
    Phase1Screen,
    PosterItem, SearchState, SettingsState, SourceGroup, SourceItem,
    StreamsState, SwitchItem,
};

/// عنصر صف رئيسية ببياناته الخام؛ الصورة تُطلب برابطها وتُركَّب
/// من كاش الذاكرة عند كل إعادة بناء نموذج.
struct HomeItemData {
    id: String,
    type_: String,
    title: String,
    rating: String,
    year: String,
    poster_url: Option<String>,
    /// خلفية Hero لهذا العمل: background وإلا poster.
    backdrop_url: Option<String>,
}

struct HomeRowData {
    id: String,
    title: String,
    items: Vec<HomeItemData>,
}

/// عنصر Hero ببياناته الخام (نصوصه كما كانت تُبنى قبل الصور).
struct HeroData {
    id: String,
    title: String,
    meta: String,
    backdrop_url: Option<String>,
}

#[derive(Default)]
struct Store {
    addons: Vec<InstalledAddon>,
    home_rows: Vec<HomeRowData>,
    hero: Vec<HeroData>,
    /// كاش ذاكرة للصور المفكوكة بمفتاح ImageRequest::key.
    images: HashMap<String, PixelBuffer>,
    /// id العمل -> (النوع، العنوان) كما ظهر في الكتالوجات.
    work_types: std::collections::HashMap<String, (String, String)>,
    /// العمل المفتوح حالياً (النوع، id، العنوان).
    current_work: Option<(String, String, String)>,
    /// مصادر قابلة للتشغيل: id المعروض -> رابط مباشر.
    stream_urls: std::collections::HashMap<String, String>,
    /// المكتبة المحلية: (النوع، id، العنوان) بترتيب الإضافة.
    library: Vec<(String, String, String)>,
    /// قنوات البث: id المعروض -> رابط القناة.
    channel_urls: std::collections::HashMap<String, String>,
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
/// الذاكرة؛ تُستدعى مرة لكل دفعة صور لا مرة لكل صورة. النصوص
/// والترتيب كما كانا قبل ربط الصور؛ الصورة من الكاش أو فارغة
/// (placeholder في الواجهة) حتى تصل دفعتها.
fn refresh_home_ui(ui: &MainWindow, store: &Store) {
    let home = ui.global::<HomeState>();
    home.set_loading(false);
    let hero: Vec<HeroItem> = store
        .hero
        .iter()
        .map(|h| HeroItem {
            id: h.id.clone().into(),
            title: h.title.clone().into(),
            kicker_text: "".into(),
            meta_text: h.meta.clone().into(),
            overview: "".into(),
            backdrop: h
                .backdrop_url
                .clone()
                .map(|url| store.image(&ImageRequest::backdrop(url)))
                .unwrap_or_default(),
        })
        .collect();
    home.set_show_hero(!hero.is_empty());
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

/// جلب صفوف كتالوج الرئيسية من الإضافات المفعّلة (كاش أولاً).
/// النصوص تُعرض أولاً، ثم تُطلب الصور (خلفيات Hero ثم بوسترات
/// الصفوف): كاش قرص فوراً ثم تحديث خلفي، وكل دفعة تعيد بناء
/// النموذج مرة واحدة.
fn fetch_home_rows(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.addons.iter().filter(|a| a.enabled).cloned().collect()
    };
    let mut rows: Vec<HomeRowData> = Vec::new();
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
                .map(|m| HomeItemData {
                    id: m.id.clone(),
                    type_: if m.type_.is_empty() {
                        catalog.type_.clone()
                    } else {
                        m.type_.clone()
                    },
                    title: m.name.clone(),
                    rating: m.imdb_rating.map(|r| format!("{r:.1}")).unwrap_or_default(),
                    year: m.year.map(|y| y.to_string()).unwrap_or_default(),
                    poster_url: m.poster.clone(),
                    backdrop_url: m.background.clone().or_else(|| m.poster.clone()),
                })
                .collect();
            rows.push(HomeRowData {
                id: format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                title,
                items,
            });
        }
    }
    // Hero: حتى 8 عناصر من صفوف الكتالوج بلا تكرار (كما كان).
    let mut seen: Vec<String> = Vec::new();
    let mut hero: Vec<HeroData> = Vec::new();
    for row in &rows {
        for item in &row.items {
            if hero.len() >= 8 || seen.contains(&item.id) {
                continue;
            }
            seen.push(item.id.clone());
            hero.push(HeroData {
                id: item.id.clone(),
                title: item.title.clone(),
                meta: [item.rating.clone(), item.year.clone()]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                backdrop_url: item.backdrop_url.clone(),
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
        for row in &rows {
            for item in &row.items {
                store
                    .work_types
                    .insert(item.id.clone(), (item.type_.clone(), item.title.clone()));
            }
        }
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
        let mut groups: Vec<(String, String, Vec<(String, String, Vec<String>, bool)>)> = Vec::new();
        let mut urls: Vec<(String, String)> = Vec::new();
        for addon in &addons {
            let url = addon.endpoint.stream_url(&type_, &id);
            let items = core_net::get_text(&url)
                .ok()
                .and_then(|body| parse_stream_response(&body).ok())
                .unwrap_or_default();
            let mut source_items: Vec<(String, String, Vec<String>, bool)> = Vec::new();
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
                source_items.push((
                    item_id,
                    stream.name.clone().unwrap_or_default(),
                    text.lines().take(4).map(str::to_owned).collect(),
                    stream.url.is_some(),
                ));
            }
            if !source_items.is_empty() {
                groups.push((
                    addon.manifest.id.clone(),
                    addon.manifest.name.clone(),
                    source_items,
                ));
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
                let groups: Vec<SourceGroup> = groups.into_iter().map(|(id, title, items)| {
                    SourceGroup {
                        id: id.into(), title: title.into(), loading: false,
                        state_text: "".into(),
                        items: ModelRc::new(VecModel::from(items.into_iter()
                            .map(|(id, badge, lines, ready)| SourceItem {
                                id: id.into(), badge_text: badge.into(),
                                resolution_text: "".into(),
                                lines: ModelRc::new(VecModel::from(
                                    lines.into_iter().map(SharedString::from)
                                        .collect::<Vec<_>>())),
                                ready,
                            }).collect::<Vec<_>>())),
                    }
                }).collect();
                s.set_groups(ModelRc::new(VecModel::from(groups)));
            }
        });
    });
}

fn library_path(dir: &PathBuf) -> PathBuf { dir.join("library.txt") }

fn save_library(dir: &PathBuf, store: &Store) {
    let text: String = store.library.iter()
        .map(|(t, id, title)| format!("{t}\t{id}\t{title}\n")).collect();
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(library_path(dir), text);
}

fn load_library(dir: &PathBuf) -> Vec<(String, String, String)> {
    std::fs::read_to_string(library_path(dir)).map(|text| {
        text.lines().filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            Some((parts.next()?.to_owned(), parts.next()?.to_owned(),
                  parts.next().unwrap_or_default().to_owned()))
        }).collect()
    }).unwrap_or_default()
}

fn refresh_library_ui(ui: &MainWindow, store: &Store) {
    let state = ui.global::<LibraryState>();
    state.set_title("المكتبة".into());
    state.set_empty(store.library.is_empty());
    state.set_in_library_text(store.library.len().to_string().into());
    let mut shelves: Vec<CatalogRow> = Vec::new();
    for (type_, label) in [("series", "مسلسلات"), ("movie", "أفلام")] {
        let items: Vec<PosterItem> = store.library.iter()
            .filter(|(t, _, _)| t == type_)
            .map(|(_, id, title)| PosterItem {
                id: id.clone().into(), title: title.clone().into(),
                poster: Default::default(), rating_text: "".into(),
                year_text: "".into(), rank: 0,
            }).collect();
        if !items.is_empty() {
            shelves.push(CatalogRow {
                id: type_.into(),
                title: format!("{label} · {}", items.len()).into(),
                show_view_all: false,
                items: ModelRc::new(VecModel::from(items)),
            });
        }
    }
    let grid: Vec<PosterItem> = store.library.iter().map(|(_, id, title)| PosterItem {
        id: id.clone().into(), title: title.clone().into(),
        poster: Default::default(), rating_text: "".into(),
        year_text: "".into(), rank: 0,
    }).collect();
    state.set_grid_items(ModelRc::new(VecModel::from(grid)));
    state.set_shelves(ModelRc::new(VecModel::from(shelves)));
}

/// بحث حي: كتالوجات الإضافات ذات extra بحث، صف لكل كتالوج.
fn run_search(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>, query: String) {
    let addons: Vec<InstalledAddon> = {
        let store = shared.lock().unwrap();
        store.addons.iter().filter(|a| a.enabled).cloned().collect()
    };
    if let Some(ui) = weak.upgrade() {
        let s = ui.global::<SearchState>();
        s.set_loading(true);
        s.set_state_text("".into());
    }
    std::thread::spawn(move || {
        let mut rows: Vec<(String, String, Vec<(String, String, String, String)>)> = Vec::new();
        let mut types: Vec<(String, String, String)> = Vec::new();
        for addon in &addons {
            for catalog in addon.manifest.catalogs.iter()
                .filter(|c| c.extra_named("search").is_some()).take(4) {
                let url = addon.endpoint.catalog_url(
                    &catalog.type_, &catalog.id,
                    &[("search".to_owned(), query.clone())]);
                let Ok(body) = core_net::get_text(&url) else { continue };
                let Ok(metas) = parse_catalog_response(&body) else { continue };
                if metas.is_empty() { continue; }
                let items: Vec<(String, String, String, String)> =
                    metas.iter().take(24).map(|m| {
                        types.push((m.id.clone(),
                            if m.type_.is_empty() { catalog.type_.clone() } else { m.type_.clone() },
                            m.name.clone()));
                        (m.id.clone(), m.name.clone(),
                         m.imdb_rating.map(|r| format!("{r:.1}")).unwrap_or_default(),
                         m.year.map(|y| y.to_string()).unwrap_or_default())
                    }).collect();
                rows.push((
                    format!("{}:{}:{}", addon.manifest.id, catalog.type_, catalog.id),
                    format!("{} - {}", addon.manifest.name, catalog.name),
                    items,
                ));
            }
        }
        {
            let mut store = shared.lock().unwrap();
            for (id, type_, title) in types {
                store.work_types.insert(id, (type_, title));
            }
            // سجل البحث محلياً.
            let path = dir.join("recent-search.txt");
            let mut recent: Vec<String> = std::fs::read_to_string(&path)
                .map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default();
            recent.retain(|q| q != &query);
            recent.insert(0, query.clone());
            recent.truncate(10);
            let _ = std::fs::write(&path, recent.join("\n"));
        }
        let empty = rows.is_empty();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let s = ui.global::<SearchState>();
                s.set_loading(false);
                if empty {
                    s.set_state_text("لا توجد نتائج من الإضافات المفعّلة.".into());
                }
                let rows: Vec<CatalogRow> = rows.into_iter().map(|(id, title, items)| {
                    CatalogRow {
                        id: id.into(), title: title.into(), show_view_all: false,
                        items: ModelRc::new(VecModel::from(items.into_iter()
                            .map(|(id, title, rating, year)| PosterItem {
                                id: id.into(), title: title.into(),
                                poster: Default::default(),
                                rating_text: rating.into(), year_text: year.into(),
                                rank: 0,
                            }).collect::<Vec<_>>())),
                    }
                }).collect();
                s.set_result_rows(ModelRc::new(VecModel::from(rows)));
            }
        });
    });
}

/// بث مباشر: قائمة M3U من رابط محفوظ محلياً (livetv-url.txt)
/// إن وُجد؛ القنوات تُفتح بالمشغّل نفسه.
fn load_livetv(dir: PathBuf, shared: Shared, weak: slint::Weak<MainWindow>) {
    std::thread::spawn(move || {
        let url = std::fs::read_to_string(dir.join("livetv-url.txt"))
            .map(|t| t.trim().to_owned()).unwrap_or_default();
        let mut channels: Vec<(String, String, String)> = Vec::new();
        let mut urls: Vec<(String, String)> = Vec::new();
        let mut state_text = String::new();
        if url.is_empty() {
            state_text = "لا توجد قائمة بث محفوظة بعد.".into();
        } else {
            match core_net::get_cached(&dir, &url, 3600) {
                Ok((body, _)) => {
                    let playlist = core_livetv::parse_m3u(&body);
                    for (i, ch) in playlist.channels.iter().take(500).enumerate() {
                        let id = format!("ch{i}");
                        urls.push((id.clone(), ch.url.clone()));
                        channels.push((id, ch.name.clone(),
                            ch.group.clone().unwrap_or_default()));
                    }
                    if channels.is_empty() {
                        state_text = "القائمة فارغة أو غير صالحة.".into();
                    }
                }
                Err(_) => state_text = "تعذّر تحميل قائمة البث.".into(),
            }
        }
        {
            let mut store = shared.lock().unwrap();
            store.channel_urls = urls.into_iter().collect();
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                let s = ui.global::<LiveTvState>();
                s.set_loading(false);
                s.set_has_playlist(!channels.is_empty());
                s.set_state_text(state_text.into());
                let channels: Vec<ChannelItem> = channels.into_iter()
                    .map(|(id, name, category)| ChannelItem {
                        logo_text: name.chars().take(4).collect::<String>().into(),
                        id: id.into(), name: name.into(), category: category.into(),
                        logo: Default::default(), has_logo: false,
                        now_text: "".into(), now_time_text: "".into(),
                        next_text: "".into(), next_time_text: "".into(),
                        progress: 0.0, favorite: false,
                    }).collect();
                s.set_channels(ModelRc::new(VecModel::from(channels)));
            }
        });
    });
}

/// ملء مدخل الإعدادات ومفاتيح موج من core-settings، والحفظ
/// المحلي في settings.json.
fn refresh_settings_ui(ui: &MainWindow, dir: &PathBuf) {
    let store = core_settings::SettingsStore::load_from(&dir.join("settings.json"))
        .unwrap_or_default();
    let state = ui.global::<SettingsState>();
    let hub = |layer: core_settings::Layer, n: i32| -> Vec<HubEntryItem> {
        core_settings::hub_entries(layer).into_iter().map(|e| HubEntryItem {
            title: e.title.into(), subtitle: e.subtitle.into(),
            target: format!("{:?}", e.target).into(), layer: n,
        }).collect()
    };
    state.set_hub_surface(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Surface, 0))));
    state.set_hub_depth(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Depth, 1))));
    state.set_hub_bottom(ModelRc::new(VecModel::from(
        hub(core_settings::Layer::Bottom, 2))));
    state.set_modes(ModelRc::new(VecModel::from(
        core_settings::MODES.iter().map(|m| ModeItem {
            id: m.id.into(), title: m.title.into(),
            subtitle: m.subtitle.into(), active: false,
        }).collect::<Vec<_>>())));
    state.set_poster_sizes(ModelRc::new(VecModel::from(
        core_settings::POSTER_SIZES.iter()
            .map(|s| SharedString::from(*s)).collect::<Vec<_>>())));
    state.set_tools(ModelRc::new(VecModel::from(
        core_settings::TOOLS.iter()
            .map(|s| SharedString::from(*s)).collect::<Vec<_>>())));
    state.set_switches(ModelRc::new(VecModel::from(
        core_settings::SWITCHES.iter().map(|def| {
            let on = store.effective_switch(def);
            SwitchItem {
                id: def.id.into(), name: def.name.into(),
                description: def.description.into(),
                on: on.unwrap_or(false), known: on.is_some(),
            }
        }).collect::<Vec<_>>())));
}


/// تقدم محلي: سطور `type\tid\ttitle\tposition_s\tduration_s`.
static PROGRESS_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static PLAYING: Mutex<Option<(String, String, String)>> = Mutex::new(None);

fn progress_path(dir: &PathBuf) -> PathBuf { dir.join("progress.txt") }

fn load_progress(dir: &PathBuf) -> Vec<(String, String, String, f64, f64)> {
    std::fs::read_to_string(progress_path(dir)).map(|text| {
        text.lines().filter_map(|line| {
            let mut p = line.split('\t');
            Some((p.next()?.to_owned(), p.next()?.to_owned(),
                  p.next().unwrap_or_default().to_owned(),
                  p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        }).collect()
    }).unwrap_or_default()
}

fn refresh_continue_ui(ui: &MainWindow, dir: &PathBuf) {
    let items: Vec<ContinueItem> = load_progress(dir).into_iter()
        .filter(|(_, _, _, pos, dur)| *dur > 0.0 && *pos > 10.0 && *pos < dur * 0.95)
        .take(20)
        .map(|(_, id, title, pos, dur)| ContinueItem {
            id: id.into(), title: title.into(), episode_text: "".into(),
            badge_text: format!("متبقي {} د", ((dur - pos) / 60.0).ceil() as i64).into(),
            progress: (pos / dur) as f32, backdrop: Default::default(),
        }).collect();
    ui.global::<HomeState>()
        .set_continue_items(ModelRc::new(VecModel::from(items)));
}

/// يُستدعى عند إغلاق المشغّل: حفظ التقدم محلياً ودفعه مزامنةً.
pub fn save_progress() {
    let (Some(dir), Some((type_, id, title))) = (
        PROGRESS_DIR.lock().unwrap().clone(),
        PLAYING.lock().unwrap().clone(),
    ) else { return };
    let Some(state) = crate::jni_player::last_state() else { return };
    if state.duration <= 0.0 || state.position < 10.0 {
        return;
    }
    let mut entries = load_progress(&dir);
    entries.retain(|(_, i, _, _, _)| i != &id);
    entries.insert(0, (type_.clone(), id.clone(), title, state.position, state.duration));
    entries.truncate(50);
    let text: String = entries.iter()
        .map(|(t, i, title, pos, dur)| format!("{t}\t{i}\t{title}\t{pos}\t{dur}\n"))
        .collect();
    let _ = std::fs::write(progress_path(&dir), text);
    std::thread::spawn(move || {
        crate::auth_ui::push_progress(
            &type_, &id,
            (state.position * 1000.0) as i64,
            (state.duration * 1000.0) as i64,
        );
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
                "party" => Phase1Screen::Party,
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
                *PLAYING.lock().unwrap() =
                    shared2.lock().unwrap().current_work.clone();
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


    // المكتبة والبحث والبث والإعدادات.
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<DetailsState>().on_toggle_library(move || {
            let mut store = shared2.lock().unwrap();
            if let Some((type_, id, title)) = store.current_work.clone() {
                if store.library.iter().any(|(_, i, _)| i == &id) {
                    store.library.retain(|(_, i, _)| i != &id);
                } else {
                    store.library.push((type_, id, title));
                }
                save_library(&dir2, &store);
                let items = store.library.clone();
                std::thread::spawn(move || crate::auth_ui::push_library(&items));
                if let Some(ui) = weak2.upgrade() {
                    refresh_library_ui(&ui, &store);
                    let in_lib = store.library.iter()
                        .any(|(_, i, _)| Some(i) == store.current_work.as_ref().map(|c| &c.1));
                    ui.global::<DetailsState>().set_in_library(in_lib);
                }
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LibraryState>().on_poster_opened(move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<LibraryState>().on_remove_confirmed(move |id: SharedString| {
            let mut store = shared2.lock().unwrap();
            store.library.retain(|(_, i, _)| i != id.as_str());
            save_library(&dir2, &store);
            if let Some(ui) = weak2.upgrade() {
                refresh_library_ui(&ui, &store);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SearchState>().on_query_accepted(move |q: SharedString| {
            let q = q.trim().to_owned();
            if !q.is_empty() {
                run_search(dir2.clone(), shared2.clone(), weak2.clone(), q);
            }
        });
    }
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SearchState>().on_poster_opened(move |id: SharedString| {
            open_work(dir2.clone(), shared2.clone(), weak2.clone(), id.to_string());
        });
    }
    {
        let shared2 = shared.clone();
        let weak2 = ui.as_weak();
        ui.global::<LiveTvState>().on_channel_opened(move |id: SharedString| {
            let url = shared2.lock().unwrap().channel_urls.get(id.as_str()).cloned();
            if let Some(url) = url {
                crate::jni_player::set_video_visible(true);
                crate::jni_player::play_source(
                    &url, 0.0,
                    feat_player::EngineSetting::Auto,
                    feat_player::ImageEnhancements::default(),
                );
                if let Some(ui) = weak2.upgrade() {
                    ui.set_show_player(true);
                }
            }
        });
    }
    {
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        ui.global::<SettingsState>().on_switch_toggled(move |id: SharedString| {
            let path = dir2.join("settings.json");
            let mut store = core_settings::SettingsStore::load_from(&path)
                .unwrap_or_default();
            if let Some(def) = core_settings::switch_by_id(id.as_str()) {
                store.toggle_switch(def);
                let _ = store.save_to(&path);
            }
            if let Some(ui) = weak2.upgrade() {
                refresh_settings_ui(&ui, &dir2);
            }
        });
    }
    refresh_settings_ui(ui, &data_dir);
    {
        let mut store = shared.lock().unwrap();
        store.library = load_library(&data_dir);
        for (type_, id, title) in store.library.clone() {
            store.work_types.insert(id, (type_, title));
        }
        refresh_library_ui(ui, &store);
    }
    load_livetv(data_dir.clone(), shared.clone(), ui.as_weak());
    *PROGRESS_DIR.lock().unwrap() = Some(data_dir.clone());
    refresh_continue_ui(ui, &data_dir);
    {
        let shared2 = shared.clone();
        let dir2 = data_dir.clone();
        let weak2 = ui.as_weak();
        std::thread::spawn(move || {
            // مزامنة: مكتبة وتقدم الحساب يندمجان مع المحلي.
            let remote = crate::auth_ui::pull_library();
            if !remote.is_empty() {
                let mut store = shared2.lock().unwrap();
                for item in remote {
                    if !store.library.iter().any(|(_, i, _)| i == &item.1) {
                        store.work_types.insert(
                            item.1.clone(), (item.0.clone(), item.2.clone()));
                        store.library.push(item);
                    }
                }
                save_library(&dir2, &store);
                let weak3 = weak2.clone();
                let shared3 = shared2.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak3.upgrade() {
                        refresh_library_ui(&ui, &shared3.lock().unwrap());
                    }
                });
            }
            let remote_progress = crate::auth_ui::pull_progress();
            if !remote_progress.is_empty() {
                let mut entries = load_progress(&dir2);
                for (type_, id, _video, pos, dur) in remote_progress {
                    if dur > 0 && !entries.iter().any(|(_, i, _, _, _)| i == &id) {
                        entries.push((type_, id, String::new(),
                            pos as f64 / 1000.0, dur as f64 / 1000.0));
                    }
                }
                let text: String = entries.iter()
                    .map(|(t, i, title, pos, dur)| {
                        format!("{t}\t{i}\t{title}\t{pos}\t{dur}\n")
                    }).collect();
                let _ = std::fs::write(progress_path(&dir2), text);
                let weak3 = weak2.clone();
                let dir3 = dir2.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak3.upgrade() {
                        refresh_continue_ui(&ui, &dir3);
                    }
                });
            }
        });
    }


    // المشاهدة الجماعية: غرفة محلية برمز، والاتصال اللحظي
    // بالخادم يُربط عند توفر جلسته (نص الحالة يصرّح بذلك).
    {
        let weak2 = ui.as_weak();
        ui.global::<PartyState>().on_create_room(move || {
            let entropy: Vec<u8> = (0..16)
                .map(|i| {
                    let t = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    ((t >> (i % 8 * 8)) & 0xff) as u8 ^ (i as u8 * 37)
                })
                .collect();
            if let Some(ui) = weak2.upgrade() {
                let state = ui.global::<PartyState>();
                match core_party::room_code_from_entropy(&entropy) {
                    Some(code) => {
                        state.set_room_code(code.into());
                        state.set_hosted_text(
                            core_party::strings::hosted_by_label(
                                "أنت", 1, core_party::MAX_SEATS,
                            )
                            .into(),
                        );
                        state.set_members(ModelRc::new(VecModel::from(
                            vec![SharedString::from("أنت")],
                        )));
                        state.set_state_text(
                            "أُنشئت الغرفة محلياً؛ مزامنة الخادم اللحظية لم تُربط بعد."
                                .into(),
                        );
                    }
                    None => state.set_state_text(
                        core_party::strings::INVALID_CODE.into(),
                    ),
                }
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<PartyState>().on_join_room(move |code: SharedString| {
            if let Some(ui) = weak2.upgrade() {
                let state = ui.global::<PartyState>();
                match core_party::normalize_room_code(code.as_str()) {
                    Some(code) => {
                        state.set_room_code(code.into());
                        state.set_state_text(
                            "سُجّل رمز الغرفة؛ مزامنة الخادم اللحظية لم تُربط بعد."
                                .into(),
                        );
                    }
                    None => state.set_state_text(
                        core_party::strings::INVALID_CODE.into(),
                    ),
                }
            }
        });
    }
    {
        let weak2 = ui.as_weak();
        ui.global::<PartyState>().on_leave_room(move || {
            if let Some(ui) = weak2.upgrade() {
                let state = ui.global::<PartyState>();
                state.set_room_code("".into());
                state.set_members(ModelRc::new(VecModel::from(
                    Vec::<SharedString>::new(),
                )));
                state.set_state_text(core_party::strings::PARTY_ENDED.into());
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
