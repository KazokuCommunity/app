// Tanpa ini Windows membuka jendela konsol di belakang launcher.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod check;
mod crash;
mod extras;
mod minecraft;
mod modrinth;
mod pack;
mod prefs;
mod profiles;
mod remote;
mod setup;
mod ui;
mod update;
mod view;
use ui::Page;

use account::{Client, Game};
use anyhow::{Context as _, Result};
use gpui::{
    App, Application, Bounds, Context, Timer, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowOptions, div, prelude::*, px, size,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq)]
enum Action {
    #[cfg(debug_assertions)]
    Local,
    Login,
    Logout,
    Microsoft,
    Offline,
    Java,
    Install,
    Play,
    Pause,
    /// Menutup Minecraft yang sedang berjalan.
    Stop,
    Account,
    Page(Page),
    Status,
    Ram(u8),
    Variant(prefs::Variant),
    Official,
    GameFolder,
    Next,
    Add,
    Archive,
    Folder,
    Upgrade,
    CheckLauncher,
    CheckModpack,
    PasteArgs,
    ClearArgs,
    Discord,
    Saweria,
    /// Varian dari popup unduhan pertama.
    Pick(prefs::Variant),
    CloseChooser,
    CloseAccount,
    /// Sedang memasang mod dari Modrinth.
    AddMod,
    ModsTab(bool),
    Search,
    DisableMods,
    RefreshLog,
    CopyLog,
    OpenLogs,
    CopyCrash,
    CloseCrash,
}
enum Update {
    Progress(String),
    Started,
    Logout,
    Login(Client),
    Selected(u64),
    Profile(Game),
    Done(String),
    Installed(String),
    Failed(String),
    Crashed(Box<crash::Crash>),
}
/// Hasil cek pembaruan yang ditampilkan di Pengaturan.
#[derive(Clone, Default)]
enum Lookup {
    #[default]
    Idle,
    Busy,
    Done(check::Check),
    Failed(String),
}
/// Hasil pencarian Modrinth di halaman Mod.
#[derive(Default)]
enum Search {
    #[default]
    Idle,
    Busy,
    Done(Vec<modrinth::Hit>),
    Failed(String),
}
#[derive(Clone)]
enum Session {
    Account(Client),
    Player(Client),
    #[cfg(debug_assertions)]
    Local,
}

struct Launcher {
    page: Page,
    status: String,
    maintenance: Option<String>,
    players: Option<(u32, u32)>,
    discord: Option<String>,
    ram: u8,
    ram_max: u8,
    memory_gb: Option<u64>,
    variant: prefs::Variant,
    recommended: prefs::Variant,
    java_args: String,
    typing_args: bool,
    prefs_path: Option<PathBuf>,
    installed: Option<String>,
    launcher_check: Lookup,
    modpack_check: Lookup,
    selected: u64,
    focus: gpui::FocusHandle,
    session: Option<Session>,
    game: Option<Game>,
    draft: String,
    message: String,
    busy: Option<Action>,
    editing: bool,
    instance_ready: bool,
    stop: Arc<AtomicBool>,
    playing: bool,
    /// Terpisah dari `stop`, karena menutup launcher tidak boleh menutup game.
    quit: Arc<AtomicBool>,
    hovered: std::collections::HashMap<&'static str, bool>,
    mods: Vec<String>,
    extras: Vec<extras::Extra>,
    searching: bool,
    query: String,
    typing_query: bool,
    search: Search,
    /// Proyek Modrinth yang sudah dibawa modpack resmi.
    official: std::collections::HashSet<String>,
    icons: std::collections::HashMap<String, Arc<gpui::Image>>,
    offer_disable: bool,
    /// Penjelasan crash yang sedang ditampilkan sebagai popup.
    crash: Option<crash::Crash>,
    /// Popup pilihan modpack sebelum unduhan pertama.
    choosing: bool,
    /// Pilihan sudah dibuat di sesi ini, jadi melanjutkan unduhan tidak bertanya lagi.
    picked: bool,
    /// Modpack yang sudah terbit; `None` selama belum diketahui.
    offers: Option<Vec<pack::Offer>>,
    log: Vec<String>,
    log_name: String,
    log_scroll: gpui::ScrollHandle,
}
// Support (login ZokuAccount dan profil kustom) ditunda, lihat docs/RENCANA.md.
const SUPPORT: bool = false;

const SAWERIA: &str = "https://saweria.co/zhartf";

fn guest() -> Option<Session> {
    Some(Session::Player(Client::public()))
}

fn run(
    action: Action,
    selected: u64,
    session: Option<Session>,
    game: Option<Game>,
    stop: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
    ram: u8,
    variant: prefs::Variant,
    java_args: &[String],
    tx: &mpsc::Sender<Update>,
) -> Result<Update> {
    let report = |line| {
        let _ = tx.send(Update::Progress(line));
    };
    match action {
        Action::Logout => {
            if let Some(Session::Account(client)) = session {
                client.revoke()?;
            }
            return Ok(Update::Logout);
        }
        Action::Upgrade => return Ok(Update::Done(update::download(&stop)?)),
        Action::Login => return Ok(Update::Login(Client::login(&stop, report)?)),
        Action::Microsoft => return Ok(Update::Profile(Game::microsoft(&stop)?)),
        Action::Java => {
            minecraft::java()?;
            return Ok(Update::Done("Java 21 x64 siap digunakan".into()));
        }
        _ => {}
    }
    let session = session.context("Silakan masuk")?;
    let base = data_dir()
        .context("Folder data tidak ditemukan")?
        .join("Kazoku");
    let custom = selected != 0;
    let manage = matches!(
        action,
        Action::Next | Action::Add | Action::Archive | Action::Folder
    );
    anyhow::ensure!(
        SUPPORT || !(custom || manage),
        "Profil kustom dinonaktifkan sementara"
    );
    let root = match &session {
        Session::Account(c) => {
            let me = c.api("me", None)?;
            anyhow::ensure!(me["account_id"] == c.id, "Akun berubah. Masuk kembali.");
            if custom || manage {
                anyhow::ensure!(
                    me["support_active"] == true,
                    "Support tidak aktif. Pilih profil resmi."
                );
            }
            if manage {
                return profiles::manage(profiles::folder(c)?, action, selected);
            }
            if custom {
                let path = profiles::folder(c)?.join(selected.to_string());
                anyhow::ensure!(path.is_dir(), "Profil sudah diarsipkan");
                path
            } else {
                base.join("original")
            }
        }
        Session::Player(_) => base.join("original"),
        #[cfg(debug_assertions)]
        Session::Local => {
            let local = match std::env::var_os("ZOKU_TEST_ROOT") {
                Some(path) => {
                    let path = std::path::PathBuf::from(path);
                    anyhow::ensure!(
                        path.is_absolute(),
                        "ZOKU_TEST_ROOT harus berupa jalur absolut"
                    );
                    path.join("uji-lokal")
                }
                None => base.join("uji-lokal"),
            };
            pack::directory(&local)?;
            let profiles = local.join("profiles");
            if manage {
                return profiles::manage(profiles, action, selected);
            }
            if custom {
                pack::directory(&profiles)?;
                profiles.join(selected.to_string())
            } else {
                local
            }
        }
    };
    let _lock = if custom {
        profiles::lock_custom(&root)?
    } else {
        pack::lock(&root)?
    };
    if action == Action::GameFolder {
        let game = root.join("game");
        pack::directory(&game)?;
        open::that(game)?;
        return Ok(Update::Done("Folder game dibuka".into()));
    }
    let install = || match &session {
        Session::Account(client) | Session::Player(client) => {
            pack::install_profile(&root, client, &stop, &report, custom, variant)
        }
        #[cfg(debug_assertions)]
        Session::Local => {
            report("Memasang zokuLoginSystem dari build lokal…".into());
            pack::install_local(&root, &stop, custom)?;
            Ok("uji lokal".into())
        }
    };
    let mut version = install()?;
    let mut note = String::new();
    if !custom && matches!(action, Action::Install | Action::Play) {
        // Tanpa jaringan ke Modrinth, pemeriksaan ini dilewati.
        let off = extras::disable_duplicates(&root, &modrinth::Api::official()).unwrap_or_default();
        if !off.is_empty() {
            note = format!(
                " · {} dimatikan karena sudah ada di modpack",
                off.join(", ")
            );
            version = install()?;
        }
    }
    if !custom {
        // Dibaca halaman Pengaturan untuk membandingkan versi.
        let record = format!("{version}\n{}", variant.name());
        std::fs::write(root.join(VERSION_FILE), record)?;
    }
    if matches!(action, Action::Install | Action::Play) {
        setup::prepare(&stop, &report)?;
    }
    if action == Action::Play {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        let game = game.context("Pilih akun game")?;
        minecraft::play(&root, &game, ram, java_args, &quit, || {
            let _ = tx.send(Update::Started);
        })?;
        if quit.load(Ordering::Relaxed) {
            return Ok(Update::Installed("Minecraft dihentikan".into()));
        }
    }
    Ok(Update::Installed(format!(
        "Instance {version} siap dimainkan{note}"
    )))
}
impl Launcher {
    fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if let Action::Page(page) = action {
            // Tombol halaman yang sedang terbuka menutupnya lagi.
            self.page = if self.page == page { Page::Home } else { page };
            self.editing = false;
            self.typing_args = false;
            self.typing_query = false;
            if self.busy.is_none() {
                self.message.clear();
            }
            if self.page == Page::Mods {
                self.load_mods();
            }
            if self.page == Page::Log {
                // Popup ditutup supaya lognya terlihat.
                self.crash = None;
                self.load_log();
            }
            cx.notify();
            return;
        }
        match action {
            Action::Status => return self.refresh_status(cx),
            Action::CheckLauncher => return self.check_launcher(cx),
            Action::CheckModpack => return self.check_modpack(cx),
            Action::PasteArgs => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let joined = format!("{} {}", self.java_args, text.trim());
                    self.set_java_args(joined.trim_start(), cx);
                }
                return;
            }
            Action::ClearArgs => return self.set_java_args("", cx),
            Action::ModsTab(searching) => {
                self.searching = searching;
                self.typing_query = false;
                if searching && matches!(self.search, Search::Idle) {
                    self.search_mods(cx);
                }
                cx.notify();
                return;
            }
            Action::Search => return self.search_mods(cx),
            Action::DisableMods => return self.change_mods(extras::disable_all, cx),
            Action::RefreshLog => self.load_log(),
            Action::CopyLog => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.log.join("\n")));
                self.message = "Log disalin".into();
            }
            Action::OpenLogs => {
                let folder = official_root().map(|root| root.join("game/logs"));
                if !folder.is_some_and(|f| f.is_dir() && open::that_detached(f).is_ok()) {
                    self.message = "Folder log belum ada".into();
                }
            }
            Action::CopyCrash => {
                if let Some(crash) = &self.crash {
                    let text = format!(
                        "{}\n{}\n{}\n{}\n\n{}",
                        crash.cause,
                        crash.advice,
                        crash.suspects.join(", "),
                        crash
                            .report
                            .as_deref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_default(),
                        crash.excerpt.join("\n")
                    );
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    self.message = "Rincian crash disalin".into();
                }
            }
            Action::CloseCrash => self.crash = None,
            Action::Discord => {
                if self.discord.is_none() {
                    self.message =
                        "Tautan Discord belum tersedia. Coba lagi setelah server bisa dihubungi."
                            .into();
                }
                if let Some(link) = self.discord.clone() {
                    self.open_link(&link, cx);
                }
                return;
            }
            Action::Saweria => return self.open_link(SAWERIA, cx),
            Action::CloseChooser => {
                self.choosing = false;
                cx.notify();
                return;
            }
            Action::CloseAccount => {
                self.editing = false;
                if self.busy.is_none() {
                    self.message.clear();
                }
                cx.notify();
                return;
            }
            Action::Pick(variant) => {
                self.choosing = false;
                self.picked = true;
                self.act(Action::Variant(variant), cx);
                return self.act(Action::Install, cx);
            }
            _ => {}
        }
        if action == Action::Stop {
            if self.playing {
                self.quit.store(true, Ordering::Relaxed);
                self.message = "Menutup Minecraft…".into();
                cx.notify();
            }
            return;
        }
        if action == Action::Pause {
            self.stop.store(true, Ordering::Relaxed);
            self.message = "Menghentikan proses…".into();
            cx.notify();
            return;
        }
        #[cfg(debug_assertions)]
        if action == Action::Local
            && self.busy.is_none()
            && !matches!(self.session, Some(Session::Account(_)))
        {
            self.session = Some(Session::Local);
            self.message = "Ketik nama offline lalu tekan Enter.".into();
            self.editing = true;
            cx.notify();
            return;
        }
        if self.busy.is_some()
            || self.session.is_none()
                && !matches!(action, Action::Login | Action::Upgrade | Action::Ram(_))
        {
            return;
        }
        if action == Action::Install
            && self.installed.is_none()
            && !self.picked
            && matches!(self.session, Some(Session::Account(_) | Session::Player(_)))
        {
            self.choosing = true;
            self.editing = false;
            self.load_offers(cx);
            cx.notify();
            return;
        }
        match action {
            Action::Ram(gb) => {
                let gb = gb.clamp(2, self.ram_max);
                if self.ram != gb {
                    self.ram = gb;
                    self.save_prefs();
                }
            }
            Action::Variant(variant) => {
                if self.variant != variant {
                    self.variant = variant;
                    // Tombol utama kembali ke UNDUH bila varian ini belum terpasang.
                    self.instance_ready = self.ready();
                    self.modpack_check = Lookup::Idle;
                    self.save_prefs();
                }
            }
            Action::Official => {
                self.selected = 0;
                self.instance_ready = self.ready();
                self.message = "Profil resmi dipilih".into();
            }
            Action::Logout if !matches!(self.session, Some(Session::Account(_))) => {
                self.page = Page::Home;
                self.selected = 0;
                self.session = guest();
                self.instance_ready = self.ready();
                self.game = None;
                self.draft.clear();
                self.editing = true;
                self.draft.clear();
                self.message = "Identitas game dihapus".into();
                self.save_prefs();
            }
            Action::Account => {
                self.editing = !self.editing;
                self.typing_args = false;
                self.typing_query = false;
                self.message = match &self.session {
                    _ if !self.editing => String::new(),
                    Some(Session::Account(c)) => format!("ID ZokuAccount untuk Support · {}", c.id),
                    _ => "Ketik nama offline lalu tekan Enter".into(),
                }
            }
            Action::Offline => match Game::offline(&self.draft) {
                Ok(g) => {
                    self.game = Some(g);
                    self.editing = false;
                    self.message = "Identitas offline dipilih".into();
                    self.save_prefs();
                }
                Err(e) => self.message = e.to_string(),
            },
            _ => {
                let java_args = match prefs::parse_java_args(&self.java_args) {
                    Ok(args) => args,
                    Err(e) if action == Action::Play => {
                        self.message = format!("{e} · Perbaiki di Pengaturan.");
                        cx.notify();
                        return;
                    }
                    Err(_) => Vec::new(),
                };
                self.busy = Some(action);
                self.offer_disable = false;
                if action == Action::Microsoft {
                    self.editing = false;
                }
                self.message = match action {
                    Action::Microsoft => "Lanjutkan login Microsoft di browser",
                    Action::Login => "Menghubungi ZokuAccount…",
                    Action::Upgrade => "Memeriksa pembaruan launcher…",
                    Action::Java => "Memeriksa Java…",
                    _ => "Memeriksa profil…",
                }
                .into();
                let (tx, rx) = mpsc::channel();
                self.stop = Arc::new(AtomicBool::new(false));
                self.quit = Arc::new(AtomicBool::new(false));
                let (client, game, stop, quit) = (
                    self.session.clone(),
                    self.game.clone(),
                    self.stop.clone(),
                    self.quit.clone(),
                );
                let selected = self.selected;
                let ram = self.ram;
                let variant = self.variant;
                std::thread::spawn(move || {
                    let result = run(
                        action, selected, client, game, stop, quit, ram, variant, &java_args, &tx,
                    )
                    .unwrap_or_else(|e| match e.downcast::<crash::Crashed>() {
                        Ok(crash::Crashed(found)) => Update::Crashed(Box::new(found)),
                        Err(e) => Update::Failed(e.to_string()),
                    });
                    let _ = tx.send(result);
                });
                self.follow(action, selected, rx, cx);
            }
        }
        cx.notify();
    }
    /// Meneruskan kemajuan dan hasil pekerjaan latar ke tampilan.
    fn follow(
        &mut self,
        action: Action,
        selected: u64,
        rx: mpsc::Receiver<Update>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(100)).await;
                let mut msg = match rx.try_recv() {
                    Ok(msg) => msg,
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(_) => Update::Failed("Proses berhenti".into()),
                };
                while matches!(msg, Update::Progress(_)) {
                    match rx.try_recv() {
                        Ok(next) => msg = next,
                        Err(_) => break,
                    }
                }
                let done = !matches!(msg, Update::Progress(_) | Update::Started);
                if this
                    .update(cx, |ui, cx| {
                        if done {
                            ui.busy = None;
                            ui.playing = false;
                        }
                        if done && action == Action::AddMod {
                            ui.load_mods();
                        }
                        match msg {
                            Update::Logout => {
                                ui.selected=0;
                                ui.session=guest();
                                ui.instance_ready=ui.ready();
                                ui.game=None;
                                ui.draft.clear();
                                ui.editing=false;
                                ui.page=Page::Home;
                                ui.message="Sesi ZokuAccount berakhir".into();
                            }
                            Update::Selected(id) => {
                                ui.selected = id;
                                ui.instance_ready=ui.ready();
                                ui.message = if action == Action::Archive {
                                    format!("Kustom {selected} diarsipkan. Berkas tetap tersimpan.")
                                } else if id == 0 {
                                    "Profil resmi".into()
                                } else {
                                    "Tambahkan hanya JAR tepercaya lewat folder Mod tambahan.".into()
                                };
                            }
                            Update::Failed(s) => {
                                if action==Action::Install{
                                    ui.installed = installed_version();
                                    ui.instance_ready=ui.ready();
                                }
                                let profile_action = matches!(action, Action::Install | Action::Play
                                    | Action::Next | Action::Folder | Action::Archive | Action::Add | Action::GameFolder);
                                if ui.selected != 0 && profile_action {
                                    ui.selected = 0;
                                    ui.instance_ready=ui.ready();
                                    ui.message = format!("{s} · Kembali ke profil resmi. Berkas kustom tetap disimpan.");
                                } else {
                                    ui.message = s;
                                }
                            }
                            Update::Crashed(found) => {
                                ui.message = format!("Minecraft berhenti: {}", found.cause);
                                ui.load_mods();
                                ui.offer_disable = ui.extras.iter().any(|e| e.enabled);
                                ui.editing = false;
                                if ui.page == Page::Log {
                                    ui.load_log();
                                }
                                ui.crash = Some(*found);
                            }
                            Update::Started => {
                                ui.playing = true;
                                ui.message = "Minecraft berjalan".into();
                            }
                            Update::Progress(s) | Update::Done(s) => {
                                ui.message = s
                            }
                            Update::Installed(s) => {
                                ui.instance_ready=true;
                                ui.load_mods();
                                ui.installed = installed_version();
                                ui.modpack_check = Lookup::Idle;
                                ui.message=s;
                            }
                            Update::Profile(g) => {
                                ui.game = Some(g);
                                ui.message = "Profil Microsoft terverifikasi".into();
                                ui.save_prefs();
                            }
                            Update::Login(c) => {
                                ui.session = Some(Session::Account(c));
                                ui.instance_ready=ui.ready();
                                ui.page=Page::Home;
                                ui.editing=true;
                                ui.message =
                                    "Pilih akun Minecraft atau gunakan nama offline".into()
                            }
                        };
                        cx.notify()
                    })
                    .is_err()
                    || done
                {
                    break;
                }
            }
        })
        .detach();
    }
}
/// Folder data milik pemain. Build debug bisa memakai folder uji.
fn data_dir() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("ZOKU_DATA_DIR") {
        return Some(path.into());
    }
    dirs::data_local_dir()
}
const VERSION_FILE: &str = "versi-modpack";

/// Folder profil resmi tempat modpack dipasang.
fn official_root() -> Option<PathBuf> {
    Some(data_dir()?.join("Kazoku/original"))
}

fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(official_root()?.join(VERSION_FILE)).ok()?;
    Some(text.lines().next()?.trim().to_owned()).filter(|version| !version.is_empty())
}

impl Launcher {
    /// Apakah pilihan pemain sudah terpasang, jadi tombol utama boleh menjadi MAIN.
    fn ready(&self) -> bool {
        self.selected == 0
            && setup::installed()
            && official_root()
                .and_then(|root| std::fs::read_to_string(root.join(VERSION_FILE)).ok())
                .is_some_and(|record| prefs::matches_variant(&record, self.variant))
    }
    fn open_link(&mut self, link: &str, cx: &mut Context<Self>) {
        if open::that_detached(link).is_err() {
            self.message = format!("Buka {link} di browser");
            cx.notify();
        }
    }
    /// Versi dan ukuran untuk popup. Bila gagal dimuat, kedua pilihan tetap terbuka.
    fn load_offers(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let offers = cx
                .background_executor()
                .spawn(async { pack::offers(&Client::public()) })
                .await;
            let _ = this.update(cx, |ui, cx| {
                ui.offers = offers.ok();
                cx.notify();
            });
        })
        .detach();
    }
    fn load_log(&mut self) {
        let path = official_root().and_then(|root| crash::newest_log(&root.join("game")));
        self.log = path
            .as_deref()
            .map(|path| crash::tail(path, 400))
            .unwrap_or_default();
        self.log_name = path
            .as_deref()
            .and_then(|path| path.file_name())
            .map(|name| format!("{} · 400 baris terakhir", name.to_string_lossy()))
            .unwrap_or_default();
        self.log_scroll.scroll_to_bottom();
    }
    fn load_mods(&mut self) {
        let Some(root) = official_root() else { return };
        self.extras = extras::load(&root);
        self.mods = view::mod_files(&root.join("game/mods"));
        self.mods.retain(|name| {
            !self
                .extras
                .iter()
                .any(|e| e.file.eq_ignore_ascii_case(name))
        });
    }
    /// Mengubah daftar mod tambahan selagi game tidak berjalan.
    fn change_mods(
        &mut self,
        change: impl FnOnce(&std::path::Path) -> Result<String>,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.message = official_root()
            .context("Folder data tidak ditemukan")
            .and_then(|root| {
                let _lock = pack::lock(&root)?;
                change(&root)
            })
            .unwrap_or_else(|e| e.to_string());
        self.offer_disable = false;
        self.crash = None;
        self.load_mods();
        cx.notify();
    }
    fn add_mod(&mut self, project: String, cx: &mut Context<Self>) {
        // Saat Support aktif lagi, pemasangan dikunci untuk yang tidak berlangganan.
        let allowed = !SUPPORT || matches!(&self.session, Some(Session::Account(c)) if c.support);
        let Some(root) = official_root().filter(|_| allowed && self.busy.is_none()) else {
            return;
        };
        self.busy = Some(Action::AddMod);
        self.offer_disable = false;
        self.message = "Memeriksa mod…".into();
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| {
                let _lock = pack::lock(&root)?;
                extras::add(&root, &modrinth::Api::official(), &project, &stop, |line| {
                    let _ = tx.send(Update::Progress(line));
                })
            })();
            let _ = tx.send(match result {
                Ok(message) => Update::Done(message),
                Err(e) => Update::Failed(format!("{e:#}")),
            });
        });
        self.follow(Action::AddMod, 0, rx, cx);
        cx.notify();
    }
    fn search_mods(&mut self, cx: &mut Context<Self>) {
        self.search = Search::Busy;
        self.typing_query = false;
        let query = self.query.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let api = modrinth::Api::official();
                    let hits = api.search(&query)?;
                    let official =
                        official_root().map(|root| extras::official_projects(&root, &api));
                    Ok::<_, anyhow::Error>((hits, official.and_then(Result::ok)))
                })
                .await;
            let _ = this.update(cx, |ui, cx| {
                match found {
                    Ok((hits, official)) => {
                        ui.official = official.unwrap_or_default();
                        ui.load_icons(&hits, cx);
                        ui.search = Search::Done(hits);
                    }
                    Err(e) => ui.search = Search::Failed(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn load_icons(&mut self, hits: &[modrinth::Hit], cx: &mut Context<Self>) {
        for hit in hits {
            let (project, Some(url)) = (hit.project_id.clone(), hit.icon_url.clone()) else {
                continue;
            };
            if self.icons.contains_key(&project) {
                continue;
            }
            cx.spawn(async move |this, cx| {
                let bytes = cx
                    .background_executor()
                    .spawn(async move { modrinth::Api::official().icon(&url) })
                    .await;
                let Ok(bytes) = bytes else { return };
                let Some(format) = view::image_format(&bytes) else {
                    return;
                };
                let _ = this.update(cx, |ui, cx| {
                    let image = Arc::new(gpui::Image::from_bytes(format, bytes));
                    ui.icons.insert(project, image);
                    cx.notify();
                });
            })
            .detach();
        }
    }
    fn save_prefs(&mut self) {
        let Some(path) = &self.prefs_path else { return };
        let prefs = prefs::Prefs {
            ram: Some(self.ram),
            // Selama sama dengan saran, pilihan ikut berubah bila RAM ditambah.
            variant: (self.variant != self.recommended).then_some(self.variant),
            java_args: self.java_args.clone(),
            // Akun Microsoft tidak disimpan; nama offline lama ikut dilupakan.
            offline_name: self
                .game
                .as_ref()
                .filter(|game| game.access.is_none())
                .map(|game| game.name.clone()),
        };
        if prefs::save(path, &prefs).is_err() {
            self.message = "Setelan tidak dapat disimpan".into();
        }
    }
    /// Teks ditampilkan apa adanya; kesalahannya muncul di bawah kolom.
    fn set_java_args(&mut self, text: &str, cx: &mut Context<Self>) {
        self.java_args = text
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|c| !c.is_control())
            .take(2000)
            .collect();
        self.save_prefs();
        cx.notify();
    }
    fn check_launcher(&mut self, cx: &mut Context<Self>) {
        self.launcher_check = Lookup::Busy;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { check::launcher() })
                .await;
            let _ = this.update(cx, |ui, cx| {
                ui.launcher_check =
                    result.map_or_else(|e| Lookup::Failed(e.to_string()), Lookup::Done);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn check_modpack(&mut self, cx: &mut Context<Self>) {
        self.modpack_check = Lookup::Busy;
        let installed = self.installed.clone();
        let variant = self.variant;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { check::modpack(installed, variant) })
                .await;
            let _ = this.update(cx, |ui, cx| {
                ui.modpack_check =
                    result.map_or_else(|e| Lookup::Failed(e.to_string()), Lookup::Done);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    /// Memeriksa status tanpa mengunci tombol utama atau menimpa pesan unduhan.
    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.status = "Memeriksa…".into();
        self.players = None;
        self.load_status(cx);
        cx.notify();
    }
    /// Memperbarui status tanpa menampilkan "Memeriksa…".
    fn load_status(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { account::server_status() })
                .await;
            let _ = this.update(cx, |ui, cx| {
                match result {
                    Ok(server) => {
                        ui.status = server.state;
                        ui.maintenance = server.message;
                        ui.players = server.players;
                        ui.discord = server.discord;
                    }
                    // Gangguan sesaat tidak menyembunyikan tombol Discord.
                    Err(_) => {
                        ui.status = "Tidak tersedia".into();
                        ui.maintenance = None;
                        ui.players = None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
impl Drop for Launcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
fn main() {
    Application::new()
        .with_assets(ui::Assets)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1160.), px(748.)), cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            cx.open_window(
                WindowOptions {
                    window_min_size: Some(size(px(820.), px(540.))),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ZokuLauncher".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_decorations: Some(WindowDecorations::Client),
                    ..Default::default()
                },
                |window, cx| {
                    window.set_window_title("ZokuLauncher");
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        focus.focus(window);
                        let prefs_path = data_dir().map(|base| base.join("Kazoku/launcher.json"));
                        let saved = prefs_path.as_deref().map(prefs::load).unwrap_or_default();
                        let memory = prefs::total_memory();
                        let ram_max = prefs::ram_max(memory);
                        let game = saved
                            .offline_name
                            .as_deref()
                            .and_then(|name| Game::offline(name).ok());
                        let mut launcher = Launcher {
                            page: Page::Home,
                            status: "Belum diperiksa".into(),
                            maintenance: None,
                            players: None,
                            discord: None,
                            ram: saved.ram.unwrap_or(4).clamp(2, ram_max),
                            ram_max,
                            variant: saved.variant.unwrap_or(prefs::recommended(memory)),
                            recommended: prefs::recommended(memory),
                            memory_gb: memory.map(|bytes| bytes.div_ceil(1 << 30)),
                            java_args: saved.java_args,
                            typing_args: false,
                            prefs_path,
                            installed: installed_version(),
                            launcher_check: Lookup::Idle,
                            modpack_check: Lookup::Idle,
                            selected: 0,
                            focus,
                            draft: game.as_ref().map(|g| g.name.clone()).unwrap_or_default(),
                            game,
                            session: guest(),
                            message: "".into(),
                            busy: None,
                            editing: false,
                            instance_ready: false,
                            stop: Arc::default(),
                            playing: false,
                            quit: Arc::default(),
                            hovered: Default::default(),
                            mods: Vec::new(),
                            extras: Vec::new(),
                            searching: false,
                            query: String::new(),
                            typing_query: false,
                            search: Search::Idle,
                            official: Default::default(),
                            icons: Default::default(),
                            offer_disable: false,
                            crash: None,
                            choosing: false,
                            picked: false,
                            offers: None,
                            log: Vec::new(),
                            log_name: String::new(),
                            log_scroll: Default::default(),
                        };
                        launcher.instance_ready = launcher.ready();
                        launcher.refresh_status(cx);
                        // Jumlah pemain disegarkan selama launcher terbuka.
                        cx.spawn(async move |this, cx| {
                            loop {
                                Timer::after(Duration::from_secs(60)).await;
                                if this.update(cx, |ui, cx| ui.load_status(cx)).is_err() {
                                    break;
                                }
                            }
                        })
                        .detach();
                        #[cfg(debug_assertions)]
                        if std::env::args().any(|arg| arg == "--uji-lokal") {
                            launcher.act(Action::Local, cx);
                        }
                        launcher
                    })
                },
            )
            .unwrap();
            cx.activate(true)
        });
}

// Memakai sesi lokal yang hanya ada di build debug.
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    #[test]
    fn profil_kustom_dinonaktifkan() {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: tidak ada tes lain yang membaca atau menulis variabel ini.
        unsafe { std::env::set_var("ZOKU_TEST_ROOT", dir.path()) };
        let (tx, _rx) = mpsc::channel();
        for (action, selected) in [(Action::Add, 0), (Action::Next, 0), (Action::Install, 1)] {
            let result = run(
                action,
                selected,
                Some(Session::Local),
                None,
                Arc::default(),
                Arc::default(),
                4,
                prefs::Variant::Regular,
                &[],
                &tx,
            );
            let error = result.err().expect("profil kustom harus ditolak");
            assert!(error.to_string().contains("dinonaktifkan"), "{error:#}");
        }
        assert!(!dir.path().join("uji-lokal").exists());
    }
}
