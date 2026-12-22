mod account;
mod minecraft;
mod pack;
mod profiles;
mod ui;
mod update;
use ui::Page;

use account::{Client, Game};
use anyhow::{Context as _, Result};
use gpui::{
    App, Application, Bounds, Context, Timer, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, size,
};
use std::{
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
    Settings,
    Page(Page),
    Status,
    Ram(u8),
    Official,
    GameFolder,
    Next,
    Add,
    Archive,
    Folder,
    Notes,
    Upgrade,
}
enum Update {
    Progress(String),
    Status((String, Option<String>)),
    News(String),
    Logout,
    Login(Client),
    Selected(u64),
    Profile(Game),
    Done(String),
    Installed(String),
    Failed(String),
}
#[derive(Clone)]
enum Session {
    Account(Client),
    #[cfg(debug_assertions)]
    Local,
}

struct Launcher {
    page: Page,
    status: String,
    maintenance: Option<String>,
    news: Option<String>,
    ram: u8,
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
}
fn run(
    action: Action,
    selected: u64,
    session: Option<Session>,
    game: Option<Game>,
    stop: Arc<AtomicBool>,
    ram: u8,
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
        Action::Notes => return Ok(Update::News(account::notes()?)),
        Action::Status => return Ok(Update::Status(account::server_status()?)),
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
        Session::Account(client) => pack::install_profile(&root, &client, &stop, report, custom)?,
        #[cfg(debug_assertions)]
        Session::Local => {
            report("Memasang mod Kazoku Login dari build lokal…".into());
            pack::install_local(&root, &stop, custom)?;
            "uji lokal".into()
        }
    };
    if action == Action::Play {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        let game = game.context("Pilih akun game")?;
        report("Minecraft berjalan · Tutup game untuk kembali".into());
        minecraft::play(&root, &game, ram)?;
    }
    Ok(Update::Installed(format!(
        "Instance {version} siap dimainkan"
    )))
}
impl Launcher {
    fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if let Action::Page(page) = action {
            self.page = page;
            if self.busy.is_none() {
                self.message.clear();
            }
            cx.notify();
            return;
        }
        if action == Action::Pause {
            self.stop.store(true, Ordering::Relaxed);
            self.message = "Menghentikan proses…".into();
            cx.notify();
            return;
        }
        #[cfg(debug_assertions)]
        if action == Action::Local && self.busy.is_none() && self.session.is_none() {
            self.session = Some(Session::Local);
            self.message = "Ketik nama offline lalu tekan Enter.".into();
            self.editing = true;
            cx.notify();
            return;
        }
        if self.busy.is_some()
            || self.session.is_none()
                && !matches!(
                    action,
                    Action::Login
                        | Action::Upgrade
                        | Action::Notes
                        | Action::Status
                        | Action::Ram(_)
                )
        {
            return;
        }
        match action {
            Action::Ram(gb) => self.ram = gb,
            Action::Official => {
                self.selected = 0;
                self.instance_ready = false;
                self.message = "Profil resmi dipilih".into();
            }
            Action::Logout if !matches!(self.session, Some(Session::Account(_))) => {
                self.page = Page::Home;
                self.selected = 0;
                self.session = None;
                self.instance_ready = false;
                self.game = None;
                self.draft.clear();
                self.editing = false;
                self.message = "Sesi lokal telah dihapus".into()
            }
            Action::Settings => {
                self.editing = !self.editing;
                self.message = match &self.session {
                    Some(Session::Account(c)) => format!("ID ZokuAccount untuk Support · {}", c.id),
                    _ => "Ketik nama offline lalu tekan Enter".into(),
                }
            }
            Action::Offline => match Game::offline(&self.draft) {
                Ok(g) => {
                    self.game = Some(g);
                    self.editing = false;
                    self.message = "Identitas offline dipilih".into()
                }
                Err(e) => self.message = e.to_string(),
            },
            _ => {
                self.busy = Some(action);
                if action == Action::Microsoft {
                    self.editing = false;
                }
                self.message = match action {
                    Action::Microsoft => "Lanjutkan login Microsoft di browser",
                    Action::Login => "Menghubungi ZokuAccount…",
                    Action::Status => "Memeriksa status server…",
                    Action::Notes => "Memuat catatan rilis…",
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
                    let result = run(action, selected, client, game, stop, ram, &tx)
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
                                        ui.session=None;
                                        ui.instance_ready=false;
                                        ui.game=None;
                                        ui.draft.clear();
                                        ui.editing=false;
                                        ui.page=Page::Home;
                                        ui.message="Sesi ZokuAccount berakhir".into();
                                    }
                                    Update::News(news) => {ui.news = Some(news);ui.message = "Catatan rilis diperbarui".into();}
                                    Update::Status((status, message)) => {
                                        ui.status = status;
                                        ui.maintenance = message;
                                        ui.message = "Status server diperbarui".into();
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
                                        if action == Action::Status {
                                            ui.status = "Tidak tersedia".into();
                                            ui.maintenance = None;
                                        }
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
                                        ui.message=s;
                                    }
                                    Update::Profile(g) => {
                                        ui.game = Some(g);
                                        ui.message = "Profil Microsoft terverifikasi".into()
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
                    ..Default::default()
                },
                |window, cx| {
                    window.set_window_title("ZokuLauncher");
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        focus.focus(window);
                        let launcher = Launcher {
                            page: Page::Home,
                            status: "Belum diperiksa".into(),
                            maintenance: None,
                            news: None,
                            ram: 4,
                            selected: 0,
                            focus,
                            game: None,
                            session: None,
                            draft: String::new(),
                            message: "".into(),
                            busy: None,
                            editing: false,
                            instance_ready: false,
                            stop: Arc::default(),
                        };
                        #[cfg(debug_assertions)]
                        let mut launcher = launcher;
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
