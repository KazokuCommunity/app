//! Mod tambahan milik pemain di profil resmi: daftar, pemasangan, dan pencabutan.
//! Berkasnya disimpan di `tambahan/`; yang aktif disalin ke `game/mods` saat bermain.
use crate::{
    modrinth::{Api, Version},
    pack, view,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Extra {
    pub file: String,
    pub project: String,
    pub version: String,
    pub title: String,
    pub sha512: String,
    pub enabled: bool,
    /// Proyek lain yang dibutuhkan mod ini.
    #[serde(default)]
    pub requires: Vec<String>,
}

/// Nama berkas lokal yang aman dari nama berkas Modrinth.
pub fn local_name(filename: &str) -> Option<String> {
    let clean: String = filename
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '_' | '+' | '-' => c,
            _ => '-',
        })
        .collect();
    let clean = clean.trim_start_matches('.');
    let usable = clean.len() > 4 && clean.len() <= 150;
    (usable && clean.to_ascii_lowercase().ends_with(".jar")).then(|| clean.to_owned())
}

pub fn path(root: &Path, extra: &Extra) -> PathBuf {
    root.join("tambahan").join(&extra.file)
}

/// Daftar yang rusak atau berisi nama berkas tidak aman diabaikan.
pub fn load(root: &Path) -> Vec<Extra> {
    let mut list: Vec<Extra> = fs::read(root.join("tambahan.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    list.retain(|extra| local_name(&extra.file).as_ref() == Some(&extra.file));
    list
}

fn save(root: &Path, list: &[Extra]) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(&serde_json::to_vec_pretty(list)?)?;
    file.persist(root.join("tambahan.json"))?;
    Ok(())
}

/// Mod di folder game yang bukan mod tambahan.
fn official_jars(root: &Path) -> Vec<String> {
    let extras = load(root);
    let mut names = view::mod_files(&root.join("game/mods"));
    names.retain(|name| !extras.iter().any(|e| e.file.eq_ignore_ascii_case(name)));
    names
}

/// Proyek Modrinth dari mod milik modpack resmi.
pub fn official_projects(root: &Path, api: &Api) -> Result<HashSet<String>> {
    let hashes = official_jars(root)
        .iter()
        .map(|name| {
            let mut hash = Sha512::new();
            std::io::copy(
                &mut fs::File::open(root.join("game/mods").join(name))?,
                &mut hash,
            )?;
            Ok(hex::encode(hash.finalize()))
        })
        .collect::<Result<Vec<_>>>()?;
    api.projects_of(&hashes)
}

/// Menyalakan satu mod beserta semua yang dibutuhkannya.
fn enable(list: &mut [Extra], project: &str) {
    let mut queue = vec![project.to_owned()];
    while let Some(next) = queue.pop() {
        if let Some(extra) = list.iter_mut().find(|e| e.project == next && !e.enabled) {
            extra.enabled = true;
            queue.extend(extra.requires.clone());
        }
    }
}

/// Versi yang akan dipasang: proyek utama dan dependensi wajib yang belum ada.
fn resolve(
    api: &Api,
    project: &str,
    official: &HashSet<String>,
    list: &mut [Extra],
    stop: &AtomicBool,
) -> Result<Vec<Version>> {
    let mut queue = vec![(Some(project.to_owned()), None::<String>)];
    let mut chosen: Vec<Version> = Vec::new();
    let mut seen = HashSet::new();
    while let Some((project, pinned)) = queue.pop() {
        ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        if let Some(id) = &project {
            if seen.contains(id) || official.contains(id) {
                continue;
            }
            if list.iter().any(|e| &e.project == id) {
                enable(list, id);
                continue;
            }
        }
        let exact = match &pinned {
            Some(id) => api.version(id)?,
            None => None,
        };
        let version = match exact {
            Some(version) => version,
            None => api.compatible(
                project
                    .as_deref()
                    .context("Mod yang dibutuhkan tidak punya versi yang cocok")?,
            )?,
        };
        let id = version.project_id.clone();
        if official.contains(&id) || list.iter().any(|e| e.project == id) {
            enable(list, &id);
            continue;
        }
        if !seen.insert(id) {
            continue;
        }
        for dependency in &version.dependencies {
            match dependency.dependency_type.as_str() {
                "required"
                    if dependency.project_id.is_some() || dependency.version_id.is_some() =>
                {
                    queue.push((dependency.project_id.clone(), dependency.version_id.clone()));
                }
                "incompatible" => {
                    let clash = dependency.project_id.as_ref().is_some_and(|other| {
                        official.contains(other)
                            || list.iter().any(|e| e.enabled && &e.project == other)
                    });
                    ensure!(!clash, "Tidak cocok dengan mod yang sudah terpasang");
                }
                _ => {}
            }
        }
        chosen.push(version);
        ensure!(chosen.len() <= 32, "Terlalu banyak mod yang dibutuhkan");
    }
    Ok(chosen)
}

/// Memasang proyek beserta mod yang dibutuhkannya.
pub fn add(
    root: &Path,
    api: &Api,
    project: &str,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    let official_names = official_jars(root);
    ensure!(
        !official_names.is_empty(),
        "Pasang modpack dulu lewat tombol UNDUH."
    );
    let mut list = load(root);
    ensure!(
        !list.iter().any(|e| e.project == project),
        "Mod ini sudah terpasang"
    );
    progress("Memeriksa mod yang dibutuhkan…".into());
    let official = official_projects(root, api)?;
    ensure!(
        !official.contains(project),
        "Mod ini sudah ada di modpack resmi"
    );
    let versions = resolve(api, project, &official, &mut list, stop)?;
    let folder = root.join("tambahan");
    pack::directory(&folder)?;
    let mut taken: HashSet<String> = official_names
        .iter()
        .chain(list.iter().map(|e| &e.file))
        .map(|name| name.to_ascii_lowercase())
        .collect();
    // Semua diunduh dulu; bila satu gagal, berkas sementara terhapus sendiri.
    let mut ready = Vec::new();
    for version in &versions {
        let file = version
            .files
            .iter()
            .find(|f| f.primary)
            .or(version.files.first())
            .context("Versi ini tidak punya berkas")?;
        let name = local_name(&file.filename).context("Nama berkas mod tidak bisa dipakai")?;
        ensure!(
            taken.insert(name.to_ascii_lowercase()),
            "Berkas {name} bentrok dengan mod yang sudah ada"
        );
        let title = api.title(&version.project_id)?;
        progress(format!("Mengunduh {title}…"));
        let downloaded = api.download(file, &folder, stop)?;
        let requires = version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
            .filter_map(|d| d.project_id.clone())
            .collect();
        let extra = Extra {
            file: name,
            project: version.project_id.clone(),
            version: version.id.clone(),
            title,
            sha512: file.hashes.sha512.clone(),
            enabled: true,
            requires,
        };
        ready.push((extra, downloaded));
    }
    let mut titles = Vec::new();
    for (extra, downloaded) in ready {
        downloaded.persist(path(root, &extra))?;
        titles.push(extra.title.clone());
        list.push(extra);
    }
    save(root, &list)?;
    Ok(format!("Terpasang: {}", titles.join(", ")))
}

/// Salinan di folder game dicabut agar tidak terbaca sebagai mod modpack.
fn take_out(root: &Path, file: &str) -> Result<()> {
    match fs::remove_file(root.join("game/mods").join(file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Keterangan tambahan bila mod aktif lain masih membutuhkan proyek ini.
fn needed_by(list: &[Extra], project: &str) -> String {
    let titles: Vec<&str> = list
        .iter()
        .filter(|e| e.enabled && e.requires.iter().any(|r| r == project))
        .map(|e| e.title.as_str())
        .collect();
    if titles.is_empty() {
        String::new()
    } else {
        format!(" Masih dibutuhkan oleh {}.", titles.join(", "))
    }
}

pub fn set_enabled(root: &Path, project: &str, enabled: bool) -> Result<String> {
    let mut list = load(root);
    let found = list
        .iter_mut()
        .find(|e| e.project == project)
        .context("Mod tidak ditemukan")?;
    let (title, file) = (found.title.clone(), found.file.clone());
    let note = if enabled {
        enable(&mut list, project);
        format!("{title} dinyalakan.")
    } else {
        found.enabled = false;
        take_out(root, &file)?;
        format!("{title} dimatikan.{}", needed_by(&list, project))
    };
    save(root, &list)?;
    Ok(note)
}

pub fn remove(root: &Path, project: &str) -> Result<String> {
    let mut list = load(root);
    let at = list
        .iter()
        .position(|e| e.project == project)
        .context("Mod tidak ditemukan")?;
    let gone = list.remove(at);
    take_out(root, &gone.file)?;
    match fs::remove_file(path(root, &gone)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    save(root, &list)?;
    Ok(format!(
        "{} dihapus.{}",
        gone.title,
        needed_by(&list, project)
    ))
}

pub fn disable_all(root: &Path) -> Result<String> {
    let mut list = load(root);
    for extra in &mut list {
        take_out(root, &extra.file)?;
        extra.enabled = false;
    }
    save(root, &list)?;
    Ok("Semua mod tambahan dimatikan. Coba MAIN lagi.".into())
}

/// Mematikan mod tambahan yang ternyata sudah masuk modpack resmi.
pub fn disable_duplicates(root: &Path, api: &Api) -> Result<Vec<String>> {
    let mut list = load(root);
    if !list.iter().any(|e| e.enabled) {
        return Ok(Vec::new());
    }
    let official = official_projects(root, api)?;
    let mut titles = Vec::new();
    for extra in list.iter_mut().filter(|e| e.enabled) {
        if official.contains(&extra.project) {
            take_out(root, &extra.file)?;
            extra.enabled = false;
            titles.push(extra.title.clone());
        }
    }
    if !titles.is_empty() {
        save(root, &list)?;
    }
    Ok(titles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        modrinth::tests::{mock, put, version},
        setup::tests::Files,
    };
    use serde_json::{Value, json};

    fn quiet(_: String) {}

    /// Folder profil dengan satu mod modpack, seperti setelah UNDUH.
    fn installed() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("game/mods")).unwrap();
        fs::write(root.path().join("game/mods/inti.jar"), b"inti").unwrap();
        root
    }

    fn publish(api: &Api, files: &Files, project: &str, dependencies: Value) -> Value {
        let meta = version(api, files, project, "release", dependencies);
        put(
            files,
            &format!("/v2/project/{project}/version"),
            json!([meta]).to_string().as_bytes(),
        );
        put(
            files,
            &format!("/v2/project/{project}"),
            json!({"title": format!("Mod {project}")})
                .to_string()
                .as_bytes(),
        );
        meta
    }

    fn needs(kind: &str, project: &str) -> Value {
        json!([{"project_id": project, "version_id": null, "dependency_type": kind}])
    }

    fn add_now(root: &Path, api: &Api, project: &str) -> Result<String> {
        add(root, api, project, &AtomicBool::new(false), quiet)
    }

    #[test]
    fn nama_berkas_dibersihkan() {
        assert_eq!(
            local_name("Jade-1.21.1+neo (1).jar").unwrap(),
            "Jade-1.21.1+neo--1-.jar"
        );
        assert_eq!(local_name("../../x.jar").unwrap(), "-..-x.jar");
        for bad in ["", "x.zip", ".jar", "..jar"] {
            assert!(local_name(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn mod_dipasang_beserta_yang_dibutuhkan() {
        let (api, files, _) = mock();
        put(&files, "/v2/version_files", b"{}");
        publish(&api, &files, "AAA", needs("required", "BBB"));
        publish(&api, &files, "BBB", json!([]));
        let root = installed();
        let message = add_now(root.path(), &api, "AAA").unwrap();
        assert!(
            message.contains("Mod AAA") && message.contains("Mod BBB"),
            "{message}"
        );

        let list = load(root.path());
        assert_eq!(list.len(), 2);
        let main = list.iter().find(|e| e.project == "AAA").unwrap();
        assert_eq!(main.requires, ["BBB"]);
        assert!(main.enabled);
        assert_eq!(
            fs::read(path(root.path(), main)).unwrap(),
            b"isi AAA release"
        );
        assert!(
            add_now(root.path(), &api, "AAA").is_err(),
            "dipasang dua kali"
        );
    }

    #[test]
    fn pemasangan_ditolak_tanpa_meninggalkan_berkas() {
        let (api, files, _) = mock();
        put(&files, "/v2/version_files", b"{}");
        publish(&api, &files, "AAA", json!([]));
        publish(&api, &files, "CCC", needs("incompatible", "AAA"));
        publish(&api, &files, "DDD", needs("required", "EEE"));
        publish(&api, &files, "EEE", json!([]));
        put(&files, "/cdn/EEE-release.jar", b"diubah orang");

        let empty = tempfile::tempdir().unwrap();
        assert!(add_now(empty.path(), &api, "AAA").is_err(), "tanpa modpack");

        let root = installed();
        add_now(root.path(), &api, "AAA").unwrap();
        assert!(add_now(root.path(), &api, "CCC").is_err(), "bentrok");
        assert!(add_now(root.path(), &api, "DDD").is_err(), "hash salah");
        assert_eq!(load(root.path()).len(), 1);
        assert_eq!(
            fs::read_dir(root.path().join("tambahan")).unwrap().count(),
            1
        );
    }

    #[test]
    fn mod_milik_modpack_tidak_dipasang_dan_duplikatnya_dimatikan() {
        let (api, files, _) = mock();
        put(&files, "/v2/version_files", b"{}");
        let meta = publish(&api, &files, "AAA", json!([]));
        let root = installed();
        add_now(root.path(), &api, "AAA").unwrap();
        assert!(disable_duplicates(root.path(), &api).unwrap().is_empty());

        // Modpack baru membawa proyek yang sama.
        put(
            &files,
            "/v2/version_files",
            json!({"hash": meta}).to_string().as_bytes(),
        );
        assert_eq!(disable_duplicates(root.path(), &api).unwrap(), ["Mod AAA"]);
        assert!(!load(root.path())[0].enabled);
        remove(root.path(), "AAA").unwrap();
        let refused = add_now(root.path(), &api, "AAA").unwrap_err().to_string();
        assert!(refused.contains("modpack"), "{refused}");
    }

    #[test]
    fn matikan_dan_hapus_mencabut_berkas_dari_game() {
        let (api, files, _) = mock();
        put(&files, "/v2/version_files", b"{}");
        publish(&api, &files, "AAA", needs("required", "BBB"));
        publish(&api, &files, "BBB", json!([]));
        let root = installed();
        add_now(root.path(), &api, "AAA").unwrap();
        let in_game = root.path().join("game/mods/BBB-release.jar");
        fs::write(&in_game, b"salinan").unwrap();

        let message = set_enabled(root.path(), "BBB", false).unwrap();
        assert!(message.contains("dibutuhkan oleh Mod AAA"), "{message}");
        assert!(!in_game.exists());
        // Menyalakan AAA ikut menyalakan yang dibutuhkannya.
        set_enabled(root.path(), "AAA", false).unwrap();
        set_enabled(root.path(), "AAA", true).unwrap();
        assert!(load(root.path()).iter().all(|e| e.enabled));

        disable_all(root.path()).unwrap();
        assert!(load(root.path()).iter().all(|e| !e.enabled));
        remove(root.path(), "AAA").unwrap();
        remove(root.path(), "BBB").unwrap();
        assert!(load(root.path()).is_empty());
        assert_eq!(
            fs::read_dir(root.path().join("tambahan")).unwrap().count(),
            0
        );
        assert!(root.path().join("game/mods/inti.jar").exists());
    }

    #[test]
    fn daftar_dengan_nama_berbahaya_diabaikan() {
        let root = tempfile::tempdir().unwrap();
        fs::write(
            root.path().join("tambahan.json"),
            r#"[{"file":"../x.jar","project":"A","version":"v","title":"t","sha512":"","enabled":true}]"#,
        )
        .unwrap();
        assert!(load(root.path()).is_empty());
    }
}
