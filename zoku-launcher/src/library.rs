//! Keadaan pustaka: pencarian, halaman proyek, dan gambar yang dimuat di latar.
use crate::lang::{t, tr};
use crate::{
    Action, Launcher, Page, Update,
    catalog::{Card, Detail, Kind, PER_PAGE, Release, Sort, Source},
    extras, fetch,
    markup::{self, Block},
    modrinth, pack, packs, view,
    work::official_root,
};
use anyhow::{Context as _, Result};
use gpui::{Context, ScrollHandle};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, atomic::AtomicBool},
};

#[derive(Default)]
pub enum Load<T> {
    #[default]
    Idle,
    Busy,
    Done(T),
    Failed(String),
}

/// Isi satu halaman proyek yang sudah siap digambar.
pub struct Project {
    pub detail: Detail,
    pub blocks: Vec<Block>,
    pub releases: Load<Vec<Release>>,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    About,
    Gallery,
    Versions,
}

#[derive(Default)]
pub struct Library {
    pub source: Source,
    pub kind: Kind,
    pub sort: Sort,
    pub hits: Load<Vec<Card>>,
    pub total: u32,
    pub offset: u32,
    /// Hasil lama tidak boleh menimpa pencarian yang lebih baru.
    turn: u64,
    pub scroll: ScrollHandle,
    /// Proyek yang sedang dibuka, dan kartunya untuk ditampilkan selagi memuat.
    pub open: Option<Card>,
    pub project: Load<Project>,
    pub tab: Tab,
    pub page_scroll: ScrollHandle,
    /// Proyek Modrinth yang sudah dibawa modpack, dihitung sekali per versi.
    pub official: HashSet<String>,
    official_for: Option<String>,
}

/// Gambar yang sudah dimuat; `None` berarti sedang dimuat atau gagal.
#[derive(Default)]
pub struct Pictures(HashMap<String, Option<Arc<gpui::Image>>>);
impl Pictures {
    pub fn get(&self, url: &str) -> Option<Arc<gpui::Image>> {
        self.0.get(url)?.clone()
    }
}

/// Menjalankan pekerjaan yang menunggu jaringan tanpa menghalangi tampilan.
pub async fn quietly<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> T {
    blocking::unblock(task).await
}

impl Launcher {
    pub fn check_extra_updates(&mut self, cx: &mut Context<Self>) {
        if self.extras.is_empty() || matches!(self.extra_updates, Load::Busy) {
            return;
        }
        self.extra_updates = Load::Busy;
        let list = self.extras.clone();
        let variant = self.variant;
        cx.spawn(async move |this, cx| {
            let result = quietly(move || extras::updates(list)).await;
            let _ = this.update(cx, |ui, cx| {
                if ui.variant == variant && matches!(ui.extra_updates, Load::Busy) {
                    ui.extra_updates = Load::Done(result);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn update_extra(&mut self, update: extras::ModUpdate, cx: &mut Context<Self>) {
        let Some(root) = official_root().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.busy = Some(Action::AddMod);
        self.message = tr!("Updating {}…", "Memperbarui {}…", update.installed.title);
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let result = (|| {
                let _lock = pack::lock(&root)?;
                extras::apply_update(&root, &update, &stop, |line| {
                    let _ = tx.try_send(Update::Progress(line));
                })
            })();
            let _ = tx.try_send(match result {
                Ok(message) => Update::Done(message),
                Err(error) => Update::Failed(error),
            });
        });
        self.follow(Action::AddMod, 0, rx, cx);
        cx.notify();
    }

    pub fn search(&mut self, offset: u32, cx: &mut Context<Self>) {
        let library = &mut self.library;
        library.turn += 1;
        library.offset = offset;
        library.hits = Load::Busy;
        library.open = None;
        library.scroll.set_offset(Default::default());
        let (turn, source, kind, sort) = (library.turn, library.source, library.kind, library.sort);
        let query = self.fields.query.read(cx).text().to_owned();
        let installed = self.installed_label(self.variant);
        let known = installed.is_some() && self.library.official_for == installed;
        cx.spawn(async move |this, cx| {
            let found = quietly(move || {
                let (hits, total) = source.store().search(kind, &query, sort, offset)?;
                let hits: Vec<Card> = hits.into_iter().filter(|card| !card.banned()).collect();
                Ok::<_, anyhow::Error>((hits, total))
            })
            .await;
            let _ = this.update(cx, |ui, cx| {
                if ui.library.turn != turn {
                    return;
                }
                match found {
                    Ok((hits, total)) => {
                        let icons = hits.iter().filter_map(|card| card.icon.clone()).collect();
                        ui.load_pictures(icons, cx);
                        ui.library.total = total;
                        ui.library.hits = Load::Done(hits);
                    }
                    Err(error) => ui.library.hits = Load::Failed(describe(&error)),
                }
                cx.notify();
            });
            if known || source != Source::Modrinth || kind != Kind::Mod {
                return;
            }
            // Penanda "Di modpack" menyusul, karena menghitung hash semua mod butuh waktu.
            let official = quietly(|| {
                let root = official_root()?;
                extras::official_projects(&root, &modrinth::Api::official()).ok()
            })
            .await;
            let _ = this.update(cx, |ui, cx| {
                if let Some(official) = official {
                    ui.library.official = official;
                    ui.library.official_for = installed;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn load_pictures(&mut self, urls: Vec<String>, cx: &mut Context<Self>) {
        // Ikon lama dilepas supaya memori tidak terus bertambah.
        if self.pictures.0.len() > 400 {
            self.pictures.0.clear();
        }
        for url in urls {
            if self.pictures.0.contains_key(&url) {
                continue;
            }
            self.pictures.0.insert(url.clone(), None);
            cx.spawn(async move |this, cx| {
                let from = url.clone();
                let Some((format, bytes)) = quietly(move || {
                    let bytes = fetch::picture(&from).ok()?;
                    Some((view::image_format(&bytes)?, bytes))
                })
                .await
                else {
                    return;
                };
                let _ = this.update(cx, |ui, cx| {
                    let image = Arc::new(gpui::Image::from_bytes(format, bytes));
                    ui.pictures.0.insert(url, Some(image));
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub fn open_project(&mut self, card: Card, cx: &mut Context<Self>) {
        self.select_page(Page::Library);
        self.library.turn += 1;
        let turn = self.library.turn;
        self.library.tab = Tab::About;
        self.library.project = Load::Busy;
        self.library.page_scroll.set_offset(Default::default());
        self.library.open = Some(card.clone());
        let (source, kind, id) = (card.source, card.kind, card.id);
        cx.spawn(async move |this, cx| {
            let project = id.clone();
            let found = quietly(move || {
                let detail = source.store().detail(&project, kind)?;
                let blocks = match source {
                    Source::Modrinth => markup::markdown(&detail.body),
                    Source::CurseForge => markup::html_blocks(&detail.body),
                };
                Ok::<_, anyhow::Error>((detail, blocks))
            })
            .await;
            let mut more = false;
            let _ = this.update(cx, |ui, cx| {
                if ui.library.turn != turn {
                    return;
                }
                match found {
                    Ok((detail, _)) if detail.card.banned() => {
                        ui.library.project = Load::Failed(
                            t(
                                "X-ray is banned on Kazoku, so this page is closed.",
                                "X-ray dilarang di Kazoku, jadi halaman ini ditutup.",
                            )
                            .into(),
                        );
                    }
                    Ok((detail, blocks)) => {
                        let pictures = detail.card.icon.iter().cloned();
                        let inline = blocks.iter().filter_map(|block| match block {
                            Block::Image { url, .. } => Some(url.clone()),
                            _ => None,
                        });
                        ui.load_pictures(pictures.chain(inline.take(16)).collect(), cx);
                        ui.library.open = Some(detail.card.clone());
                        ui.library.project = Load::Done(Project {
                            detail,
                            blocks,
                            releases: Load::Busy,
                        });
                        more = true;
                    }
                    Err(error) => ui.library.project = Load::Failed(describe(&error)),
                }
                cx.notify();
            });
            if !more {
                return;
            }
            let releases = quietly(move || source.store().releases(&id, kind)).await;
            let _ = this.update(cx, |ui, cx| {
                if ui.library.turn == turn
                    && let Load::Done(project) = &mut ui.library.project
                {
                    project.releases = match releases {
                        Ok(list) => Load::Done(list),
                        Err(error) => Load::Failed(describe(&error)),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.library.tab = tab;
        if tab == Tab::Gallery
            && let Load::Done(project) = &self.library.project
        {
            let shots = project.detail.gallery.iter().take(24);
            let shots = shots.map(|shot| shot.url.clone()).collect();
            self.load_pictures(shots, cx);
        }
        cx.notify();
    }

    /// Memasang mod, shader, atau resource pack dari pustaka.
    pub fn add_from_library(
        &mut self,
        card: &Card,
        version: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = official_root().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.busy = Some(Action::AddMod);
        self.message = tr!("Preparing {}…", "Menyiapkan {}…", card.title);
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        let (source, kind, project) = (card.source, card.kind, card.id.clone());
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let result = (|| {
                let _lock = pack::lock(&root)?;
                let store = source.store();
                let progress = |line| {
                    let _ = tx.try_send(Update::Progress(line));
                };
                if kind == Kind::Mod {
                    let wanted = extras::Wanted {
                        project: &project,
                        version: version.as_deref(),
                    };
                    extras::add(&root, &*store, &wanted, &stop, progress)
                } else {
                    let version = version.as_deref();
                    packs::add(&root, &*store, kind, &project, version, &stop, progress)
                }
            })();
            let _ = tx.try_send(match result {
                Ok(message) => Update::Done(message),
                Err(e) => Update::Failed(e),
            });
        });
        self.follow(Action::AddMod, 0, rx, cx);
        cx.notify();
    }

    /// Mengubah mod, shader, atau resource pack selagi game tidak berjalan.
    pub fn change_files(
        &mut self,
        change: impl FnOnce(&std::path::Path) -> Result<String>,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            self.message = t(
                "Wait until this finishes, or close Minecraft first.",
                "Tunggu sampai selesai, atau tutup Minecraft dulu.",
            )
            .into();
            cx.notify();
            return;
        }
        let result = official_root()
            .context(t(
                "The data folder wasn't found",
                "Folder data tidak ditemukan",
            ))
            .and_then(|root| {
                let _lock = pack::lock(&root)?;
                change(&root)
            });
        match result {
            Ok(message) => self.message = message,
            Err(error) => self.fail(Action::AddMod, error),
        }
        self.load_files();
        cx.notify();
    }

    pub fn load_files(&mut self) {
        let Some(root) = official_root() else { return };
        self.extras = extras::load(&root);
        if let Load::Done((updates, _)) = &mut self.extra_updates {
            updates.retain(|update| {
                self.extras.iter().any(|item| {
                    item.source == update.installed.source
                        && item.project == update.installed.project
                        && item.version == update.installed.version
                })
            });
        }
        self.mods = extras::official_jars(&root);
        self.shaders = packs::list(&root, Kind::Shader);
        self.resources = packs::list(&root, Kind::Resource);
        self.saved_packs = packs::saved(&root);
    }

    /// Keadaan satu proyek di komputer ini.
    pub fn owned(&self, card: &Card) -> Owned {
        match card.kind {
            Kind::Mod => {
                if self.extras.iter().any(|e| e.project == card.id) {
                    Owned::Installed
                } else if card.source == Source::Modrinth
                    && self.library.official.contains(&card.id)
                {
                    Owned::InPack
                } else {
                    Owned::No
                }
            }
            kind => {
                let found = self
                    .saved_packs
                    .iter()
                    .any(|s| s.kind == kind && s.source == card.source && s.project == card.id);
                if found { Owned::Installed } else { Owned::No }
            }
        }
    }

    pub fn pages(&self) -> (u32, u32) {
        let total = self.library.total.div_ceil(PER_PAGE).clamp(1, 100);
        ((self.library.offset / PER_PAGE + 1).min(total), total)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Owned {
    No,
    Installed,
    InPack,
}

fn describe(error: &anyhow::Error) -> String {
    match error.downcast_ref::<crate::problem::Problem>() {
        Some(problem) => format!("{}. {}", problem.title, problem.detail),
        None => error.to_string(),
    }
}
