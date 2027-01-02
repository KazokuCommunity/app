//! Permintaan ke situs mod: galat yang jelas, unduhan yang diperiksa, dan gambar kecil.
use crate::lang::{t, tr};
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
        ureq::Error::Status(404, _) => anyhow::anyhow!(
            "{}",
            tr!("Not found on {site}", "Tidak ditemukan di {site}")
        ),
        ureq::Error::Status(429, _) => {
            anyhow::anyhow!(
                "{}",
                tr!(
                    "{site} is limiting requests. Try again shortly.",
                    "{site} sedang membatasi permintaan. Coba lagi sebentar."
                )
            )
        }
        ureq::Error::Status(code, _) => anyhow::anyhow!(
            "{}",
            tr!(
                "{site} replied with HTTP {code}",
                "{site} menjawab HTTP {code}"
            )
        ),
        ureq::Error::Transport(_) => {
            anyhow::anyhow!(
                "{}",
                tr!(
                    "Can't reach {site}. Check your internet connection.",
                    "Tidak bisa menghubungi {site}. Periksa internet."
                )
            )
        }
    })
}

pub fn json<T: serde::de::DeserializeOwned>(request: ureq::Request, site: &str) -> Result<T> {
    reply(request.call(), site)?.into_json().with_context(|| {
        tr!(
            "The reply from {site} couldn't be read",
            "Jawaban {site} tidak bisa dibaca"
        )
    })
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
        t("The file size looks wrong", "Ukuran berkas tidak wajar")
    );
    // Berkas besar boleh lama, asalkan datanya terus mengalir.
    let request = request.timeout(std::time::Duration::from_secs(1800));
    let mut body = reply(request.call(), site)?
        .into_reader()
        .take(file.size + 1);
    let (kind, wanted) = digest_spec(&file.hash);
    let mut hash = digest::Context::new(kind);
    let mut out = tempfile::NamedTempFile::new_in(dir)?;
    let (mut size, mut buf) = (0, [0; 65536]);
    loop {
        ensure!(!stop.load(Ordering::Relaxed), t("Cancelled", "Dibatalkan"));
        let n = body
            .read(&mut buf)
            .context(t("The download was interrupted", "Unduhan terputus"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).context(t(
            "Couldn't write to disk. Check your free space.",
            "Gagal menulis. Periksa ruang disk.",
        ))?;
        size += n as u64;
    }
    if size != file.size || !hex::encode(hash.finish()).eq_ignore_ascii_case(wanted) {
        bail!(
            "{}",
            tr!(
                "{} doesn't match the data from {site}",
                "{} tidak cocok dengan data {site}",
                file.name
            )
        );
    }
    out.as_file().sync_all()?;
    Ok(out)
}

fn digest_spec(hash: &Hash) -> (&'static digest::Algorithm, &str) {
    match hash {
        Hash::Sha512(value) => (&digest::SHA512, value),
        Hash::Sha1(value) => (&digest::SHA1_FOR_LEGACY_USE_ONLY, value),
    }
}

pub fn matches(path: &Path, file: &Download) -> Result<bool> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() != file.size {
        return Ok(false);
    }
    let (kind, expected) = digest_spec(&file.hash);
    let mut hash = digest::Context::new(kind);
    let mut stream = std::fs::File::open(path)?.take(file.size + 1);
    let mut buffer = [0; 65536];
    let mut size = 0u64;
    loop {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        size += count as u64;
    }
    Ok(size == file.size && hex::encode(hash.finish()).eq_ignore_ascii_case(expected))
}

pub fn picture(url: &str) -> Result<Vec<u8>> {
    ensure!(
        picture_allowed(url),
        t("The image address was rejected", "Alamat gambar ditolak")
    );
    let mut bytes = Vec::new();
    reply(get(url).call(), t("the image site", "situs gambar"))?
        .into_reader()
        .take(MAX_PICTURE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_PICTURE,
        t("The image is too large", "Gambar terlalu besar")
    );
    Ok(bytes)
}
