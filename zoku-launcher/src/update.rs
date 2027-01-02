use crate::account::{agent, origin};
use crate::lang::{t, tr};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn managed_by_deb() -> bool {
    cfg!(target_os = "linux")
        && std::env::current_exe()
            .is_ok_and(|path| path == Path::new("/usr/lib/zoku-launcher/zoku-launcher"))
}

pub fn deb_update_hint() -> &'static str {
    t(
        "Install a newer .deb package with APT to update the launcher.",
        "Pasang paket .deb yang lebih baru lewat APT untuk memperbarui launcher.",
    )
}

#[derive(Deserialize)]
struct Installer {
    target: String,
    artifact_id: String,
    version: String,
    size_bytes: u64,
    sha256: String,
}

// Metadata dari server lewat HTTPS; unduhan dicocokkan dengan ukuran dan SHA-256-nya.
fn installer(
    v: &serde_json::Value,
    os: &str,
    current: &str,
) -> Result<(Installer, semver::Version, uuid::Uuid)> {
    let item = Installer::deserialize(&v["data"])?;
    let version = semver::Version::parse(&item.version)?;
    let id = uuid::Uuid::parse_str(&item.artifact_id)?;
    ensure!(
        item.target == format!("{os}-x86_64")
            && version > semver::Version::parse(current)?
            && (1..=128 << 20).contains(&item.size_bytes),
        t(
            "The version or target doesn't match",
            "Versi atau target tidak sesuai"
        )
    );
    Ok((item, version, id))
}

/// Installer yang lebih baru untuk komputer ini, bila ada.
fn latest() -> Result<Option<(Installer, semver::Version, uuid::Uuid)>> {
    let os = if managed_by_deb() {
        "linux-deb"
    } else {
        std::env::consts::OS
    };
    ensure!(
        cfg!(target_arch = "x86_64") && matches!(os, "linux" | "windows" | "linux-deb"),
        t("This platform isn't supported", "Platform tidak didukung")
    );
    let current = env!("CARGO_PKG_VERSION");
    let api = origin()?;
    let res = match agent()
        .get(&format!("{api}/updates/{os}/x86_64/{current}"))
        .call()
    {
        // Server menjawab 404 selama belum ada rilis launcher sama sekali.
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        other => other.context(t(
            "The update feed isn't available",
            "Feed pembaruan belum tersedia",
        ))?,
    };
    if res.status() == 204 {
        return Ok(None);
    }
    let v: serde_json::Value = serde_json::from_reader(res.into_reader().take(16384))?;
    installer(&v, os, current).map(Some)
}

pub fn check() -> Result<Option<String>> {
    Ok(latest()?.map(|(_, version, _)| version.to_string()))
}

/// Mengunduh installer terbaru ke `folder` dan memeriksanya; `None` bila sudah terbaru.
pub fn download(
    folder: &Path,
    stop: &AtomicBool,
    progress: impl Fn(String),
) -> Result<Option<PathBuf>> {
    let Some((item, version, id)) = latest()? else {
        return Ok(None);
    };
    crate::pack::directory(folder)?;
    let ext = if managed_by_deb() {
        "deb"
    } else if cfg!(windows) {
        "exe"
    } else {
        "tar.gz"
    };
    let path = folder.join(format!("ZokuLauncher-{version}.{ext}"));
    // Sisa pembaruan sebelumnya tidak diperlukan lagi.
    for old in std::fs::read_dir(folder)?.flatten() {
        if old.path() != path && old.file_type().is_ok_and(|kind| kind.is_file()) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let api = origin()?;
    let download = agent()
        .get(&format!("{api}/api/v1/public/downloads/{id}"))
        .timeout(std::time::Duration::from_secs(1800))
        .set("Accept-Encoding", "identity")
        .call()
        .context(t(
            "The installer couldn't be downloaded. Check your internet connection, then try again.",
            "Installer tidak bisa diunduh. Periksa internet lalu coba lagi.",
        ))?;
    ensure!(
        download.status() == 200,
        t("The release isn't active", "Rilis tidak aktif")
    );
    let mut body = download.into_reader().take(item.size_bytes + 1);
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    let mut buf = [0; 65536];
    let mut hash = Sha256::new();
    let (mut size, mut shown) = (0, u64::MAX);
    loop {
        ensure!(
            !stop.load(Ordering::Relaxed),
            t("Download cancelled", "Unduhan dibatalkan")
        );
        let n = body
            .read(&mut buf)
            .context(t("The download was interrupted", "Unduhan terputus"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        tmp.write_all(&buf[..n]).context(t(
            "Couldn't write to disk. Check your free space.",
            "Gagal menulis. Periksa ruang disk.",
        ))?;
        size += n as u64;
        if size / 100_000 != shown {
            shown = size / 100_000;
            progress(tr!(
                "Downloading ZokuLauncher {version} · {}/{} KB",
                "Mengunduh ZokuLauncher {version} · {}/{} KB",
                size / 1000,
                item.size_bytes / 1000
            ));
        }
    }
    ensure!(
        size == item.size_bytes && hex::encode(hash.finalize()) == item.sha256,
        t(
            "The installer doesn't match the server's data. Try again.",
            "Installer tidak cocok dengan data server. Coba lagi."
        )
    );
    tmp.as_file().sync_all()?;
    tmp.persist(&path)?;
    Ok(Some(path))
}

/// Menjalankan installer yang sudah diperiksa. Launcher harus segera ditutup setelah ini;
/// installer membukanya lagi bila selesai.
pub fn install(path: &Path) -> Result<()> {
    ensure!(!managed_by_deb(), deb_update_hint());
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new(path);
        command.args([
            "/SILENT",
            "/SP-",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            // Tanpa ini installer menyerah bila launcher belum sempat tertutup.
            "/FORCECLOSEAPPLICATIONS",
            "/BUKALAGI=1",
        ]);
        command
    };
    #[cfg(not(windows))]
    let mut command = {
        let folder = path.with_extension("").with_extension("");
        crate::pack::directory(&folder)?;
        let status = std::process::Command::new("tar")
            .arg("xzf")
            .arg(path)
            .arg("-C")
            .arg(&folder)
            .status()
            .context(t(
                "The tar command isn't available",
                "Perintah tar tidak tersedia",
            ))?;
        ensure!(
            status.success(),
            t(
                "The installer couldn't be opened",
                "Installer tidak bisa dibuka"
            )
        );
        let mut command = std::process::Command::new("sh");
        command.arg(folder.join("install.sh")).arg("--open");
        command
    };
    command
        .stdin(std::process::Stdio::null())
        .spawn()
        .context(t(
            "The installer couldn't be started",
            "Installer tidak bisa dijalankan",
        ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn feed_updater_tanpa_tanda_tangan() {
        let feed = json!({"data": {"target": "windows-x86_64",
            "artifact_id": "11111111-1111-1111-1111-111111111111",
            "version": "9.0.0", "size_bytes": 9, "sha256": "a".repeat(64)}});
        let (item, version, _) = installer(&feed, "windows", "0.0.3").unwrap();
        assert_eq!((item.size_bytes, version.major), (9, 9));
        assert!(installer(&feed, "linux", "0.0.3").is_err());
        assert!(installer(&feed, "windows", "9.0.0").is_err());
    }
}
