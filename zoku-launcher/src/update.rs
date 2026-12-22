use crate::account::{agent, origin};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature;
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

pub fn download(stop: &AtomicBool) -> Result<String> {
    let os = std::env::consts::OS;
    ensure!(
        cfg!(target_arch = "x86_64") && matches!(os, "linux" | "windows"),
        "Platform tidak didukung"
    );
    let current = env!("CARGO_PKG_VERSION");
    let api = origin()?;
    let http = agent();
    let res = http
        .get(&format!("{api}/updates/{os}/x86_64/{current}"))
        .call()
        .context("Feed pembaruan belum tersedia")?;
    if res.status() == 204 {
        return Ok("Versi launcher sudah sesuai.".into());
    }
    let key = STANDARD
        .decode(option_env!("UPDATE_PUBLIC_KEY").context("Kunci updater belum dikemas")?)?;
    let v: serde_json::Value = serde_json::from_reader(res.into_reader().take(16384))?;
    ensure!(v["key_id"] == "updater-v1", "Kunci updater tidak dikenal");
    let data = STANDARD.decode(v["payload_base64"].as_str().unwrap_or(""))?;
    let sig = STANDARD.decode(v["signature_base64"].as_str().unwrap_or(""))?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(&data, &sig)
        .map_err(|_| anyhow::anyhow!("Tanda tangan installer salah"))?;
    let item: Installer = serde_json::from_slice(&data)?;
    let version = semver::Version::parse(&item.version)?;
    let id = uuid::Uuid::parse_str(&item.artifact_id)?;
    ensure!(
        item.target == format!("{os}-x86_64")
            && version > semver::Version::parse(current)?
            && (1..=128 << 20).contains(&item.size_bytes),
        "Versi atau target tidak sesuai"
    );
    let download = http
        .get(&format!("{api}/api/v1/public/downloads/{id}"))
        .set("Accept-Encoding", "identity")
        .call()?;
    let download = match download.status() {
        200 => download,
        302 => {
            let link = url::Url::parse(download.header("Location").context("Tautan hilang")?)?;
            crate::pack::check_link(&link, &id.to_string())?;
            http.get(link.as_str())
                .set("Accept-Encoding", "identity")
                .call()
                .map_err(|_| anyhow::anyhow!("Unduh ulang installer"))?
        }
        _ => anyhow::bail!("Rilis tidak aktif"),
    };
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
