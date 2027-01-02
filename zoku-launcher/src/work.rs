//! Pekerjaan latar tombol utama: memasang, bermain, login, dan memperbarui launcher.
use crate::lang::{t, tr};
use crate::{
    Action, VERSION_LABEL, account,
    account::{Client, Game},
    crash, data_dir, extras, minecraft, pack,
    prefs::Variant,
    problem::Problem,
    profil, profiles, setup, update,
};
use anyhow::{Context as _, Result};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

// Support (login ZokuAccount dan profil kustom) ditunda, lihat docs/RENCANA.md.
pub const SUPPORT: bool = false;

#[derive(Clone)]
pub enum Session {
    Account(Client),
    Player(Client),
    #[cfg(debug_assertions)]
    Local,
}
pub fn guest() -> Session {
    Session::Player(Client::public())
}

pub enum Update {
    Progress(String),
    /// Login Microsoft diperbarui; tokennya perlu disimpan lagi.
    Renewed(Box<Game>),
    /// Login tersimpan sudah tidak berlaku.
    Ended,
    Started,
    Logout,
    Login(Client),
    Selected(u64),
    Profile(Box<Game>),
    Done(String),
    Installed(String),
    /// Installer launcher sudah diperiksa dan siap dijalankan.
    Ready(PathBuf),
    Failed(anyhow::Error),
    Crashed(Box<crash::Crash>),
}

pub struct Job {
    pub action: Action,
    pub selected: u64,
    pub session: Session,
    pub game: Option<Game>,
    pub variant: Variant,
    pub launch: minecraft::Launch,
    pub stop: Arc<AtomicBool>,
    pub quit: Arc<AtomicBool>,
}

/// Folder profil resmi tempat modpack dipasang.
pub fn official_root() -> Option<PathBuf> {
    Some(data_dir()?.join("Kazoku/original"))
}

impl Job {
    pub fn start(self, tx: async_channel::Sender<Update>) {
        std::thread::spawn(move || {
            let result = self
                .run(&tx)
                .unwrap_or_else(|e| match e.downcast::<crash::Crashed>() {
                    Ok(crash::Crashed(found)) => Update::Crashed(Box::new(found)),
                    Err(e) => Update::Failed(e),
                });
            let _ = tx.try_send(result);
        });
    }

    /// Memastikan token Minecraft masih berlaku sebelum game dijalankan.
    fn player(&self, tx: &async_channel::Sender<Update>) -> Result<Game> {
        let game = self
            .game
            .clone()
            .context(t("Choose a game account first", "Pilih akun game dulu"))?;
        if game.fresh() {
            return Ok(game);
        }
        let Some(refresh) = &game.refresh else {
            return Err(Problem::new(
                t("Sign in with Microsoft again", "Masuk Microsoft lagi"),
                t("The saved sign-in wasn't found on this computer. Sign in once more, or play with an offline name.", "Login yang tersimpan tidak ditemukan di komputer ini. Masuk sekali lagi, atau mainkan dengan nama offline."),
            )
            .into());
        };
        let _ = tx.try_send(Update::Progress(
            t(
                "Refreshing your Microsoft sign-in…",
                "Memperbarui login Microsoft…",
            )
            .into(),
        ));
        match Game::resume(refresh) {
            Ok(renewed) => {
                let _ = tx.try_send(Update::Renewed(Box::new(renewed.clone())));
                Ok(renewed)
            }
            Err(error) => {
                if account::session_ended(&error) {
                    let _ = tx.try_send(Update::Ended);
                }
                Err(error)
            }
        }
    }

    fn run(&self, tx: &async_channel::Sender<Update>) -> Result<Update> {
        let (action, selected, stop) = (self.action, self.selected, &*self.stop);
        let report = |line| {
            let _ = tx.try_send(Update::Progress(line));
        };
        match action {
            Action::Logout => {
                if let Session::Account(client) = &self.session {
                    client.revoke()?;
                }
                return Ok(Update::Logout);
            }
            Action::Upgrade => {
                let folder = data_dir()
                    .context(t(
                        "The data folder wasn't found",
                        "Folder data tidak ditemukan",
                    ))?
                    .join("Kazoku/pembaruan");
                return Ok(match update::download(&folder, stop, report)? {
                    Some(path) => Update::Ready(path),
                    None => Update::Done(
                        t(
                            "ZokuLauncher is up to date",
                            "ZokuLauncher sudah versi terbaru",
                        )
                        .into(),
                    ),
                });
            }
            Action::Login => return Ok(Update::Login(Client::login(stop, report)?)),
            Action::Microsoft => {
                return Ok(Update::Profile(Box::new(Game::microsoft(stop)?)));
            }
            Action::Java => {
                match &self.launch.java {
                    Some(java) => minecraft::check_java(java)?,
                    None => drop(minecraft::java()?),
                }
                return Ok(Update::Done(
                    t("Java 21 x64 is ready", "Java 21 x64 siap dipakai").into(),
                ));
            }
            _ => {}
        }
        let player = match action {
            Action::Play => Some(self.player(tx)?),
            _ => None,
        };
        let base = data_dir()
            .context(t(
                "The data folder wasn't found",
                "Folder data tidak ditemukan",
            ))?
            .join("Kazoku");
        let custom = selected != 0;
        let manage = matches!(
            action,
            Action::Next | Action::Add | Action::Archive | Action::Folder
        );
        anyhow::ensure!(
            SUPPORT || !(custom || manage),
            t(
                "Custom profiles are turned off for now",
                "Profil kustom dinonaktifkan sementara"
            )
        );
        let root = match &self.session {
            Session::Account(c) => {
                let me = c.api("me", None)?;
                anyhow::ensure!(
                    me["account_id"] == c.id,
                    t(
                        "The account changed. Sign in again.",
                        "Akun berubah. Masuk kembali."
                    )
                );
                if custom || manage {
                    anyhow::ensure!(
                        me["support_active"] == true,
                        t(
                            "Support isn't active. Choose the official profile.",
                            "Support tidak aktif. Pilih profil resmi."
                        )
                    );
                }
                if manage {
                    return profiles::manage(profiles::folder(c)?, action, selected);
                }
                if custom {
                    let path = profiles::folder(c)?.join(selected.to_string());
                    anyhow::ensure!(
                        path.is_dir(),
                        t("This profile has been archived", "Profil sudah diarsipkan")
                    );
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
                            t(
                                "ZOKU_TEST_ROOT must be an absolute path",
                                "ZOKU_TEST_ROOT harus berupa jalur absolut"
                            )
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
        if !custom {
            profil::switch(&root, self.variant)?;
        }
        let thorough = action == Action::Verify;
        let mode = match action {
            Action::Play => pack::InstallMode::Play,
            Action::Verify => pack::InstallMode::Verify,
            _ => pack::InstallMode::Sync,
        };
        let install = || match &self.session {
            Session::Account(client) | Session::Player(client) => {
                pack::install_profile(&root, client, stop, report, custom, self.variant, mode)
            }
            #[cfg(debug_assertions)]
            Session::Local => {
                report(
                    t(
                        "Installing zokuLoginSystem from the local build…",
                        "Memasang zokuLoginSystem dari build lokal…",
                    )
                    .into(),
                );
                pack::install_local(&root, stop, custom)?;
                Ok(t("local test", "uji lokal").into())
            }
        };
        let mut version = install()?;
        let mut notes = Vec::new();
        if !custom {
            let off = extras::disable_duplicates(&root).unwrap_or_default();
            if !off.is_empty() {
                notes.push(tr!("{} turned off", "{} dimatikan", off.join(", ")));
                version = install()?;
            }
            let gone = crate::packs::banish_xray(&root).unwrap_or_default();
            if !gone.is_empty() {
                notes.push(tr!(
                    "{} removed because of X-ray",
                    "{} disingkirkan karena X-ray",
                    gone.join(", ")
                ));
            }
            // Dibaca tombol utama dan Pengaturan untuk membandingkan versi.
            let record = format!("{version}\n{}", self.variant.name());
            std::fs::write(profil::dir(&root).join(VERSION_LABEL), record)?;
        }
        setup::prepare(thorough, stop, &report)?;
        if let Some(player) = player {
            anyhow::ensure!(!stop.load(Ordering::Relaxed), t("Cancelled", "Dibatalkan"));
            minecraft::play(&root, &player, &self.launch, &self.quit, || {
                let _ = tx.try_send(Update::Started);
            })?;
            return Ok(Update::Installed(
                if self.quit.load(Ordering::Relaxed) {
                    t("Minecraft was stopped", "Minecraft dihentikan")
                } else {
                    t("See you next time", "Sampai jumpa lagi")
                }
                .into(),
            ));
        }
        notes.insert(
            0,
            if thorough {
                t(
                    "Every file has been checked",
                    "Semua berkas sudah diperiksa",
                )
                .into()
            } else {
                tr!(
                    "Modpack {version} is ready to play",
                    "Modpack {version} siap dimainkan"
                )
            },
        );
        Ok(Update::Installed(notes.join(" · ")))
    }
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
        let (tx, _rx) = async_channel::unbounded();
        for (action, selected) in [(Action::Add, 0), (Action::Next, 0), (Action::Install, 1)] {
            let job = Job {
                action,
                selected,
                session: Session::Local,
                game: None,
                variant: Variant::Regular,
                launch: Default::default(),
                stop: Arc::default(),
                quit: Arc::default(),
            };
            let error = job.run(&tx).err().expect("profil kustom harus ditolak");
            assert!(error.to_string().contains("dinonaktifkan"), "{error:#}");
        }
        assert!(!dir.path().join("uji-lokal").exists());
    }

    #[test]
    fn akun_microsoft_tanpa_sesi_diminta_masuk_lagi() {
        let (tx, _rx) = async_channel::unbounded();
        let job = Job {
            action: Action::Play,
            selected: 0,
            session: guest(),
            game: Game::remembered("Steve", "5627dd98e6be3c21b8a8e92344183641"),
            variant: Variant::Regular,
            launch: Default::default(),
            stop: Arc::default(),
            quit: Arc::default(),
        };
        let error = job.run(&tx).err().unwrap();
        assert!(error.downcast_ref::<Problem>().is_some(), "{error:#}");
    }
}
