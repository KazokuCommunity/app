mod account;
mod check;
mod minecraft;
mod pack;
mod prefs;
mod profiles;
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
    Account,
    Page(Page),
    Status,
    Ram(u8),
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
}
enum Update {
    Progress(String),
    Logout,
    Login(Client),
    Selected(u64),
    Profile(Game),
    Done(String),
    Installed(String),
    Failed(String),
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
    hovered: std::collections::HashMap<&'static str, bool>,
    mods: Vec<String>,
}
// Support (login ZokuAccount dan profil kustom) ditunda, lihat docs/RENCANA.md.
const SUPPORT: bool = false;

fn guest() -> Option<Session> {
    Some(Session::Player(Client::public()))
}

fn run(
    action: Action,
    selected: u64,
    session: Option<Session>,
    game: Option<Game>,
    stop: Arc<AtomicBool>,
    ram: u8,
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
    let base = dirs::data_local_dir()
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
    let version = match session {
        Session::Account(client) | Session::Player(client) => {
            pack::install_profile(&root, &client, &stop, report, custom)?
        }
        #[cfg(debug_assertions)]
        Session::Local => {
            report("Memasang mod Kazoku Login dari build lokal…".into());
            pack::install_local(&root, &stop, custom)?;
            "uji lokal".into()
        }
    };
    if !custom {
        // Dibaca halaman Pengaturan untuk membandingkan versi.
        std::fs::write(root.join(VERSION_FILE), &version)?;
    }
    if matches!(action, Action::Install | Action::Play) {
        setup::prepare(&stop, &report)?;
    }
    if action == Action::Play {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        let game = game.context("Pilih akun game")?;
        report("Minecraft berjalan · Tutup game untuk kembali".into());
        minecraft::play(&root, &game, ram, java_args)?;
    }
    Ok(Update::Installed(format!(
        "Instance {version} siap dimainkan"
    )))
}
impl Launcher {
    fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if let Action::Page(page) = action {
            // Tombol halaman yang sedang terbuka menutupnya lagi.
            self.page = if self.page == page { Page::Home } else { page };
            self.editing = false;
            self.typing_args = false;
            if self.busy.is_none() {
                self.message.clear();
            }
            if self.page == Page::Mods {
                self.load_mods();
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
            Action::Discord => {
                if let Some(link) = &self.discord {
                    if open::that_detached(link).is_err() {
                        self.message = format!("Buka {link} di browser");
                        cx.notify();
                    }
                }
                return;
            }
            _ => {}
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
        match action {
            Action::Ram(gb) => {
                let gb = gb.clamp(2, self.ram_max);
                if self.ram != gb {
                    self.ram = gb;
                    self.save_prefs();
                }
            }
            Action::Official => {
                self.selected = 0;
                self.instance_ready = false;
                self.message = "Profil resmi dipilih".into();
            }
            Action::Logout if !matches!(self.session, Some(Session::Account(_))) => {
                self.page = Page::Home;
                self.selected = 0;
                self.session = guest();
                self.instance_ready = false;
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
                let (client, game, stop) =
                    (self.session.clone(), self.game.clone(), self.stop.clone());
                let selected = self.selected;
                let ram = self.ram;
                std::thread::spawn(move || {
                    let result = run(action, selected, client, game, stop, ram, &java_args, &tx)
                        .unwrap_or_else(|e| Update::Failed(e.to_string()));
                    let _ = tx.send(result);
                });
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
                        let done = !matches!(msg, Update::Progress(_));
                        if this
                            .update(cx, |ui, cx| {
                                if done {
                                    ui.busy = None
                                }
                                match msg {
                                    Update::Logout => {
                                        ui.selected=0;
                                        ui.session=guest();
                                        ui.instance_ready=false;
                                        ui.game=None;
                                        ui.draft.clear();
                                        ui.editing=false;
                                        ui.page=Page::Home;
                                        ui.message="Sesi ZokuAccount berakhir".into();
                                    }
                                    Update::Selected(id) => {
                                        if ui.selected!=id{ui.instance_ready=false;}
                                        ui.selected = id;
                                        ui.message = if action == Action::Archive {
                                            format!("Kustom {selected} diarsipkan. Berkas tetap tersimpan.")
                                        } else if id == 0 {
                                            "Profil resmi".into()
                                        } else {
                                            "Tambahkan hanya JAR tepercaya lewat folder Mod tambahan.".into()
                                        };
                                    }
                                    Update::Failed(s) => {
                                        if action==Action::Install{ui.instance_ready=false;}
                                        let profile_action = matches!(action, Action::Install | Action::Play
                                            | Action::Next | Action::Folder | Action::Archive | Action::Add | Action::GameFolder);
                                        if ui.selected != 0 && profile_action {
                                            ui.selected = 0;
                                            ui.instance_ready=false;
                                            ui.message = format!("{s} · Kembali ke profil resmi. Berkas kustom tetap disimpan.");
                                        } else {
                                            ui.message = s;
                                        }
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
                                        ui.instance_ready=false;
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
        cx.notify();
    }
}
const VERSION_FILE: &str = "versi-modpack";

/// Folder profil resmi tempat modpack dipasang.
fn official_root() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("Kazoku/original"))
}

fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(official_root()?.join(VERSION_FILE)).ok()?;
    Some(text.trim().to_owned()).filter(|version| !version.is_empty())
}

impl Launcher {
    fn load_mods(&mut self) {
        self.mods = official_root()
            .map(|root| view::mod_files(&root.join("game/mods")))
            .unwrap_or_default();
    }
    fn save_prefs(&mut self) {
        let Some(path) = &self.prefs_path else { return };
        let prefs = prefs::Prefs {
            ram: Some(self.ram),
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
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { check::modpack(installed) })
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
                        let prefs_path =
                            dirs::data_local_dir().map(|base| base.join("Kazoku/launcher.json"));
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
                            hovered: Default::default(),
                            mods: Vec::new(),
                        };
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
                Arc::new(AtomicBool::new(false)),
                4,
                &[],
                &tx,
            );
            let error = result.err().expect("profil kustom harus ditolak");
            assert!(error.to_string().contains("dinonaktifkan"), "{error:#}");
        }
        assert!(!dir.path().join("uji-lokal").exists());
    }
}
