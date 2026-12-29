//! Permintaan ke situs mod: galat yang jelas, unduhan yang diperiksa, dan gambar kecil.
use crate::{
    account::agent,
    catalog::{Download, Hash, picture_allowed},
};
use anyhow::{Context, Result, bail, ensure};
use ring::digest;
use std::{
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/// Modrinth menolak User-Agent bawaan pustaka.
const AGENT: &str = concat!("KazokuCommunity/ZokuLauncher/", env!("CARGO_PKG_VERSION"));
const MAX_FILE: u64 = 1 << 30;
const MAX_PICTURE: u64 = 8 << 20;

pub fn get(url: &str) -> ureq::Request {
    agent().get(url).set("User-Agent", AGENT)
}
pub fn agent_head(url: &str) -> ureq::Request {
    agent().head(url).set("User-Agent", AGENT)
}
pub fn post(url: &str) -> ureq::Request {
    agent().post(url).set("User-Agent", AGENT)
}

pub fn reply(result: Result<ureq::Response, ureq::Error>, site: &str) -> Result<ureq::Response> {
    result.map_err(|error| match error {
        ureq::Error::Status(404, _) => anyhow::anyhow!("Tidak ditemukan di {site}"),
        ureq::Error::Status(429, _) => {
            anyhow::anyhow!("{site} sedang membatasi permintaan. Coba lagi sebentar.")
        }
        ureq::Error::Status(code, _) => anyhow::anyhow!("{site} menjawab HTTP {code}"),
        ureq::Error::Transport(_) => {
            anyhow::anyhow!("Tidak bisa menghubungi {site}. Periksa internet.")
        }
    })
}

pub fn json<T: serde::de::DeserializeOwned>(request: ureq::Request, site: &str) -> Result<T> {
    reply(request.call(), site)?
        .into_json()
        .with_context(|| format!("Jawaban {site} tidak bisa dibaca"))
}

/// Mengunduh ke berkas sementara di `dir` lalu memeriksa ukuran dan hash-nya.
pub fn verified(
    request: ureq::Request,
    file: &Download,
    dir: &Path,
    stop: &AtomicBool,
    site: &str,
) -> Result<tempfile::NamedTempFile> {
    ensure!(
        file.size > 0 && file.size <= MAX_FILE,
        "Ukuran berkas tidak wajar"
    );
    // Berkas besar boleh lama, asalkan datanya terus mengalir.
    let request = request.timeout(std::time::Duration::from_secs(1800));
    let mut body = reply(request.call(), site)?
        .into_reader()
        .take(file.size + 1);
    let (kind, wanted) = match &file.hash {
        Hash::Sha512(hash) => (&digest::SHA512, hash),
        Hash::Sha1(hash) => (&digest::SHA1_FOR_LEGACY_USE_ONLY, hash),
    };
    let mut hash = digest::Context::new(kind);
    let mut out = tempfile::NamedTempFile::new_in(dir)?;
    let (mut size, mut buf) = (0, [0; 65536]);
    loop {
        ensure!(!stop.load(Ordering::Relaxed), "Dibatalkan");
        let n = body.read(&mut buf).context("Unduhan terputus")?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n])
            .context("Gagal menulis. Periksa ruang disk.")?;
        size += n as u64;
    }
    if size != file.size || !hex::encode(hash.finish()).eq_ignore_ascii_case(wanted) {
        bail!("{} tidak cocok dengan data {site}", file.name);
    }
    out.as_file().sync_all()?;
    Ok(out)
}

pub fn picture(url: &str) -> Result<Vec<u8>> {
    ensure!(picture_allowed(url), "Alamat gambar ditolak");
    let mut bytes = Vec::new();
    reply(get(url).call(), "situs gambar")?
        .into_reader()
        .take(MAX_PICTURE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_PICTURE, "Gambar terlalu besar");
    Ok(bytes)
}
