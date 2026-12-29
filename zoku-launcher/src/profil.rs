//! Folder mod tiap profil modpack.
//!
//! Minecraft membaca `game/mods`, jadi folder itu selalu milik profil yang sedang dipakai.
//! Folder profil lain menunggu di `profil/<nama>/mods`. Berganti profil hanya memindahkan
//! folder, tanpa mengunduh atau menyalin. Setelan, dunia, dan config tetap satu.
use crate::lang::t;
use crate::{pack, prefs::Variant};
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MARKER: &str = "profil/aktif";
/// Catatan milik tiap profil.
pub const VERSION: &str = "versi-modpack";
pub const RECORD: &str = "berkas-modpack.json";
pub const EXTRAS: &str = "tambahan.json";

fn home(root: &Path, variant: Variant) -> PathBuf {
    root.join("profil").join(variant.name())
}

/// Profil yang modnya ada di `game/mods`. `None` untuk folder yang belum memakai tata letak ini.
pub fn active(root: &Path) -> Option<Variant> {
    let marker = fs::read_to_string(root.join(MARKER)).ok()?;
    Variant::parse(marker.split('>').next()?.trim())
}

/// Tempat catatan profil yang sedang dipakai.
pub fn dir(root: &Path) -> PathBuf {
    active(root).map_or_else(|| root.to_owned(), |variant| home(root, variant))
}

/// Folder dan catatan profil lain, sebagai sumber mod yang sama tanpa mengunduh lagi.
pub fn others(root: &Path) -> Vec<PathBuf> {
    let Some(active) = active(root) else {
        return Vec::new();
    };
    Variant::ALL
        .into_iter()
        .filter(|variant| *variant != active)
        .map(|variant| home(root, variant))
        .collect()
}

/// Catatan versi terpasang milik satu profil.
pub fn version(root: &Path, variant: Variant) -> Option<String> {
    let dir = match active(root) {
        Some(_) => home(root, variant),
        None => root.to_owned(),
    };
    fs::read_to_string(dir.join(VERSION)).ok()
}

fn mark(root: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let folder = root.join("profil");
    let mut file = tempfile::NamedTempFile::new_in(&folder)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(root.join(MARKER))?;
    Ok(())
}

/// Memindahkan data launcher 0.1.x, yang hanya punya satu folder mod.
fn migrate(root: &Path, wanted: Variant) -> Result<Variant> {
    let old = fs::read_to_string(root.join(VERSION)).unwrap_or_default();
    let label = old.lines().next().unwrap_or_default().trim();
    let current = Variant::ALL
        .into_iter()
        .find(|variant| label.ends_with(&format!("({})", variant.name())))
        .unwrap_or(wanted);
    for variant in Variant::ALL {
        pack::directory(&home(root, variant))?;
    }
    let copy = |name: &str, variant: Variant| -> Result<()> {
        let from = root.join(name);
        if from.is_file() {
            fs::copy(from, home(root, variant).join(name))?;
        }
        Ok(())
    };
    copy(VERSION, current)?;
    copy(RECORD, current)?;
    // Mod tambahan tadinya ikut ke semua profil, jadi tetap begitu sampai pemain mengubahnya.
    for variant in Variant::ALL {
        copy(EXTRAS, variant)?;
    }
    mark(root, current.name())?;
    // Aslinya baru dihapus setelah salinannya resmi dipakai.
    for name in [VERSION, RECORD, EXTRAS] {
        let _ = fs::remove_file(root.join(name));
    }
    Ok(current)
}

/// Menyelesaikan perpindahan yang sudah dicatat; aman diulang bila sempat terputus.
fn finish(root: &Path, from: Variant, to: Variant) -> Result<()> {
    let busy = t(
        "The mods folder is in use. Close Minecraft, then try again.",
        "Folder mod sedang dipakai. Tutup Minecraft lalu coba lagi.",
    );
    let live = root.join("game/mods");
    let stash = home(root, from).join("mods");
    let next = home(root, to).join("mods");
    if !stash.try_exists()? {
        pack::directory(&live)?;
        fs::rename(&live, &stash).context(busy)?;
    }
    if !live.try_exists()? {
        if next.try_exists()? {
            fs::rename(&next, &live).context(busy)?;
        } else {
            pack::directory(&live)?;
        }
    }
    mark(root, to.name())
}

/// Menjadikan `to` profil yang dipakai. Kunci folder harus sudah dipegang.
pub fn switch(root: &Path, to: Variant) -> Result<()> {
    pack::directory(&root.join("profil"))?;
    for variant in Variant::ALL {
        pack::directory(&home(root, variant))?;
    }
    let text = fs::read_to_string(root.join(MARKER)).unwrap_or_default();
    let mut current = match text.split_once('>') {
        Some((from, next)) => match (Variant::parse(from.trim()), Variant::parse(next.trim())) {
            (Some(from), Some(next)) => {
                finish(root, from, next)?;
                next
            }
            _ => migrate(root, to)?,
        },
        None => match Variant::parse(text.trim()) {
            Some(current) => current,
            None => migrate(root, to)?,
        },
    };
    if current != to {
        // Folder yang tidak seharusnya ada di sini disingkirkan, bukan ditimpa.
        let stray = home(root, current).join("mods");
        if stray.try_exists()? {
            let kept = root.join("cadangan");
            pack::directory(&kept)?;
            fs::rename(
                &stray,
                kept.join(format!("mods-{}", uuid::Uuid::new_v4().simple())),
            )?;
        }
        mark(root, &format!("{}>{}", current.name(), to.name()))?;
        if let Err(error) = finish(root, current, to) {
            // Belum ada yang berpindah, jadi catatannya dikembalikan.
            if !home(root, current).join("mods").exists() {
                mark(root, current.name())?;
            }
            return Err(error);
        }
        current = to;
    }
    debug_assert_eq!(active(root), Some(current));
    pack::directory(&root.join("game/mods"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Variant::*;

    fn mods(root: &Path) -> Vec<String> {
        crate::view::mod_files(&root.join("game/mods"))
    }

    #[test]
    fn tiap_profil_punya_folder_mod_sendiri() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        switch(root, Regular)?;
        assert!(mods(root).is_empty());
        fs::write(root.join("game/mods/a.jar"), "a")?;
        fs::create_dir_all(root.join("game/config"))?;
        fs::write(root.join("game/config/x.toml"), "setelan")?;
        fs::write(self::dir(root).join(VERSION), "1.0.0 (regular)\nregular")?;

        switch(root, HighEnd)?;
        assert!(mods(root).is_empty());
        assert!(root.join("profil/regular/mods/a.jar").is_file());
        fs::write(root.join("game/mods/b.jar"), "b")?;
        switch(root, HighEnd)?;
        assert_eq!(mods(root), ["b.jar"]);

        switch(root, Regular)?;
        assert_eq!(mods(root), ["a.jar"]);
        assert_eq!(active(root), Some(Regular));
        assert!(version(root, Regular).unwrap().starts_with("1.0.0"));
        assert_eq!(version(root, HighEnd), None);
        assert_eq!(
            fs::read_to_string(root.join("game/config/x.toml"))?,
            "setelan"
        );
        Ok(())
    }

    #[test]
    fn data_launcher_lama_dipindahkan() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join("game/mods"))?;
        fs::write(root.join("game/mods/a.jar"), "a")?;
        fs::write(root.join(VERSION), "1.2.0 (minimal)\nminimal")?;
        fs::write(root.join(RECORD), "{}")?;
        fs::write(root.join(EXTRAS), "[]")?;
        assert_eq!(active(root), None);
        // Pemain sudah memilih Regular, tetapi yang terpasang masih Minimal.
        switch(root, Regular)?;
        assert!(mods(root).is_empty());
        assert!(root.join("profil/minimal/mods/a.jar").is_file());
        assert!(version(root, Minimal).unwrap().starts_with("1.2.0"));
        assert_eq!(version(root, Regular), None);
        for name in ["minimal", "regular", "highend"] {
            assert!(root.join("profil").join(name).join(EXTRAS).is_file());
        }
        assert!(!root.join(VERSION).exists() && !root.join(EXTRAS).exists());
        Ok(())
    }

    #[test]
    fn perpindahan_yang_terputus_diselesaikan() -> Result<()> {
        // Terputus sebelum mulai, setelah langkah pertama, dan sebelum catatan akhir.
        for step in 0..3 {
            let dir = tempfile::tempdir()?;
            let root = dir.path();
            switch(root, HighEnd)?;
            fs::write(root.join("game/mods/b.jar"), "b")?;
            switch(root, Minimal)?;
            fs::write(root.join("game/mods/a.jar"), "a")?;
            mark(root, "minimal>highend")?;
            if step > 0 {
                fs::rename(root.join("game/mods"), root.join("profil/minimal/mods"))?;
            }
            if step > 1 {
                fs::rename(root.join("profil/highend/mods"), root.join("game/mods"))?;
            }
            switch(root, HighEnd)?;
            assert_eq!(mods(root), ["b.jar"], "langkah {step}");
            switch(root, Minimal)?;
            assert_eq!(mods(root), ["a.jar"], "langkah {step}");
        }
        Ok(())
    }
}
