//! Cek pembaruan launcher dan modpack tanpa memasang apa pun.
use crate::{account, pack, prefs::Variant, update};
use anyhow::{Context, Result};
use serde_json::Value;

#[derive(Clone)]
pub struct Check {
    pub summary: String,
    pub notes: String,
    /// Ada versi launcher baru yang bisa diunduh.
    pub newer: bool,
}

pub fn summary(installed: Option<&str>, latest: &str) -> String {
    match installed {
        None => format!("Belum terpasang. Versi terbaru {latest}."),
        Some(current) if current == latest => format!("Sudah versi terbaru ({latest})."),
        Some(current) => format!("Versi {latest} tersedia (terpasang {current})."),
    }
}

/// Catatan rilis satu jenis ("launcher" atau "modpack"), paling banyak tiga.
pub fn format_notes(data: &Value, kind: &str) -> String {
    let text = |note: &Value, key| note[key].as_str().unwrap_or_default().to_owned();
    let notes: Vec<String> = data
        .as_array()
        .into_iter()
        .flatten()
        .filter(|note| note["kind"] == kind)
        .take(3)
        .map(|note| {
            let title = format!("{} · {}", text(note, "version"), text(note, "summary"));
            format!("{title}\n{}", text(note, "body")).trim().to_owned()
        })
        .collect();
    if notes.is_empty() {
        "Belum ada catatan rilis.".into()
    } else {
        notes.join("\n\n")
    }
}

/// Catatan yang gagal dimuat tidak membatalkan hasil cek versi.
fn notes(kind: &str) -> String {
    account::changelogs()
        .map(|data| format_notes(&data, kind))
        .unwrap_or_else(|_| "Catatan rilis belum bisa dimuat.".into())
}

pub fn launcher() -> Result<Check> {
    let current = env!("CARGO_PKG_VERSION");
    let latest = update::check()?;
    Ok(Check {
        summary: summary(Some(current), latest.as_deref().unwrap_or(current)),
        notes: notes("launcher"),
        newer: latest.is_some(),
    })
}

pub fn modpack(installed: Option<String>, wanted: Variant) -> Result<Check> {
    let (active, variant) = pack::active_release(&account::Client::public(), wanted)?;
    let latest = active["pack_version"]
        .as_str()
        .context("Belum ada rilis modpack")?;
    let latest = &pack::version_label(latest, variant);
    Ok(Check {
        summary: summary(installed.as_deref(), latest),
        notes: notes("modpack"),
        newer: installed.as_ref() != Some(latest),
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
    fn catatan_rilis_disaring_per_jenis() {
        let data = json!([
            {"kind": "launcher", "version": "0.0.4", "summary": "Tampilan baru", "body": "Rinci"},
            {"kind": "modpack", "version": "1.1.0", "summary": "Mod baru", "body": "Daftar"},
            {"kind": "modpack", "version": "1.0.3", "summary": "c", "body": ""},
            {"kind": "modpack", "version": "1.0.2", "summary": "b", "body": ""},
            {"kind": "modpack", "version": "1.0.1", "summary": "a", "body": ""},
        ]);
        assert_eq!(
            format_notes(&data, "launcher"),
            "0.0.4 · Tampilan baru\nRinci"
        );
        let modpack = format_notes(&data, "modpack");
        assert!(modpack.starts_with("1.1.0 · Mod baru\nDaftar\n\n1.0.3 · c"));
        assert!(!modpack.contains("1.0.1"));
        assert_eq!(
            format_notes(&json!([]), "modpack"),
            "Belum ada catatan rilis."
        );
        assert_eq!(
            format_notes(&json!(null), "modpack"),
            "Belum ada catatan rilis."
        );
    }
}
