//! Memasang Java 21, Minecraft, dan NeoForge ke folder yang dikelola launcher.
use crate::lang::{t, tr};
use crate::{minecraft, pack};
use anyhow::{Context, Result, bail, ensure};
use ring::digest;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

pub const VERSION: &str = "1.21.1";
pub const LOADER: &str = "neoforge-21.1.268";
const PATCHED_CLIENT: &str =
    "libraries/net/neoforged/neoforge/21.1.268/neoforge-21.1.268-client.jar";
// SHA-1 installer dipaku agar yang dijalankan selalu berkas resmi yang sama.
const NEOFORGE: (&str, &str) = (
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.268/neoforge-21.1.268-installer.jar",
    "616fbe33217edd12e7a74b0264176efa831a1cdd",
);
const DOWNLOADERS: usize = 16;

pub struct Sources<'a> {
    pub versions: &'a str,
    pub runtimes: &'a str,
    pub assets: &'a str,
}
const OFFICIAL: Sources = Sources {
    versions: "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
    runtimes: "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json",
    assets: "https://resources.download.minecraft.net",
};

#[derive(Clone)]
pub struct Item {
    url: String,
    pub path: PathBuf,
    sha1: String,
    size: u64,
}
impl Item {
    /// Membaca objek `{url, sha1, size}` seperti yang dipakai metadata Mojang.
    fn new(meta: &Value, path: PathBuf) -> Result<Self> {
        let url = meta["url"]
            .as_str()
            .context(t("Metadata without an address", "Metadata tanpa alamat"))?;
        let sha1 = meta["sha1"]
            .as_str()
            .context(t("Metadata without a SHA-1", "Metadata tanpa SHA-1"))?;
        ensure!(
            secure(url),
            "{}",
            tr!(
                "Download addresses must use HTTPS: {url}",
                "Alamat unduhan harus HTTPS: {url}"
            )
        );
        ensure!(
            is_sha1(sha1),
            t("The SHA-1 is not valid", "SHA-1 tidak valid")
        );
        Ok(Self {
            url: url.into(),
            path,
            sha1: sha1.into(),
            size: meta["size"].as_u64().unwrap_or(0),
        })
    }
}

fn secure(url: &str) -> bool {
    url.starts_with("https://") || (cfg!(test) && url.starts_with("http://127.0.0.1:"))
}
fn is_sha1(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn sha1_hex(data: &[u8]) -> String {
    hex::encode(digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, data))
}
fn file_sha1(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = digest::Context::new(&digest::SHA1_FOR_LEGACY_USE_ONLY);
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hex::encode(hash.finish()));
        }
        hash.update(&buf[..n]);
    }
}

fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    ensure!(
        !relative.contains(['\\', ':'])
            && relative
                .split('/')
                .all(|part| !matches!(part, "" | "." | "..")),
        "{}",
        tr!("Unsafe path: {relative}", "Jalur tidak aman: {relative}")
    );
    Ok(relative
        .split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part)))
}

fn http() -> ureq::Agent {
    // Tanpa batas waktu total: berkas besar di koneksi lambat tetap selesai.
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(30))
        // Sambungan dipakai lagi; ribuan aset kecil tidak perlu membuka HTTPS baru.
        .max_idle_connections_per_host(DOWNLOADERS)
        .redirects(3)
        .build()
}

/// Gangguan jaringan sesaat (misalnya DNS) dicoba lagi dengan jeda sebelum menyerah.
fn retry<T>(stop: &AtomicBool, mut attempt: impl FnMut() -> Result<T>) -> Result<T> {
    let mut result = attempt();
    for seconds in [1, 4, 10] {
        if result.is_ok() || stop.load(Ordering::Relaxed) {
            break;
        }
        std::thread::sleep(if cfg!(test) {
            Duration::from_millis(10)
        } else {
            Duration::from_secs(seconds)
        });
        result = attempt();
    }
    result
}

/// Waktu pemeriksaan lengkap terakhir yang berhasil; `None` berarti periksa semuanya.
type Checked = Option<SystemTime>;

/// Berkas yang tidak berubah sejak pemeriksaan terakhir tidak perlu dibaca ulang.
fn untouched(path: &Path, size: u64, checked: Checked) -> bool {
    let Some(checked) = checked else { return false };
    fs::metadata(path).is_ok_and(|meta| {
        meta.is_file()
            && meta.len() > 0
            && (size == 0 || meta.len() == size)
            && meta.modified().is_ok_and(|time| time <= checked)
    })
}

fn download(agent: &ureq::Agent, item: &Item, checked: Checked, stop: &AtomicBool) -> Result<()> {
    let valid = || {
        untouched(&item.path, item.size, checked)
            || item.path.is_file() && file_sha1(&item.path).is_ok_and(|h| h == item.sha1)
    };
    if valid() {
        return Ok(());
    }
    let parent = item
        .path
        .parent()
        .context(t("A file path is not valid", "Jalur berkas tidak valid"))?;
    fs::create_dir_all(parent)?;
    let limit = if item.size > 0 { item.size } else { 64 << 20 };
    let attempt = || -> Result<()> {
        let response = agent
            .get(&item.url)
            .set("Accept-Encoding", "identity")
            .call()
            .context(t(
                "Download failed. Check your internet connection, then try again.",
                "Gagal mengunduh. Periksa internet lalu coba lagi.",
            ))?;
        let mut source = response.into_reader().take(limit + 1);
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        let mut buf = [0; 65536];
        loop {
            ensure!(
                !stop.load(Ordering::Relaxed),
                t(
                    "Download paused. Press DOWNLOAD to continue.",
                    "Unduhan dijeda. Pilih Lanjutkan."
                )
            );
            let n = source
                .read(&mut buf)
                .context(t("The download was interrupted", "Unduhan terputus"))?;
            if n == 0 {
                break;
            }
            temp.write_all(&buf[..n]).context(t(
                "Couldn't write to disk. Check your free space.",
                "Gagal menulis. Periksa ruang disk.",
            ))?;
        }
        ensure!(
            file_sha1(temp.path())? == item.sha1,
            "{}",
            tr!("SHA-1 mismatch: {}", "SHA-1 tidak cocok: {}", item.url)
        );
        temp.persist(&item.path)
            .context(t("Couldn't save a file", "Gagal menyimpan berkas"))?;
        Ok(())
    };
    retry(stop, attempt)
}

/// Mengunduh yang belum ada atau rusak, beberapa sekaligus.
fn fetch_all(
    items: &[Item],
    label: &str,
    checked: Checked,
    stop: &AtomicBool,
    report: &(impl Fn(String) + Sync),
) -> Result<()> {
    let mut seen = HashSet::new();
    // Aset dengan isi sama memakai berkas yang sama.
    let items: Vec<&Item> = items.iter().filter(|i| seen.insert(&i.path)).collect();
    let next = AtomicUsize::new(0);
    // Unduhan besar dihitung per MB: jumlah berkas menyesatkan karena ukurannya timpang.
    let total: u64 = items.iter().map(|item| item.size).sum();
    let progress = Mutex::new((0usize, 0u64));
    let failed = AtomicBool::new(false);
    let agent = http();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..DOWNLOADERS.min(items.len()))
            .map(|_| {
                scope.spawn(|| -> Result<()> {
                    while !failed.load(Ordering::Relaxed) {
                        ensure!(
                            !stop.load(Ordering::Relaxed),
                            t(
                                "Download paused. Press DOWNLOAD to continue.",
                                "Unduhan dijeda. Pilih Lanjutkan."
                            )
                        );
                        let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            break;
                        };
                        if let Err(error) = download(&agent, item, checked, stop) {
                            failed.store(true, Ordering::Relaxed);
                            return Err(error);
                        }
                        // Dilaporkan selagi terkunci agar angkanya tidak pernah mundur.
                        let mut done = progress.lock().unwrap_or_else(PoisonError::into_inner);
                        done.0 += 1;
                        done.1 += item.size;
                        report(if total >= 1 << 20 {
                            format!("{label} {}/{} MB", done.1 >> 20, total >> 20)
                        } else {
                            format!("{label} {}/{}", done.0, items.len())
                        });
                    }
                    Ok(())
                })
            })
            .collect();
        for worker in workers {
            worker.join().map_err(|_| {
                anyhow::anyhow!(t("The download ended unexpectedly", "Unduhan berhenti"))
            })??;
        }
        Ok(())
    })
}

fn get_json(url: &str) -> Result<Vec<u8>> {
    ensure!(
        secure(url),
        "{}",
        tr!(
            "Download addresses must use HTTPS: {url}",
            "Alamat unduhan harus HTTPS: {url}"
        )
    );
    // Daftar berkasnya kecil, jadi jeda percobaan ulang tidak perlu bisa dibatalkan.
    retry(&AtomicBool::new(false), || {
        let response = http().get(url).call().context(t(
            "Couldn't get the file list. Check your internet connection.",
            "Gagal mengambil daftar berkas. Periksa internet.",
        ))?;
        let mut data = Vec::new();
        response
            .into_reader()
            .take(8 << 20)
            .read_to_end(&mut data)?;
        Ok(data)
    })
}
fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context(t("A file path is not valid", "Jalur berkas tidak valid"))?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(data)?;
    temp.persist(path)
        .context(t("Couldn't save a file", "Gagal menyimpan berkas"))?;
    Ok(())
}

/// Metadata versi disimpan agar pemasangan yang sudah lengkap tidak perlu jaringan.
fn version_doc(sources: &Sources, home: &Path) -> Result<Value> {
    let path = home.join(format!("versions/{VERSION}/{VERSION}.json"));
    if let Some(doc) = read_json(&path).filter(|d| d["id"] == VERSION) {
        return Ok(doc);
    }
    let manifest: Value = serde_json::from_slice(&get_json(sources.versions)?)?;
    let entry = manifest["versions"]
        .as_array()
        .and_then(|list| list.iter().find(|v| v["id"] == VERSION))
        .context(t(
            "This Minecraft version isn't in Mojang's list",
            "Versi Minecraft tidak ada di daftar Mojang",
        ))?;
    let data = get_json(
        entry["url"]
            .as_str()
            .context(t("The version address is empty", "Alamat versi kosong"))?,
    )?;
    ensure!(
        entry["sha1"] == sha1_hex(&data),
        t("Minecraft metadata is damaged", "Metadata Minecraft rusak")
    );
    write_file(&path, &data)?;
    Ok(serde_json::from_slice(&data)?)
}

fn library_items(home: &Path, doc: &Value) -> Result<Vec<Item>> {
    let mut items = vec![];
    for library in doc["libraries"]
        .as_array()
        .context(t("Library metadata is missing", "Metadata pustaka hilang"))?
    {
        let artifact = &library["downloads"]["artifact"];
        // Alamat kosong berarti berkas dibuat oleh installer, bukan diunduh.
        if !minecraft::allowed(library) || artifact["url"].as_str().is_none_or(str::is_empty) {
            continue;
        }
        let relative = artifact["path"]
            .as_str()
            .context(t("A library without a path", "Pustaka tanpa jalur"))?;
        let path = safe_join(&home.join("libraries"), relative)?;
        items.push(Item::new(artifact, path)?);
    }
    Ok(items)
}

fn minecraft_files(
    sources: &Sources,
    home: &Path,
    checked: Checked,
    stop: &AtomicBool,
    report: &(impl Fn(String) + Sync),
) -> Result<()> {
    let doc = version_doc(sources, home)?;
    let mut items = library_items(home, &doc)?;
    items.push(Item::new(
        &doc["downloads"]["client"],
        home.join(format!("versions/{VERSION}/{VERSION}.jar")),
    )?);
    fetch_all(
        &items,
        t("Downloading Minecraft", "Mengunduh Minecraft"),
        checked,
        stop,
        report,
    )?;

    let id = doc["assetIndex"]["id"]
        .as_str()
        .context(t("The asset index is empty", "Indeks aset kosong"))?;
    let index_path = safe_join(&home.join("assets/indexes"), &format!("{id}.json"))?;
    let index = Item::new(&doc["assetIndex"], index_path.clone())?;
    fetch_all(
        &[index],
        t("Downloading the asset list", "Mengunduh daftar aset"),
        checked,
        stop,
        report,
    )?;
    let index =
        read_json(&index_path).context(t("The asset index is damaged", "Indeks aset rusak"))?;
    let objects = home.join("assets/objects");
    let mut items = vec![];
    for object in index["objects"]
        .as_object()
        .context(t("The asset index is damaged", "Indeks aset rusak"))?
        .values()
    {
        let hash = object["hash"]
            .as_str()
            .context(t("An asset without a hash", "Aset tanpa hash"))?;
        ensure!(
            is_sha1(hash),
            t("An asset hash is not valid", "Hash aset tidak valid")
        );
        let url = format!("{}/{}/{hash}", sources.assets, &hash[..2]);
        ensure!(
            secure(&url),
            "{}",
            tr!(
                "Download addresses must use HTTPS: {url}",
                "Alamat unduhan harus HTTPS: {url}"
            )
        );
        items.push(Item {
            url,
            path: objects.join(&hash[..2]).join(hash),
            sha1: hash.into(),
            size: object["size"].as_u64().unwrap_or(0),
        });
    }
    fetch_all(
        &items,
        t("Downloading assets", "Mengunduh aset"),
        checked,
        stop,
        report,
    )
}

/// Lokasi Java yang dipasang launcher di dalam folder `home`.
pub fn java_path_in(home: &Path) -> PathBuf {
    home.join("runtime/java-21/bin")
        .join(if cfg!(windows) { "java.exe" } else { "java" })
}

fn java_runtime(
    sources: &Sources,
    home: &Path,
    checked: Checked,
    stop: &AtomicBool,
    report: &(impl Fn(String) + Sync),
) -> Result<PathBuf> {
    let root = home.join("runtime/java-21");
    let saved = home.join("runtime/java-21.json");
    let listing = match read_json(&saved) {
        Some(listing) => listing,
        None => {
            let platform = if cfg!(windows) {
                "windows-x64"
            } else {
                "linux"
            };
            let index: Value = serde_json::from_slice(&get_json(sources.runtimes)?)?;
            let manifest = &index[platform]["java-runtime-delta"][0]["manifest"];
            let url = manifest["url"]
                .as_str()
                .context(t("Java 21 isn't available", "Java 21 tidak tersedia"))?;
            let data = get_json(url)?;
            ensure!(
                manifest["sha1"] == sha1_hex(&data),
                t("The Java file list is damaged", "Daftar Java rusak")
            );
            write_file(&saved, &data)?;
            serde_json::from_slice(&data)?
        }
    };
    let files = listing["files"]
        .as_object()
        .context(t("The Java file list is damaged", "Daftar Java rusak"))?;
    let mut items = vec![];
    for (name, entry) in files {
        let path = safe_join(&root, name)?;
        match entry["type"].as_str() {
            Some("directory") => fs::create_dir_all(&path)?,
            Some("file") => items.push(Item::new(&entry["downloads"]["raw"], path)?),
            Some("link") => {}
            _ => bail!(
                "{}",
                tr!(
                    "Unknown Java file type: {name}",
                    "Jenis berkas Java tidak dikenal: {name}"
                )
            ),
        }
    }
    fetch_all(
        &items,
        t("Downloading Java 21", "Mengunduh Java 21"),
        checked,
        stop,
        report,
    )?;
    #[cfg(unix)]
    for (name, entry) in files {
        use std::os::unix::fs::PermissionsExt;
        let path = safe_join(&root, name)?;
        if entry["executable"] == true {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
        if entry["type"] == "link" {
            let target = entry["target"]
                .as_str()
                .context(t("A link without a target", "Tautan tanpa tujuan"))?;
            ensure!(
                link_stays_inside(name, target),
                t("A Java link is not safe", "Tautan Java tidak aman")
            );
            if fs::symlink_metadata(&path).is_err() {
                std::os::unix::fs::symlink(target, &path)?;
            }
        }
    }
    Ok(java_path_in(home))
}

#[cfg(any(unix, test))]
fn link_stays_inside(name: &str, target: &str) -> bool {
    let mut depth = name.split('/').count() - 1;
    !target.starts_with('/')
        && target.split('/').all(|part| match part {
            ".." => depth.checked_sub(1).map(|d| depth = d).is_some(),
            "." | "" => true,
            _ => {
                depth += 1;
                true
            }
        })
}

/// Menjalankan installer resmi NeoForge bila hasilnya belum ada atau rusak.
fn neoforge(
    java: &Path,
    home: &Path,
    installer: (&str, &str),
    checked: Checked,
    stop: &AtomicBool,
    report: &(impl Fn(String) + Sync),
) -> Result<()> {
    let loader = home.join(format!("versions/{LOADER}/{LOADER}.json"));
    let client = home.join(PATCHED_CLIENT);
    let marker = home.join(format!("{LOADER}.ok"));
    if loader.is_file()
        && marker.is_file()
        && (untouched(&client, 0, checked)
            || fs::read_to_string(&marker)
                .ok()
                .zip(file_sha1(&client).ok())
                .is_some_and(|(saved, now)| saved == now))
    {
        return Ok(());
    }
    let cache = home.join("cache");
    let jar = cache.join("neoforge-installer.jar");
    let meta = serde_json::json!({"url": installer.0, "sha1": installer.1});
    fetch_all(
        &[Item::new(&meta, jar.clone())?],
        t("Downloading NeoForge", "Mengunduh NeoForge"),
        checked,
        stop,
        report,
    )?;
    let profiles = home.join("launcher_profiles.json");
    if !profiles.is_file() {
        // Installer menolak folder tanpa berkas ini.
        write_file(&profiles, br#"{"profiles":{}}"#)?;
    }
    if marker.is_file() {
        fs::remove_file(&marker)?;
    }
    report(
        t(
            "Installing NeoForge (a few minutes)…",
            "Memasang NeoForge (beberapa menit)…",
        )
        .into(),
    );
    let log = cache.join("neoforge-install.log");
    let output = fs::File::create(&log)?;
    let mut command = minecraft::java_command(java);
    command
        .arg("-jar")
        .arg(&jar)
        .arg("--install-client")
        .arg(home)
        .current_dir(&cache)
        .stdout(output.try_clone()?)
        .stderr(output);
    minecraft::scrub(&mut command);
    let mut child = command
        .spawn()
        .context(t("Java couldn't be started", "Gagal memulai Java"))?;
    let status = loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            bail!(t("Installation cancelled", "Pemasangan dibatalkan"));
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    ensure!(
        status.success() && loader.is_file() && client.is_file(),
        "{}",
        tr!(
            "NeoForge couldn't be installed. See {}",
            "Pemasangan NeoForge gagal. Lihat {}",
            log.display()
        )
    );
    write_file(&marker, file_sha1(&client)?.as_bytes())
}

/// Folder Minecraft milik pemain sendiri; bila diisi, launcher tidak memasang apa pun.
fn external_home() -> Option<PathBuf> {
    std::env::var_os("ZOKU_MINECRAFT_HOME").map(PathBuf::from)
}
pub fn home() -> Result<PathBuf> {
    match external_home() {
        Some(path) => Ok(path),
        None => Ok(crate::data_dir()
            .context(t(
                "The data folder wasn't found",
                "Folder data tidak ditemukan",
            ))?
            .join("Kazoku/minecraft")),
    }
}

/// Apakah pemasangan Minecraft pernah selesai; NeoForge dipasang paling akhir.
pub fn installed() -> bool {
    external_home().is_some()
        || home().is_ok_and(|home| home.join(format!("{LOADER}.ok")).is_file())
}

const CHECKED: &str = "diperiksa";

/// Melengkapi Java, Minecraft, dan NeoForge. Aman diulang untuk memperbaiki.
/// `thorough` membaca ulang semua berkas, bukan hanya yang berubah sejak pemeriksaan terakhir.
pub fn prepare(thorough: bool, stop: &AtomicBool, report: &(impl Fn(String) + Sync)) -> Result<()> {
    if external_home().is_some() {
        return Ok(());
    }
    let home = home()?;
    let _lock = pack::lock(&home)?;
    let marker = home.join(CHECKED);
    let checked = fs::metadata(&marker)
        .and_then(|meta| meta.modified())
        .ok()
        .filter(|_| !thorough);
    let java = match minecraft::system_java() {
        Some(java) => java,
        None => {
            let java = java_runtime(&OFFICIAL, &home, checked, stop, report)?;
            minecraft::check_java(&java)?;
            java
        }
    };
    minecraft_files(&OFFICIAL, &home, checked, stop, report)?;
    neoforge(&java, &home, NEOFORGE, checked, stop, report)?;
    let loader = read_json(&home.join(format!("versions/{LOADER}/{LOADER}.json")))
        .context(t("NeoForge metadata is damaged", "Metadata NeoForge rusak"))?;
    fetch_all(
        &library_items(&home, &loader)?,
        t("Checking NeoForge", "Memeriksa NeoForge"),
        checked,
        stop,
        report,
    )?;
    write_file(&marker, b"")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        collections::HashMap,
        fs,
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::Arc,
    };

    pub(crate) type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

    // Server HTTP sekali pakai di loopback; mencatat setiap permintaan.
    pub(crate) fn serve() -> (String, Files, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let files: Files = Arc::default();
        let hits: Arc<Mutex<Vec<String>>> = Arc::default();
        let (served, log) = (files.clone(), hits.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut line = String::new();
                let mut length = 0;
                while reader.read_line(&mut line).unwrap() > 2 {
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                // Isi POST dibaca habis agar koneksi tidak diputus paksa.
                std::io::Read::read_exact(&mut reader, &mut vec![0; length]).unwrap();
                let path = first.split(' ').nth(1).unwrap_or("/").to_owned();
                let seen = {
                    let mut log = log.lock().unwrap();
                    log.push(path.clone());
                    log.iter().filter(|p| **p == path).count()
                };
                // Meniru gangguan jaringan: koneksi pertama diputus tanpa jawaban.
                if path.starts_with("/flaky") && seen == 1 {
                    continue;
                }
                let body = {
                    let files = served.lock().unwrap();
                    let without_query = path.split('?').next().unwrap_or(&path);
                    files
                        .get(&path)
                        .or_else(|| files.get(without_query))
                        .cloned()
                };
                let (status, body) = match body {
                    Some(body) => ("200 OK", body),
                    None => ("404 Not Found", Vec::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (base, files, hits)
    }

    fn put(files: &Files, base: &str, path: &str, body: &[u8]) -> Value {
        files.lock().unwrap().insert(path.into(), body.to_vec());
        json!({"url": format!("{base}{path}"), "sha1": sha1_hex(body), "size": body.len()})
    }

    fn quiet(_: String) {}

    #[test]
    fn jalur_dari_metadata_tidak_bisa_keluar_folder() {
        let root = Path::new("root");
        assert_eq!(
            safe_join(root, "a/b.jar").unwrap(),
            root.join("a").join("b.jar")
        );
        for bad in [
            "",
            "../a",
            "a/../../b",
            "/etc/passwd",
            "C:/x",
            "a\\b",
            "a//b",
        ] {
            assert!(safe_join(root, bad).is_err(), "diterima: {bad}");
        }
    }

    #[test]
    fn unduhan_dicek_sha1_dan_tidak_diulang() {
        let (base, files, hits) = serve();
        let meta = put(&files, &base, "/a.bin", b"isi");
        let dir = tempfile::tempdir().unwrap();
        let item = Item::new(&meta, dir.path().join("sub/a.bin")).unwrap();
        let stop = AtomicBool::new(false);
        fetch_all(&[item.clone(), item.clone()], "uji", None, &stop, &quiet).unwrap();
        fetch_all(&[item.clone()], "uji", None, &stop, &quiet).unwrap();
        assert_eq!(fs::read(&item.path).unwrap(), b"isi");
        assert_eq!(hits.lock().unwrap().len(), 1);
        // Yang tidak berubah sejak pemeriksaan terakhir tidak dibaca ulang.
        let later = SystemTime::now() + Duration::from_secs(5);
        assert!(untouched(&item.path, item.size, Some(later)));
        assert!(!untouched(&item.path, item.size + 1, Some(later)));
        assert!(!untouched(
            &item.path,
            item.size,
            Some(SystemTime::UNIX_EPOCH)
        ));
        assert!(!untouched(&item.path, item.size, None));
        // Berkas rusak diunduh ulang.
        fs::write(&item.path, b"xxx").unwrap();
        fetch_all(&[item.clone()], "uji", None, &stop, &quiet).unwrap();
        assert_eq!(fs::read(&item.path).unwrap(), b"isi");
        // Isi server yang tidak cocok ditolak dan tidak dipasang.
        files
            .lock()
            .unwrap()
            .insert("/a.bin".into(), b"jahat".to_vec());
        fs::remove_file(&item.path).unwrap();
        assert!(fetch_all(&[item.clone()], "uji", None, &stop, &quiet).is_err());
        assert!(!item.path.exists());
        // Dibatalkan pemain.
        stop.store(true, Ordering::Relaxed);
        assert!(fetch_all(&[item], "uji", None, &stop, &quiet).is_err());
    }

    #[test]
    fn tautan_java_tidak_boleh_keluar_folder() {
        assert!(link_stays_inside("legal/java.compiler/A", "../java.base/A"));
        assert!(!link_stays_inside("legal/A", "../../A"));
        assert!(!link_stays_inside("A", "/etc/passwd"));
    }

    #[test]
    fn gangguan_jaringan_sesaat_dicoba_lagi() {
        let (base, files, hits) = serve();
        put(&files, &base, "/flaky.json", b"{}");
        assert_eq!(get_json(&format!("{base}/flaky.json")).unwrap(), b"{}");
        assert_eq!(hits.lock().unwrap().len(), 2);
    }

    #[test]
    fn kemajuan_unduhan_besar_dalam_mb() {
        let (base, files, _) = serve();
        let dir = tempfile::tempdir().unwrap();
        let items: Vec<_> = [b'a', b'b']
            .into_iter()
            .map(|byte| {
                let name = char::from(byte);
                let meta = put(&files, &base, &format!("/{name}"), &vec![byte; 3 << 20]);
                Item::new(&meta, dir.path().join(name.to_string())).unwrap()
            })
            .collect();
        let lines = Mutex::new(Vec::new());
        let report = |line| lines.lock().unwrap().push(line);
        fetch_all(
            &items,
            "Mengunduh aset",
            None,
            &AtomicBool::new(false),
            &report,
        )
        .unwrap();
        assert_eq!(
            lines.lock().unwrap().last().unwrap(),
            "Mengunduh aset 6/6 MB"
        );
    }

    #[test]
    fn hanya_https_yang_diunduh() {
        let meta = json!({"url": "http://example.net/a", "sha1": "a".repeat(40), "size": 1});
        assert!(Item::new(&meta, PathBuf::from("a")).is_err());
    }

    #[test]
    fn minecraft_dipasang_dari_metadata() {
        let (base, files, hits) = serve();
        let client = put(&files, &base, "/client.jar", b"client");
        let mut library = put(&files, &base, "/lib.jar", b"lib");
        library["path"] = json!("org/example/lib/1/lib-1.jar");
        let asset = sha1_hex(b"ikon");
        files
            .lock()
            .unwrap()
            .insert(format!("/assets/{}/{asset}", &asset[..2]), b"ikon".to_vec());
        let index = json!({"objects": {
            "icons/a.png": {"hash": asset.clone(), "size": 4},
            "icons/b.png": {"hash": asset.clone(), "size": 4},
        }});
        let mut index_meta = put(&files, &base, "/17.json", index.to_string().as_bytes());
        index_meta["id"] = json!("17");
        let version = json!({
            "id": "1.21.1", "assetIndex": index_meta, "downloads": {"client": client},
            "libraries": [
                {"name": "org.example:lib:1", "downloads": {"artifact": library}},
                {"name": "org.example:mac:1", "rules": [{"action": "allow", "os": {"name": "osx"}}],
                 "downloads": {"artifact": {"path": "mac.jar", "url": format!("{base}/mac.jar"),
                 "sha1": "a".repeat(40), "size": 1}}},
            ],
        });
        let version_meta = put(
            &files,
            &base,
            "/1.21.1.json",
            version.to_string().as_bytes(),
        );
        let mut entry = version_meta;
        entry["id"] = json!("1.21.1");
        put(
            &files,
            &base,
            "/manifest.json",
            json!({"versions": [entry]}).to_string().as_bytes(),
        );
        let manifest = format!("{base}/manifest.json");
        let assets = format!("{base}/assets");
        let sources = Sources {
            versions: &manifest,
            runtimes: "",
            assets: &assets,
        };
        let home = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        minecraft_files(&sources, home.path(), None, &stop, &quiet).unwrap();
        let read = |p: &str| fs::read(home.path().join(p)).unwrap();
        assert_eq!(read("versions/1.21.1/1.21.1.jar"), b"client");
        assert_eq!(read("libraries/org/example/lib/1/lib-1.jar"), b"lib");
        assert_eq!(
            read(&format!("assets/objects/{}/{asset}", &asset[..2])),
            b"ikon"
        );
        assert!(home.path().join("assets/indexes/17.json").is_file());
        assert!(home.path().join("versions/1.21.1/1.21.1.json").is_file());
        assert!(!home.path().join("libraries/mac.jar").exists());
        // Sudah lengkap: tidak perlu jaringan lagi.
        let before = hits.lock().unwrap().len();
        minecraft_files(&sources, home.path(), None, &stop, &quiet).unwrap();
        assert_eq!(hits.lock().unwrap().len(), before);
    }

    #[test]
    fn java_dipasang_dari_manifest_runtime() {
        let (base, files, _) = serve();
        let exe = if cfg!(windows) {
            "bin/java.exe"
        } else {
            "bin/java"
        };
        let binary = put(&files, &base, "/java.bin", b"biner");
        let mut listing = json!({"files": {"bin": {"type": "directory"}}});
        listing["files"][exe] =
            json!({"type": "file", "executable": true, "downloads": {"raw": binary}});
        let manifest = put(
            &files,
            &base,
            "/runtime.json",
            listing.to_string().as_bytes(),
        );
        let platform = if cfg!(windows) {
            "windows-x64"
        } else {
            "linux"
        };
        let mut index = json!({});
        index[platform]["java-runtime-delta"] = json!([{"manifest": manifest}]);
        put(&files, &base, "/java.json", index.to_string().as_bytes());
        let runtimes = format!("{base}/java.json");
        let sources = Sources {
            versions: "",
            runtimes: &runtimes,
            assets: "",
        };
        let home = tempfile::tempdir().unwrap();
        let path =
            java_runtime(&sources, home.path(), None, &AtomicBool::new(false), &quiet).unwrap();
        assert_eq!(path, java_path_in(home.path()));
        assert_eq!(fs::read(path).unwrap(), b"biner");
    }

    #[test]
    #[ignore = "membutuhkan JDK 21 di JAVA_HOME"]
    fn neoforge_dipasang_lewat_installer() {
        let jdk = PathBuf::from(std::env::var_os("JAVA_HOME").unwrap()).join("bin");
        let build = tempfile::tempdir().unwrap();
        // Installer tiruan: menulis hasil yang sama letaknya dengan installer NeoForge.
        fs::write(
            build.path().join("Fake.java"),
            r#"import java.nio.file.*;
public class Fake {
    public static void main(String[] a) throws Exception {
        if (!a[0].equals("--install-client")) System.exit(2);
        var home = Path.of(a[1]);
        if (!Files.isRegularFile(home.resolve("launcher_profiles.json"))) System.exit(3);
        var json = home.resolve("versions/neoforge-21.1.268");
        var jar = home.resolve("libraries/net/neoforged/neoforge/21.1.268");
        Files.createDirectories(json);
        Files.createDirectories(jar);
        Files.writeString(json.resolve("neoforge-21.1.268.json"), "{\"libraries\":[]}");
        Files.writeString(jar.resolve("neoforge-21.1.268-client.jar"), "patched");
    }
}"#,
        )
        .unwrap();
        let run = |tool: &str, args: &[&str]| {
            let status = std::process::Command::new(jdk.join(tool))
                .args(args)
                .current_dir(build.path())
                .status()
                .unwrap();
            assert!(status.success(), "{tool}");
        };
        run("javac", &["Fake.java"]);
        run("jar", &["cfe", "installer.jar", "Fake", "Fake.class"]);
        let (base, files, hits) = serve();
        let meta = put(
            &files,
            &base,
            "/installer.jar",
            &fs::read(build.path().join("installer.jar")).unwrap(),
        );
        let url = meta["url"].as_str().unwrap();
        let sha1 = meta["sha1"].as_str().unwrap();
        let java = jdk.join(if cfg!(windows) { "java.exe" } else { "java" });
        let home = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let install = || neoforge(&java, home.path(), (url, sha1), None, &stop, &quiet);
        install().unwrap();
        let client = home
            .path()
            .join("libraries/net/neoforged/neoforge/21.1.268/neoforge-21.1.268-client.jar");
        assert_eq!(fs::read_to_string(&client).unwrap(), "patched");
        // Sudah terpasang: installer tidak dijalankan lagi.
        install().unwrap();
        assert_eq!(hits.lock().unwrap().len(), 1);
        // Hasil rusak diperbaiki.
        fs::write(&client, "rusak").unwrap();
        install().unwrap();
        assert_eq!(fs::read_to_string(&client).unwrap(), "patched");
    }
}
