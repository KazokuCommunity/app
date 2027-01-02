// Tanpa ini Windows membuka jendela konsol di belakang launcher.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod catalog;
mod check;
mod crash;
mod curseforge;
mod extras;
mod fetch;
mod field;
mod jar;
mod lang;
mod library;
mod markup;
mod mclogs;
mod minecraft;
mod modrinth;
mod pack;
mod packs;
mod prefs;
mod presence;
mod problem;
mod profil;
mod profiles;
mod remote;
mod setup;
mod theme;
mod ui;
mod update;
mod view;
mod work;

use crate::lang::{t, tr};
use account::{Client, Game};
use catalog::Kind;
use field::Field;
use gpui::{
    App, AppContext as _, Application, Bounds, Context, Entity, Focusable as _, Subscription,
    Timer, TitlebarOptions, UniformListScrollHandle, Window, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use library::{Library, Load, Pictures, quietly};
use prefs::{Prefs, Profile, Variant};
use problem::Problem;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use work::{Job, Session, Update, guest, official_root};

/// Pekerjaan yang dijalankan di latar, satu per satu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Login,
    Logout,
    Microsoft,
    Java,
    Install,
    /// Seperti Install, tetapi semua berkas dibaca ulang.
    Verify,
    Play,
    Upgrade,
    /// Memasang dari pustaka.
    AddMod,
    Upload,
    // Profil kustom, ditunda.
    Next,
    Add,
    Archive,
    Folder,
    // Hanya untuk tombol utama.
    Pause,
    /// Menutup Minecraft yang sedang berjalan.
    Stop,
    Account,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Library,
    Files,
    Log,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ProfileTab {
    #[default]
    Memory,
    Window,
    Files,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Document {
    Terms,
    Privacy,
}

/// Jendela kecil di atas halaman; yang terakhir dibuka ada paling depan.
pub enum Popup {
    /// Persetujuan ketentuan saat launcher pertama kali dibuka.
    Agree,
    Read(Document),
    Account,
    /// Pilihan modpack sebelum unduhan pertama.
    Chooser,
    Profile(ProfileTab),
    Settings,
    Update,
    Notes(check::Note),
    Problem(Problem),
    Crash(Box<crash::Crash>),
    Upload,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Profile,
    Sort,
}

/// Versi Ketentuan Layanan; dinaikkan bila isinya berubah penting.
const TERMS: u32 = 1;
const VERSION_LABEL: &str = profil::VERSION;
const SAWERIA: &str = "https://saweria.co/zhartf";
/// Nama login tersimpan di Windows Credential Manager atau keyring Linux.
const SECRET: &str = "https://zokulauncher.kazoku/microsoft";

struct Fields {
    name: Entity<Field>,
    query: Entity<Field>,
    java_args: Entity<Field>,
    width: Entity<Field>,
    height: Entity<Field>,
}

struct Launcher {
    page: Page,
    page_visit: usize,
    popups: Vec<Popup>,
    menu: Option<Menu>,
    popup_scroll: gpui::ScrollHandle,
    focus: gpui::FocusHandle,
    fields: Fields,
    _listen: Vec<Subscription>,

    status: String,
    maintenance: Option<String>,
    players: Option<(u32, u32)>,
    discord: Option<String>,
    join_address: Option<String>,
    notes: Vec<check::Note>,

    prefs: Prefs,
    prefs_path: Option<PathBuf>,
    memory: Option<u64>,
    ram_max: u8,
    variant: Variant,
    recommended: Variant,

    installed: BTreeMap<Variant, String>,
    ready: bool,
    /// Modpack yang sudah terbit; `None` selama belum diketahui.
    offers: Option<Vec<pack::Offer>>,
    launcher_check: Load<check::Check>,
    modpack_check: Load<check::Check>,

    session: Session,
    selected: u64,
    game: Option<Game>,

    busy: Option<Action>,
    message: String,
    stop: Arc<AtomicBool>,
    playing: bool,
    presence: mpsc::Sender<presence::Presence>,
    /// Terpisah dari `stop`, karena menutup launcher tidak boleh menutup game.
    quit: Arc<AtomicBool>,

    mods: Vec<String>,
    extras: Vec<extras::Extra>,
    extra_updates: Load<(Vec<extras::ModUpdate>, usize)>,
    shaders: Vec<packs::Item>,
    resources: Vec<packs::Item>,
    saved_packs: Vec<packs::Saved>,
    files_kind: Kind,
    files_scroll: gpui::ScrollHandle,
    offer_disable: bool,
    library: Library,
    pictures: Pictures,

    log: Arc<Vec<String>>,
    log_path: Option<PathBuf>,
    log_scroll: UniformListScrollHandle,
    upload: Load<String>,
}

/// Folder data milik pemain. Build debug bisa memakai folder uji.
fn data_dir() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("ZOKU_DATA_DIR") {
        return Some(path.into());
    }
    dirs::data_local_dir()
}

impl Launcher {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        let prefs_path = data_dir().map(|base| base.join("Kazoku/launcher.json"));
        let prefs = prefs_path.as_deref().map(prefs::load).unwrap_or_default();
        lang::set(prefs.language);
        theme::set(prefs.theme);
        let memory = prefs::total_memory();
        let recommended = prefs::recommended(memory);
        let variant = prefs.variant.unwrap_or(recommended);
        let game = match &prefs.account {
            Some(saved) => Game::remembered(&saved.name, &saved.uuid),
            None => prefs
                .offline_name
                .as_deref()
                .and_then(|name| Game::offline(name).ok()),
        };
        let field = |cx: &mut Context<Self>, hint: &'static str, limit, allowed| {
            cx.new(|cx| Field::new(hint, limit, allowed, cx))
        };
        let fields = Fields {
            name: field(cx, name_hint(), 16, field::player_name),
            query: field(cx, query_hint(), 60, field::any),
            java_args: field(cx, java_hint(), 2000, field::any),
            width: field(cx, "1280", 5, field::digit),
            height: field(cx, "720", 5, field::digit),
        };
        if let Some(name) = &prefs.offline_name {
            fields.name.update(cx, |field, cx| field.set(name, cx));
        }
        use field::Event::*;
        let _listen = vec![
            cx.subscribe(&fields.name, |ui, _, event, cx| match event {
                Submitted => ui.use_offline(cx),
                Cancelled => ui.close_popup(cx),
                Changed => {}
            }),
            cx.subscribe(&fields.query, |ui, _, event, cx| match event {
                Submitted => ui.search(0, cx),
                Cancelled => {
                    ui.fields.query.update(cx, |field, cx| field.set("", cx));
                    ui.search(0, cx)
                }
                Changed => {}
            }),
            cx.subscribe(&fields.java_args, |ui, field, event, cx| match event {
                Changed => {
                    let text = field.read(cx).text().to_owned();
                    ui.change_profile(|profile| profile.java_args = text, cx);
                }
                _ => ui.close_popup(cx),
            }),
            cx.subscribe(&fields.width, |ui, _, event, cx| ui.window_size(event, cx)),
            cx.subscribe(&fields.height, |ui, _, event, cx| ui.window_size(event, cx)),
        ];
        let mut ui = Self {
            page: Page::Home,
            page_visit: 0,
            popups: Vec::new(),
            menu: None,
            popup_scroll: Default::default(),
            focus,
            fields,
            _listen,
            status: "Memeriksa…".into(),
            maintenance: None,
            players: None,
            discord: None,
            join_address: None,
            notes: Vec::new(),
            prefs_path,
            memory,
            ram_max: prefs::ram_max(memory),
            variant,
            recommended,
            installed: BTreeMap::new(),
            ready: false,
            offers: None,
            launcher_check: Load::Idle,
            modpack_check: Load::Idle,
            session: guest(),
            selected: 0,
            game,
            busy: None,
            message: String::new(),
            stop: Arc::default(),
            playing: false,
            presence: presence::start(),
            quit: Arc::default(),
            mods: Vec::new(),
            extras: Vec::new(),
            extra_updates: Load::Idle,
            shaders: Vec::new(),
            resources: Vec::new(),
            saved_packs: Vec::new(),
            files_kind: Kind::Mod,
            files_scroll: Default::default(),
            offer_disable: false,
            library: Library::default(),
            pictures: Pictures::default(),
            log: Arc::default(),
            log_path: None,
            log_scroll: UniformListScrollHandle::new(),
            upload: Load::Idle,
            prefs,
        };
        if ui.prefs.terms < TERMS {
            ui.popups.push(Popup::Agree);
        }
        #[cfg(debug_assertions)]
        if std::env::args().any(|arg| arg == "--uji-lokal") {
            ui.session = Session::Local;
        }
        ui.place_profile();
        ui.update_presence();
        ui.refresh_installed();
        ui.load_status(cx);
        ui.load_offers(cx);
        ui.load_notes(cx);
        ui.restore_login(cx);
        ui.check_launcher(true, cx);
        ui.check_modpack(cx);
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
        ui
    }

    // Setelan.

    fn profile(&self) -> Profile {
        self.prefs
            .profiles
            .get(&self.variant)
            .cloned()
            .unwrap_or_default()
    }
    fn ram(&self) -> u8 {
        self.profile()
            .ram
            .unwrap_or_else(|| prefs::suggested_ram(self.variant, self.memory))
            .clamp(2, self.ram_max)
    }
    fn change_profile(&mut self, change: impl FnOnce(&mut Profile), cx: &mut Context<Self>) {
        let mut profile = self.profile();
        change(&mut profile);
        if profile == Profile::default() {
            self.prefs.profiles.remove(&self.variant);
        } else {
            self.prefs.profiles.insert(self.variant, profile);
        }
        self.save_prefs();
        cx.notify();
    }
    fn save_prefs(&mut self) {
        self.update_presence();
        // Selama sama dengan saran, pilihan ikut berubah bila RAM ditambah.
        self.prefs.variant = (self.variant != self.recommended).then_some(self.variant);
        let Some(path) = &self.prefs_path else { return };
        if prefs::save(path, &self.prefs).is_err() {
            self.message = t("Settings couldn't be saved", "Setelan tidak dapat disimpan").into();
        }
    }
    fn set_language(&mut self, lang: lang::Lang, cx: &mut Context<Self>) {
        lang::set(lang);
        self.prefs.language = lang;
        // Pesan lama masih dalam bahasa sebelumnya.
        if self.busy.is_none() {
            self.message.clear();
        }
        self.save_prefs();
        for (field, hint) in [
            (&self.fields.name, name_hint()),
            (&self.fields.query, query_hint()),
            (&self.fields.java_args, java_hint()),
        ] {
            field.update(cx, |field, cx| field.set_placeholder(hint, cx));
        }
        cx.notify();
    }
    /// Mengisi kolom teks dari profil yang sedang dibuka.
    fn fill_profile_fields(&mut self, cx: &mut Context<Self>) {
        let profile = self.profile();
        let (width, height) = profile
            .window
            .map(|(w, h)| (w.to_string(), h.to_string()))
            .unwrap_or_default();
        for (field, text) in [
            (&self.fields.java_args, &profile.java_args),
            (&self.fields.width, &width),
            (&self.fields.height, &height),
        ] {
            field.update(cx, |field, cx| field.set(text, cx));
        }
    }
    fn window_size(&mut self, event: &field::Event, cx: &mut Context<Self>) {
        if !matches!(event, field::Event::Changed) {
            return self.close_popup(cx);
        }
        let read = |field: &Entity<Field>| field.read(cx).text().parse::<u16>().ok();
        // Ukuran yang belum lengkap atau terlalu kecil berarti memakai bawaan Minecraft.
        let size = read(&self.fields.width)
            .zip(read(&self.fields.height))
            .filter(|(w, h)| (320..=16384).contains(w) && (240..=16384).contains(h));
        self.change_profile(|profile| profile.window = size, cx);
    }

    // Profil modpack.

    fn installed_label(&self, variant: Variant) -> Option<String> {
        self.installed.get(&variant).cloned()
    }
    /// Membaca lagi versi yang terpasang di tiap profil.
    fn refresh_installed(&mut self) {
        self.installed.clear();
        let Some(root) = official_root() else { return };
        for variant in Variant::ALL {
            if let Some(record) = profil::version(&root, variant)
                && prefs::matches_variant(&record, variant)
                && let Some(label) = record.lines().next()
            {
                self.installed.insert(variant, label.trim().to_owned());
            }
        }
        // Tombol utama hanya menjadi MAIN bila pilihan pemain sudah lengkap.
        self.ready = setup::installed() && self.installed.contains_key(&self.variant);
        // Mode uji memasang mod dari build lokal, tanpa modpack dari server.
        #[cfg(debug_assertions)]
        if matches!(self.session, Session::Local) {
            self.ready = true;
        }
    }
    /// Menaruh folder mod profil pilihan di tempat yang dibaca Minecraft.
    fn place_profile(&mut self) {
        let Some(root) = official_root().filter(|root| root.is_dir()) else {
            return;
        };
        let result = pack::lock(&root).and_then(|_lock| profil::switch(&root, self.variant));
        if let Err(error) = result {
            // Pilihan mengikuti folder yang benar-benar ada di game.
            if let Some(active) = profil::active(&root) {
                self.variant = active;
            }
            self.fail(Action::Install, error);
        }
        self.load_files();
    }
    fn choose(&mut self, variant: Variant, cx: &mut Context<Self>) {
        self.menu = None;
        if self.busy.is_some() {
            self.message = t(
                "Wait until this finishes, or close Minecraft first.",
                "Tunggu sampai selesai, atau tutup Minecraft dulu.",
            )
            .into();
        } else if self.variant != variant {
            self.variant = variant;
            self.modpack_check = Load::Idle;
            self.extra_updates = Load::Idle;
            self.place_profile();
            self.refresh_installed();
            self.save_prefs();
            self.message = if self.ready {
                tr!(
                    "Using the {} profile",
                    "Profil {} dipakai",
                    self.variant.title()
                )
            } else {
                tr!(
                    "Press DOWNLOAD to install {}",
                    "Tekan UNDUH untuk memasang {}",
                    self.variant.title()
                )
            };
            self.fill_profile_fields(cx);
            self.check_modpack(cx);
        }
        cx.notify();
    }

    // Popup.

    fn open(&mut self, popup: Popup, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        match &popup {
            Popup::Profile(_) => self.fill_profile_fields(cx),
            Popup::Account => window.focus(&self.fields.name.focus_handle(cx)),
            Popup::Chooser => self.load_offers(cx),
            _ => self.focus.focus(window),
        }
        self.popup_scroll.set_offset(Default::default());
        self.popups.push(popup);
        cx.notify();
    }
    fn close_popup(&mut self, cx: &mut Context<Self>) {
        // Ketentuan tidak bisa ditutup tanpa dijawab.
        if !matches!(self.popups.last(), Some(Popup::Agree)) {
            self.popups.pop();
        }
        cx.notify();
    }
    /// Menampilkan galat sebagai popup, kecuali pemain sendiri yang membatalkan.
    fn fail(&mut self, action: Action, error: anyhow::Error) {
        let text = error.to_string();
        if let Some(update) = error.downcast_ref::<pack::UpdateRequired>() {
            self.modpack_check = Load::Done(check::Check {
                summary: text.clone(),
                newer: Some(update.0.clone()),
            });
            self.message = text;
            if !self
                .popups
                .iter()
                .any(|popup| matches!(popup, Popup::Update))
            {
                self.popups.push(Popup::Update);
            }
            return;
        }
        if problem::cancelled(&text) {
            self.message = text;
            return;
        }
        let found = problem::explain(action, error);
        self.message = found.title.clone();
        // Popup masalah yang lama diganti, bukan ditumpuk.
        self.popups.retain(|p| !matches!(p, Popup::Problem(_)));
        self.popups.push(Popup::Problem(found));
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.menu = None;
        self.select_page(page);
        match page {
            Page::Library if matches!(self.library.hits, Load::Idle) => self.search(0, cx),
            Page::Files => self.load_files(),
            Page::Log => self.load_log(),
            _ => {}
        }
        cx.notify();
    }
    fn select_page(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_visit += 1;
        }
    }
    fn open_link(&mut self, link: &str, cx: &mut Context<Self>) {
        if !link.starts_with("https://") || open::that_detached(link).is_err() {
            self.message = tr!("Open {link} in your browser", "Buka {link} di browser");
            cx.notify();
        }
    }
    fn open_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        let opened = official_root()
            .map(|root| root.join(folder))
            .is_some_and(|f| pack::directory(&f).is_ok() && open::that_detached(f).is_ok());
        if !opened {
            self.message = t("The folder couldn't be opened", "Folder tidak bisa dibuka").into();
            cx.notify();
        }
    }

    // Akun.

    fn use_offline(&mut self, cx: &mut Context<Self>) {
        let name = self.fields.name.read(cx).text().to_owned();
        match Game::offline(&name) {
            Ok(game) => {
                self.prefs.offline_name = Some(name);
                self.prefs.account = None;
                self.game = Some(game);
                self.popups.retain(|p| !matches!(p, Popup::Account));
                self.message = t("Offline name set", "Nama offline dipakai").into();
                self.forget_login(cx);
                self.save_prefs();
            }
            Err(error) => self.message = error.to_string(),
        }
        cx.notify();
    }
    fn use_microsoft(&mut self, game: Game, cx: &mut Context<Self>) {
        self.prefs.account = Some(prefs::Account {
            name: game.name.clone(),
            uuid: game.uuid.clone(),
        });
        if let Some(refresh) = &game.refresh {
            let saving = cx.write_credentials(SECRET, &game.name, refresh.as_bytes());
            cx.spawn(async move |this, cx| {
                if saving.await.is_err() {
                    let _ = this.update(cx, |ui, cx| {
                        ui.message = t(
                            "The sign-in couldn't be saved, so you'll have to sign in again later.",
                            "Login tidak bisa disimpan, jadi Anda perlu masuk lagi nanti.",
                        )
                        .into();
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        self.game = Some(game);
        self.save_prefs();
    }
    /// Mengambil login Microsoft dari penyimpanan rahasia sistem.
    fn restore_login(&mut self, cx: &mut Context<Self>) {
        if self.prefs.account.is_none() {
            return;
        }
        let reading = cx.read_credentials(SECRET);
        cx.spawn(async move |this, cx| {
            let saved = reading.await.ok().flatten();
            let _ = this.update(cx, |ui, _| {
                if let Some(game) = ui.game.as_mut().filter(|game| game.microsoft) {
                    game.refresh = saved.and_then(|(_, token)| String::from_utf8(token).ok());
                }
            });
        })
        .detach();
    }
    fn forget_login(&mut self, cx: &mut Context<Self>) {
        cx.delete_credentials(SECRET).detach();
    }
    fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.game = None;
        self.prefs.account = None;
        self.prefs.offline_name = None;
        self.fields.name.update(cx, |field, cx| field.set("", cx));
        self.forget_login(cx);
        self.save_prefs();
        self.message = t(
            "Account removed from this launcher",
            "Akun dihapus dari launcher ini",
        )
        .into();
        cx.notify();
    }

    // Pekerjaan utama.

    fn launch(&self) -> anyhow::Result<minecraft::Launch> {
        let profile = self.profile();
        Ok(minecraft::Launch {
            ram: self.ram(),
            java: profile.java.clone(),
            args: profile.args()?,
            window: profile.window,
            fullscreen: profile.fullscreen,
            join: profile.join,
            join_address: self.join_address.clone(),
        })
    }
    fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::Account => return self.open(Popup::Account, window, cx),
            Action::Stop => {
                if self.playing {
                    self.quit.store(true, Ordering::Relaxed);
                    self.message = t("Closing Minecraft…", "Menutup Minecraft…").into();
                    cx.notify();
                }
                return;
            }
            Action::Pause => {
                self.stop.store(true, Ordering::Relaxed);
                self.message = t("Stopping…", "Menghentikan…").into();
                cx.notify();
                return;
            }
            _ if self.busy.is_some() => return,
            // Unduhan pertama bertanya dulu, karena ukurannya besar.
            Action::Install if self.installed.is_empty() && !self.chosen() => {
                return self.open(Popup::Chooser, window, cx);
            }
            _ => {}
        }
        self.begin(action, cx);
    }
    /// Pemain sudah memilih modpack lewat popup yang masih terbuka.
    fn chosen(&self) -> bool {
        matches!(self.popups.last(), Some(Popup::Chooser))
    }
    fn begin(&mut self, action: Action, cx: &mut Context<Self>) {
        let launch = match self.launch() {
            Ok(launch) => launch,
            Err(error) if action == Action::Play => {
                self.fail(
                    action,
                    error.context(t(
                        "The Java arguments in Profile settings are wrong",
                        "Argumen Java di Pengaturan profil salah",
                    )),
                );
                cx.notify();
                return;
            }
            Err(_) => Default::default(),
        };
        self.busy = Some(action);
        self.offer_disable = false;
        self.message = match action {
            Action::Microsoft => t(
                "Continue signing in in your browser",
                "Lanjutkan login di browser",
            ),
            Action::Login => t("Contacting ZokuAccount…", "Menghubungi ZokuAccount…"),
            Action::Upgrade => t("Preparing the update…", "Menyiapkan pembaruan…"),
            Action::Java => t("Checking Java…", "Memeriksa Java…"),
            Action::Verify => t("Checking every file…", "Memeriksa semua berkas…"),
            _ => t("Checking the modpack…", "Memeriksa modpack…"),
        }
        .into();
        let (tx, rx) = async_channel::unbounded();
        self.stop = Arc::default();
        self.quit = Arc::default();
        let selected = self.selected;
        Job {
            action,
            selected,
            session: self.session.clone(),
            game: self.game.clone(),
            variant: self.variant,
            launch,
            stop: self.stop.clone(),
            quit: self.quit.clone(),
        }
        .start(tx);
        self.follow(action, selected, rx, cx);
        cx.notify();
    }
    /// Meneruskan kemajuan dan hasil pekerjaan latar ke tampilan.
    fn follow(
        &mut self,
        action: Action,
        selected: u64,
        rx: async_channel::Receiver<Update>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            loop {
                let first = rx.recv().await.unwrap_or_else(|_| {
                    Update::Failed(anyhow::anyhow!(t(
                        "The task ended unexpectedly",
                        "Proses berhenti"
                    )))
                });
                let mut news = vec![first];
                while let Ok(update) = rx.try_recv() {
                    if matches!(update, Update::Progress(_))
                        && matches!(news.last(), Some(Update::Progress(_)))
                    {
                        news.pop();
                    }
                    news.push(update);
                }
                let done = news.iter().any(finished);
                let alive = this.update(cx, |ui, cx| {
                    for update in news {
                        ui.receive(action, selected, update, cx);
                    }
                    cx.notify()
                });
                if alive.is_err() || done {
                    break;
                }
            }
        })
        .detach();
    }
    fn receive(&mut self, action: Action, selected: u64, update: Update, cx: &mut Context<Self>) {
        if finished(&update) {
            if self.playing && self.prefs.minimize {
                show_window(true, cx);
            }
            self.busy = None;
            if self.playing {
                self.playing = false;
                self.update_presence();
            }
            self.refresh_installed();
            self.load_files();
        }
        match update {
            Update::Progress(text) | Update::Done(text) => self.message = text,
            Update::Started => {
                self.playing = true;
                self.update_presence();
                self.message = t("Minecraft is running", "Minecraft berjalan").into();
                if self.prefs.minimize {
                    show_window(false, cx);
                }
            }
            Update::Renewed(game) => self.use_microsoft(*game, cx),
            Update::Ended => {
                if let Some(game) = &mut self.game {
                    game.refresh = None;
                }
                self.forget_login(cx);
            }
            Update::Profile(game) => {
                self.message = tr!("Signed in as {}", "Masuk sebagai {}", game.name);
                self.popups.retain(|p| !matches!(p, Popup::Account));
                self.use_microsoft(*game, cx);
            }
            Update::Installed(text) => {
                self.modpack_check = Load::Idle;
                self.message = text;
            }
            Update::Ready(path) => {
                if update::managed_by_deb() {
                    self.popups.retain(|popup| !matches!(popup, Popup::Update));
                    self.message = tr!(
                        "Package downloaded. Install it with your package manager: {}",
                        "Paket sudah diunduh. Pasang lewat pengelola paket: {}",
                        path.display()
                    );
                    let _ =
                        open::that(&path).or_else(|err| path.parent().map_or(Err(err), open::that));
                    return;
                }
                self.message = t(
                    "Installing the update. The launcher will reopen in a moment.",
                    "Memasang pembaruan. Launcher terbuka lagi sebentar lagi.",
                )
                .into();
                match update::install(&path) {
                    Ok(()) => cx.quit(),
                    Err(error) => self.fail(Action::Upgrade, error),
                }
            }
            Update::Crashed(found) => {
                self.message = tr!(
                    "Minecraft stopped: {}",
                    "Minecraft berhenti: {}",
                    found.cause
                );
                self.offer_disable = self.extras.iter().any(|e| e.enabled);
                if self.page == Page::Log {
                    self.load_log();
                }
                self.popups.push(Popup::Crash(found));
            }
            Update::Failed(error) => {
                if self.selected != 0 {
                    self.selected = 0;
                }
                self.fail(action, error);
            }
            Update::Logout => {
                self.selected = 0;
                self.session = guest();
                self.message = t("ZokuAccount session ended", "Sesi ZokuAccount berakhir").into();
            }
            Update::Login(client) => {
                self.session = Session::Account(client);
                self.message = t("ZokuAccount connected", "ZokuAccount tersambung").into();
            }
            Update::Selected(id) => {
                self.selected = id;
                self.message = match (action, id) {
                    (Action::Archive, _) => {
                        tr!(
                            "Custom {selected} archived. Its files are kept.",
                            "Kustom {selected} diarsipkan. Berkas tetap tersimpan."
                        )
                    }
                    (_, 0) => t("Official profile", "Profil resmi").into(),
                    _ => t(
                        "Only add JARs you trust to the extra mods folder.",
                        "Tambahkan hanya JAR tepercaya lewat folder Mod tambahan.",
                    )
                    .into(),
                };
            }
        }
    }

    fn update_presence(&self) {
        let _ = self.presence.send(presence::Presence {
            playing: self.playing,
            player: self.game.as_ref().map(|game| game.name.clone()),
            profile: self.variant.title(),
        });
    }

    // Data dari server.

    fn load_status(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = quietly(account::server_status).await;
            let _ = this.update(cx, |ui, cx| {
                match result {
                    Ok(server) => {
                        ui.status = server.state;
                        ui.maintenance = server.message;
                        ui.players = server.players;
                        ui.discord = server.discord;
                        ui.join_address = server.join_address;
                    }
                    // Gangguan sesaat tidak menyembunyikan tombol Discord.
                    Err(_) => {
                        ui.status = "Tidak terhubung".into();
                        ui.maintenance = None;
                        ui.players = None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// Versi dan ukuran modpack. Bila gagal dimuat, semua pilihan tetap terbuka.
    fn load_offers(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let offers = quietly(|| pack::offers(&Client::public())).await;
            let _ = this.update(cx, |ui, cx| {
                if let Ok(offers) = offers {
                    ui.offers = Some(offers);
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn load_notes(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if let Ok(notes) = quietly(check::notes).await {
                let _ = this.update(cx, |ui, cx| {
                    ui.notes = notes;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    // Pembaruan.

    fn check_launcher(&mut self, announce: bool, cx: &mut Context<Self>) {
        if matches!(self.launcher_check, Load::Busy) {
            return;
        }
        self.launcher_check = Load::Busy;
        cx.spawn(async move |this, cx| {
            let result = quietly(check::launcher).await;
            let _ = this.update(cx, |ui, cx| {
                let newer = result.as_ref().is_ok_and(|check| check.newer.is_some());
                ui.launcher_check = finish(result);
                if announce && newer && !ui.popups.iter().any(|p| matches!(p, Popup::Update)) {
                    // Di bawah popup lain yang sudah lebih dulu terbuka.
                    ui.popups.insert(0, Popup::Update);
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn check_modpack(&mut self, cx: &mut Context<Self>) {
        if matches!(self.modpack_check, Load::Busy) {
            return;
        }
        self.modpack_check = Load::Busy;
        let variant = self.variant;
        let installed = self.installed_label(variant);
        cx.spawn(async move |this, cx| {
            let current = installed.clone();
            let result = quietly(move || check::modpack(installed, variant)).await;
            let _ = this.update(cx, |ui, cx| {
                if ui.variant == variant
                    && ui.installed_label(variant) == current
                    && matches!(ui.modpack_check, Load::Busy)
                {
                    ui.modpack_check = finish(result);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
    fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.check_launcher(false, cx);
        self.check_modpack(cx);
    }

    // Log.

    fn load_log(&mut self) {
        self.log_path = official_root().and_then(|root| crash::newest_log(&root.join("game")));
        self.log = Arc::new(
            self.log_path
                .as_deref()
                .map(|path| crash::tail(path, 3000))
                .unwrap_or_default(),
        );
        self.log_scroll.scroll_to_item(
            self.log.len().saturating_sub(1),
            gpui::ScrollStrategy::Bottom,
        );
        if !matches!(self.upload, Load::Busy) {
            self.upload = Load::Idle;
        }
    }
    /// Mengunggah laporan crash bila ada, atau log yang sedang ditampilkan.
    fn upload_log(&mut self, cx: &mut Context<Self>) {
        let crash = self.popups.iter().rev().find_map(|popup| match popup {
            Popup::Crash(found) => found.report.clone(),
            _ => None,
        });
        let path = crash
            .or_else(|| official_root().and_then(|root| crash::newest_log(&root.join("game"))));
        let Some(path) = path else {
            self.upload = Load::Failed(
                t(
                    "There's no log to upload yet.",
                    "Belum ada log untuk diunggah.",
                )
                .into(),
            );
            cx.notify();
            return;
        };
        self.upload = Load::Busy;
        cx.spawn(async move |this, cx| {
            let result = quietly(move || mclogs::upload(&path)).await;
            let _ = this.update(cx, |ui, cx| {
                ui.upload = match result {
                    Ok(url) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                        Load::Done(url)
                    }
                    Err(error) => Load::Failed(error.to_string()),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn name_hint() -> &'static str {
    t("Player name", "Nama pemain")
}
fn query_hint() -> &'static str {
    t(
        "Search by name or purpose, for example minimap",
        "Cari nama atau fungsi, misalnya minimap",
    )
}
fn java_hint() -> &'static str {
    t(
        "Example: -XX:+AlwaysPreTouch",
        "Contoh: -XX:+AlwaysPreTouch",
    )
}
/// Mengecilkan jendela selama bermain, lalu memunculkannya lagi.
fn show_window(visible: bool, cx: &mut Context<Launcher>) {
    cx.defer(move |cx| {
        for handle in cx.windows() {
            let _ = handle.update(cx, |_, window, _| {
                if visible {
                    window.activate_window()
                } else {
                    window.minimize_window()
                }
            });
        }
    });
}
fn finished(update: &Update) -> bool {
    !matches!(
        update,
        Update::Progress(_) | Update::Started | Update::Renewed(_) | Update::Ended
    )
}
fn finish(result: anyhow::Result<check::Check>) -> Load<check::Check> {
    result.map_or_else(|e| Load::Failed(e.to_string()), Load::Done)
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
            field::bind(cx);
            let bounds = Bounds::centered(None, size(px(1180.), px(748.)), cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            cx.open_window(
                WindowOptions {
                    window_min_size: Some(size(px(860.), px(560.))),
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
                    cx.new(|cx| Launcher::new(window, cx))
                },
            )
            .unwrap();
            cx.activate(true)
        });
}
