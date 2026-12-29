//! Galat yang ditampilkan sebagai popup: apa yang terjadi, dan apa yang bisa dilakukan.
use crate::Action;
use crate::lang::t;

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub title: String,
    pub detail: String,
    /// Halaman yang membantu menyelesaikannya: nama tombol dan alamatnya.
    pub link: Option<(&'static str, &'static str)>,
    /// Keterangan teknis untuk admin; kosong bila tidak ada.
    pub technical: String,
}

impl Problem {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            link: None,
            technical: String::new(),
        }
    }
    pub fn link(mut self, name: &'static str, url: &'static str) -> Self {
        self.link = Some((name, url));
        self
    }
    pub fn technical(mut self, text: impl Into<String>) -> Self {
        self.technical = text.into();
        self
    }
    /// Isi yang disalin pemain untuk dikirim ke admin.
    pub fn report(&self) -> String {
        [&self.title, &self.detail, &self.technical]
            .into_iter()
            .filter(|part| !part.is_empty())
            .map(String::as_str)
            .chain([concat!("ZokuLauncher ", env!("CARGO_PKG_VERSION"))])
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.title)
    }
}
impl std::error::Error for Problem {}

/// Pembatalan oleh pemain sendiri bukan masalah, jadi tidak perlu popup.
pub fn cancelled(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "dibatalkan",
        "dijeda",
        "dihentikan",
        "cancelled",
        "paused",
        "stopped",
    ]
    .iter()
    .any(|word| text.contains(word))
}

/// Judul menurut pekerjaan yang gagal; rinciannya berasal dari galat itu sendiri.
pub fn explain(action: Action, error: anyhow::Error) -> Problem {
    let error = match error.downcast::<Problem>() {
        Ok(problem) => return problem,
        Err(error) => error,
    };
    let title = match action {
        Action::Microsoft => t("Microsoft sign-in failed", "Login Microsoft gagal"),
        Action::Play => t(
            "Minecraft couldn't be started",
            "Minecraft tidak bisa dijalankan",
        ),
        Action::Install | Action::Verify => t(
            "The modpack couldn't be installed",
            "Modpack gagal dipasang",
        ),
        Action::Upgrade => t(
            "The launcher couldn't be updated",
            "Launcher gagal diperbarui",
        ),
        Action::AddMod => t("Couldn't install this", "Tidak bisa dipasang"),
        Action::Java => t("This Java can't be used", "Java tidak bisa dipakai"),
        Action::Upload => t("The log couldn't be uploaded", "Log gagal diunggah"),
        _ => t("Something went wrong", "Terjadi masalah"),
    };
    let detail = error.to_string();
    // Penyebab di baliknya berguna bagi admin, tetapi membingungkan bila jadi pesan utama.
    let technical = error
        .chain()
        .skip(1)
        .map(ToString::to_string)
        .filter(|cause| *cause != detail)
        .collect::<Vec<_>>()
        .join(" · ");
    Problem::new(title, detail).technical(technical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn galat_dijelaskan_dengan_judul_dan_sebabnya() {
        let error = Err::<(), _>(std::io::Error::other("disk penuh"))
            .context("Gagal menulis. Periksa ruang disk.")
            .unwrap_err();
        let problem = explain(Action::Install, error);
        assert_eq!(problem.title, "Modpack gagal dipasang");
        assert_eq!(problem.detail, "Gagal menulis. Periksa ruang disk.");
        assert_eq!(problem.technical, "disk penuh");
        assert!(problem.report().contains("ZokuLauncher "));

        let ready = Problem::new("Judul", "Isi").link("Buka", "https://contoh.example");
        assert_eq!(explain(Action::Play, ready.clone().into()), ready);
    }

    #[test]
    fn pembatalan_tidak_dianggap_masalah() {
        assert!(cancelled("Unduhan dijeda. Yang sudah selesai aman."));
        assert!(cancelled("Login dibatalkan atau kedaluwarsa"));
        assert!(!cancelled("Koneksi gagal. Coba lagi."));
        assert!(cancelled("Download paused") && cancelled("Sign-in cancelled"));
        assert!(!cancelled("The download was interrupted"));
    }
}
