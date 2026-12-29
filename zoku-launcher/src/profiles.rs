use crate::lang::t;
use crate::{Action, Update, account::Client, pack};
use anyhow::{Context, Result, ensure};
use std::{fs, path::PathBuf};

pub fn folder(c: &Client) -> Result<PathBuf> {
    let account = uuid::Uuid::parse_str(&c.id)?;
    let mut path = dirs::data_local_dir().context(t(
        "The data folder wasn't found",
        "Folder data tidak ditemukan",
    ))?;
    for part in ["Kazoku", "profiles", &account.to_string()] {
        path.push(part);
        pack::directory(&path)?;
    }
    Ok(path)
}

// Acquire locks in the same order as manage. While the base is locked,
// archiving can close the child handle before renaming on Windows.
pub fn lock_custom(root: &std::path::Path) -> Result<fs::File> {
    let _base = pack::lock(root.parent().context(t(
        "The profile folder wasn't found",
        "Folder profil tidak ditemukan",
    ))?)?;
    ensure!(
        root.is_dir(),
        t("This profile has been archived", "Profil sudah diarsipkan")
    );
    pack::lock(root)
}

pub fn manage(base: PathBuf, action: Action, selected: u64) -> Result<Update> {
    let _lock = pack::lock(&base)?;
    let mut ids = vec![0];
    // Another window may still have an archived profile selected.
    let mut last_archived = 0;
    for item in fs::read_dir(&base)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            let name = item.file_name();
            let name = name.to_string_lossy();
            if let Ok(id) = name.parse::<u64>() {
                if id > 0 && name == id.to_string() {
                    ids.push(id)
                }
            } else if let Some((number, suffix)) =
                name.strip_prefix("arsip-").and_then(|s| s.split_once('-'))
                && let Ok(id) = number.parse::<u64>()
                && uuid::Uuid::parse_str(suffix).is_ok()
            {
                last_archived = last_archived.max(id);
            }
        }
    }
    ids.sort_unstable();
    let mut next = selected;
    match action {
        Action::Add => {
            next = last_archived
                .max(*ids.last().unwrap())
                .checked_add(1)
                .context(t("No profile numbers left", "Nomor profil habis"))?;
            fs::create_dir(base.join(next.to_string()))?;
            fs::create_dir(base.join(next.to_string()).join("tambahan"))?;
        }
        Action::Archive | Action::Folder => {
            ensure!(
                selected != 0 && ids.contains(&selected),
                t("Choose a custom profile", "Pilih profil kustom")
            );
            let root = base.join(selected.to_string());
            let guard = pack::lock(&root)?;
            if action == Action::Archive {
                drop(guard);
                fs::rename(
                    root,
                    base.join(format!("arsip-{}-{}", selected, uuid::Uuid::new_v4())),
                )?;
                next = 0;
            } else {
                let dir = root.join("tambahan");
                pack::directory(&dir)?;
                open::that(dir)?;
            }
        }
        _ => next = ids.iter().copied().find(|n| *n > selected).unwrap_or(0),
    }
    Ok(Update::Selected(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_ids_cannot_select_a_new_profile() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().join("profiles");
        let select = |action, id| manage(base.clone(), action, id);
        select(Action::Add, 0)?;
        select(Action::Archive, 1)?;
        assert!(matches!(select(Action::Next, 0)?, Update::Selected(0)));
        assert!(matches!(select(Action::Add, 0)?, Update::Selected(2)));
        assert!(select(Action::Archive, 1).is_err());
        assert!(lock_custom(&base.join("1")).is_err());
        assert!(matches!(select(Action::Next, 0)?, Update::Selected(2)));
        Ok(())
    }

    #[test]
    fn custom_profiles_are_isolated_and_archive_keeps_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().join("profiles");
        let select = |action, id| match manage(base.clone(), action, id)? {
            Update::Selected(next) => Ok(next),
            _ => anyhow::bail!("Hasil pengelolaan profil tidak sesuai"),
        };
        assert!(select(Action::Archive, 0).is_err());
        assert_eq!(select(Action::Add, 0)?, 1);
        fs::write(base.join("1/tambahan/demo.jar"), b"demo")?;
        assert_eq!(select(Action::Add, 1)?, 2);
        assert!(!base.join("2/tambahan/demo.jar").exists());
        assert_eq!(select(Action::Next, 2)?, 0);
        assert_eq!(select(Action::Next, 0)?, 1);
        assert_eq!(select(Action::Next, 1)?, 2);
        let in_use = lock_custom(&base.join("1"))?;
        assert!(select(Action::Archive, 1).is_err());
        drop(in_use);
        assert_eq!(select(Action::Archive, 1)?, 0);
        assert!(lock_custom(&base.join("1")).is_err());
        assert!(!base.join("1").exists());
        assert_eq!(select(Action::Next, 0)?, 2);
        let archive = fs::read_dir(&base)?
            .filter_map(Result::ok)
            .find(|item| item.file_name().to_string_lossy().starts_with("arsip-1-"))
            .context("Arsip tidak ditemukan")?;
        assert_eq!(fs::read(archive.path().join("tambahan/demo.jar"))?, b"demo");
        Ok(())
    }

    #[cfg(debug_assertions)]
    #[test]
    #[ignore = "requires JDK 21 and the locally built zokuLoginSystem JAR"]
    fn local_install_repairs_core_and_preserves_extras() -> Result<()> {
        use std::sync::atomic::AtomicBool;
        crate::minecraft::java()?;
        let temp = tempfile::tempdir()?;
        let base = temp.path().join("profiles");
        manage(base.clone(), Action::Add, 0)?;
        let profile = base.join("1");
        let stop = AtomicBool::new(false);
        fs::write(profile.join("tambahan/demo.jar"), b"demo")?;
        pack::install_local(&profile, &stop, true)?;
        let mods = profile.join("game/mods");
        let core = mods.join("zokuLoginSystem.jar");
        let original = fs::read(&core)?;
        assert!(original.starts_with(b"PK"));
        fs::write(&core, b"broken")?;
        pack::install_local(&profile, &stop, true)?;
        assert_eq!(fs::read(&core)?, original);
        assert_eq!(fs::read(mods.join("demo.jar"))?, b"demo");
        fs::write(profile.join("tambahan/ZokuLoginSystem.jar"), b"conflict")?;
        assert!(pack::install_local(&profile, &stop, true).is_err());
        assert_eq!(fs::read(&core)?, original);
        fs::remove_file(profile.join("tambahan/ZokuLoginSystem.jar"))?;
        fs::remove_file(profile.join("tambahan/demo.jar"))?;
        let cancelled = AtomicBool::new(true);
        assert!(pack::install_local(&profile, &cancelled, true).is_err());
        assert!(mods.join("demo.jar").exists());
        pack::install_local(&profile, &stop, true)?;
        assert!(!mods.join("demo.jar").exists());
        assert_eq!(fs::read(core)?, original);
        Ok(())
    }
}
