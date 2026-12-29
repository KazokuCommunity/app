//! Bentuk bersama untuk hasil Modrinth dan CurseForge.
use crate::lang::t;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path, sync::atomic::AtomicBool};

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Modrinth,
    CurseForge,
}
impl Source {
    pub const ALL: [Self; 2] = [Self::Modrinth, Self::CurseForge];
    pub fn name(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::CurseForge => "CurseForge",
        }
    }
    pub fn store(self) -> Box<dyn Store> {
        match self {
            Self::Modrinth => Box::new(crate::modrinth::Api::official()),
            Self::CurseForge => Box::new(crate::curseforge::Api::official()),
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Mod,
    Shader,
    Resource,
}
impl Kind {
    pub const ALL: [Self; 3] = [Self::Mod, Self::Shader, Self::Resource];
    pub fn name(self) -> &'static str {
        match self {
            Self::Mod => t("Mods", "Mod"),
            Self::Shader => t("Shaders", "Shader"),
            Self::Resource => t("Resource packs", "Resource pack"),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum Sort {
    #[default]
    Relevance,
    Downloads,
    Updated,
}
impl Sort {
    pub const ALL: [Self; 3] = [Self::Relevance, Self::Downloads, Self::Updated];
    pub fn name(self) -> &'static str {
        match self {
            Self::Relevance => t("Most relevant", "Paling cocok"),
            Self::Downloads => t("Most downloaded", "Unduhan terbanyak"),
            Self::Updated => t("Recently updated", "Baru diperbarui"),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Downloads => "downloads",
            Self::Updated => "updated",
        }
    }
}

/// Satu baris di pustaka.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub source: Source,
    pub kind: Kind,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub summary: String,
    pub downloads: u64,
    pub icon: Option<String>,
    /// Tanggal terakhir diperbarui, "2026-12-29".
    pub updated: String,
    pub categories: Vec<String>,
}

/// Halaman satu proyek.
#[derive(Clone, Debug)]
pub struct Detail {
    pub card: Card,
    /// Penjelasan lengkap, dalam Markdown atau HTML.
    pub body: String,
    pub gallery: Vec<Picture>,
    pub links: Vec<(String, String)>,
    pub page: String,
    pub license: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub url: String,
    pub title: String,
}

/// Satu versi yang bisa dipasang.
#[derive(Clone, Debug)]
pub struct Release {
    pub id: String,
    pub project: String,
    pub name: String,
    pub stable: bool,
    pub date: String,
    pub requires: Vec<Need>,
    pub clashes: Vec<String>,
    pub file: Download,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub project: Option<String>,
    pub version: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Download {
    pub name: String,
    /// `None` bila pembuatnya hanya mengizinkan unduhan lewat situs.
    pub url: Option<String>,
    pub size: u64,
    pub hash: Hash,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Hash {
    Sha512(String),
    Sha1(String),
}

/// Situs tempat mod, shader, dan resource pack dicari.
pub trait Store: Send {
    fn source(&self) -> Source;
    /// Hasil mulai dari `offset`, beserta jumlah seluruhnya.
    fn search(&self, kind: Kind, query: &str, sort: Sort, offset: u32) -> Result<(Vec<Card>, u32)>;
    fn detail(&self, id: &str, kind: Kind) -> Result<Detail>;
    /// Versi yang cocok dengan game ini, yang terbaru lebih dulu.
    fn releases(&self, id: &str, kind: Kind) -> Result<Vec<Release>>;
    /// Versi tertentu; `None` bila tidak cocok dengan game ini.
    fn release(&self, project: Option<&str>, id: &str) -> Result<Option<Release>>;
    /// Proyek pemilik berkas-berkas dengan SHA-512 tersebut, bila situsnya mendukung.
    fn projects_of(&self, _: &[String]) -> Result<HashSet<String>> {
        Ok(HashSet::new())
    }
    fn download(
        &self,
        file: &Download,
        dir: &Path,
        stop: &AtomicBool,
    ) -> Result<tempfile::NamedTempFile>;
}

/// Rilis stabil terbaru, atau yang terbaru bila belum ada yang stabil.
pub fn best(mut releases: Vec<Release>) -> Option<Release> {
    let at = releases.iter().position(|r| r.stable).unwrap_or(0);
    (!releases.is_empty()).then(|| releases.swap_remove(at))
}

pub const PER_PAGE: u32 = 20;

/// Mod, shader, dan resource pack X-ray dilarang di Kazoku, dengan ejaan apa pun.
pub fn xray(text: &str) -> bool {
    let text = text.to_lowercase();
    if text.contains("xray") {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|at| {
        let alone = at == 0 || !chars[at - 1].is_alphanumeric();
        let rest: String = chars[at + 1..].iter().take(4).collect();
        chars[at] == 'x'
            && alone
            && ["-ray", " ray", "_ray", ".ray", "+ray"].contains(&rest.as_str())
    })
}
impl Card {
    pub fn banned(&self) -> bool {
        [&self.title, &self.slug, &self.summary]
            .into_iter()
            .any(|text| xray(text))
    }
}

/// Alamat gambar yang boleh dimuat. Halaman mod ditulis orang lain, jadi gambarnya hanya
/// diambil dari tempat yang lazim dipakai, bukan dari server sembarang.
pub fn picture_allowed(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    let hosts = [
        "cdn.modrinth.com",
        "media.forgecdn.net",
        "i.imgur.com",
        "raw.githubusercontent.com",
        "user-images.githubusercontent.com",
        "wsrv.nl",
        "i.ibb.co",
    ];
    url.scheme() == "https"
        && url.username().is_empty()
        && url.port().is_none()
        && url.host_str().is_some_and(|host| hosts.contains(&host))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn xray_dikenali_dengan_berbagai_ejaan() {
        for bad in [
            "Xray Ultimate",
            "X-Ray",
            "Advanced XRay (NeoForge)",
            "Simple x ray pack",
            "x_ray-1.21.jar",
            "cave/x-ray",
        ] {
            assert!(xray(bad), "{bad}");
        }
        for good in [
            "Jade",
            "Max Raymond's Mod",
            "Complementary Shaders",
            "Vortex Raytracing",
            "X",
            "",
        ] {
            assert!(!xray(good), "{good}");
        }
    }

    #[test]
    fn gambar_hanya_dari_tempat_yang_dikenal() {
        assert!(picture_allowed("https://cdn.modrinth.com/data/a/b.png"));
        assert!(picture_allowed("https://media.forgecdn.net/avatars/1.png"));
        for bad in [
            "http://cdn.modrinth.com/a.png",
            "https://cdn.modrinth.com.jahat.example/a.png",
            "https://a@cdn.modrinth.com/a.png",
            "https://192.168.1.1/a.png",
            "file:///C:/a.png",
        ] {
            assert!(!picture_allowed(bad), "{bad}");
        }
    }
}
