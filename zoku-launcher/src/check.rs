//! Cek pembaruan launcher dan modpack tanpa memasang apa pun.
use crate::lang::{t, tr};
use crate::{account, pack, prefs::Variant, update};
use anyhow::{Context, Result};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub launcher: bool,
    /// Profil modpack, atau sistem untuk launcher.
    pub target: String,
    pub version: String,
    pub title: String,
    pub body: String,
    /// "2026-12-29".
    pub date: String,
}

#[derive(Clone)]
pub struct Check {
    pub summary: String,
    pub notes: Vec<Note>,
    /// Versi baru yang bisa dipasang.
    pub newer: Option<String>,
}

pub fn summary(installed: Option<&str>, latest: &str) -> String {
    match installed {
        None => tr!(
            "Not installed. The latest version is {latest}.",
            "Belum terpasang. Versi terbaru {latest}."
        ),
        Some(current) if current == latest => tr!(
            "You have the latest version ({latest}).",
            "Sudah versi terbaru ({latest})."
        ),
        Some(current) => tr!(
            "Version {latest} is available (installed: {current}).",
            "Versi {latest} tersedia (terpasang {current})."
        ),
    }
}

/// Catatan rilis dari server, yang terbaru lebih dulu.
pub fn parse_notes(data: &Value) -> Vec<Note> {
    let text = |note: &Value, key: &str| note[key].as_str().unwrap_or_default().trim().to_owned();
    data.as_array()
        .into_iter()
        .flatten()
        .filter(|note| matches!(note["kind"].as_str(), Some("launcher" | "modpack")))
        .map(|note| Note {
            launcher: note["kind"] == "launcher",
            target: text(note, "target"),
            version: text(note, "version"),
            title: text(note, "summary"),
            body: text(note, "body"),
            date: text(note, "published_at").chars().take(10).collect(),
        })
        .collect()
}

/// Paling banyak tiga catatan untuk launcher ini atau satu profil modpack.
pub fn notes_for(notes: &[Note], variant: Option<Variant>) -> Vec<Note> {
    let launcher_target = if update::managed_by_deb() {
        "linux-deb-x86_64".to_owned()
    } else {
        format!("{}-x86_64", std::env::consts::OS)
    };
    notes
        .iter()
        .filter(|note| match variant {
            Some(variant) => !note.launcher && note.target == variant.name(),
            None => note.launcher && note.target == launcher_target,
        })
        .take(3)
        .cloned()
        .collect()
}

pub fn notes() -> Result<Vec<Note>> {
    Ok(parse_notes(&account::changelogs()?))
}

pub fn launcher() -> Result<Check> {
    if update::managed_by_deb() {
        return Ok(Check {
            summary: update::deb_update_hint().to_owned(),
            notes: Vec::new(),
            newer: None,
        });
    }
    let current = env!("CARGO_PKG_VERSION");
    let latest = update::check()?;
    Ok(Check {
        summary: summary(Some(current), latest.as_deref().unwrap_or(current)),
        // Catatan yang gagal dimuat tidak membatalkan hasil cek versi.
        notes: notes_for(&notes().unwrap_or_default(), None),
        newer: latest,
    })
}

pub fn modpack(installed: Option<String>, wanted: Variant) -> Result<Check> {
    let (active, variant) = pack::active_release(&account::Client::public(), wanted)?;
    let latest = active["pack_version"].as_str().context(t(
        "No modpack has been released yet",
        "Belum ada rilis modpack",
    ))?;
    let label = pack::version_label(latest, variant);
    Ok(Check {
        summary: summary(installed.as_deref(), &label),
        notes: notes_for(&notes().unwrap_or_default(), Some(variant)),
        newer: (installed.as_ref() != Some(&label)).then(|| latest.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ringkasan_versi() {
        assert_eq!(
            summary(None, "1.2.0"),
            "Belum terpasang. Versi terbaru 1.2.0."
        );
        assert_eq!(
            summary(Some("1.2.0"), "1.2.0"),
            "Sudah versi terbaru (1.2.0)."
        );
        assert_eq!(
            summary(Some("1.0.0"), "1.2.0"),
            "Versi 1.2.0 tersedia (terpasang 1.0.0)."
        );
    }

    #[test]
    fn catatan_rilis_disaring_per_profil() {
        let os = format!("{}-x86_64", std::env::consts::OS);
        let modpack = |version: &str, target: &str| {
            json!({"kind": "modpack", "target": target, "version": version, "summary": "Mod baru",
                "body": "Daftar", "published_at": "2026-12-29T03:00:00+00:00"})
        };
        let notes = parse_notes(&json!([
            {"kind": "launcher", "target": os, "version": "0.2.0", "summary": "Tampilan baru", "body": "Rinci"},
            {"kind": "launcher", "target": "lain-x86_64", "version": "0.2.0", "summary": "x", "body": ""},
            {"kind": "acara", "version": "1"},
            modpack("1.4.0", "highend"), modpack("1.3.0", "regular"), modpack("1.2.0", "regular"),
            modpack("1.1.0", "regular"), modpack("1.0.0", "regular"),
        ]));
        assert_eq!(notes.len(), 7);
        let launcher = notes_for(&notes, None);
        assert_eq!(launcher.len(), 1);
        assert_eq!(launcher[0].title, "Tampilan baru");
        let regular = notes_for(&notes, Some(Variant::Regular));
        assert_eq!(regular.len(), 3);
        assert_eq!(
            (regular[0].version.as_str(), regular[0].date.as_str()),
            ("1.3.0", "2026-12-29")
        );
        assert!(parse_notes(&json!(null)).is_empty());
    }
}
