use crate::{
    account::Client,
    prefs::{Variant, offered},
};
use anyhow::{Context, Result, bail, ensure};
use futures_lite::{future::block_on, io::BufReader};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    side: String,
    source_id: String,
    size_bytes: u64,
    sha256: String,
    required: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    schema_version: u8,
    release_id: String,
    pack_version: String,
    minecraft: String,
    neoforge: String,
    java_major: u8,
    min_launcher: String,
    server_id: String,
    files: Vec<Entry>,
    archive: Option<PackArchive>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackArchive {
    size_bytes: u64,
    sha256: String,
    source_id: String,
}
/// Menolak jalur yang keluar dari folder game atau tidak bisa dibuat di Windows.
/// Harus sama dengan validPackPath di zoku-service.
fn safe_path(path: &str) -> bool {
    path.split('/').all(|s| {
        let stem = s
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        !s.is_empty()
            && !s.ends_with([' ', '.'])
            && !s.contains(|c: char| c.is_control() || "<>:\"|?*\\".contains(c))
            && !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !(stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
    })
}
// Keutuhan dijaga HTTPS dan SHA-256 di dalam manifest; isinya tetap diperiksa di sini.
fn parse(id: &str, v: Value) -> Result<Pack> {
    let m: Pack = serde_json::from_value(v)?;
    ensure!(
        ((m.schema_version == 1 && m.archive.is_none())
            || (m.schema_version == 2 && m.archive.is_some()))
            && m.release_id == id
            && m.server_id == "kazoku"
            && m.java_major == 21
            && m.minecraft == "1.21.1"
            && m.neoforge == "21.1.268",
        "Rilis tidak kompatibel"
    );
    ensure!(
        semver::Version::parse(&m.min_launcher)?
            <= semver::Version::parse(env!("CARGO_PKG_VERSION"))?,
        "Perbarui ZokuLauncher"
    );
    semver::Version::parse(&m.pack_version)?;
    ensure!(
        m.files.len() <= 10_000 && m.files.iter().any(|f| f.path.starts_with("mods/")),
        "Daftar mod tidak valid"
    );
    let mut paths = HashSet::new();
    let mut total = 0;
    for f in &m.files {
        ensure!(
            safe_path(&f.path)
                && paths.insert(f.path.to_ascii_lowercase())
                && f.required
                && matches!(f.side.as_str(), "both" | "client"),
            "Jalur atau sisi berkas tidak valid"
        );
        ensure!(
            f.size_bytes <= 512 << 20
                && f.sha256.len() == 64
                && f.sha256
                    .bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
                && f.source_id == format!("packs/{id}/{}", f.sha256),
            "Sumber berkas tidak valid"
        );
        total += f.size_bytes
    }
    ensure!(total <= 4u64 << 30, "Modpack terlalu besar");
    if let Some(zip) = &m.archive {
        ensure!(
            zip.size_bytes > 0
                && zip.size_bytes <= 512 << 20
                && zip.sha256.len() == 64
                && zip
                    .sha256
                    .bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
                && zip.source_id == format!("packs/{id}/{}", zip.sha256),
            "Sumber ZIP tidak valid"
        );
    }
    Ok(m)
}
fn matches_file(p: &Path, entry: &Entry) -> Result<bool> {
    let meta = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    ensure!(meta.is_file(), "Berkas bukan file biasa");
    if meta.len() != entry.size_bytes {
        return Ok(false);
    }
    Ok(file_sha256(p)? == entry.sha256)
}
fn file_sha256(p: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(p)?, &mut hash)?;
    Ok(hex::encode(hash.finalize()))
}
pub fn directory(p: &Path) -> Result<()> {
    if !p.try_exists()? {
        fs::create_dir_all(p)?
    }
    ensure!(
        fs::symlink_metadata(p)?.is_dir(),
        "Direktori profil tidak aman"
    );
    Ok(())
}
pub fn lock(root: &Path) -> Result<File> {
    directory(root)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("profile.lock"))?;
    file.try_lock().context("Profil resmi sedang digunakan")?;
    Ok(file)
}
fn transfer(mut source: impl Read, mut out: impl Write, stop: &AtomicBool) -> Result<()> {
    let mut buf = [0; 65536];
    loop {
        ensure!(
            !stop.load(Ordering::Relaxed),
            "Unduhan dijeda. Pilih Lanjutkan."
        );
        let n = source
            .read(&mut buf)
            .context("Unduhan terputus. Pilih Lanjutkan.")?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n])
            .context("Gagal menulis. Periksa ruang disk.")?;
    }
}
fn fetch(client: &Client, id: &str, entry: &Entry, path: &Path, stop: &AtomicBool) -> Result<()> {
    if matches_file(path, entry)? {
        return Ok(());
    }
    let mut start = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if start >= entry.size_bytes {
        start = 0
    }
    let data = client.api(
        &format!("releases/{id}/download-links"),
        Some(json!({"hashes":[entry.sha256]})),
    )?;
    let link = data[&entry.sha256]
        .as_str()
        .context("Tautan tidak tersedia")?;
    let local_path = format!("/api/v1/releases/{id}/files/{}", entry.sha256);
    ensure!(link == local_path, "Tautan unduhan ditolak");
    let mut req = client.get(&local_path)?.set("Accept-Encoding", "identity");
    if start > 0 {
        req = req.set("Range", &format!("bytes={start}-"))
    }
    let res = req
        .call()
        .map_err(|_| anyhow::anyhow!("Unduhan terputus. Pilih Lanjutkan."))?;
    if res.status() == 200 {
        start = 0
    } else {
        ensure!(
            res.status() == 206
                && res.header("Content-Range")
                    == Some(
                        format!(
                            "bytes {start}-{}/{}",
                            entry.size_bytes - 1,
                            entry.size_bytes
                        )
                        .as_str()
                    ),
            "Rentang unduhan tidak cocok"
        );
    }
    let mut out = OpenOptions::new()
        .create(true)
        .write(true)
        .append(start > 0)
        .truncate(start == 0)
        .open(path)?;
    transfer(
        res.into_reader().take(entry.size_bytes - start + 1),
        &mut out,
        stop,
    )?;
    out.sync_all()?;
    drop(out);
    if !matches_file(path, entry)? {
        if fs::metadata(path)?.len() >= entry.size_bytes {
            fs::remove_file(path)?;
            bail!("SHA-256 salah. Rilis sebelumnya dipertahankan.")
        }
        bail!("Unduhan belum lengkap. Pilih Lanjutkan.")
    }
    Ok(())
}

fn matches_installed(game: &Path, entry: &Entry) -> Result<bool> {
    let mut parent = game.to_path_buf();
    for part in Path::new(&entry.path)
        .parent()
        .context("Jalur berkas tidak valid")?
        .iter()
    {
        parent.push(part);
        if parent.try_exists()? {
            directory(&parent)?;
        }
    }
    matches_file(&game.join(&entry.path), entry)
}

fn extract_signed_zip(
    archive: &Path,
    stage: &Path,
    files: &[Entry],
    stop: &AtomicBool,
) -> Result<()> {
    use futures_lite::io::AsyncReadExt;
    block_on(async {
        let source = BufReader::new(async_fs::File::open(archive).await?);
        let mut zip = async_zip::base::read::seek::ZipFileReader::new(source).await?;
        let files: HashMap<&str, &Entry> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        let mut seen = HashSet::new();
        let mut buffer = [0u8; 65536];
        for i in 0..zip.file().entries().len() {
            let info = &zip.file().entries()[i];
            if info.dir()? {
                continue;
            }
            let path = info.filename().as_str()?.to_owned();
            let file = files
                .get(path.as_str())
                .context("Berkas ZIP tidak ada dalam manifest")?;
            ensure!(
                safe_path(&path)
                    && seen.insert(path.clone())
                    && info.uncompressed_size() == file.size_bytes,
                "Isi ZIP tidak cocok"
            );
            let dest = stage.join(&path);
            directory(dest.parent().context("Jalur ZIP tidak valid")?)?;
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dest)?;
            let mut reader = zip.reader_without_entry(i).await?;
            let mut written = 0u64;
            loop {
                ensure!(!stop.load(Ordering::Relaxed), "Ekstraksi dijeda");
                let n = reader.read(&mut buffer).await?;
                if n == 0 {
                    break;
                }
                written += n as u64;
                ensure!(
                    written <= file.size_bytes,
                    "Hasil ekstraksi melebihi manifest"
                );
                output.write_all(&buffer[..n])?;
            }
            output.sync_all()?;
            ensure!(
                matches_file(&dest, file)?,
                "SHA-256 hasil ekstraksi tidak cocok"
            );
        }
        ensure!(
            seen.len() == files.len(),
            "ZIP tidak berisi seluruh berkas manifest"
        );
        Ok(())
    })
}
fn recover(root: &Path) -> Result<()> {
    let journal = root.join("pending");
    if !journal.try_exists()? {
        return Ok(());
    }
    let name = fs::read_to_string(&journal)?;
    uuid::Uuid::parse_str(&name)?;
    let backup = root.join(name);
    for part in ["config", "mods"] {
        let old = backup.join(part);
        let live = root.join("game").join(part);
        if old.try_exists()? {
            if live.try_exists()? {
                fs::rename(&live, backup.join(format!("new-{part}")))?
            }
            fs::rename(old, live)?;
        }
    }
    fs::remove_file(journal)?;
    Ok(())
}
fn activate(root: &Path, stage: &Path) -> Result<()> {
    let game = root.join("game");
    let name = uuid::Uuid::new_v4().to_string();
    let backup = root.join(&name);
    fs::create_dir(&backup)?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    tmp.write_all(name.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(root.join("pending"))?;
    let result = (|| -> Result<()> {
        fs::rename(game.join("mods"), backup.join("mods"))?;
        fs::rename(stage.join("mods"), game.join("mods"))?;
        fs::remove_file(root.join("pending"))?;
        Ok(())
    })();
    if result.is_err() {
        recover(root)?
    }
    result
}

/// Isi modpack yang terakhir dipasang: jalur dan SHA-256.
const RECORD: &str = "berkas-modpack.json";
type Installed = HashMap<String, String>;

fn installed_files(root: &Path) -> Installed {
    fs::read(root.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
/// Milik pemain setelah dipasang pertama kali; versi baru tidak menggantinya.
fn player_owned(path: &str) -> bool {
    path == "options.txt" || path.starts_with("saves/")
}
/// mods/ selalu disamakan persis dengan modpack. Berkas lain ditulis bila belum ada
/// atau bila admin mengubahnya, supaya perubahan pemain dan game tidak hilang.
fn outdated<'a>(game: &Path, files: &'a [Entry], saved: &Installed) -> Result<Vec<&'a Entry>> {
    let mut fresh = Vec::new();
    for f in files.iter().filter(|f| !f.path.starts_with("mods/")) {
        let exists = game.join(&f.path).try_exists()?;
        let known = saved.get(&f.path);
        if if player_owned(&f.path) {
            !exists && known.is_none()
        } else {
            !exists || known != Some(&f.sha256)
        } {
            fresh.push(f);
        }
    }
    Ok(fresh)
}
/// Memindahkan berkas dari `stage` ke folder game. Berkas pemain yang tergantikan
/// disimpan di `cadangan/`.
fn place(root: &Path, stage: &Path, fresh: &[&Entry], saved: &Installed) -> Result<()> {
    let game = root.join("game");
    for f in fresh {
        let mut parent = game.clone();
        for part in Path::new(&f.path).parent().into_iter().flatten() {
            parent.push(part);
            directory(&parent)?;
        }
        let dest = game.join(&f.path);
        if matches_file(&dest, f)? {
            continue;
        }
        if dest.try_exists()? && saved.get(&f.path) != Some(&file_sha256(&dest)?) {
            let kept = root.join("cadangan").join(&f.path);
            directory(kept.parent().context("Jalur berkas tidak valid")?)?;
            fs::rename(&dest, kept)?;
        }
        fs::rename(stage.join(&f.path), dest)
            .with_context(|| format!("Tidak bisa memasang {}", f.path))?;
    }
    Ok(())
}
/// Membuang sisa versi lama yang tidak diubah pemain, lalu mencatat isi yang baru.
fn settle(root: &Path, files: &[Entry], saved: &Installed) -> Result<()> {
    let game = root.join("game");
    let kept: HashSet<_> = files.iter().map(|f| f.path.to_lowercase()).collect();
    for (path, hash) in saved {
        let file = game.join(path);
        if kept.contains(&path.to_lowercase())
            || player_owned(path)
            || !safe_path(path)
            || !file.is_file()
            || file_sha256(&file)? != *hash
        {
            continue;
        }
        fs::remove_file(&file)?;
        // Folder yang masih berisi menolak dihapus, dan di situlah berhenti.
        for dir in file.ancestors().skip(1).take_while(|dir| *dir != game) {
            if fs::remove_dir(dir).is_err() {
                break;
            }
        }
    }
    let now: Installed = files
        .iter()
        .map(|f| (f.path.clone(), f.sha256.clone()))
        .collect();
    if now != *saved {
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(&serde_json::to_vec(&now)?)?;
        file.persist(root.join(RECORD))?;
    }
    Ok(())
}

#[cfg(test)]
pub fn install(
    root: &Path,
    client: &Client,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    install_profile(root, client, stop, progress, false, Variant::Regular)
}
/// Modpack yang bisa diunduh sekarang.
#[derive(Debug, PartialEq)]
pub struct Offer {
    pub variant: Variant,
    pub version: String,
    pub size_bytes: u64,
}
pub fn offers(client: &Client) -> Result<Vec<Offer>> {
    Ok(parse_offers(&client.api("public/modpacks", None)?))
}
fn parse_offers(list: &Value) -> Vec<Offer> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Offer {
                variant: serde_json::from_value(item["variant"].clone()).ok()?,
                version: item["version"].as_str()?.into(),
                size_bytes: item["size_bytes"].as_u64()?,
            })
        })
        .collect()
}
/// Rilis aktif untuk varian pilihan pemain, beserta varian yang benar-benar dipakai.
pub fn active_release(client: &Client, wanted: Variant) -> Result<(Value, Variant)> {
    let list = client.api("public/modpacks", None)?;
    let published: Vec<&str> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["variant"].as_str())
        .collect();
    let variant = offered(wanted, &published);
    let path = format!("servers/kazoku/active-release?variant={}", variant.name());
    Ok((client.api(&path, None)?, variant))
}
/// Nama versi yang ditampilkan dan dibandingkan, misalnya "1.2.0 (minimal)".
pub fn version_label(version: &str, variant: Variant) -> String {
    format!("{version} ({})", variant.name())
}
pub fn install_profile(
    root: &Path,
    client: &Client,
    stop: &AtomicBool,
    progress: impl Fn(String),
    custom: bool,
    wanted: Variant,
) -> Result<String> {
    let game = root.join("game");
    directory(&game)?;
    recover(root)?;
    let (active, variant) = active_release(client, wanted)?;
    let id = active["release_id"].as_str().context("Belum ada rilis")?;
    uuid::Uuid::parse_str(id)?;
    let v = client.api(&format!("releases/{id}/manifest"), None)?;
    let m = parse(id, v)?;
    let cache = root.join("cache");
    directory(&cache)?;
    directory(&game.join("mods"))?;
    let extras = additional(root, custom, &m.files)?;
    let saved = installed_files(root);
    let fresh = outdated(&game, &m.files, &saved)?;
    let mut missing = false;
    for f in m.files.iter().filter(|f| f.path.starts_with("mods/")) {
        missing |= !matches_installed(&game, f)?;
    }
    let mut clean = !missing;
    for f in &extras {
        clean &= matches_file(&game.join(&f.path), f)?;
    }
    for item in fs::read_dir(game.join("mods"))? {
        let file = item?;
        let kind = file.file_type()?;
        // Folder dan berkas selain JAR bisa dibuat oleh mod saat game berjalan.
        if kind.is_dir() || !crate::view::is_jar(&file.file_name().to_string_lossy()) {
            continue;
        }
        ensure!(kind.is_file(), "Berkas asing dalam mods");
        clean &= m
            .files
            .iter()
            .chain(&extras)
            .any(|f| game.join(&f.path) == file.path());
    }
    let stage = tempfile::tempdir_in(root)?;
    directory(&stage.path().join("mods"))?;
    if let Some(archive) = m.archive.as_ref().filter(|_| missing || !fresh.is_empty()) {
        let entry = Entry {
            path: "instance.zip".into(),
            side: "client".into(),
            source_id: archive.source_id.clone(),
            size_bytes: archive.size_bytes,
            sha256: archive.sha256.clone(),
            required: true,
        };
        let downloaded = cache.join(&archive.sha256);
        progress(format!("Mengunduh instance {}…", m.pack_version));
        fetch(client, id, &entry, &downloaded, stop)?;
        progress(format!("Mengekstrak instance {}…", m.pack_version));
        extract_signed_zip(&downloaded, stage.path(), &m.files, stop)?;
    } else {
        let needed: HashSet<_> = fresh.iter().map(|f| f.path.as_str()).collect();
        for (i, f) in m.files.iter().enumerate() {
            ensure!(!stop.load(Ordering::Relaxed), "Unduhan dijeda");
            let is_mod = f.path.starts_with("mods/");
            if !(needed.contains(f.path.as_str()) || is_mod && !clean) {
                continue;
            }
            progress(format!(
                "{} · {}/{} · {}",
                m.pack_version,
                i + 1,
                m.files.len(),
                f.path
            ));
            let current = game.join(&f.path);
            let cached = cache.join(&f.sha256);
            let source = if matches_installed(&game, f)? {
                current
            } else {
                fetch(client, id, f, &cached, stop)?;
                cached
            };
            let dest = stage.path().join(&f.path);
            directory(dest.parent().context("Jalur berkas tidak valid")?)?;
            fs::copy(source, &dest)?;
            OpenOptions::new().write(true).open(&dest)?.sync_all()?;
            ensure!(matches_file(&dest, f)?, "Salinan tidak cocok");
        }
    }
    ensure!(
        active_release(client, wanted)?.0["release_id"] == id,
        "Rilis berubah. Coba lagi."
    );
    ensure!(!stop.load(Ordering::Relaxed), "Unduhan dijeda");
    if !clean {
        for f in extras {
            let dest = stage.path().join(&f.path);
            fs::copy(root.join("tambahan").join(&f.path[5..]), &dest)?;
            ensure!(matches_file(&dest, &f)?, "Mod tambahan berubah");
        }
        activate(root, stage.path())?
    }
    place(root, stage.path(), &fresh, &saved)?;
    settle(root, &m.files, &saved)?;
    Ok(version_label(&m.pack_version, variant))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_zip_extraction_matches_manifest() -> Result<()> {
        use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("instance.zip");
        let zip = block_on(async {
            let mut zip = ZipFileWriter::new(Vec::new());
            zip.write_entry_whole(
                ZipEntryBuilder::new("mods/core.jar".into(), Compression::Deflate),
                b"fixture",
            )
            .await?;
            zip.close().await
        })?;
        fs::write(&archive, zip)?;
        let stage = dir.path().join("stage");
        directory(&stage)?;
        let mut file = Entry {
            path: "mods/core.jar".into(),
            side: "both".into(),
            source_id: String::new(),
            size_bytes: 7,
            sha256: hex::encode(Sha256::digest(b"fixture")),
            required: true,
        };
        let stop = AtomicBool::new(false);
        extract_signed_zip(&archive, &stage, std::slice::from_ref(&file), &stop)?;
        assert_eq!(fs::read(stage.join("mods/core.jar"))?, b"fixture");
        let invalid = dir.path().join("invalid");
        directory(&invalid)?;
        file.sha256 = "0".repeat(64);
        assert!(extract_signed_zip(&archive, &invalid, &[file], &stop).is_err());
        Ok(())
    }
    #[test]
    fn disk_and_network_failure() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        struct Lost;
        impl Read for Lost {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::ConnectionReset.into())
            }
        }
        let stop = AtomicBool::new(false);
        assert!(transfer(&b"pack"[..], Full, &stop).is_err());
        let mut part = Vec::new();
        assert!(transfer((&b"begin"[..]).chain(Lost), &mut part, &stop).is_err());
        assert_eq!(part, b"begin");
    }
    #[test]
    fn mod_tambahan_resmi_hanya_yang_aktif_dan_tidak_menimpa_modpack() -> Result<()> {
        let root = tempfile::tempdir()?;
        fs::create_dir(root.path().join("tambahan"))?;
        for name in ["a.jar", "b.jar", "inti.jar"] {
            fs::write(root.path().join("tambahan").join(name), name)?;
        }
        let entry = |file: &str, enabled: bool| {
            json!({"file": file, "project": file, "version": "v", "title": file,
                "sha512": "", "enabled": enabled})
        };
        fs::write(
            root.path().join("tambahan.json"),
            json!([
                entry("a.jar", true),
                entry("b.jar", false),
                entry("inti.jar", true),
                entry("hilang.jar", true),
            ])
            .to_string(),
        )?;
        let core = Entry {
            path: "mods/Inti.jar".into(),
            size_bytes: 4,
            sha256: hex::encode(Sha256::digest(b"lain")),
            required: true,
            source_id: String::new(),
            side: "client".into(),
        };
        let extras = additional(root.path(), false, std::slice::from_ref(&core))?;
        assert_eq!(
            extras.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["mods/a.jar"]
        );
        Ok(())
    }
    #[test]
    fn modpack_yang_terbit_dibaca() {
        let list = json!([
            {"variant": "minimal", "version": "0.0.3", "size_bytes": 23703581, "minecraft": "1.21.1"},
            {"variant": "raksasa", "version": "1.0.0", "size_bytes": 1},
        ]);
        let expected = Offer {
            variant: Variant::Minimal,
            version: "0.0.3".into(),
            size_bytes: 23703581,
        };
        assert_eq!(parse_offers(&list), [expected]);
        assert!(parse_offers(&Value::Null).is_empty());
    }
    #[test]
    fn paths_and_corruption() -> Result<()> {
        for p in [
            "mods/../a.jar",
            "../options.txt",
            "/options.txt",
            "C:/options.txt",
            "",
            "config//a",
            "config/./a",
            "config/NUL.txt",
            "config/..",
            "config/akhir /x.json",
            "config/a:b",
            "config/a?.json",
            "config/CONIN$",
            "config/CON .txt",
            "config/a\nb",
            "config/a./x",
            "mods/a\\b.jar",
        ] {
            assert!(!safe_path(p), "{p}")
        }
        for p in [
            "config/jei/world/server/Minecraft Server (a_b)/lookupHistory.json",
            "config/bank_features/.guide_version",
            "mods/sodium-neoforge-0.6.13+mc1.21.1.jar",
            "mods/[1.21.1] Contoh's Mod.jar",
            "mods/khusus/tambahan.jar",
            "mods/daftar.txt",
            "options.txt",
            "servers.dat",
            "resourcepacks/Latar §6Emas é.zip",
        ] {
            assert!(safe_path(p), "{p}")
        }
        let f = tempfile::NamedTempFile::new()?;
        let item = Entry {
            path: "mods/a.jar".into(),
            size_bytes: 3,
            sha256: hex::encode(Sha256::digest(b"abc")),
            source_id: "".into(),
            side: "both".into(),
            required: true,
        };
        fs::write(f.path(), b"abc")?;
        assert!(matches_file(f.path(), &item)?);
        fs::write(f.path(), b"bad")?;
        assert!(!matches_file(f.path(), &item)?);
        Ok(())
    }
    #[test]
    fn setelan_pemain_tidak_ditimpa() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (root, game) = (dir.path(), dir.path().join("game"));
        directory(&game)?;
        let entry = |path: &str, text: &str| Entry {
            path: path.into(),
            side: "client".into(),
            source_id: String::new(),
            size_bytes: text.len() as u64,
            sha256: hex::encode(Sha256::digest(text)),
            required: true,
        };
        // Memasang satu versi modpack, seperti install_profile setelah ekstraksi.
        let install = |list: &[(&str, &str)]| -> Result<usize> {
            let stage = tempfile::tempdir_in(root)?;
            let files: Vec<_> = list.iter().map(|(p, t)| entry(p, t)).collect();
            for (path, text) in list {
                let dest = stage.path().join(path);
                directory(dest.parent().unwrap())?;
                fs::write(dest, text)?;
            }
            let saved = installed_files(root);
            let fresh = outdated(&game, &files, &saved)?;
            let count = fresh.len();
            place(root, stage.path(), &fresh, &saved)?;
            settle(root, &files, &saved)?;
            Ok(count)
        };
        let read = |path: &str| fs::read_to_string(game.join(path)).ok();
        let first = [
            ("mods/inti.jar", "jar"),
            ("options.txt", "bawaan"),
            ("servers.dat", "alamat 1"),
            ("config/a/b.toml", "1"),
            ("shaderpacks/berat.zip", "shader"),
            ("mods/khusus/catatan.txt", "catatan"),
            ("saves/Dunia/level.dat", "dunia"),
        ];
        // mods/ punya jalurnya sendiri, jadi tidak ikut dihitung.
        assert_eq!(install(&first)?, 5);
        assert_eq!(read("options.txt").as_deref(), Some("bawaan"));
        assert_eq!(read("config/a/b.toml").as_deref(), Some("1"));
        assert!(!game.join("mods").exists());

        // Diubah pemain atau game: versi yang sama tidak mengembalikannya.
        fs::write(game.join("options.txt"), "pemain")?;
        fs::write(game.join("servers.dat"), "alamat 1 + ikon")?;
        fs::write(game.join("config/a/b.toml"), "2")?;
        fs::remove_dir_all(game.join("saves/Dunia"))?;
        directory(&game.join("mods/khusus"))?;
        fs::write(game.join("mods/khusus/catatan.txt"), "catatan")?;
        fs::write(game.join("mods/inti.jar"), "jar")?;
        assert_eq!(install(&first)?, 0);
        assert_eq!(read("servers.dat").as_deref(), Some("alamat 1 + ikon"));
        assert_eq!(read("config/a/b.toml").as_deref(), Some("2"));

        // Versi baru: yang diubah admin ikut berubah, setelan dan dunia pemain tidak.
        let second = [
            ("mods/inti.jar", "jar"),
            ("options.txt", "bawaan baru"),
            ("servers.dat", "alamat 2"),
            ("config/a/b.toml", "1"),
            ("saves/Dunia/level.dat", "dunia baru"),
        ];
        assert_eq!(install(&second)?, 1);
        assert_eq!(read("options.txt").as_deref(), Some("pemain"));
        assert_eq!(read("servers.dat").as_deref(), Some("alamat 2"));
        assert_eq!(read("config/a/b.toml").as_deref(), Some("2"));
        assert!(!game.join("saves/Dunia").exists());
        // Yang ditimpa disimpan; sisa versi lama yang tidak diubah pemain dibuang.
        assert_eq!(
            fs::read_to_string(root.join("cadangan/servers.dat"))?,
            "alamat 1 + ikon"
        );
        assert!(!game.join("shaderpacks").exists());
        assert!(!game.join("mods/khusus").exists());
        assert!(game.join("mods/inti.jar").exists());

        // Berkas yang hilang dipasang lagi.
        fs::remove_file(game.join("config/a/b.toml"))?;
        assert_eq!(install(&second)?, 1);
        assert_eq!(read("config/a/b.toml").as_deref(), Some("1"));
        Ok(())
    }
    #[test]
    fn recover_interruption() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let _lock = lock(root)?;
        assert!(lock(root).is_err());
        let game = root.join("game");
        let backup = uuid::Uuid::new_v4().to_string();
        for path in ["game/config", "game/mods", "game/saves"] {
            directory(&root.join(path))?
        }
        fs::write(game.join("saves/a"), "player")?;
        fs::write(game.join("mods/test.jar"), "old")?;
        fs::create_dir(root.join(&backup))?;
        fs::write(root.join("pending"), &backup)?;
        fs::rename(game.join("mods"), root.join(backup).join("mods"))?;
        directory(&game.join("mods"))?;
        fs::write(game.join("mods/test.jar"), "new")?;
        recover(root)?;
        assert_eq!(fs::read_to_string(game.join("mods/test.jar"))?, "old");
        assert_eq!(fs::read_to_string(game.join("saves/a"))?, "player");
        Ok(())
    }
    #[test]
    fn manifest_tanpa_tanda_tangan_tetap_diperiksa() -> Result<()> {
        let id = "11111111-1111-1111-1111-111111111111";
        let hash = "a".repeat(64);
        let manifest = json!({
            "schema_version": 1, "release_id": id, "pack_version": "1.0.0",
            "minecraft": "1.21.1", "neoforge": "21.1.268", "java_major": 21,
            "min_launcher": "0.0.3", "server_id": "kazoku",
            "files": [{"path": "mods/core.jar", "side": "both", "required": true,
                "size_bytes": 1, "sha256": hash.clone(), "source_id": format!("packs/{id}/{hash}")}],
        });
        assert_eq!(parse(id, manifest.clone())?.pack_version, "1.0.0");
        let mut escaped = manifest;
        escaped["files"][0]["path"] = json!("mods/../core.jar");
        assert!(parse(id, escaped).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires F3 integration service"]
    fn from_service() -> Result<()> {
        let client = Client::public();
        let root = std::path::PathBuf::from(std::env::var("LAB_PROFILE")?);
        let version = std::env::var("LAB_VERSION")?;
        let current = client.api("servers/kazoku/active-release", None)?;
        let id = current["release_id"].as_str().unwrap();
        let mut doc = client.api(&format!("releases/{id}/manifest"), None)?;
        let manifest = parse(id, doc.clone())?;
        doc["release_id"] = json!("00000000-0000-0000-0000-000000000000");
        assert!(parse(id, doc).is_err());
        let game = root.join("game");
        let file = game.join("mods/zokuLoginSystem.jar");
        let _lock = lock(&root)?;
        let stop = AtomicBool::new(true);
        let install_now = || install(&root, &client, &stop, |msg| println!("{msg}"));
        assert!(install_now().is_err());
        if version == "1.0.1" {
            assert_eq!(
                fs::read_to_string(game.join("config/version.txt"))?,
                "1.0.0"
            )
        }
        stop.store(false, Ordering::Relaxed);
        let config = manifest
            .files
            .iter()
            .find(|f| f.path.starts_with("config/"))
            .unwrap();
        let partial = root.join("cache").join(&config.sha256);
        fs::write(&partial, "1.")?;
        assert_eq!(install_now()?, version_label(&version, Variant::Regular));
        assert_eq!(
            fs::read_to_string(game.join("config/version.txt"))?,
            version
        );
        let jar = manifest
            .files
            .iter()
            .find(|f| f.path.starts_with("mods/"))
            .unwrap();
        assert!(matches_file(&file, jar)?);
        if version == "1.0.0" {
            fs::write(game.join("config/user.ini"), "custom")?;
            fs::create_dir(game.join("saves"))?;
            fs::write(game.join("saves/world"), "data")?;
            fs::write(&file, "broken")?;
            install_now()?;
            assert!(matches_file(&file, jar)?);
        }
        assert_eq!(fs::read_to_string(game.join("config/user.ini"))?, "custom");
        assert_eq!(fs::read_to_string(game.join("saves/world"))?, "data");
        Ok(())
    }
}

#[cfg(debug_assertions)]
pub fn install_local(root: &Path, stop: &AtomicBool, custom: bool) -> Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../zoku-service/integrations/neoforge/build/libs/zokuLoginSystem-1.0.0.jar");
    let bytes = fs::read(source).context("Bangun JAR zokuLoginSystem 1.0.0 terlebih dahulu")?;
    ensure!(bytes.starts_with(b"PK"), "JAR lokal tidak valid");
    let game = root.join("game");
    directory(&game)?;
    let mods = game.join("mods");
    directory(&mods)?;
    if custom {
        recover(root)?;
        let core = Entry {
            path: "mods/zokuLoginSystem.jar".into(),
            size_bytes: bytes.len() as u64,
            sha256: hex::encode(Sha256::digest(&bytes)),
            required: true,
            source_id: String::new(),
            side: "client".into(),
        };
        let extras = additional(root, true, std::slice::from_ref(&core))?;
        let mut clean = fs::read_dir(&mods)?.count() == extras.len() + 1
            && matches_file(&game.join(&core.path), &core)?;
        for item in &extras {
            clean &= matches_file(&game.join(&item.path), item)?;
        }
        if clean {
            return Ok(());
        }
        let stage = tempfile::tempdir_in(root)?;
        directory(&stage.path().join("mods"))?;
        fs::write(stage.path().join(&core.path), &bytes)?;
        for file in extras {
            let dest = stage.path().join(&file.path);
            fs::copy(root.join("tambahan").join(&file.path[5..]), &dest)?;
            ensure!(matches_file(&dest, &file)?, "Mod tambahan berubah");
        }
        ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        return activate(root, stage.path());
    }
    let dest = mods.join("zokuLoginSystem.jar");
    if dest.try_exists()? {
        ensure!(
            fs::symlink_metadata(&dest)?.is_file(),
            "Jalur mod tidak aman"
        );
        if fs::read(&dest)? == bytes {
            return Ok(());
        }
    }
    let mut temp = tempfile::NamedTempFile::new_in(&mods)?;
    transfer(bytes.as_slice(), &mut temp, stop)?;
    temp.as_file().sync_all()?;
    ensure!(
        fs::read(temp.path())? == bytes,
        "Salinan mod lokal tidak cocok"
    );
    temp.persist(dest)?;
    Ok(())
}

fn additional(root: &Path, custom: bool, core: &[Entry]) -> Result<Vec<Entry>> {
    let mut extras = Vec::new();
    if !custom {
        // Profil resmi: mod dari Modrinth yang aktif. Yang bentrok dengan
        // modpack atau berkasnya hilang dilewati agar game tetap bisa dibuka.
        let mut names: HashSet<_> = core.iter().map(|f| f.path.to_ascii_lowercase()).collect();
        let mut hashes: HashSet<_> = core.iter().map(|f| f.sha256.clone()).collect();
        for extra in crate::extras::load(root).iter().filter(|e| e.enabled) {
            let source = crate::extras::path(root, extra);
            let path = format!("mods/{}", extra.file);
            if !source.is_file() || !names.insert(path.to_ascii_lowercase()) {
                continue;
            }
            let mut hash = Sha256::new();
            let size_bytes = io::copy(&mut File::open(source)?, &mut hash)?;
            let sha256 = hex::encode(hash.finalize());
            if size_bytes > 0 && hashes.insert(sha256.clone()) {
                extras.push(Entry {
                    path,
                    size_bytes,
                    sha256,
                    required: false,
                    source_id: String::new(),
                    side: "client".into(),
                });
            }
        }
    } else {
        let dir = root.join("tambahan");
        directory(&dir)?;
        let mut names: HashSet<_> = core.iter().map(|f| f.path.to_ascii_lowercase()).collect();
        let mut hashes: HashSet<_> = core.iter().map(|f| f.sha256.clone()).collect();
        for item in fs::read_dir(dir)? {
            let item = item?;
            let path = format!("mods/{}", item.file_name().to_string_lossy());
            ensure!(
                item.file_type()?.is_file()
                    && safe_path(&path)
                    && crate::view::is_jar(&path)
                    && names.insert(path.to_ascii_lowercase()),
                "Mod tambahan tidak valid atau bentrok dengan mod inti"
            );
            let mut hash = Sha256::new();
            let size_bytes = io::copy(&mut File::open(item.path())?, &mut hash)?;
            let sha256 = hex::encode(hash.finalize());
            ensure!(
                size_bytes > 0 && hashes.insert(sha256.clone()),
                "Mod kosong atau duplikat"
            );
            extras.push(Entry {
                path,
                size_bytes,
                sha256,
                required: false,
                source_id: String::new(),
                side: "client".into(),
            });
        }
    }
    Ok(extras)
}
