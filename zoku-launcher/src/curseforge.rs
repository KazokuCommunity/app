//! CurseForge lewat server Kazoku, karena kunci API-nya tidak boleh ada di launcher.
//! Berkasnya sendiri diunduh langsung dari CurseForge.
use crate::lang::t;
use crate::{
    account::origin,
    catalog::{Card, Detail, Download, Hash, Kind, Need, Picture, Release, Sort, Source, Store},
    fetch,
    problem::Problem,
    setup,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{path::Path, sync::atomic::AtomicBool};

const SITE: &str = "CurseForge";

pub struct Api {
    base: Result<String, String>,
    files: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    id: u64,
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    date_modified: String,
    logo: Option<Logo>,
    #[serde(default)]
    authors: Vec<Named>,
    #[serde(default)]
    categories: Vec<Named>,
    #[serde(default)]
    screenshots: Vec<Shot>,
    links: Option<Links>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Logo {
    thumbnail_url: Option<String>,
}
#[derive(Deserialize)]
struct Named {
    name: String,
}
#[derive(Deserialize)]
struct Shot {
    url: String,
    #[serde(default)]
    title: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Links {
    website_url: Option<String>,
    wiki_url: Option<String>,
    issues_url: Option<String>,
    source_url: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    id: u64,
    mod_id: u64,
    display_name: String,
    file_name: String,
    /// 1 rilis, 2 beta, 3 alpha.
    release_type: u8,
    #[serde(default)]
    file_date: String,
    file_length: u64,
    download_url: Option<String>,
    #[serde(default = "yes")]
    is_available: bool,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    hashes: Vec<FileHash>,
    #[serde(default)]
    dependencies: Vec<Relation>,
}
fn yes() -> bool {
    true
}
#[derive(Deserialize)]
struct FileHash {
    value: String,
    /// 1 SHA-1, 2 MD5.
    algo: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Relation {
    mod_id: u64,
    /// 3 wajib, 5 tidak cocok.
    relation_type: u8,
}
#[derive(Deserialize)]
struct Reply<T> {
    data: T,
    pagination: Option<Page>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    total_count: u32,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Mod => "mod",
        Kind::Shader => "shader",
        Kind::Resource => "resourcepack",
    }
}
fn known_id(id: &str) -> Result<&str> {
    ensure!(
        id.parse::<u32>().is_ok(),
        t(
            "The CurseForge ID is not valid",
            "ID CurseForge tidak valid"
        )
    );
    Ok(id)
}
fn day(date: &str) -> String {
    date.chars().take(10).collect()
}

fn card(project: &Project, kind: Kind) -> Card {
    Card {
        source: Source::CurseForge,
        kind,
        id: project.id.to_string(),
        slug: project.slug.clone(),
        title: project.name.clone(),
        author: project
            .authors
            .first()
            .map(|a| a.name.clone())
            .unwrap_or_default(),
        summary: project.summary.clone(),
        downloads: project.download_count.max(0.) as u64,
        icon: project.logo.as_ref().and_then(|l| l.thumbnail_url.clone()),
        updated: day(&project.date_modified),
        categories: project.categories.iter().map(|c| c.name.clone()).collect(),
    }
}

fn release(file: File, kind: Kind) -> Option<Release> {
    let has = |name: &str| file.game_versions.iter().any(|v| v == name);
    if !file.is_available || !has(setup::VERSION) || kind == Kind::Mod && !has("NeoForge") {
        return None;
    }
    let sha1 = file.hashes.iter().find(|h| h.algo == 1)?.value.clone();
    let related = |wanted: u8| {
        file.dependencies
            .iter()
            .filter(move |d| d.relation_type == wanted)
            .map(|d| d.mod_id.to_string())
    };
    Some(Release {
        requires: related(3)
            .map(|project| Need {
                project: Some(project),
                version: None,
            })
            .collect(),
        clashes: related(5).collect(),
        id: file.id.to_string(),
        project: file.mod_id.to_string(),
        name: file.display_name,
        stable: file.release_type == 1,
        date: day(&file.file_date),
        file: Download {
            name: file.file_name,
            url: file.download_url,
            size: file.file_length,
            hash: Hash::Sha1(sha1),
        },
    })
}

impl Api {
    pub fn official() -> Self {
        Self {
            base: origin()
                .map(|api| format!("{api}/api/v1/public/curseforge"))
                .map_err(|e| e.to_string()),
            files: vec![
                "https://edge.forgecdn.net/files/".into(),
                "https://mediafilez.forgecdn.net/files/".into(),
            ],
        }
    }
    fn ask<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Reply<T>> {
        let base = self.base.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut request = fetch::get(&format!("{base}/{path}"));
        for (key, value) in query {
            request = request.query(key, value);
        }
        match request.call() {
            Err(ureq::Error::Status(503, _)) => Err(Problem::new(
                t("CurseForge isn't turned on yet", "CurseForge belum dinyalakan"),
                t("Kazoku's admins haven't added a CurseForge key to the server. Use Modrinth for now.", "Admin Kazoku belum memasang kunci CurseForge di server. Pakai Modrinth dulu."),
            )
            .into()),
            // Server Kazoku yang belum diperbarui tidak mengenal alamat ini.
            Err(ureq::Error::Status(404, reply)) if !reply.content_type().contains("problem") => {
                Err(Problem::new(
                    t("CurseForge isn't available yet", "CurseForge belum tersedia"),
                    t("Kazoku's server needs an update first. Use Modrinth for now.", "Server Kazoku perlu diperbarui lebih dulu. Pakai Modrinth dulu."),
                )
                .into())
            }
            other => fetch::reply(other, SITE)?
                .into_json()
                .context(t("CurseForge's reply couldn't be read", "Jawaban CurseForge tidak bisa dibaca")),
        }
    }
}

impl Store for Api {
    fn source(&self) -> Source {
        Source::CurseForge
    }

    fn search(&self, kind: Kind, query: &str, sort: Sort, offset: u32) -> Result<(Vec<Card>, u32)> {
        let found: Reply<Vec<Project>> = self.ask(
            "search",
            &[
                ("kind", kind_name(kind)),
                ("q", query.trim()),
                ("sort", sort.key()),
                ("index", &offset.to_string()),
            ],
        )?;
        let total = found.pagination.map_or(0, |page| page.total_count);
        Ok((
            found
                .data
                .iter()
                .map(|project| card(project, kind))
                .collect(),
            total,
        ))
    }

    fn detail(&self, id: &str, kind: Kind) -> Result<Detail> {
        let id = known_id(id)?;
        let project: Project = self.ask(&format!("mods/{id}"), &[])?.data;
        let body: String = self
            .ask(&format!("mods/{id}/description"), &[])
            .map(|reply| reply.data)
            .unwrap_or_default();
        let links = project.links.as_ref();
        let pick = |name: &str, url: Option<&Option<String>>| {
            let url = url?.as_ref()?;
            url.starts_with("https://")
                .then(|| (name.to_owned(), url.clone()))
        };
        Ok(Detail {
            card: card(&project, kind),
            body,
            page: links
                .and_then(|l| l.website_url.clone())
                .filter(|url| url.starts_with("https://www.curseforge.com/"))
                .unwrap_or_else(|| format!("https://www.curseforge.com/projects/{id}")),
            links: [
                pick(
                    t("Source code", "Kode sumber"),
                    links.map(|l| &l.source_url),
                ),
                pick(
                    t("Report an issue", "Laporkan masalah"),
                    links.map(|l| &l.issues_url),
                ),
                pick("Wiki", links.map(|l| &l.wiki_url)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            gallery: project
                .screenshots
                .into_iter()
                .map(|shot| Picture {
                    url: shot.url,
                    title: shot.title,
                })
                .collect(),
            license: String::new(),
        })
    }

    fn releases(&self, id: &str, kind: Kind) -> Result<Vec<Release>> {
        let found: Reply<Vec<File>> = self.ask(
            &format!("mods/{}/files", known_id(id)?),
            &[("kind", kind_name(kind))],
        )?;
        let mut list: Vec<Release> = found
            .data
            .into_iter()
            .filter_map(|file| release(file, kind))
            .collect();
        list.sort_by(|a, b| b.date.cmp(&a.date));
        Ok(list)
    }

    fn release(&self, project: Option<&str>, id: &str) -> Result<Option<Release>> {
        let project = project.context(t(
            "A CurseForge version without a project",
            "Versi CurseForge tanpa proyek",
        ))?;
        Ok(self
            .releases(project, Kind::Mod)?
            .into_iter()
            .find(|release| release.id == id))
    }

    fn download(
        &self,
        file: &Download,
        dir: &Path,
        stop: &AtomicBool,
    ) -> Result<tempfile::NamedTempFile> {
        let Some(url) = &file.url else {
            return Err(Problem::new(
                t("The author doesn't allow launcher downloads", "Pembuatnya melarang unduhan lewat launcher"),
                t("This file can only be downloaded from the CurseForge site. Pick another mod, or look for the same one on Modrinth.", "Berkas ini hanya boleh diunduh di situs CurseForge. Pilih mod lain, atau cari mod yang sama di Modrinth."),
            )
            .into());
        };
        ensure!(
            self.files.iter().any(|prefix| url.starts_with(prefix)),
            t(
                "The download address was rejected",
                "Alamat unduhan ditolak"
            )
        );
        // Nama berkas CurseForge boleh berisi spasi dan tanda lain.
        let url = url::Url::parse(url)?;
        fetch::verified(
            redirected(url.as_str(), &self.files)?,
            file,
            dir,
            stop,
            SITE,
        )
    }
}

/// edge.forgecdn.net mengalihkan ke mediafilez.forgecdn.net; tujuan lain ditolak.
fn redirected(url: &str, allowed: &[String]) -> Result<ureq::Request> {
    let reply = fetch::reply(fetch::agent_head(url).call(), SITE)?;
    if !(300..400).contains(&reply.status()) {
        return Ok(fetch::get(url));
    }
    let next = reply.header("Location").context(t(
        "A redirect without a destination",
        "Pengalihan tanpa tujuan",
    ))?;
    ensure!(
        allowed.iter().any(|prefix| next.starts_with(prefix)),
        t(
            "The download address was rejected",
            "Alamat unduhan ditolak"
        )
    );
    Ok(fetch::get(next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        modrinth::tests::put,
        setup::tests::{Files, serve},
    };
    use serde_json::json;
    use sha2::Digest;

    fn mock() -> (Api, Files) {
        let (base, files, _) = serve();
        let api = Api {
            files: vec![format!("{base}/files/")],
            base: Ok(base),
        };
        (api, files)
    }

    #[test]
    fn hasil_curseforge_dibaca() {
        let (api, files) = mock();
        put(
            &files,
            "/search",
            json!({"data": [{"id": 324717, "name": "Jade", "slug": "jade", "summary": "Info",
                "downloadCount": 1.5e8, "dateModified": "2026-12-01T00:00:00Z",
                "logo": {"thumbnailUrl": "https://media.forgecdn.net/a.png"},
                "authors": [{"name": "Snownee"}], "categories": [{"name": "Utility"}], "links": null}],
                "pagination": {"totalCount": 77}})
            .to_string()
            .as_bytes(),
        );
        let (found, total) = api.search(Kind::Mod, "jade", Sort::Relevance, 0).unwrap();
        assert_eq!(total, 77);
        assert_eq!(
            (
                found[0].id.as_str(),
                found[0].downloads,
                found[0].author.as_str()
            ),
            ("324717", 150_000_000, "Snownee")
        );
        assert!(api.releases("bukan-angka", Kind::Mod).is_err());
    }

    #[test]
    fn hanya_berkas_neoforge_yang_bisa_dipasang() {
        let (api, files) = mock();
        let body = b"isi jar";
        let base = api.base.clone().unwrap();
        let file = |id: u64, versions: serde_json::Value, url: Option<String>| {
            json!({"id": id, "modId": 1, "displayName": format!("v{id}"), "fileName": "a.jar",
                "releaseType": 1, "fileDate": format!("2026-12-0{id}T00:00:00Z"), "fileLength": body.len(),
                "downloadUrl": url, "gameVersions": versions,
                "hashes": [{"value": hex::encode(ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, body)), "algo": 1}],
                "dependencies": [{"modId": 9, "relationType": 3}, {"modId": 8, "relationType": 5}, {"modId": 7, "relationType": 2}]})
        };
        put(&files, "/files/1/a.jar", body);
        put(
            &files,
            "/mods/1/files",
            json!({"data": [
                file(1, json!(["1.21.1", "NeoForge"]), Some(format!("{base}/files/1/a.jar"))),
                file(2, json!(["1.21.1", "Fabric"]), None),
                file(3, json!(["1.20.1", "NeoForge"]), None),
                file(4, json!(["NeoForge", "1.21.1", "Client"]), None),
            ]})
            .to_string()
            .as_bytes(),
        );
        let list = api.releases("1", Kind::Mod).unwrap();
        assert_eq!(
            list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["4", "1"]
        );
        assert_eq!(list[1].requires[0].project.as_deref(), Some("9"));
        assert_eq!(list[1].clashes, ["8"]);
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let saved = api.download(&list[1].file, dir.path(), &stop).unwrap();
        assert_eq!(
            sha2::Sha256::digest(std::fs::read(saved.path()).unwrap()),
            sha2::Sha256::digest(body)
        );
        // Pembuat mod ini tidak mengizinkan unduhan dari luar situsnya.
        let refused = api.download(&list[0].file, dir.path(), &stop).unwrap_err();
        assert!(refused.downcast_ref::<Problem>().is_some());
    }
}
