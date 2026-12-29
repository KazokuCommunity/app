//! Shader dan resource pack: daftar, pemasangan, dan pengaktifan.
//! Dipakai bersama semua profil, karena setelan game juga bersama.
use crate::lang::{t, tr};
use crate::{
    catalog::{Kind, Source, Store, best, xray},
    extras::refuse_xray,
    pack,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

const RECORD: &str = "paket.json";

/// Paket yang dipasang lewat pustaka.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Saved {
    pub kind: Kind,
    pub source: Source,
    pub project: String,
    pub version: String,
    pub title: String,
    pub file: String,
}

/// Satu paket di folder game, dari mana pun asalnya.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub file: String,
    pub title: String,
    pub active: bool,
    pub size: u64,
}

pub fn folder(root: &Path, kind: Kind) -> PathBuf {
    root.join("game").join(match kind {
        Kind::Mod => "mods",
        Kind::Shader => "shaderpacks",
        Kind::Resource => "resourcepacks",
    })
}

pub fn saved(root: &Path) -> Vec<Saved> {
    fs::read(root.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
fn store(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .context(t("The folder is not valid", "Folder tidak valid"))?;
    pack::directory(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}
fn save(root: &Path, list: &[Saved]) -> Result<()> {
    store(&root.join(RECORD), &serde_json::to_vec_pretty(list)?)
}

/// Nama berkas yang aman untuk Windows; bentuk aslinya dipertahankan sebisanya.
fn local_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if "<>:\"/\\|?*§".contains(c) { '-' } else { c })
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_owned();
    (clean.len() > 4 && clean.len() <= 150 && clean.to_ascii_lowercase().ends_with(".zip"))
        .then_some(clean)
}

/// Paket yang ada di folder game, berurutan menurut nama.
pub fn list(root: &Path, kind: Kind) -> Vec<Item> {
    let saved = saved(root);
    let active = active(root, kind);
    let mut items: Vec<Item> = fs::read_dir(folder(root, kind))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let meta = entry.metadata().ok()?;
            // Paket boleh berupa folder yang sudah diekstrak.
            let usable = meta.is_dir() && !file.starts_with('.')
                || file.to_ascii_lowercase().ends_with(".zip");
            usable.then(|| Item {
                title: saved
                    .iter()
                    .find(|s| s.kind == kind && s.file == file)
                    .map(|s| s.title.clone())
                    .unwrap_or_else(|| file.trim_end_matches(".zip").to_owned()),
                active: active.contains(&file),
                size: if meta.is_file() { meta.len() } else { 0 },
                file,
            })
        })
        .collect();
    items.sort_by_key(|item| item.title.to_lowercase());
    items
}

pub fn add(
    root: &Path,
    site: &dyn Store,
    kind: Kind,
    project: &str,
    version: Option<&str>,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    let card = site.detail(project, kind)?.card;
    let releases = site.releases(project, kind)?;
    let release = match version {
        Some(id) => releases.into_iter().find(|r| r.id == id),
        None => best(releases),
    }
    .with_context(|| {
        tr!(
            "There's no version for Minecraft {} yet",
            "Belum ada versi untuk Minecraft {}",
            crate::setup::VERSION
        )
    })?;
    let name = local_name(&release.file.name)
        .context(t("This file isn't a ZIP", "Berkas ini bukan ZIP"))?;
    refuse_xray(&[&card.title, &card.slug, &card.summary, &name])?;
    let dir = folder(root, kind);
    pack::directory(&dir)?;
    progress(tr!("Downloading {}…", "Mengunduh {}…", card.title));
    let downloaded = site.download(&release.file, &dir, stop)?;
    let mut list = saved(root);
    // Versi lama diganti, dan tetap aktif bila tadinya aktif.
    let old = list
        .iter()
        .position(|s| s.kind == kind && s.project == card.id && s.source == site.source())
        .map(|at| list.remove(at));
    let was_active = old
        .as_ref()
        .is_some_and(|old| active(root, kind).contains(&old.file));
    if let Some(old) = old.filter(|old| old.file != name) {
        if was_active {
            set_active(root, kind, &old.file, false)?;
        }
        let _ = fs::remove_file(dir.join(&old.file));
    }
    downloaded.persist(dir.join(&name)).context(t(
        "The file is in use. Close Minecraft, then try again.",
        "Berkasnya sedang dipakai. Tutup Minecraft lalu coba lagi.",
    ))?;
    list.push(Saved {
        kind,
        source: site.source(),
        project: card.id,
        version: release.id,
        title: card.title.clone(),
        file: name.clone(),
    });
    save(root, &list)?;
    // Baru dipasang berarti ingin dipakai.
    set_active(root, kind, &name, true)?;
    Ok(tr!("{} installed", "{} terpasang", card.title))
}

fn known(root: &Path, kind: Kind, file: &str) -> Result<PathBuf> {
    ensure!(
        !file.contains(['/', '\\']) && file != ".." && file != ".",
        t("The pack name is not valid", "Nama paket tidak valid")
    );
    let path = folder(root, kind).join(file);
    ensure!(
        path.try_exists()?,
        t("Pack not found", "Paket tidak ditemukan")
    );
    Ok(path)
}

pub fn remove(root: &Path, kind: Kind, file: &str) -> Result<String> {
    let path = known(root, kind, file)?;
    set_active(root, kind, file, false)?;
    if path.is_dir() {
        // Folder bisa berisi karya pemain sendiri, jadi dipindahkan dan bukan dihapus.
        let kept = root.join("cadangan");
        pack::directory(&kept)?;
        fs::rename(
            &path,
            kept.join(format!("{file}-{}", uuid::Uuid::new_v4().simple())),
        )?;
    } else {
        fs::remove_file(&path).context(t(
            "The file is in use. Close Minecraft, then try again.",
            "Berkasnya sedang dipakai. Tutup Minecraft lalu coba lagi.",
        ))?;
    }
    let mut list = saved(root);
    list.retain(|s| s.kind != kind || s.file != file);
    save(root, &list)?;
    Ok(t("Pack removed", "Paket dihapus").into())
}

/// Memindahkan paket X-ray ke `cadangan/` sebelum game dijalankan.
pub fn banish_xray(root: &Path) -> Result<Vec<String>> {
    let mut gone = Vec::new();
    for kind in [Kind::Shader, Kind::Resource] {
        for item in list(root, kind) {
            if !xray(&item.file) && !xray(&item.title) {
                continue;
            }
            set_active(root, kind, &item.file, false)?;
            let kept = root.join("cadangan");
            pack::directory(&kept)?;
            fs::rename(
                folder(root, kind).join(&item.file),
                kept.join(format!("{}-{}", uuid::Uuid::new_v4().simple(), item.file)),
            )?;
            gone.push(item.title);
        }
    }
    Ok(gone)
}

const IRIS: &str = "game/config/iris.properties";
const OPTIONS: &str = "game/options.txt";

/// Nilai satu baris `kunci<pemisah>nilai`.
fn value<'a>(text: &'a str, key: &str, separator: char) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(separator))
}
/// Mengganti atau menambahkan satu baris tanpa menyentuh baris lain.
fn with_value(text: &str, key: &str, separator: char, value: &str) -> String {
    let line = format!("{key}{separator}{value}");
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|old| {
            let same = old
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(separator));
            found |= same;
            if same { line.clone() } else { old.to_owned() }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    lines.join("\n") + "\n"
}

/// Urutan resource pack di options.txt, dari yang paling bawah.
fn resource_packs(options: &str) -> Vec<String> {
    value(options, "resourcePacks", ':')
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

/// Nama berkas paket yang sedang dipakai.
pub fn active(root: &Path, kind: Kind) -> Vec<String> {
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_default();
    match kind {
        Kind::Mod => Vec::new(),
        Kind::Resource => resource_packs(&read(OPTIONS))
            .iter()
            .filter_map(|pack| pack.strip_prefix("file/").map(str::to_owned))
            .collect(),
        Kind::Shader => {
            let text = read(IRIS);
            let on = value(&text, "enableShaders", '=') != Some("false");
            // Iris menulis berkas .properties Java, yang meloloskan beberapa tanda.
            value(&text, "shaderPack", '=')
                .filter(|name| on && !name.is_empty())
                .map(|name| name.replace("\\", ""))
                .into_iter()
                .collect()
        }
    }
}

/// Memakai atau melepas satu paket. Hanya boleh selagi game tidak berjalan.
pub fn set_active(root: &Path, kind: Kind, file: &str, on: bool) -> Result<()> {
    match kind {
        Kind::Mod => Ok(()),
        Kind::Resource => {
            let path = root.join(OPTIONS);
            let text = fs::read_to_string(&path).unwrap_or_default();
            let mut packs = resource_packs(&text);
            let entry = format!("file/{file}");
            packs.retain(|pack| *pack != entry);
            if on {
                if packs.is_empty() {
                    packs.push("vanilla".into());
                }
                packs.push(entry);
            } else if !path.is_file() {
                return Ok(());
            }
            let next = with_value(&text, "resourcePacks", ':', &serde_json::to_string(&packs)?);
            store(&path, next.as_bytes())
        }
        Kind::Shader => {
            let path = root.join(IRIS);
            let text = fs::read_to_string(&path).unwrap_or_default();
            let current = active(root, kind);
            if !on && current != [file] {
                return Ok(());
            }
            let text = if on {
                // '=' dan ':' di dalam nilai aman, tetapi garis miring terbalik tidak.
                with_value(&text, "shaderPack", '=', file)
            } else {
                text
            };
            let next = with_value(
                &text,
                "enableShaders",
                '=',
                if on { "true" } else { "false" },
            );
            store(&path, next.as_bytes())
        }
    }
}

/// Shader membutuhkan Iris atau Oculus.
pub fn shader_ready(mods: &[String]) -> bool {
    mods.iter().any(|name| {
        let name = name.to_ascii_lowercase();
        name.starts_with("iris") || name.starts_with("oculus")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modrinth::tests::{mock, put};
    use serde_json::json;
    use sha2::{Digest, Sha512};

    fn publish(api: &crate::modrinth::Api, files: &crate::setup::tests::Files, name: &str) {
        let body = format!("isi {name}");
        put(files, &format!("/cdn/{name}"), body.as_bytes());
        put(
            files,
            "/v2/project/PPP",
            json!({"id": "PPP", "slug": "indah", "title": "Indah", "description": "", "icon_url": null})
                .to_string()
                .as_bytes(),
        );
        put(
            files,
            "/v2/project/PPP/version",
            json!([{"id": format!("v{name}"), "project_id": "PPP", "version_type": "release",
                "game_versions": ["1.21.1"], "loaders": ["minecraft", "iris"],
                "files": [{"filename": name, "url": format!("{}{name}", api.files), "primary": true,
                    "size": body.len(), "hashes": {"sha512": hex::encode(Sha512::digest(&body))}}]}])
            .to_string()
            .as_bytes(),
        );
    }

    #[test]
    fn resource_pack_dipasang_dipakai_dan_dihapus() -> Result<()> {
        let (api, files, _) = mock();
        publish(&api, &files, "Indah v1.zip".replace(' ', "_").as_str());
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join("game"))?;
        fs::write(
            root.join(OPTIONS),
            "version:3955\nfov:0.5\nresourcePacks:[\"vanilla\",\"mod_resources\"]\nlang:id_id\n",
        )?;
        let stop = AtomicBool::new(false);
        let install = || add(root, &api, Kind::Resource, "PPP", None, &stop, |_| {});
        install()?;
        let options = fs::read_to_string(root.join(OPTIONS))?;
        assert!(
            options.contains(r#"resourcePacks:["vanilla","mod_resources","file/Indah_v1.zip"]"#),
            "{options}"
        );
        assert!(options.contains("fov:0.5\n") && options.contains("lang:id_id"));
        let shown = list(root, Kind::Resource);
        assert_eq!((shown[0].title.as_str(), shown[0].active), ("Indah", true));

        // Versi baru menggantikan yang lama dan tetap dipakai.
        publish(&api, &files, "Indah_v2.zip");
        install()?;
        assert_eq!(active(root, Kind::Resource), ["Indah_v2.zip"]);
        assert_eq!(list(root, Kind::Resource).len(), 1);

        set_active(root, Kind::Resource, "Indah_v2.zip", false)?;
        assert!(active(root, Kind::Resource).is_empty());
        remove(root, Kind::Resource, "Indah_v2.zip")?;
        assert!(list(root, Kind::Resource).is_empty() && saved(root).is_empty());
        assert!(remove(root, Kind::Resource, "../options.txt").is_err());
        assert!(root.join(OPTIONS).is_file());
        Ok(())
    }

    #[test]
    fn hanya_satu_shader_yang_dipakai() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(folder(root, Kind::Shader))?;
        for name in ["a.zip", "b.zip"] {
            fs::write(folder(root, Kind::Shader).join(name), "x")?;
        }
        set_active(root, Kind::Shader, "a.zip", true)?;
        set_active(root, Kind::Shader, "b.zip", true)?;
        assert_eq!(active(root, Kind::Shader), ["b.zip"]);
        set_active(root, Kind::Shader, "a.zip", false)?;
        assert_eq!(active(root, Kind::Shader), ["b.zip"]);
        set_active(root, Kind::Shader, "b.zip", false)?;
        assert!(active(root, Kind::Shader).is_empty());
        assert!(shader_ready(&["iris-neoforge-1.8.12.jar".into()]));
        assert!(!shader_ready(&["sodium.jar".into()]));
        Ok(())
    }

    #[test]
    fn paket_xray_disingkirkan() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(folder(root, Kind::Resource))?;
        for name in ["Xray_Ultimate.zip", "Faithful.zip"] {
            fs::write(folder(root, Kind::Resource).join(name), "x")?;
            set_active(root, Kind::Resource, name, true)?;
        }
        assert_eq!(banish_xray(root)?, ["Xray_Ultimate"]);
        assert_eq!(active(root, Kind::Resource), ["Faithful.zip"]);
        assert_eq!(fs::read_dir(root.join("cadangan"))?.count(), 1);
        assert!(banish_xray(root)?.is_empty());
        Ok(())
    }
}
