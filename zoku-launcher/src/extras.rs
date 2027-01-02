//! Mod tambahan milik pemain: daftar, pemasangan, dan pencabutan.
//! Tiap profil punya daftarnya sendiri. Berkasnya disimpan bersama di `tambahan/`; yang
//! aktif disalin ke `game/mods` saat bermain.
use crate::lang::{t, tr};
use crate::{
    catalog::{Kind, Need, Release, Source, Store, best, xray},
    jar, pack,
    problem::Problem,
    profil, view,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{
    collections::{BTreeSet, HashSet},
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
    /// Kosong untuk berkas dari CurseForge, yang memakai SHA-1.
    #[serde(default)]
    pub sha512: String,
    pub enabled: bool,
    #[serde(default)]
    pub source: Source,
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
    read(&profil::dir(root))
}
fn read(dir: &Path) -> Vec<Extra> {
    let mut list: Vec<Extra> = fs::read(dir.join(profil::EXTRAS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    list.retain(|extra| local_name(&extra.file).as_ref() == Some(&extra.file));
    list
}

fn save(root: &Path, list: &[Extra]) -> Result<()> {
    let dir = profil::dir(root);
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    file.write_all(&serde_json::to_vec_pretty(list)?)?;
    file.persist(dir.join(profil::EXTRAS))?;
    Ok(())
}

/// JAR milik modpack di folder game. Diambil dari catatan pemasangan, karena mod tambahan
/// bisa punya nama berkas yang sama persis dengan mod modpack.
pub fn official_jars(root: &Path) -> Vec<String> {
    let mut names = view::mod_files(&root.join("game/mods"));
    let record = pack::recorded_mods(root);
    if record.is_empty() {
        let extras = load(root);
        names.retain(|name| !extras.iter().any(|e| e.file.eq_ignore_ascii_case(name)));
    } else {
        names.retain(|name| record.contains(name));
    }
    names
}

/// Proyek Modrinth dari mod milik modpack resmi.
pub fn official_projects(root: &Path, store: &dyn Store) -> Result<HashSet<String>> {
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
    store.projects_of(&hashes)
}

/// ID semua mod milik modpack, dibaca langsung dari JAR-nya.
fn official_ids(root: &Path) -> BTreeSet<String> {
    official_jars(root)
        .iter()
        .filter_map(|name| jar::mod_ids(&root.join("game/mods").join(name)).ok())
        .flatten()
        .collect()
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

/// Mod yang diminta pemain; `version` kosong berarti versi stabil terbaru.
pub struct Wanted<'a> {
    pub project: &'a str,
    pub version: Option<&'a str>,
}

/// Versi yang akan dipasang: proyek utama dan dependensi wajib yang belum ada.
fn resolve(
    store: &dyn Store,
    wanted: &Wanted,
    official: &HashSet<String>,
    list: &mut [Extra],
    stop: &AtomicBool,
) -> Result<Vec<Release>> {
    let mut queue = vec![Need {
        project: Some(wanted.project.to_owned()),
        version: wanted.version.map(str::to_owned),
    }];
    let mut chosen: Vec<Release> = Vec::new();
    let mut seen = HashSet::new();
    while let Some(need) = queue.pop() {
        ensure!(!stop.load(Ordering::Relaxed), t("Cancelled", "Dibatalkan"));
        if let Some(id) = &need.project {
            if seen.contains(id) || official.contains(id) {
                continue;
            }
            if list.iter().any(|e| &e.project == id) {
                enable(list, id);
                continue;
            }
        }
        let exact = match &need.version {
            Some(id) => store.release(need.project.as_deref(), id)?,
            None => None,
        };
        let release = match exact {
            Some(release) => release,
            None => {
                let project = need.project.as_deref().context(t(
                    "A required mod has no matching version",
                    "Mod yang dibutuhkan tidak punya versi yang cocok",
                ))?;
                best(store.releases(project, Kind::Mod)?).with_context(|| {
                    tr!(
                        "There's no version for NeoForge {} yet",
                        "Belum ada versi untuk NeoForge {}",
                        crate::setup::VERSION
                    )
                })?
            }
        };
        let id = release.project.clone();
        if official.contains(&id) || list.iter().any(|e| e.project == id) {
            enable(list, &id);
            continue;
        }
        if !seen.insert(id) {
            continue;
        }
        let clash = release.clashes.iter().any(|other| {
            official.contains(other) || list.iter().any(|e| e.enabled && &e.project == other)
        });
        ensure!(
            !clash,
            t(
                "Not compatible with a mod you already have",
                "Tidak cocok dengan mod yang sudah terpasang"
            )
        );
        queue.extend(release.requires.iter().cloned());
        chosen.push(release);
        ensure!(
            chosen.len() <= 32,
            t(
                "Too many required mods",
                "Terlalu banyak mod yang dibutuhkan"
            )
        );
    }
    Ok(chosen)
}

pub fn refuse_xray(names: &[&str]) -> Result<()> {
    if names.iter().any(|name| xray(name)) {
        return Err(Problem::new(
            t("X-ray is banned on Kazoku", "X-ray dilarang di Kazoku"),
            t(
                "X-ray mods, shaders, and resource packs can't be installed with ZokuLauncher.",
                "Mod, shader, dan resource pack X-ray tidak bisa dipasang lewat ZokuLauncher.",
            ),
        )
        .into());
    }
    Ok(())
}

/// Memasang proyek beserta mod yang dibutuhkannya.
pub fn add(
    root: &Path,
    store: &dyn Store,
    wanted: &Wanted,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    install(root, store, wanted, None, stop, progress)
}

#[derive(Clone, Debug)]
pub struct ModUpdate {
    pub installed: Extra,
    pub release: Release,
}

pub fn updates(list: Vec<Extra>) -> (Vec<ModUpdate>, usize) {
    let stores = Source::ALL.map(|source| (source, source.store()));
    let mut results = Vec::new();
    let mut failures = 0;
    for installed in list {
        let Some((_, store)) = stores
            .iter()
            .find(|(source, _)| *source == installed.source)
        else {
            continue;
        };
        match store.releases(&installed.project, Kind::Mod) {
            Ok(mut releases) => {
                if let Some(current) = releases
                    .iter()
                    .position(|entry| entry.id == installed.version)
                {
                    releases.truncate(current);
                } else if !releases.is_empty() {
                    // Some catalog pages omit older versions. Look up the
                    // installed file before offering any version as newer.
                    match store.release(Some(&installed.project), &installed.version) {
                        Ok(Some(current)) if !current.date.is_empty() => {
                            releases.retain(|entry| entry.date > current.date);
                        }
                        _ => {
                            failures += 1;
                            continue;
                        }
                    }
                }
                if let Some(release) = releases.into_iter().find(|entry| {
                    entry.stable && entry.file.url.is_some() && entry.project == installed.project
                }) {
                    results.push(ModUpdate { installed, release });
                }
            }
            Err(_) => failures += 1,
        }
    }
    (results, failures)
}

pub fn apply_update(
    root: &Path,
    update: &ModUpdate,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    let store = update.installed.source.store();
    let wanted = Wanted {
        project: &update.installed.project,
        version: Some(&update.release.id),
    };
    install(
        root,
        &*store,
        &wanted,
        Some(&update.installed.version),
        stop,
        progress,
    )
}

fn install(
    root: &Path,
    store: &dyn Store,
    wanted: &Wanted,
    replace: Option<&str>,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    let official_names = official_jars(root);
    ensure!(
        !official_names.is_empty(),
        t(
            "Install the modpack first with the DOWNLOAD button.",
            "Pasang modpack dulu lewat tombol UNDUH."
        )
    );
    let mut list = load(root);
    let previous = if let Some(expected) = replace {
        let at = list
            .iter()
            .position(|item| {
                item.project == wanted.project
                    && item.source == store.source()
                    && item.version == expected
            })
            .context(t(
                "The installed mod changed. Check again.",
                "Mod terpasang berubah. Periksa lagi.",
            ))?;
        Some(list.remove(at))
    } else {
        ensure!(
            !list.iter().any(|e| e.project == wanted.project),
            t("This mod is already installed", "Mod ini sudah terpasang")
        );
        None
    };
    progress(t("Checking required mods…", "Memeriksa mod yang dibutuhkan…").into());
    // Dilewati bila situsnya tidak menjawab; ID di dalam JAR tetap diperiksa di bawah.
    let official = official_projects(root, store).unwrap_or_default();
    ensure!(
        !official.contains(wanted.project),
        t(
            "This mod is already in the official modpack",
            "Mod ini sudah ada di modpack resmi"
        )
    );
    let mut ids = official_ids(root);
    ids.extend(
        list.iter()
            .filter_map(|e| jar::mod_ids(&path(root, e)).ok())
            .flatten(),
    );
    let enable_new = previous.as_ref().is_none_or(|old| old.enabled);
    let old_flags = (!enable_new).then(|| list.iter().map(|item| item.enabled).collect::<Vec<_>>());
    let releases = resolve(store, wanted, &official, &mut list, stop)?;
    if let Some(flags) = old_flags {
        for (item, enabled) in list.iter_mut().zip(flags) {
            item.enabled = enabled;
        }
    }
    if replace.is_some() {
        ensure!(
            releases
                .iter()
                .any(|release| release.project == wanted.project
                    && Some(release.id.as_str()) == wanted.version),
            t(
                "That mod update is no longer available. Check again.",
                "Update mod itu sudah tidak tersedia. Periksa lagi."
            )
        );
    }
    let folder = root.join("tambahan");
    pack::directory(&folder)?;
    let mut taken: HashSet<String> = official_names
        .iter()
        .chain(list.iter().map(|e| &e.file))
        .map(|name| name.to_ascii_lowercase())
        .collect();
    // Semua diunduh dulu; bila satu gagal, berkas sementara terhapus sendiri.
    let mut ready = Vec::new();
    for release in &releases {
        let main = release.project == wanted.project;
        let mut name = local_name(&release.file.name).context(t(
            "The mod's file name can't be used",
            "Nama berkas mod tidak bisa dipakai",
        ))?;
        let title = store.detail(&release.project, Kind::Mod)?.card;
        refuse_xray(&[&title.title, &title.slug, &title.summary, &name])?;
        let existing = folder.join(&name);
        let replaced_name = previous
            .as_ref()
            .is_some_and(|old| old.file.eq_ignore_ascii_case(&name));
        let shared = !replaced_name
            && !taken.contains(&name.to_ascii_lowercase())
            && crate::fetch::matches(&existing, &release.file).unwrap_or(false);
        if replaced_name
            || !shared && existing.exists() && !taken.contains(&name.to_ascii_lowercase())
        {
            name = format!("update-{}.jar", uuid::Uuid::new_v4());
        }
        let downloaded = if shared {
            None
        } else {
            progress(tr!("Downloading {}…", "Mengunduh {}…", title.title));
            Some(store.download(&release.file, &folder, stop)?)
        };
        let own = jar::mod_ids(
            downloaded
                .as_ref()
                .map_or(existing.as_path(), |file| file.path()),
        )
        .unwrap_or_default();
        refuse_xray(&own.iter().map(String::as_str).collect::<Vec<_>>())?;
        if !own.is_disjoint(&ids) {
            // Dependensi yang sudah dibawa modpack dari situs lain tidak perlu dipasang.
            ensure!(
                !main,
                "{}",
                tr!(
                    "{} is already in the modpack or your mod list",
                    "{} sudah ada di modpack atau daftar mod Anda",
                    title.title
                )
            );
            continue;
        }
        ids.extend(own);
        ensure!(
            taken.insert(name.to_ascii_lowercase()),
            "{}",
            tr!(
                "The file {name} clashes with a mod you already have",
                "Berkas {name} bentrok dengan mod yang sudah ada"
            )
        );
        let extra = Extra {
            file: name,
            project: release.project.clone(),
            version: release.id.clone(),
            title: title.title,
            sha512: match &release.file.hash {
                crate::catalog::Hash::Sha512(hash) => hash.clone(),
                crate::catalog::Hash::Sha1(_) => String::new(),
            },
            enabled: enable_new,
            source: store.source(),
            requires: release
                .requires
                .iter()
                .filter_map(|need| need.project.clone())
                .collect(),
        };
        ready.push((extra, downloaded));
    }
    let mut titles = Vec::new();
    let mut written = Vec::new();
    let commit = (|| -> Result<()> {
        for (extra, downloaded) in ready {
            let destination = path(root, &extra);
            if let Some(downloaded) = downloaded {
                downloaded.persist_noclobber(&destination)?;
                written.push(destination);
            }
            titles.push(extra.title.clone());
            list.push(extra);
        }
        if let Some(old) = &previous {
            take_out(root, &old.file)?;
        }
        save(root, &list)
    })();
    if commit.is_err() {
        for destination in written {
            let _ = fs::remove_file(destination);
        }
    }
    commit?;
    if let Some(old) = previous {
        if !used_by_other_profile(root, &old.file) {
            let _ = fs::remove_file(path(root, &old));
        }
        Ok(tr!("Updated: {}", "Diperbarui: {}", titles.join(", ")))
    } else {
        Ok(tr!("Installed: {}", "Terpasang: {}", titles.join(", ")))
    }
}

/// Salinan di folder game dicabut agar tidak terbaca sebagai mod modpack.
fn take_out(root: &Path, file: &str) -> Result<()> {
    match fs::remove_file(root.join("game/mods").join(file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn used_by_other_profile(root: &Path, file: &str) -> bool {
    profil::others(root)
        .iter()
        .any(|dir| read(dir).iter().any(|item| item.file == file))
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
        tr!(
            " Still needed by {}.",
            " Masih dibutuhkan oleh {}.",
            titles.join(", ")
        )
    }
}

pub fn set_enabled(root: &Path, project: &str, enabled: bool) -> Result<String> {
    let mut list = load(root);
    let found = list
        .iter_mut()
        .find(|e| e.project == project)
        .context(t("Mod not found", "Mod tidak ditemukan"))?;
    let (title, file) = (found.title.clone(), found.file.clone());
    let note = if enabled {
        enable(&mut list, project);
        tr!("{title} turned on.", "{title} dinyalakan.")
    } else {
        found.enabled = false;
        take_out(root, &file)?;
        tr!(
            "{title} turned off.{}",
            "{title} dimatikan.{}",
            needed_by(&list, project)
        )
    };
    save(root, &list)?;
    Ok(note)
}

pub fn remove(root: &Path, project: &str) -> Result<String> {
    let mut list = load(root);
    let at = list
        .iter()
        .position(|e| e.project == project)
        .context(t("Mod not found", "Mod tidak ditemukan"))?;
    let gone = list.remove(at);
    take_out(root, &gone.file)?;
    // Berkasnya tetap disimpan bila profil lain masih memakainya.
    if !used_by_other_profile(root, &gone.file) {
        match fs::remove_file(path(root, &gone)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    save(root, &list)?;
    Ok(tr!(
        "{} removed.{}",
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
    Ok(t(
        "All extra mods are off. Try PLAY again.",
        "Semua mod tambahan dimatikan. Coba MAIN lagi.",
    )
    .into())
}

/// Mematikan mod tambahan yang ternyata sudah masuk modpack resmi, dan mod X-ray.
pub fn disable_duplicates(root: &Path) -> Result<Vec<String>> {
    let mut list = load(root);
    if !list.iter().any(|e| e.enabled) {
        return Ok(Vec::new());
    }
    let official = official_ids(root);
    let mut titles = Vec::new();
    for extra in list.iter_mut().filter(|e| e.enabled) {
        let ids = jar::mod_ids(&path(root, extra)).unwrap_or_default();
        let banned = xray(&extra.title) || xray(&extra.file) || ids.iter().any(|id| xray(id));
        if banned || !ids.is_disjoint(&official) {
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
        jar::tests::jar,
        modrinth::{
            Api,
            tests::{mock, put, version},
        },
        prefs::Variant,
        setup::tests::Files,
    };
    use serde_json::{Value, json};

    fn quiet(_: String) {}

    /// Folder profil dengan satu mod modpack, seperti setelah UNDUH.
    fn installed() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("game/mods")).unwrap();
        fs::write(root.path().join("game/mods/inti.jar"), jar("inti")).unwrap();
        root
    }

    fn publish(api: &Api, files: &Files, project: &str, dependencies: Value) -> Value {
        let body = jar(&format!("mod_{}", project.to_lowercase()));
        let meta = version(api, files, project, "release", &body, dependencies);
        put(
            files,
            &format!("/v2/project/{project}/version"),
            json!([meta]).to_string().as_bytes(),
        );
        put(
            files,
            &format!("/v2/project/{project}"),
            json!({"id": project, "slug": project.to_lowercase(), "title": format!("Mod {project}"),
                "description": "", "icon_url": null})
                .to_string()
                .as_bytes(),
        );
        meta
    }

    fn needs(kind: &str, project: &str) -> Value {
        json!([{"project_id": project, "version_id": null, "dependency_type": kind}])
    }

    fn add_now(root: &Path, api: &Api, project: &str) -> Result<String> {
        let wanted = Wanted {
            project,
            version: None,
        };
        add(root, api, &wanted, &AtomicBool::new(false), quiet)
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
        assert_eq!(fs::read(path(root.path(), main)).unwrap(), jar("mod_aaa"));
        assert!(
            add_now(root.path(), &api, "AAA").is_err(),
            "dipasang dua kali"
        );
    }

    #[test]
    fn update_yang_dipilih_mengganti_satu_mod_dan_tetap_nonaktif() {
        let (api, files, _) = mock();
        publish(&api, &files, "AAA", json!([]));
        publish(&api, &files, "BBB", json!([]));
        let root = installed();
        add_now(root.path(), &api, "AAA").unwrap();
        add_now(root.path(), &api, "BBB").unwrap();
        set_enabled(root.path(), "AAA", false).unwrap();
        let old = load(root.path())
            .into_iter()
            .find(|item| item.project == "AAA")
            .unwrap();
        let body = jar("mod_aaa_updated");
        let mut next = version(&api, &files, "AAA", "release", &body, json!([]));
        next["id"] = json!("vAAAnext");
        put(&files, "/v2/version/vAAAnext", next.to_string().as_bytes());
        install(
            root.path(),
            &api,
            &Wanted {
                project: "AAA",
                version: Some("vAAAnext"),
            },
            Some(&old.version),
            &AtomicBool::new(false),
            quiet,
        )
        .unwrap();
        let mods = load(root.path());
        let updated = mods.iter().find(|item| item.project == "AAA").unwrap();
        assert_eq!(updated.version, "vAAAnext");
        assert!(!updated.enabled);
        assert_eq!(fs::read(path(root.path(), updated)).unwrap(), body);
        assert!(!path(root.path(), &old).exists());
        assert!(
            mods.iter()
                .any(|item| item.project == "BBB" && item.version == "vBBBrelease")
        );
    }

    #[test]
    fn pemasangan_ditolak_tanpa_meninggalkan_berkas() {
        let (api, files, _) = mock();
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
        publish(&api, &files, "AAA", needs("required", "BBB"));
        publish(&api, &files, "BBB", json!([]));
        let root = installed();
        // BBB sudah dibawa modpack dengan nama berkas lain, jadi hanya AAA yang dipasang.
        fs::write(
            root.path().join("game/mods/bbb-dari-situs-lain.jar"),
            jar("mod_bbb"),
        )
        .unwrap();
        let message = add_now(root.path(), &api, "AAA").unwrap();
        assert!(!message.contains("BBB"), "{message}");
        assert!(disable_duplicates(root.path()).unwrap().is_empty());

        // Modpack baru membawa mod yang sama, bahkan dengan nama berkas yang sama.
        fs::write(
            root.path().join(profil::RECORD),
            json!({"mods/AAA-release.jar": "x"}).to_string(),
        )
        .unwrap();
        fs::write(
            root.path().join("game/mods/AAA-release.jar"),
            jar("mod_aaa"),
        )
        .unwrap();
        assert_eq!(disable_duplicates(root.path()).unwrap(), ["Mod AAA"]);
        fs::remove_file(root.path().join(profil::RECORD)).unwrap();
        set_enabled(root.path(), "AAA", true).unwrap();
        // Atau dengan nama lain.
        fs::write(root.path().join("game/mods/a-baru.jar"), jar("mod_aaa")).unwrap();
        assert_eq!(disable_duplicates(root.path()).unwrap(), ["Mod AAA"]);
        assert!(!load(root.path())[0].enabled);
        remove(root.path(), "AAA").unwrap();
        let refused = add_now(root.path(), &api, "AAA").unwrap_err().to_string();
        assert!(refused.contains("modpack"), "{refused}");
    }

    #[test]
    fn mod_xray_ditolak() {
        let (api, files, _) = mock();
        publish(&api, &files, "AAA", json!([]));
        put(
            &files,
            "/v2/project/AAA",
            br#"{"id":"AAA","slug":"cave-finder","title":"Cave Finder","description":"An X-Ray mod","icon_url":null}"#,
        );
        let root = installed();
        let refused = add_now(root.path(), &api, "AAA").unwrap_err().to_string();
        assert!(refused.contains("X-ray"), "{refused}");
        assert!(load(root.path()).is_empty());
        // Nama halamannya boleh menipu, tetapi ID di dalam JAR tidak.
        publish(&api, &files, "BBB", json!([]));
        let meta = version(
            &api,
            &files,
            "BBB",
            "release",
            &jar("advanced_xray"),
            json!([]),
        );
        put(
            &files,
            "/v2/project/BBB/version",
            json!([meta]).to_string().as_bytes(),
        );
        assert!(add_now(root.path(), &api, "BBB").is_err());
    }

    #[test]
    fn tiap_profil_punya_daftar_sendiri() {
        let (api, files, _) = mock();
        publish(&api, &files, "AAA", json!([]));
        let root = tempfile::tempdir().unwrap();
        for variant in [Variant::HighEnd, Variant::Regular] {
            profil::switch(root.path(), variant).unwrap();
            fs::write(root.path().join("game/mods/inti.jar"), jar("inti")).unwrap();
            assert!(load(root.path()).is_empty());
            add_now(root.path(), &api, "AAA").unwrap();
        }
        let file = path(root.path(), &load(root.path())[0]);
        remove(root.path(), "AAA").unwrap();
        assert!(file.is_file(), "masih dipakai High End");
        profil::switch(root.path(), Variant::HighEnd).unwrap();
        assert_eq!(load(root.path()).len(), 1);
        remove(root.path(), "AAA").unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn matikan_dan_hapus_mencabut_berkas_dari_game() {
        let (api, files, _) = mock();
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
