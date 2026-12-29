//! Akses baca ke API publik Modrinth.
use crate::lang::t;
use crate::{
    catalog::{
        Card, Detail, Download, Hash, Kind, Need, PER_PAGE, Picture, Release, Sort, Source, Store,
    },
    fetch, setup,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{collections::HashSet, path::Path, sync::atomic::AtomicBool};

#[derive(Deserialize)]
struct Hit {
    project_id: String,
    #[serde(default)]
    slug: String,
    title: String,
    author: String,
    description: String,
    downloads: u64,
    icon_url: Option<String>,
    #[serde(default)]
    date_modified: String,
    #[serde(default)]
    display_categories: Vec<String>,
}

#[derive(Deserialize)]
struct Project {
    id: String,
    slug: String,
    title: String,
    description: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    downloads: u64,
    icon_url: Option<String>,
    #[serde(default)]
    updated: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    gallery: Vec<Shot>,
    license: Option<License>,
    source_url: Option<String>,
    issues_url: Option<String>,
    wiki_url: Option<String>,
    discord_url: Option<String>,
}
#[derive(Deserialize)]
struct Shot {
    url: String,
    title: Option<String>,
}
#[derive(Deserialize)]
struct License {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Version {
    id: String,
    project_id: String,
    #[serde(default)]
    version_number: String,
    version_type: String,
    #[serde(default)]
    date_published: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
    files: Vec<VersionFile>,
}
#[derive(Deserialize)]
struct Dependency {
    version_id: Option<String>,
    project_id: Option<String>,
    dependency_type: String,
}
#[derive(Deserialize)]
struct VersionFile {
    filename: String,
    url: String,
    primary: bool,
    size: u64,
    hashes: Hashes,
}
#[derive(Deserialize)]
struct Hashes {
    sha512: String,
}

/// Alamat API dan awalan berkas; diganti server tiruan saat diuji.
pub struct Api {
    pub base: String,
    pub files: String,
}

fn known_id(id: &str) -> Result<&str> {
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        t("The Modrinth ID is not valid", "ID Modrinth tidak valid")
    );
    Ok(id)
}

fn loaders(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Mod => &["neoforge"],
        Kind::Shader => &["iris", "optifine"],
        Kind::Resource => &["minecraft"],
    }
}

fn compatible(version: &Version) -> bool {
    let known = Kind::ALL.into_iter().flat_map(loaders);
    version.game_versions.iter().any(|v| v == setup::VERSION)
        && known
            .into_iter()
            .any(|name| version.loaders.iter().any(|l| l == name))
}

fn day(date: &str) -> String {
    date.chars().take(10).collect()
}

fn release(version: Version) -> Option<Release> {
    let at = version.files.iter().position(|f| f.primary).unwrap_or(0);
    let file = version.files.into_iter().nth(at)?;
    let (mut requires, mut clashes) = (Vec::new(), Vec::new());
    for need in version.dependencies {
        match need.dependency_type.as_str() {
            "required" if need.project_id.is_some() || need.version_id.is_some() => {
                requires.push(Need {
                    project: need.project_id,
                    version: need.version_id,
                });
            }
            "incompatible" => clashes.extend(need.project_id),
            _ => {}
        }
    }
    Some(Release {
        id: version.id,
        project: version.project_id,
        name: version.version_number,
        stable: version.version_type == "release",
        date: day(&version.date_published),
        requires,
        clashes,
        file: Download {
            name: file.filename,
            url: Some(file.url),
            size: file.size,
            hash: Hash::Sha512(file.hashes.sha512),
        },
    })
}

impl Api {
    pub fn official() -> Self {
        Self {
            base: "https://api.modrinth.com".into(),
            files: "https://cdn.modrinth.com/".into(),
        }
    }

    fn json<T: serde::de::DeserializeOwned>(&self, request: ureq::Request) -> Result<T> {
        fetch::json(request, "Modrinth")
    }
    fn get(&self, path: &str) -> ureq::Request {
        fetch::get(&format!("{}{path}", self.base))
    }
}

impl Store for Api {
    fn source(&self) -> Source {
        Source::Modrinth
    }

    fn search(&self, kind: Kind, query: &str, sort: Sort, offset: u32) -> Result<(Vec<Card>, u32)> {
        #[derive(Deserialize)]
        struct Found {
            hits: Vec<Hit>,
            #[serde(default)]
            total_hits: u32,
        }
        let project = match kind {
            Kind::Mod => "mod",
            Kind::Shader => "shader",
            Kind::Resource => "resourcepack",
        };
        let mut facets = vec![
            vec![format!("project_type:{project}")],
            vec![format!("versions:{}", setup::VERSION)],
        ];
        if kind == Kind::Mod {
            facets.push(vec!["categories:neoforge".into()]);
            facets.push(vec![
                "client_side:required".into(),
                "client_side:optional".into(),
            ]);
        }
        let request = self
            .get("/v2/search")
            .query("query", query.trim())
            .query("facets", &serde_json::to_string(&facets)?)
            .query("index", sort.key())
            .query("offset", &offset.to_string())
            .query("limit", &PER_PAGE.to_string());
        let found: Found = self.json(request)?;
        let cards = found
            .hits
            .into_iter()
            .map(|hit| Card {
                source: Source::Modrinth,
                kind,
                id: hit.project_id,
                slug: hit.slug,
                title: hit.title,
                author: hit.author,
                summary: hit.description,
                downloads: hit.downloads,
                icon: hit.icon_url,
                updated: day(&hit.date_modified),
                categories: hit.display_categories,
            })
            .collect();
        Ok((cards, found.total_hits))
    }

    fn detail(&self, id: &str, kind: Kind) -> Result<Detail> {
        let id = known_id(id)?;
        let project: Project = self.json(self.get(&format!("/v2/project/{id}")))?;
        #[derive(Deserialize)]
        struct Member {
            role: String,
            user: User,
        }
        #[derive(Deserialize)]
        struct User {
            username: String,
        }
        // Nama pembuat hanya pelengkap; halaman tetap tampil tanpa itu.
        let team: Vec<Member> = self
            .json(self.get(&format!("/v2/project/{id}/members")))
            .unwrap_or_default();
        let author = team
            .iter()
            .find(|member| member.role == "Owner")
            .or(team.first())
            .map(|member| member.user.username.clone())
            .unwrap_or_default();
        let path = match kind {
            Kind::Mod => "mod",
            Kind::Shader => "shader",
            Kind::Resource => "resourcepack",
        };
        let links = [
            (t("Source code", "Kode sumber"), project.source_url),
            (t("Report an issue", "Laporkan masalah"), project.issues_url),
            ("Wiki", project.wiki_url),
            ("Discord", project.discord_url),
        ]
        .into_iter()
        .filter_map(|(name, url)| Some((name.to_owned(), url?)))
        .filter(|(_, url)| url.starts_with("https://"))
        .collect();
        Ok(Detail {
            page: format!("https://modrinth.com/{path}/{}", project.slug),
            body: project.body,
            gallery: project
                .gallery
                .into_iter()
                .map(|shot| Picture {
                    url: shot.url,
                    title: shot.title.unwrap_or_default(),
                })
                .collect(),
            links,
            license: project
                .license
                .map(|l| if l.name.is_empty() { l.id } else { l.name })
                .unwrap_or_default(),
            card: Card {
                source: Source::Modrinth,
                kind,
                id: project.id,
                slug: project.slug,
                title: project.title,
                author,
                summary: project.description,
                downloads: project.downloads,
                icon: project.icon_url,
                updated: day(&project.updated),
                categories: project.categories,
            },
        })
    }

    fn releases(&self, id: &str, kind: Kind) -> Result<Vec<Release>> {
        let request = self
            .get(&format!("/v2/project/{}/version", known_id(id)?))
            .query("loaders", &serde_json::to_string(loaders(kind))?)
            .query("game_versions", &format!(r#"["{}"]"#, setup::VERSION))
            .query("include_changelog", "false");
        // Modrinth mengurutkan dari yang terbaru.
        let versions: Vec<Version> = self.json(request)?;
        Ok(versions
            .into_iter()
            .filter(compatible)
            .filter_map(release)
            .collect())
    }

    fn release(&self, _: Option<&str>, id: &str) -> Result<Option<Release>> {
        let version: Version = self.json(self.get(&format!("/v2/version/{}", known_id(id)?)))?;
        Ok(Some(version).filter(compatible).and_then(release))
    }

    fn projects_of(&self, sha512: &[String]) -> Result<HashSet<String>> {
        if sha512.is_empty() {
            return Ok(HashSet::new());
        }
        #[derive(Deserialize)]
        struct Owner {
            project_id: String,
        }
        let found: std::collections::HashMap<String, Owner> = fetch::reply(
            fetch::post(&format!("{}/v2/version_files", self.base))
                .send_json(serde_json::json!({"hashes": sha512, "algorithm": "sha512"})),
            "Modrinth",
        )?
        .into_json()
        .context(t(
            "Modrinth's reply couldn't be read",
            "Jawaban Modrinth tidak bisa dibaca",
        ))?;
        Ok(found.into_values().map(|v| v.project_id).collect())
    }

    fn download(
        &self,
        file: &Download,
        dir: &Path,
        stop: &AtomicBool,
    ) -> Result<tempfile::NamedTempFile> {
        let url = file.url.as_deref().context(t(
            "This version has no file",
            "Versi ini tidak punya berkas",
        ))?;
        ensure!(
            url.starts_with(&self.files),
            t(
                "The download address was rejected",
                "Alamat unduhan ditolak"
            )
        );
        fetch::verified(fetch::get(url), file, dir, stop, "Modrinth")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        catalog::best,
        setup::tests::{Files, serve},
    };
    use serde_json::{Value, json};
    use sha2::{Digest, Sha512};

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
        body: &[u8],
        dependencies: Value,
    ) -> Value {
        put(files, &format!("/cdn/{project}-{kind}.jar"), body);
        json!({
            "id": format!("v{project}{kind}"),
            "project_id": project,
            "version_number": "1.0",
            "version_type": kind,
            "game_versions": ["1.21.1"],
            "loaders": ["neoforge"],
            "dependencies": dependencies,
            "files": [{
                "filename": format!("{project}-{kind}.jar"),
                "url": format!("{}{project}-{kind}.jar", api.files),
                "primary": true,
                "size": body.len(),
                "hashes": {"sha512": hex::encode(Sha512::digest(body))},
            }],
        })
    }

    #[test]
    fn cari_hanya_yang_cocok_untuk_pemain() {
        let (api, files, hits) = mock();
        put(
            &files,
            "/v2/search",
            json!({"total_hits": 41, "hits": [{"project_id": "AAA", "slug": "jade", "title": "Jade",
                "author": "snownee", "description": "Info blok", "downloads": 1200,
                "icon_url": null, "date_modified": "2026-12-01T10:00:00Z"}]})
            .to_string()
            .as_bytes(),
        );
        let (found, total) = api.search(Kind::Mod, "jade", Sort::Downloads, 20).unwrap();
        assert_eq!(total, 41);
        assert_eq!(
            (
                found[0].id.as_str(),
                found[0].downloads,
                found[0].updated.as_str()
            ),
            ("AAA", 1200, "2026-12-01")
        );
        api.search(Kind::Shader, "", Sort::Relevance, 0).unwrap();
        let asked = hits.lock().unwrap().clone();
        for part in [
            "query=jade",
            "neoforge",
            "1.21.1",
            "project_type%3Amod",
            "client_side%3Arequired",
            "client_side%3Aoptional",
            "index=downloads",
            "offset=20",
        ] {
            assert!(asked[0].contains(part), "{part} tidak ada di {}", asked[0]);
        }
        assert!(asked[1].contains("project_type%3Ashader") && !asked[1].contains("neoforge"));
    }

    #[test]
    fn versi_rilis_didahulukan_dari_beta() {
        let (api, files, _) = mock();
        let list = json!([
            version(&api, &files, "AAA", "beta", b"isi beta", json!([])),
            version(&api, &files, "AAA", "release", b"isi", json!([])),
        ]);
        put(
            &files,
            "/v2/project/AAA/version",
            list.to_string().as_bytes(),
        );
        let list = api.releases("AAA", Kind::Mod).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(best(list).unwrap().id, "vAAArelease");

        put(&files, "/v2/project/BBB/version", b"[]");
        assert!(best(api.releases("BBB", Kind::Mod).unwrap()).is_none());
        assert!(api.releases("../etc", Kind::Mod).is_err());
    }

    #[test]
    fn berkas_ditolak_bila_hash_atau_alamat_salah() {
        let (api, files, _) = mock();
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let meta = version(&api, &files, "AAA", "release", b"isi AAA", json!([]));
        let good = release(serde_json::from_value(meta).unwrap()).unwrap().file;
        let saved = api.download(&good, dir.path(), &stop).unwrap();
        assert_eq!(std::fs::read(saved.path()).unwrap(), b"isi AAA");

        let mut changed = good.clone();
        changed.hash = Hash::Sha512("0".repeat(128));
        assert!(api.download(&changed, dir.path(), &stop).is_err());
        let mut elsewhere = good.clone();
        elsewhere.url = elsewhere.url.map(|url| url.replace("/cdn/", "/lain/"));
        assert!(api.download(&elsewhere, dir.path(), &stop).is_err());
    }

    #[test]
    fn halaman_proyek_dibaca() {
        let (api, files, _) = mock();
        put(
            &files,
            "/v2/project/jade",
            json!({"id": "AAA", "slug": "jade", "title": "Jade", "description": "Info blok",
                "body": "# Jade", "downloads": 5, "icon_url": null, "updated": "2026-12-01T00:00:00Z",
                "categories": ["utility"], "gallery": [{"url": "https://cdn.modrinth.com/a.png", "title": null}],
                "license": {"id": "MIT", "name": ""}, "source_url": "https://github.com/x",
                "issues_url": "javascript:alert(1)", "wiki_url": null, "discord_url": null})
            .to_string()
            .as_bytes(),
        );
        put(
            &files,
            "/v2/project/jade/members",
            br#"[{"role":"Owner","user":{"username":"snownee"}}]"#,
        );
        let page = api.detail("jade", Kind::Mod).unwrap();
        assert_eq!(page.card.author, "snownee");
        assert_eq!(page.page, "https://modrinth.com/mod/jade");
        assert_eq!(page.license, "MIT");
        assert_eq!(page.links.len(), 1, "{:?}", page.links);
    }
}
