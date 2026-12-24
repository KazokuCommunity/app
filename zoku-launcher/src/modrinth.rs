//! Akses baca ke API publik Modrinth: cari mod, pilih versi, unduh berkas.
use crate::setup;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha512};
use std::{
    collections::HashSet,
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Deserialize, Clone, Debug)]
pub struct Hit {
    pub project_id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    version_type: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    pub files: Vec<VersionFile>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VersionFile {
    pub filename: String,
    pub url: String,
    pub primary: bool,
    pub size: u64,
    pub hashes: Hashes,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Hashes {
    pub sha512: String,
}

/// Alamat API dan awalan berkas; diganti server tiruan saat diuji.
pub struct Api {
    pub base: String,
    pub files: String,
}

const MAX_FILE: u64 = 128 << 20;
const MAX_ICON: u64 = 2 << 20;
/// Modrinth menolak User-Agent bawaan pustaka.
const AGENT: &str = concat!("KazokuCommunity/ZokuLauncher/", env!("CARGO_PKG_VERSION"));

fn known_id(id: &str) -> Result<&str> {
    ensure!(
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()),
        "ID Modrinth tidak valid"
    );
    Ok(id)
}

fn compatible_with_game(version: &Version) -> bool {
    version.game_versions.iter().any(|v| v == setup::VERSION)
        && version.loaders.iter().any(|l| l == "neoforge")
}

fn failed(error: ureq::Error) -> anyhow::Error {
    match error {
        ureq::Error::Status(404, _) => anyhow::anyhow!("Tidak ditemukan di Modrinth"),
        ureq::Error::Status(429, _) => {
            anyhow::anyhow!("Modrinth sedang membatasi permintaan. Coba lagi sebentar.")
        }
        ureq::Error::Status(code, _) => anyhow::anyhow!("Modrinth menjawab HTTP {code}"),
        ureq::Error::Transport(_) => anyhow::anyhow!("Tidak bisa menghubungi Modrinth"),
    }
}

impl Api {
    pub fn official() -> Self {
        Self {
            base: "https://api.modrinth.com".into(),
            files: "https://cdn.modrinth.com/".into(),
        }
    }

    fn get(&self, url: &str) -> ureq::Request {
        crate::account::agent().get(url).set("User-Agent", AGENT)
    }

    fn json<T: serde::de::DeserializeOwned>(&self, request: ureq::Request) -> Result<T> {
        request
            .call()
            .map_err(failed)?
            .into_json()
            .context("Jawaban Modrinth tidak bisa dibaca")
    }

    /// Mod untuk versi game ini yang bisa berjalan di sisi pemain.
    pub fn search(&self, query: &str) -> Result<Vec<Hit>> {
        #[derive(Deserialize)]
        struct Found {
            hits: Vec<Hit>,
        }
        let facets = serde_json::json!([
            ["project_type:mod"],
            ["categories:neoforge"],
            [format!("versions:{}", setup::VERSION)],
            ["client_side:required", "client_side:optional"],
        ]);
        let request = self
            .get(&format!("{}/v2/search", self.base))
            .query("query", query.trim())
            .query("facets", &facets.to_string())
            .query("limit", "20");
        Ok(self.json::<Found>(request)?.hits)
    }

    /// Versi terbaik untuk NeoForge dan versi game ini: rilis dulu, lalu lainnya.
    pub fn compatible(&self, project: &str) -> Result<Version> {
        let request = self
            .get(&format!(
                "{}/v2/project/{}/version",
                self.base,
                known_id(project)?
            ))
            .query("loaders", r#"["neoforge"]"#)
            .query("game_versions", &format!(r#"["{}"]"#, setup::VERSION))
            .query("include_changelog", "false");
        // Modrinth mengurutkan dari yang terbaru.
        let mut versions: Vec<Version> = self.json(request)?;
        versions.retain(compatible_with_game);
        let release = versions.iter().position(|v| v.version_type == "release");
        ensure!(
            !versions.is_empty(),
            "Tidak ada versi untuk NeoForge {}",
            setup::VERSION
        );
        Ok(versions.swap_remove(release.unwrap_or(0)))
    }

    /// Versi tertentu; `None` bila tidak cocok dengan game ini.
    pub fn version(&self, id: &str) -> Result<Option<Version>> {
        let request = self.get(&format!("{}/v2/version/{}", self.base, known_id(id)?));
        let version: Version = self.json(request)?;
        Ok(Some(version).filter(compatible_with_game))
    }

    pub fn title(&self, project: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Project {
            title: String,
        }
        let request = self.get(&format!("{}/v2/project/{}", self.base, known_id(project)?));
        Ok(self.json::<Project>(request)?.title)
    }

    /// Proyek pemilik berkas-berkas dengan SHA-512 tersebut.
    pub fn projects_of(&self, sha512: &[String]) -> Result<HashSet<String>> {
        if sha512.is_empty() {
            return Ok(HashSet::new());
        }
        let found: std::collections::HashMap<String, Version> = crate::account::agent()
            .post(&format!("{}/v2/version_files", self.base))
            .set("User-Agent", AGENT)
            .send_json(serde_json::json!({"hashes": sha512, "algorithm": "sha512"}))
            .map_err(failed)?
            .into_json()
            .context("Jawaban Modrinth tidak bisa dibaca")?;
        Ok(found.into_values().map(|v| v.project_id).collect())
    }

    fn reader(&self, url: &str) -> Result<Box<dyn Read + Send + Sync + 'static>> {
        ensure!(url.starts_with(&self.files), "Alamat unduhan ditolak");
        Ok(self.get(url).call().map_err(failed)?.into_reader())
    }

    /// Mengunduh ke berkas sementara di `dir` dan memeriksa ukuran serta SHA-512.
    pub fn download(
        &self,
        file: &VersionFile,
        dir: &Path,
        stop: &AtomicBool,
    ) -> Result<tempfile::NamedTempFile> {
        ensure!(
            file.size > 0 && file.size <= MAX_FILE,
            "Ukuran berkas tidak wajar"
        );
        let mut body = self.reader(&file.url)?.take(file.size + 1);
        let mut out = tempfile::NamedTempFile::new_in(dir)?;
        let (mut hash, mut size, mut buf) = (Sha512::new(), 0, [0; 65536]);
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
        if size != file.size
            || !hex::encode(hash.finalize()).eq_ignore_ascii_case(&file.hashes.sha512)
        {
            bail!("{} tidak cocok dengan data Modrinth", file.filename);
        }
        out.as_file().sync_all()?;
        Ok(out)
    }

    pub fn icon(&self, url: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.reader(url)?
            .take(MAX_ICON + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX_ICON, "Ikon terlalu besar");
        Ok(bytes)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::setup::tests::{Files, serve};
    use serde_json::{Value, json};

    pub(crate) fn mock() -> (Api, Files, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let (base, files, hits) = serve();
        let api = Api {
            files: format!("{base}/cdn/"),
            base,
        };
        (api, files, hits)
    }

    pub(crate) fn put(files: &Files, path: &str, body: &[u8]) {
        files.lock().unwrap().insert(path.into(), body.to_vec());
    }

    /// Metadata versi beserta berkasnya di server tiruan.
    pub(crate) fn version(
        api: &Api,
        files: &Files,
        project: &str,
        kind: &str,
        dependencies: Value,
    ) -> Value {
        let body = format!("isi {project} {kind}");
        put(
            files,
            &format!("/cdn/{project}-{kind}.jar"),
            body.as_bytes(),
        );
        json!({
            "id": format!("v{project}{kind}"),
            "project_id": project,
            "version_type": kind,
            "game_versions": ["1.21.1"],
            "loaders": ["neoforge"],
            "dependencies": dependencies,
            "files": [{
                "filename": format!("{project}-{kind}.jar"),
                "url": format!("{}{project}-{kind}.jar", api.files),
                "primary": true,
                "size": body.len(),
                "hashes": {"sha512": hex::encode(Sha512::digest(body.as_bytes()))},
            }],
        })
    }

    #[test]
    fn cari_hanya_mod_yang_cocok_untuk_pemain() {
        let (api, files, hits) = mock();
        put(
            &files,
            "/v2/search",
            json!({"hits": [{"project_id": "AAA", "title": "Jade", "author": "snownee",
                "description": "Info blok", "downloads": 1200, "icon_url": null}]})
            .to_string()
            .as_bytes(),
        );
        let found = api.search("jade").unwrap();
        assert_eq!(
            (found[0].project_id.as_str(), found[0].downloads),
            ("AAA", 1200)
        );
        let asked = hits.lock().unwrap()[0].clone();
        for part in [
            "query=jade",
            "neoforge",
            "1.21.1",
            "project_type%3Amod",
            "client_side%3Arequired",
            "client_side%3Aoptional",
        ] {
            assert!(asked.contains(part), "{part} tidak ada di {asked}");
        }
    }

    #[test]
    fn versi_rilis_didahulukan_dari_beta() {
        let (api, files, _) = mock();
        let list = json!([
            version(&api, &files, "AAA", "beta", json!([])),
            version(&api, &files, "AAA", "release", json!([])),
        ]);
        put(
            &files,
            "/v2/project/AAA/version",
            list.to_string().as_bytes(),
        );
        assert_eq!(api.compatible("AAA").unwrap().id, "vAAArelease");

        put(&files, "/v2/project/BBB/version", b"[]");
        assert!(api.compatible("BBB").is_err());
        assert!(api.compatible("../etc").is_err());
    }

    #[test]
    fn berkas_ditolak_bila_hash_atau_alamat_salah() {
        let (api, files, _) = mock();
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let meta = version(&api, &files, "AAA", "release", json!([]));
        let good: Version = serde_json::from_value(meta).unwrap();
        let saved = api.download(&good.files[0], dir.path(), &stop).unwrap();
        assert_eq!(std::fs::read(saved.path()).unwrap(), b"isi AAA release");

        let mut changed = good.files[0].clone();
        changed.hashes.sha512 = "0".repeat(128);
        assert!(api.download(&changed, dir.path(), &stop).is_err());
        let mut elsewhere = good.files[0].clone();
        elsewhere.url = elsewhere.url.replace("/cdn/", "/lain/");
        assert!(api.download(&elsewhere, dir.path(), &stop).is_err());
    }
}
