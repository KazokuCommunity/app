//! Mengunggah log ke mclo.gs supaya mudah dikirim ke admin.
use crate::crash;
use crate::lang::{t, tr};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::path::Path;

const API: &str = "https://api.mclo.gs/1/log";
/// Batas mclo.gs.
const LINES: usize = 25_000;
const BYTES: u64 = 10 << 20;

/// Isi log yang aman dibagikan: tanpa token dan tanpa nama pengguna komputer.
fn redact(text: &str, home: Option<&str>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let kept = &lines[lines.len().saturating_sub(LINES)..];
    let clean = kept
        .iter()
        .map(|line| crash::clean(line))
        .collect::<Vec<_>>()
        .join("\n");
    match home.filter(|home| home.len() > 3) {
        Some(home) => {
            // Log Java menulis jalur Windows dengan garis miring biasa maupun terbalik.
            let slashes = home.replace('\\', "/");
            clean.replace(home, "~").replace(&slashes, "~")
        }
        None => clean,
    }
}

#[derive(Deserialize)]
struct Reply {
    success: bool,
    url: Option<String>,
    error: Option<String>,
}

fn accepted(reply: Reply) -> Result<String> {
    ensure!(
        reply.success,
        "{}",
        tr!(
            "mclo.gs rejected this log: {}",
            "mclo.gs menolak log ini: {}",
            reply
                .error
                .unwrap_or_else(|| t("no reason given", "tanpa alasan").into())
        )
    );
    reply
        .url
        .filter(|url| url.starts_with("https://mclo.gs/"))
        .context(t(
            "mclo.gs sent an incomplete reply",
            "Jawaban mclo.gs tidak lengkap",
        ))
}

/// Mengunggah satu berkas log dan mengembalikan tautannya.
pub fn upload(path: &Path) -> Result<String> {
    let bytes = crash::last_bytes(path, BYTES - (64 << 10))
        .context(t("The log couldn't be read", "Log tidak bisa dibaca"))?;
    let home = dirs::home_dir();
    let text = redact(
        &String::from_utf8_lossy(&bytes),
        home.as_deref().and_then(Path::to_str),
    );
    ensure!(
        !text.trim().is_empty(),
        t("This log is still empty", "Log ini masih kosong")
    );
    let reply = crate::fetch::reply(
        crate::fetch::post(API).send_form(&[("content", &text)]),
        "mclo.gs",
    )?;
    accepted(reply.into_json().context(t(
        "The reply from mclo.gs couldn't be read",
        "Jawaban mclo.gs tidak bisa dibaca",
    ))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rahasia_tidak_ikut_terunggah() {
        let text = "launching --accessToken abc.def --version 1\nC:\\Users\\Budi\\AppData\\x C:/Users/Budi/mods/a.jar\n\u{1b}[31mmerah";
        let clean = redact(text, Some("C:\\Users\\Budi"));
        assert!(
            !clean.contains("abc.def") && !clean.contains("Budi"),
            "{clean}"
        );
        assert!(
            clean.contains("~/mods/a.jar") && clean.ends_with("merah"),
            "{clean}"
        );
        let long = "x\n".repeat(LINES + 10);
        assert_eq!(redact(&long, None).lines().count(), LINES);
    }

    #[test]
    fn hanya_tautan_mclogs_yang_diterima() {
        let reply = |text: &str| accepted(serde_json::from_str(text).unwrap());
        assert_eq!(
            reply(r#"{"success":true,"id":"a","url":"https://mclo.gs/a"}"#).unwrap(),
            "https://mclo.gs/a"
        );
        assert!(reply(r#"{"success":true,"url":"https://lain.example/a"}"#).is_err());
        let refused = reply(r#"{"success":false,"error":"kosong"}"#).unwrap_err();
        assert!(refused.to_string().contains("kosong"));
    }

    /// Mengirim log buatan ke layanan asli; hanya dijalankan dengan sengaja.
    #[test]
    #[ignore = "mengunggah ke mclo.gs"]
    fn unggah_sungguhan() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            file.path(),
            "[12:00:00] [main/INFO]: Uji unggah ZokuLauncher",
        )
        .unwrap();
        println!("{}", upload(file.path()).unwrap());
    }
}
