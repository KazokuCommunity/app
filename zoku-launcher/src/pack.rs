use crate::lang::{t, tr};
use crate::{
    account::Client,
    prefs::{Variant, offered},
    profil,
    remote::Remote,
};
use anyhow::{Context, Result, bail, ensure};
use async_zip::base::read::seek::ZipFileReader;
use futures_lite::future::block_on;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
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
        t("This release isn't compatible", "Rilis tidak kompatibel")
    );
    ensure!(
        semver::Version::parse(&m.min_launcher)?
            <= semver::Version::parse(env!("CARGO_PKG_VERSION"))?,
        t("Update ZokuLauncher", "Perbarui ZokuLauncher")
    );
    semver::Version::parse(&m.pack_version)?;
    ensure!(
        m.files.len() <= 10_000 && m.files.iter().any(|f| f.path.starts_with("mods/")),
        t("The mod list is not valid", "Daftar mod tidak valid")
    );
    let mut paths = HashSet::new();
    let mut total = 0;
    for f in &m.files {
        ensure!(
            safe_path(&f.path)
                && paths.insert(f.path.to_ascii_lowercase())
                && f.required
                && matches!(f.side.as_str(), "both" | "client"),
            t(
                "A file path or side is not valid",
                "Jalur atau sisi berkas tidak valid"
            )
        );
        ensure!(
            f.size_bytes <= 512 << 20
                && f.sha256.len() == 64
                && f.sha256
                    .bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
                && f.source_id == format!("packs/{id}/{}", f.sha256),
            t("A file source is not valid", "Sumber berkas tidak valid")
        );
        total += f.size_bytes
    }
    ensure!(
        total <= 4u64 << 30,
        t("The modpack is too large", "Modpack terlalu besar")
    );
    if let Some(zip) = &m.archive {
        ensure!(
            zip.size_bytes > 0
                && zip.size_bytes <= 1 << 30
                && zip.sha256.len() == 64
                && zip
                    .sha256
                    .bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
                && zip.source_id == format!("packs/{id}/{}", zip.sha256),
            t("The ZIP source is not valid", "Sumber ZIP tidak valid")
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
    ensure!(
        meta.is_file(),
        t("Not a regular file", "Berkas bukan file biasa")
    );
    if meta.len() != entry.size_bytes {
        return Ok(false);
    }
    Ok(file_sha256(p)? == entry.sha256)
}
/// Mod yang sudah pernah diperiksa: ukuran, waktu ubah, dan SHA-256-nya.
///
/// Membaca ulang ratusan MB setiap menekan MAIN memakan waktu lama, padahal berkas yang
/// berubah selalu ikut mengubah waktu ubahnya. "Verifikasi ulang" tetap membaca semuanya.
#[derive(Default)]
struct Stamps(HashMap<String, (u64, u64, String)>);
const STAMPS: &str = "cek-mod.json";

fn stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::symlink_metadata(path).ok()?;
    let time = meta.modified().ok()?;
    let time = time.duration_since(std::time::UNIX_EPOCH).ok()?;
    meta.is_file()
        .then(|| (meta.len(), u64::try_from(time.as_nanos()).unwrap_or(0)))
}
impl Stamps {
    fn load(root: &Path) -> Self {
        Self(
            fs::read(profil::dir(root).join(STAMPS))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        )
    }
    fn known(&self, path: &Path, entry: &Entry) -> bool {
        self.0.get(&entry.path).is_some_and(|(size, time, hash)| {
            *size == entry.size_bytes
                && *hash == entry.sha256
                && stamp(path) == Some((*size, *time))
        })
    }
    /// Mencatat mod yang baru saja dipasang atau diperiksa.
    fn save(root: &Path, files: &[Entry]) -> Result<()> {
        let list: HashMap<_, _> = files
            .iter()
            .filter(|f| f.path.starts_with("mods/"))
            .filter_map(|f| {
                let (size, time) = stamp(&root.join("game").join(&f.path))?;
                Some((f.path.clone(), (size, time, f.sha256.clone())))
            })
            .collect();
        let dir = profil::dir(root);
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        file.write_all(&serde_json::to_vec(&list)?)?;
        file.persist(dir.join(STAMPS))?;
        Ok(())
    }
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
        t(
            "The profile folder is not safe",
            "Direktori profil tidak aman"
        )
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
    file.try_lock().context(t(
        "The official profile is in use",
        "Profil resmi sedang digunakan",
    ))?;
    Ok(file)
}
fn transfer(mut source: impl Read, mut out: impl Write, stop: &AtomicBool) -> Result<()> {
    let mut buf = [0; 65536];
    loop {
        ensure!(
            !stop.load(Ordering::Relaxed),
            t(
                "Download paused. Press DOWNLOAD to continue.",
                "Unduhan dijeda. Pilih Lanjutkan."
            )
        );
        let n = source.read(&mut buf).context(t(
            "The download was interrupted. Press DOWNLOAD to continue.",
            "Unduhan terputus. Pilih Lanjutkan.",
        ))?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n]).context(t(
            "Couldn't write to disk. Check your free space.",
            "Gagal menulis. Periksa ruang disk.",
        ))?;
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
        .context(t("The link isn't available", "Tautan tidak tersedia"))?;
    let local_path = format!("/api/v1/releases/{id}/files/{}", entry.sha256);
    ensure!(
        link == local_path,
        t("The download link was rejected", "Tautan unduhan ditolak")
    );
    let mut req = client.get(&local_path)?.set("Accept-Encoding", "identity");
    if start > 0 {
        req = req.set("Range", &format!("bytes={start}-"))
    }
    let res = req.call().map_err(|_| {
        anyhow::anyhow!(t(
            "The download was interrupted. Press DOWNLOAD to continue.",
            "Unduhan terputus. Pilih Lanjutkan."
        ))
    })?;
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
            t(
                "The download range doesn't match",
                "Rentang unduhan tidak cocok"
            )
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
            bail!(t(
                "Wrong SHA-256. The previous release was kept.",
                "SHA-256 salah. Rilis sebelumnya dipertahankan."
            ))
        }
        bail!(t(
            "The download is incomplete. Press DOWNLOAD to continue.",
            "Unduhan belum lengkap. Pilih Lanjutkan."
        ))
    }
    Ok(())
}

fn matches_installed(game: &Path, entry: &Entry) -> Result<bool> {
    let mut parent = game.to_path_buf();
    for part in Path::new(&entry.path)
        .parent()
        .context(t("A file path is not valid", "Jalur berkas tidak valid"))?
        .iter()
    {
        parent.push(part);
        if parent.try_exists()? {
            directory(&parent)?;
        }
    }
    matches_file(&game.join(&entry.path), entry)
}

/// Mengunduh hanya `wanted` dari ZIP modpack ke `cache/`, dinamai menurut SHA-256.
/// Berkas yang sudah selesai tetap ada bila unduhannya terputus.
fn fetch_from_zip(
    open: impl Fn(u64, u64) -> Result<Box<dyn Read + Send>>,
    size: u64,
    wanted: &[&Entry],
    cache: &Path,
    stop: &AtomicBool,
    progress: impl Fn(u64, u64),
) -> Result<()> {
    use futures_lite::io::AsyncReadExt;
    let total = std::cell::Cell::new(0);
    let report = |done: u64| {
        if total.get() > 0 {
            progress(done.min(total.get()), total.get())
        }
    };
    block_on(async {
        let mut zip = ZipFileReader::new(Remote::new(size, stop, open, report)).await?;
        let wanted: HashMap<&str, &Entry> = wanted.iter().map(|f| (f.path.as_str(), *f)).collect();
        let mut jobs = Vec::new();
        let mut offsets = Vec::new();
        for (index, entry) in zip.file().entries().iter().enumerate() {
            offsets.push(entry.header_offset());
            let Some(file) = wanted.get(entry.filename().as_str()?) else {
                continue;
            };
            ensure!(
                entry.uncompressed_size() == file.size_bytes,
                t("The ZIP contents don't match", "Isi ZIP tidak cocok")
            );
            jobs.push((entry.header_offset(), index, *file));
        }
        ensure!(
            jobs.len() == wanted.len(),
            t("The ZIP contents are incomplete", "Isi ZIP tidak lengkap")
        );
        offsets.sort_unstable();
        jobs.sort_unstable_by_key(|job| job.0);
        // Tiap berkas berakhir di awal berkas berikutnya.
        let ranges = jobs
            .iter()
            .map(|(from, ..)| {
                let next = offsets.partition_point(|at| at <= from);
                (*from, offsets.get(next).copied().unwrap_or(size))
            })
            .collect();
        total.set(zip.inner_mut().plan(ranges));
        let mut buffer = [0u8; 65536];
        for (_, index, file) in jobs {
            let mut output = tempfile::NamedTempFile::new_in(cache)?;
            let mut hash = Sha256::new();
            let mut written = 0u64;
            let mut reader = zip.reader_without_entry(index).await?;
            loop {
                ensure!(!stop.load(Ordering::Relaxed), t("Stopped", "Dihentikan"));
                let n = reader.read(&mut buffer).await?;
                if n == 0 {
                    break;
                }
                written += n as u64;
                ensure!(
                    written <= file.size_bytes,
                    t(
                        "The ZIP contents exceed the manifest",
                        "Isi ZIP melebihi manifest"
                    )
                );
                hash.update(&buffer[..n]);
                output.write_all(&buffer[..n]).context(t(
                    "Couldn't write to disk. Check your free space.",
                    "Gagal menulis. Periksa ruang disk.",
                ))?;
            }
            ensure!(
                hex::encode(hash.finalize()) == file.sha256,
                "{}",
                tr!("SHA-256 mismatch: {}", "SHA-256 {} tidak cocok", file.path)
            );
            output.persist(cache.join(&file.sha256))?;
        }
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
#[cfg(debug_assertions)]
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

/// Isi modpack yang terakhir dipasang di satu profil: jalur dan SHA-256.
type Installed = HashMap<String, String>;

fn read_record(file: PathBuf) -> Installed {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
/// Nama JAR modpack yang tercatat di profil ini.
pub fn recorded_mods(root: &Path) -> HashSet<String> {
    read_record(profil::dir(root).join(profil::RECORD))
        .into_keys()
        .filter_map(|path| path.strip_prefix("mods/").map(str::to_owned))
        .collect()
}
/// Catatan pemasangan: milik profil ini, dan milik profil lain beserta foldernya.
#[derive(Default)]
struct Saved {
    own: Installed,
    others: Vec<(PathBuf, Installed)>,
    /// Setelan yang terakhir dipasang dari profil mana pun.
    shared: Installed,
}
const SHARED: &str = "berkas-bersama.json";
impl Saved {
    fn load(root: &Path) -> Self {
        Self {
            own: read_record(profil::dir(root).join(profil::RECORD)),
            shared: read_record(root.join(SHARED)),
            others: profil::others(root)
                .into_iter()
                .map(|dir| {
                    let record = read_record(dir.join(profil::RECORD));
                    (dir, record)
                })
                .collect(),
        }
    }
    fn records(&self) -> impl Iterator<Item = &Installed> {
        std::iter::once(&self.own).chain(self.others.iter().map(|(_, record)| record))
    }
    /// Profil ini baru pertama kali dipasang di samping profil lain, jadi setelan yang
    /// sudah ada adalah milik pemain.
    fn first_here(&self) -> bool {
        self.own.is_empty() && self.others.iter().any(|(_, record)| !record.is_empty())
    }
}
/// Milik pemain setelah dipasang pertama kali; versi baru tidak menggantinya.
fn player_owned(path: &str) -> bool {
    path == "options.txt" || path.starts_with("saves/")
}
/// Berkas yang perlu dipasang. mods/ selalu disamakan persis dengan modpack.
///
/// Berkas lain ditulis bila belum ada, atau bila admin mengubahnya di versi baru.
/// Setelan dipakai bersama semua profil: yang sudah ada dibiarkan saat pemain ganti
/// profil, kecuali daftar server, yang harus selalu bisa dipakai masuk.
fn outdated<'a>(
    game: &Path,
    files: &'a [Entry],
    saved: &Saved,
    stamps: &Stamps,
) -> Result<Vec<&'a Entry>> {
    let first = saved.first_here();
    let mut fresh = Vec::new();
    for f in files {
        // Versi ini sudah pernah dipasang, di profil ini atau profil lain.
        let applied = || {
            [&saved.own, &saved.shared]
                .iter()
                .any(|r| r.get(&f.path) == Some(&f.sha256))
        };
        let due = if f.path.starts_with("mods/") {
            !stamps.known(&game.join(&f.path), f) && !matches_installed(game, f)?
        } else if !game.join(&f.path).try_exists()? {
            !(player_owned(&f.path) && saved.records().any(|r| r.contains_key(&f.path)))
        } else if player_owned(&f.path) || first && f.path != "servers.dat" {
            false
        } else {
            !applied() && !matches_installed(game, f)?
        };
        if due {
            fresh.push(f);
        }
    }
    Ok(fresh)
}

/// Menyiapkan `f` di `cache/` dari berkas yang sudah ada di komputer; `false` berarti
/// harus diunduh. Mod yang sama di profil lain ditautkan, jadi tidak memakai ruang dua kali.
fn provide(root: &Path, f: &Entry, saved: &Saved) -> Result<bool> {
    let ready = root.join("cache").join(&f.sha256);
    if matches_file(&ready, f)? {
        return Ok(true);
    }
    let here = saved
        .own
        .iter()
        .map(|(path, hash)| (root.join("game"), path, hash));
    let there = saved
        .others
        .iter()
        .flat_map(|(dir, record)| record.iter().map(|(path, hash)| (dir.clone(), path, hash)));
    for (dir, path, hash) in here.chain(there) {
        if *hash != f.sha256 || !path.starts_with("mods/") || !safe_path(path) {
            continue;
        }
        let source = dir.join(path);
        if !matches_file(&source, f).unwrap_or(false) {
            continue;
        }
        // Sisa unduhan yang terputus boleh ditimpa.
        let _ = fs::remove_file(&ready);
        if fs::hard_link(&source, &ready).is_err() {
            fs::copy(&source, &ready).context(t(
                "Couldn't write to disk. Check your free space.",
                "Gagal menulis. Periksa ruang disk.",
            ))?;
        }
        return Ok(true);
    }
    Ok(false)
}
fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}
/// Mengeluarkan satu berkas dari folder game. Milik modpack dihapus, sedangkan milik atau
/// hasil ubahan pemain dipindahkan ke `cadangan/`.
fn retire(root: &Path, path: &str, saved: &Installed) -> Result<()> {
    let file = root.join("game").join(path);
    // Launcher sebelum 0.1.1 belum mencatat isi modpack.
    let ours = saved.is_empty() && path.starts_with("mods/")
        || saved.contains_key(path) && saved.get(path) == Some(&file_sha256(&file)?);
    let result = if ours {
        fs::remove_file(&file)
    } else {
        let dest = root.join("cadangan").join(path);
        directory(
            dest.parent()
                .context(t("A file path is not valid", "Jalur berkas tidak valid"))?,
        )?;
        fs::rename(&file, dest)
    };
    result.with_context(|| {
        tr!(
            "{path} is in use. Close Minecraft, then try again.",
            "{path} sedang dipakai. Tutup Minecraft lalu coba lagi."
        )
    })
}
/// Menyamakan folder game dengan modpack. Semua berkas `fresh` sudah ada di `cache/`.
fn apply(
    root: &Path,
    files: &[Entry],
    extras: &[Entry],
    fresh: &[&Entry],
    saved: &Installed,
) -> Result<()> {
    let game = root.join("game");
    let cache = root.join("cache");
    // Yang tidak ada lagi di modpack.
    let kept: HashSet<_> = files
        .iter()
        .chain(extras)
        .map(|f| f.path.to_lowercase())
        .collect();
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
        retire(root, path, saved)?;
        // Folder yang masih berisi menolak dihapus, dan di situlah berhenti.
        for dir in file.ancestors().skip(1).take_while(|dir| *dir != game) {
            if fs::remove_dir(dir).is_err() {
                break;
            }
        }
    }
    directory(&game.join("mods"))?;
    // JAR lain ikut dimuat game, jadi dikeluarkan. Folder dan berkas selain JAR
    // bisa milik mod, misalnya cache, dan dibiarkan.
    for item in fs::read_dir(game.join("mods"))? {
        let item = item?;
        let path = format!("mods/{}", item.file_name().to_string_lossy());
        if item.file_type()?.is_dir()
            || !crate::view::is_jar(&path)
            || files
                .iter()
                .chain(extras)
                .any(|f| same_path(&f.path, &path))
        {
            continue;
        }
        retire(root, &path, saved)?;
    }
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for f in fresh {
        *uses.entry(&f.sha256).or_default() += 1;
    }
    for f in fresh {
        let mut parent = game.clone();
        for part in Path::new(&f.path).parent().into_iter().flatten() {
            parent.push(part);
            directory(&parent)?;
        }
        let dest = game.join(&f.path);
        if dest.try_exists()? {
            if matches_file(&dest, f)? {
                continue;
            }
            retire(root, &f.path, saved)?;
        }
        let source = cache.join(&f.sha256);
        let left = uses.entry(&f.sha256).or_default();
        *left -= 1;
        if *left == 0 {
            fs::rename(source, dest)
        } else {
            fs::copy(source, dest).map(drop)
        }
        .with_context(|| tr!("Couldn't install {}", "Tidak bisa memasang {}", f.path))?;
    }
    for f in extras {
        let dest = game.join(&f.path);
        if !matches_file(&dest, f)? {
            let temp = tempfile::NamedTempFile::new_in(root)?;
            fs::copy(root.join("tambahan").join(&f.path[5..]), temp.path())?;
            ensure!(
                matches_file(temp.path(), f)?,
                t("An extra mod changed", "Mod tambahan berubah")
            );
            temp.persist(dest)?;
        }
    }
    let now: Installed = files
        .iter()
        .map(|f| (f.path.clone(), f.sha256.clone()))
        .collect();
    if now != *saved {
        let dir = profil::dir(root);
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        file.write_all(&serde_json::to_vec(&now)?)?;
        file.persist(dir.join(profil::RECORD))?;
    }
    let mut shared = now;
    shared.retain(|path, _| !path.starts_with("mods/"));
    if profil::active(root).is_some() && shared != read_record(root.join(SHARED)) {
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(&serde_json::to_vec(&shared)?)?;
        file.persist(root.join(SHARED))?;
    }
    Stamps::save(root, files)?;
    tidy(root);
    Ok(())
}
/// Membuang sisa unduhan dan versi lama.
/// Kegagalan di sini tidak menghalangi pemain untuk bermain.
fn tidy(root: &Path) {
    let entries = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten();
    for item in entries(&root.join("cache")) {
        let _ = fs::remove_file(item.path());
    }
    // Launcher sebelum 0.1.2 meninggalkan satu folder bernama UUID per pembaruan.
    for item in entries(root) {
        let name = item.file_name().to_string_lossy().into_owned();
        if item.file_type().is_ok_and(|kind| kind.is_dir())
            && (name.starts_with(".tmp") || uuid::Uuid::parse_str(&name).is_ok())
        {
            let _ = fs::remove_dir_all(item.path());
        }
    }
}

#[cfg(test)]
pub fn install(
    root: &Path,
    client: &Client,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<String> {
    install_profile(
        root,
        client,
        stop,
        progress,
        false,
        Variant::Regular,
        InstallMode::Sync,
    )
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    Sync,
    Verify,
    Play,
}

#[derive(Debug)]
pub struct UpdateRequired(pub String);

impl std::fmt::Display for UpdateRequired {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&tr!(
            "Download modpack {} before playing.",
            "Unduh modpack {} sebelum bermain.",
            self.0
        ))
    }
}

impl std::error::Error for UpdateRequired {}

pub fn install_profile(
    root: &Path,
    client: &Client,
    stop: &AtomicBool,
    progress: impl Fn(String),
    custom: bool,
    wanted: Variant,
    mode: InstallMode,
) -> Result<String> {
    let (active, variant) = active_release(client, wanted)?;
    if mode == InstallMode::Play && !custom {
        let version = active["pack_version"]
            .as_str()
            .context(t("There's no release yet", "Belum ada rilis"))?;
        let recorded =
            fs::read_to_string(profil::dir(root).join(crate::VERSION_LABEL)).unwrap_or_default();
        if recorded.lines().next() != Some(version_label(version, variant).as_str()) {
            return Err(UpdateRequired(version.to_owned()).into());
        }
    }
    let game = root.join("game");
    directory(&game)?;
    recover(root)?;
    let id = active["release_id"]
        .as_str()
        .context(t("There's no release yet", "Belum ada rilis"))?;
    uuid::Uuid::parse_str(id)?;
    let v = client.api(&format!("releases/{id}/manifest"), None)?;
    let m = parse(id, v)?;
    let cache = root.join("cache");
    directory(&cache)?;
    directory(&game.join("mods"))?;
    let extras = additional(root, custom, &m.files)?;
    let saved = Saved::load(root);
    let stamps = if mode == InstallMode::Verify {
        Stamps::default()
    } else {
        Stamps::load(root)
    };
    let fresh = outdated(&game, &m.files, &saved, &stamps)?;
    let mut missing = Vec::new();
    let mut seen = HashSet::new();
    for f in &fresh {
        if seen.insert(&f.sha256) && !provide(root, f, &saved)? {
            missing.push(*f);
        }
    }
    let shown = std::cell::RefCell::new(String::new());
    let report = |done: u64, total: u64| {
        let (unit, name) = if total >= 1 << 20 {
            (20, "MB")
        } else {
            (10, "KB")
        };
        let line = tr!(
            "Downloading modpack {} · {}/{} {name}",
            "Mengunduh modpack {} · {}/{} {name}",
            m.pack_version,
            done >> unit,
            (total >> unit).max(1)
        );
        if *shown.borrow() != line {
            progress(line.clone());
            shown.replace(line);
        }
    };
    match &m.archive {
        Some(archive) if !missing.is_empty() => {
            let path = format!("/api/v1/releases/{id}/files/{}", archive.sha256);
            let size = archive.size_bytes;
            let open = |from: u64, to: u64| -> Result<Box<dyn Read + Send>> {
                let res = client
                    .get(&path)?
                    .set("Accept-Encoding", "identity")
                    .set("Range", &format!("bytes={from}-{}", to - 1))
                    .call()?;
                ensure!(
                    res.status() == 206
                        && res.header("Content-Range")
                            == Some(format!("bytes {from}-{}/{size}", to - 1).as_str()),
                    t(
                        "The download range doesn't match",
                        "Rentang unduhan tidak cocok"
                    )
                );
                Ok(Box::new(res.into_reader().take(to - from)))
            };
            progress(
                t(
                    "Checking for changed files…",
                    "Memeriksa berkas yang berubah…",
                )
                .into(),
            );
            let result = fetch_from_zip(open, size, &missing, &cache, stop, report);
            ensure!(
                !stop.load(Ordering::Relaxed),
                t(
                    "Download paused. Finished files won't be downloaded again.",
                    "Unduhan dijeda. Yang sudah selesai tidak diunduh ulang."
                )
            );
            result.context(t(
                "The download was interrupted. Check your internet connection, then try again.",
                "Unduhan terputus. Periksa internet lalu coba lagi.",
            ))?;
        }
        _ => {
            let total = missing.iter().map(|f| f.size_bytes).sum();
            let mut done = 0;
            for f in missing {
                ensure!(
                    !stop.load(Ordering::Relaxed),
                    t("Download paused", "Unduhan dijeda")
                );
                fetch(client, id, f, &cache.join(&f.sha256), stop)?;
                done += f.size_bytes;
                report(done, total);
            }
        }
    }
    ensure!(
        active_release(client, wanted)?.0["release_id"] == id,
        t(
            "The release changed. Try again.",
            "Rilis berubah. Coba lagi."
        )
    );
    ensure!(
        !stop.load(Ordering::Relaxed),
        t("Download paused", "Unduhan dijeda")
    );
    apply(root, &m.files, &extras, &fresh, &saved.own)?;
    Ok(version_label(&m.pack_version, variant))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(path: &str, data: &[u8]) -> Entry {
        Entry {
            path: path.into(),
            side: "client".into(),
            source_id: String::new(),
            size_bytes: data.len() as u64,
            sha256: hex::encode(Sha256::digest(data)),
            required: true,
        }
    }
    #[test]
    fn hanya_berkas_yang_berubah_diunduh() -> Result<()> {
        use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};
        use std::cell::{Cell, RefCell};
        // Data acak semu, supaya tidak mengecil saat dikompresi.
        let blob = |seed: u32, len: usize| -> Vec<u8> {
            let mut x = seed;
            let mut next = || {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                (x >> 24) as u8
            };
            (0..len).map(|_| next()).collect()
        };
        let contents: Vec<(String, Vec<u8>)> = (0..6)
            .map(|i| (format!("mods/{i}.jar"), blob(i + 1, 2 << 20)))
            .chain((0..300).map(|i| (format!("config/{i}.toml"), blob(i + 50, 300))))
            .chain([("config/kosong é.toml".to_owned(), Vec::new())])
            .collect();
        let zip = block_on(async {
            let mut zip = ZipFileWriter::new(Vec::new());
            for (path, data) in &contents {
                let builder = ZipEntryBuilder::new(path.clone().into(), Compression::Deflate);
                zip.write_entry_whole(builder, data).await?;
            }
            zip.close().await
        })?;
        let files: Vec<Entry> = contents.iter().map(|(p, d)| entry(p, d)).collect();
        let dir = tempfile::tempdir()?;
        let stop = AtomicBool::new(false);
        let (requests, bytes) = (Cell::new(0), Cell::new(0));
        let last = RefCell::new((0, 0));
        let cutoff = Cell::new(None);
        let open = |from: u64, to: u64| -> Result<Box<dyn Read + Send>> {
            requests.set(requests.get() + 1);
            bytes.set(bytes.get() + to - from);
            let part = zip[from as usize..to as usize].to_vec();
            // Sambungan pertama yang besar putus di tengah.
            let len = cutoff.take().unwrap_or(part.len()).min(part.len());
            Ok(Box::new(io::Cursor::new(part).take(len as u64)))
        };
        let run = |wanted: &[&Entry], cache: &Path| {
            requests.set(0);
            bytes.set(0);
            fetch_from_zip(open, zip.len() as u64, wanted, cache, &stop, |a, b| {
                last.replace((a, b));
            })
        };

        // Satu mod dari 12 MB: yang terunduh mod itu dan daftar isinya.
        let one = dir.path().join("satu");
        directory(&one)?;
        run(&[&files[3]], &one)?;
        assert!(matches_file(&one.join(&files[3].sha256), &files[3])?);
        assert_eq!(fs::read_dir(&one)?.count(), 1);
        assert!(bytes.get() < 3 << 20, "{} byte", bytes.get());
        assert!(last.borrow().0 == last.borrow().1 && last.borrow().1 > 2 << 20);

        // Semuanya: berkas berurutan diambil sekaligus, bukan satu permintaan per berkas.
        let all = dir.path().join("semua");
        directory(&all)?;
        run(&files.iter().collect::<Vec<_>>(), &all)?;
        for f in &files {
            assert!(matches_file(&all.join(&f.sha256), f)?, "{}", f.path);
        }
        assert!(requests.get() < 8, "{} permintaan", requests.get());

        // Sambungan putus dilanjutkan sendiri.
        let cut = dir.path().join("putus");
        directory(&cut)?;
        cutoff.set(Some(100_000));
        run(&[&files[0], &files[5]], &cut)?;
        assert!(matches_file(&cut.join(&files[5].sha256), &files[5])?);

        let mut wrong = entry("mods/1.jar", &contents[1].1);
        wrong.sha256 = "0".repeat(64);
        assert!(run(&[&wrong], &cut).is_err());
        assert!(run(&[&entry("mods/asing.jar", b"x")], &cut).is_err());
        stop.store(true, Ordering::Relaxed);
        assert!(run(&[&files[1]], &cut).is_err());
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
    /// Memasang satu versi modpack tanpa jaringan. Mengembalikan jalur yang "diunduh".
    fn pasang(root: &Path, list: &[(&str, &str)]) -> Result<Vec<String>> {
        let (game, cache) = (root.join("game"), root.join("cache"));
        directory(&game)?;
        directory(&cache)?;
        let files: Vec<_> = list.iter().map(|(p, t)| entry(p, t.as_bytes())).collect();
        let saved = Saved::load(root);
        let fresh = outdated(&game, &files, &saved, &Stamps::load(root))?;
        let mut fetched = Vec::new();
        for f in &fresh {
            if !provide(root, f, &saved)? {
                let text = list.iter().find(|(path, _)| *path == f.path).unwrap().1;
                fs::write(cache.join(&f.sha256), text)?;
                fetched.push(f.path.clone());
            }
        }
        apply(root, &files, &[], &fresh, &saved.own)?;
        for stamps in [Stamps::load(root), Stamps::default()] {
            assert!(outdated(&game, &files, &Saved::load(root), &stamps)?.is_empty());
        }
        Ok(fetched)
    }
    #[test]
    fn pembaruan_hanya_mengganti_yang_berubah() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (root, game) = (dir.path(), dir.path().join("game"));
        let read = |path: &str| fs::read_to_string(game.join(path)).ok();
        let first = [
            ("mods/inti.jar", "jar"),
            ("mods/a-1.jar", "a1"),
            ("mods/khusus/catatan.txt", "catatan"),
            ("options.txt", "bawaan"),
            ("servers.dat", "alamat 1"),
            ("config/a/b.toml", "1"),
            ("config/tetap.toml", "sama"),
            ("shaderpacks/berat.zip", "shader"),
            ("saves/Dunia/level.dat", "dunia"),
        ];
        assert_eq!(pasang(root, &first)?.len(), first.len());
        assert!(pasang(root, &first)?.is_empty());

        // Diubah pemain atau game: versi yang sama tidak mengembalikannya.
        fs::write(game.join("options.txt"), "pemain")?;
        fs::write(game.join("servers.dat"), "alamat 1 + ikon")?;
        fs::write(game.join("config/tetap.toml"), "diatur pemain")?;
        fs::remove_dir_all(game.join("saves/Dunia"))?;
        directory(&game.join("mods/cache-mod"))?;
        fs::write(game.join("mods/cache-mod/data"), "cache")?;
        fs::write(game.join("mods/selundupan.jar"), "milik pemain")?;
        assert!(pasang(root, &first)?.is_empty());
        assert_eq!(read("servers.dat").as_deref(), Some("alamat 1 + ikon"));
        assert!(!game.join("mods/selundupan.jar").exists());
        assert!(root.join("cadangan/mods/selundupan.jar").exists());

        // Versi baru: hanya yang diubah admin yang diunduh.
        let second = [
            ("mods/inti.jar", "jar"),
            ("mods/a-2.jar", "a2"),
            ("options.txt", "bawaan baru"),
            ("servers.dat", "alamat 2"),
            ("config/a/b.toml", "2"),
            ("config/tetap.toml", "sama"),
            ("saves/Dunia/level.dat", "dunia baru"),
        ];
        assert_eq!(
            pasang(root, &second)?,
            ["mods/a-2.jar", "servers.dat", "config/a/b.toml"]
        );
        assert_eq!(read("options.txt").as_deref(), Some("pemain"));
        assert_eq!(read("servers.dat").as_deref(), Some("alamat 2"));
        assert_eq!(read("config/a/b.toml").as_deref(), Some("2"));
        assert_eq!(read("config/tetap.toml").as_deref(), Some("diatur pemain"));
        assert_eq!(read("mods/cache-mod/data").as_deref(), Some("cache"));
        for gone in ["saves/Dunia", "shaderpacks", "mods/khusus", "mods/a-1.jar"] {
            assert!(!game.join(gone).exists(), "{gone}");
        }
        assert_eq!(
            fs::read_to_string(root.join("cadangan/servers.dat"))?,
            "alamat 1 + ikon"
        );

        // Berkas yang hilang dipasang lagi.
        fs::remove_file(game.join("config/a/b.toml"))?;
        fs::remove_file(game.join("mods/inti.jar"))?;
        assert_eq!(pasang(root, &second)?.len(), 2);
        Ok(())
    }
    #[test]
    fn ganti_profil_hanya_mengganti_mod() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (root, game) = (dir.path(), dir.path().join("game"));
        let read = |path: &str| fs::read_to_string(game.join(path)).ok();
        let regular = [
            ("mods/inti.jar", "jar"),
            ("mods/ringan.jar", "ringan"),
            ("options.txt", "regular"),
            ("config/grafis.toml", "sedang"),
            ("servers.dat", "alamat 1"),
        ];
        let highend = [
            ("mods/inti.jar", "jar"),
            ("mods/shader.jar", "shader"),
            ("options.txt", "highend"),
            ("config/grafis.toml", "tinggi"),
            ("config/shader.toml", "[shader]"),
            ("resourcepacks/indah.zip", "indah"),
            ("servers.dat", "alamat 2"),
        ];
        profil::switch(root, Variant::Regular)?;
        pasang(root, &regular)?;
        directory(&game.join("xaero"))?;
        fs::write(game.join("xaero/peta"), "peta pemain")?;
        profil::switch(root, Variant::HighEnd)?;
        assert_eq!(
            pasang(root, &highend)?,
            [
                "mods/shader.jar",
                "config/shader.toml",
                "resourcepacks/indah.zip",
                "servers.dat"
            ]
        );
        // Setelan yang sudah ada tidak berubah walaupun belum pernah disentuh pemain.
        assert_eq!(read("options.txt").as_deref(), Some("regular"));
        assert_eq!(read("config/grafis.toml").as_deref(), Some("sedang"));
        assert_eq!(read("servers.dat").as_deref(), Some("alamat 2"));
        assert_eq!(view_mods(&game), ["inti.jar", "shader.jar"]);

        // Kembali ke Regular: modnya masih di foldernya, jadi tidak ada yang diunduh.
        profil::switch(root, Variant::Regular)?;
        assert!(pasang(root, &regular)?.is_empty());
        assert_eq!(view_mods(&game), ["inti.jar", "ringan.jar"]);
        assert_eq!(read("config/shader.toml").as_deref(), Some("[shader]"));
        assert_eq!(read("resourcepacks/indah.zip").as_deref(), Some("indah"));
        assert_eq!(read("xaero/peta").as_deref(), Some("peta pemain"));
        // Bermain lagi di profil yang sama juga tidak mengubah apa pun.
        assert!(pasang(root, &regular)?.is_empty());
        assert_eq!(read("config/grafis.toml").as_deref(), Some("sedang"));
        assert!(game.join("resourcepacks/indah.zip").exists());

        // Setelan yang diganti admin di versi baru dipasang sekali, lalu tidak diulang
        // di profil lain.
        let next = |grafis: &'static str| {
            [
                ("mods/inti.jar", "jar"),
                ("config/grafis.toml", grafis),
                ("servers.dat", "alamat 2"),
            ]
        };
        pasang(root, &next("baru"))?;
        assert_eq!(read("config/grafis.toml").as_deref(), Some("baru"));
        fs::write(game.join("config/grafis.toml"), "diatur pemain")?;
        profil::switch(root, Variant::HighEnd)?;
        pasang(root, &next("baru"))?;
        assert_eq!(read("config/grafis.toml").as_deref(), Some("diatur pemain"));
        Ok(())
    }
    fn view_mods(game: &Path) -> Vec<String> {
        crate::view::mod_files(&game.join("mods"))
    }
    #[test]
    fn sisa_versi_lama_dibersihkan() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        // Peninggalan launcher 0.1.0: tanpa catatan, dengan ZIP dan folder cadangan.
        for old in [
            "game/mods",
            "cache",
            "11111111-1111-4111-8111-111111111111/mods",
        ] {
            directory(&root.join(old))?;
        }
        directory(&root.join(".tmpAbC123"))?;
        fs::write(root.join("cache").join("a".repeat(64)), "ZIP lama")?;
        fs::write(root.join("game/mods/v1.jar"), "v1")?;
        pasang(root, &[("mods/v2.jar", "v2")])?;
        pasang(root, &[("mods/v3.jar", "v3")])?;
        let mut left: Vec<_> = fs::read_dir(root)?
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            ["berkas-modpack.json", "cache", "cek-mod.json", "game"]
        );
        assert_eq!(fs::read_dir(root.join("cache"))?.count(), 0);
        Ok(())
    }
    #[test]
    fn mod_yang_diubah_tetap_ketahuan() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (root, game) = (dir.path(), dir.path().join("game"));
        let list = [("mods/a.jar", "isi"), ("mods/b.jar", "isi b")];
        pasang(root, &list)?;
        // Ukurannya sama, tetapi waktu ubahnya berbeda.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(game.join("mods/a.jar"), "iSi")?;
        assert_eq!(pasang(root, &list)?, ["mods/a.jar"]);
        assert_eq!(fs::read_to_string(game.join("mods/a.jar"))?, "isi");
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
        let mut archive = manifest.clone();
        archive["schema_version"] = json!(2);
        archive["min_launcher"] = json!("0.4.3");
        archive["archive"] = json!({
            "size_bytes": 1u64 << 30,
            "sha256": hash,
            "source_id": format!("packs/{id}/{hash}")
        });
        assert_eq!(
            parse(id, archive.clone())?.archive.unwrap().size_bytes,
            1 << 30
        );
        archive["archive"]["size_bytes"] = json!((1u64 << 30) + 1);
        assert!(parse(id, archive).is_err());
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
    let bytes = fs::read(source).context(t(
        "Build the zokuLoginSystem 1.0.0 JAR first",
        "Bangun JAR zokuLoginSystem 1.0.0 terlebih dahulu",
    ))?;
    ensure!(
        bytes.starts_with(b"PK"),
        t("The local JAR is not valid", "JAR lokal tidak valid")
    );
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
            ensure!(
                matches_file(&dest, &file)?,
                t("An extra mod changed", "Mod tambahan berubah")
            );
        }
        ensure!(!stop.load(Ordering::Relaxed), t("Cancelled", "Dibatalkan"));
        return activate(root, stage.path());
    }
    let dest = mods.join("zokuLoginSystem.jar");
    if dest.try_exists()? {
        ensure!(
            fs::symlink_metadata(&dest)?.is_file(),
            t("The mod path is not safe", "Jalur mod tidak aman")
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
        t(
            "The local mod copy doesn't match",
            "Salinan mod lokal tidak cocok"
        )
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
                t(
                    "An extra mod is not valid or clashes with a core mod",
                    "Mod tambahan tidak valid atau bentrok dengan mod inti"
                )
            );
            let mut hash = Sha256::new();
            let size_bytes = io::copy(&mut File::open(item.path())?, &mut hash)?;
            let sha256 = hex::encode(hash.finalize());
            ensure!(
                size_bytes > 0 && hashes.insert(sha256.clone()),
                t("An empty or duplicate mod", "Mod kosong atau duplikat")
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
