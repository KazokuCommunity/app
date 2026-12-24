use crate::account::{agent, origin};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};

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
        "Versi atau target tidak sesuai"
    );
    Ok((item, version, id))
}

/// Installer yang lebih baru untuk komputer ini, bila ada.
fn latest() -> Result<Option<(Installer, semver::Version, uuid::Uuid)>> {
    let os = std::env::consts::OS;
    ensure!(
        cfg!(target_arch = "x86_64") && matches!(os, "linux" | "windows"),
        "Platform tidak didukung"
    );
    let current = env!("CARGO_PKG_VERSION");
    let api = origin()?;
    let res = match agent()
        .get(&format!("{api}/updates/{os}/x86_64/{current}"))
        .call()
    {
        // Server menjawab 404 selama belum ada rilis launcher sama sekali.
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        other => other.context("Feed pembaruan belum tersedia")?,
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

pub fn download(stop: &AtomicBool) -> Result<String> {
    let Some((item, version, id)) = latest()? else {
        return Ok("Versi launcher sudah sesuai.".into());
    };
    let os = std::env::consts::OS;
    let api = origin()?;
    let http = agent();
    let download = http
        .get(&format!("{api}/api/v1/public/downloads/{id}"))
        .set("Accept-Encoding", "identity")
        .call()?;
    ensure!(download.status() == 200, "Rilis tidak aktif");
    let mut body = download.into_reader().take(item.size_bytes + 1);
    let dir = dirs::download_dir().context("Folder unduhan tidak ditemukan")?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    let mut buf = [0; 65536];
    let mut hash = Sha256::new();
    let mut size = 0;
    loop {
        ensure!(!stop.load(Ordering::Relaxed), "Unduhan dibatalkan");
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        tmp.write_all(&buf[..n])?;
        size += n as u64;
    }
    ensure!(
        size == item.size_bytes && hex::encode(hash.finalize()) == item.sha256,
        "Installer tidak cocok"
    );
    let ext = if os == "windows" { "exe" } else { "tar.gz" };
    let path = dir.join(format!("ZokuLauncher-{version}-{id}.{ext}"));
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(&path)
        .context("Periksa file yang sudah ada di Unduhan")?;
    Ok(format!(
        "Installer terverifikasi. Tutup launcher lalu pasang dari {}",
        path.display()
    ))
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
