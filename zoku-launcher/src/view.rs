//! Keputusan tampilan yang bisa diuji tanpa membuka jendela.
use crate::Action;
use crate::lang::{indonesian, t};

/// Label dan aksi tombol utama di bilah bawah.
pub fn primary(
    busy: Option<Action>,
    playing: bool,
    ready: bool,
    has_game: bool,
) -> (&'static str, Option<Action>) {
    match busy {
        Some(_) if playing => (t("STOP", "BERHENTI"), Some(Action::Stop)),
        Some(_) => (t("CANCEL", "BATAL"), Some(Action::Pause)),
        None if !ready => (t("DOWNLOAD", "UNDUH"), Some(Action::Install)),
        None if !has_game => (t("PLAY", "MAIN"), Some(Action::Account)),
        None => (t("PLAY", "MAIN"), Some(Action::Play)),
    }
}

/// "2026-12-29" menjadi "29 Des 2026".
pub fn short_date(date: &str) -> String {
    const ENGLISH: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const INDONESIAN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let months = if indonesian() { INDONESIAN } else { ENGLISH };
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    let month = month
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| months.get(m.wrapping_sub(1)).copied());
    match (year, month, day.and_then(|d| d.parse::<u8>().ok())) {
        (Some(year), Some(month), Some(day)) => format!("{day} {month} {year}"),
        _ => date.to_owned(),
    }
}

/// Ukuran berkas singkat: 640 KB, 12,3 MB, 1,2 GB.
pub fn size(bytes: u64) -> String {
    let tenths = |unit: u64, name: &str| {
        let tenths = (bytes * 10).div_ceil(unit);
        match (tenths / 10, tenths % 10) {
            (whole, 0) => format!("{whole} {name}"),
            (whole, _) if whole >= 100 => format!("{whole} {name}"),
            (whole, part) => format!("{whole}{}{part} {name}", t(".", ",")),
        }
    };
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => tenths(1_000_000, "MB"),
        _ => tenths(1_000_000_000, "GB"),
    }
}

/// Kemajuan 0..1 dari bagian "selesai/total" pada pesan unduhan.
pub fn progress(message: &str) -> Option<f32> {
    message.split_whitespace().rev().find_map(|word| {
        let (done, total) = word.split_once('/')?;
        let (done, total) = (done.parse::<u64>().ok()?, total.parse::<u64>().ok()?);
        (total > 0).then(|| (done as f32 / total as f32).min(1.0))
    })
}

pub fn is_jar(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".jar")
}

/// Nama berkas JAR di folder mod, berurutan; kosong bila folder belum ada.
pub fn mod_files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_jar(name))
        .collect();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names
}

/// Angka unduhan singkat: 950, 12 rb, 3,4 jt.
pub fn compact(count: u64) -> String {
    let short = |unit: u64, name: &str| {
        let tenths = count / (unit / 10);
        match (tenths / 10, tenths % 10) {
            (whole, 0) => format!("{whole}{name}"),
            (whole, part) if whole < 100 => format!("{whole}{}{part}{name}", t(".", ",")),
            (whole, _) => format!("{whole}{name}"),
        }
    };
    match count {
        0..1_000 => count.to_string(),
        1_000..1_000_000 => short(1_000, t("K", " rb")),
        _ => short(1_000_000, t("M", " jt")),
    }
}

/// Jenis gambar dari byte awalnya; Modrinth memakai beberapa format ikon.
pub fn image_format(bytes: &[u8]) -> Option<gpui::ImageFormat> {
    use gpui::ImageFormat::*;
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some(Png),
        [0xff, 0xd8, ..] => Some(Jpeg),
        [b'G', b'I', b'F', b'8', ..] => Some(Gif),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some(Webp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tombol_utama_mengikuti_keadaan() {
        for (state, expected) in [
            (
                (Some(Action::Install), false, false, false),
                ("BATAL", Some(Action::Pause)),
            ),
            (
                (Some(Action::Play), true, true, true),
                ("BERHENTI", Some(Action::Stop)),
            ),
            ((None, false, false, true), ("UNDUH", Some(Action::Install))),
            ((None, false, true, false), ("MAIN", Some(Action::Account))),
            ((None, false, true, true), ("MAIN", Some(Action::Play))),
        ] {
            let (busy, playing, ready, game) = state;
            assert_eq!(primary(busy, playing, ready, game), expected);
        }
    }

    #[test]
    fn tanggal_dan_ukuran_diringkas() {
        assert_eq!(short_date("2026-12-09"), "9 Des 2026");
        assert_eq!(short_date("2026-13-09"), "2026-13-09");
        assert_eq!(short_date(""), "");
        for (bytes, text) in [
            (500, "1 KB"),
            (640_000, "640 KB"),
            (12_300_000, "12,3 MB"),
            (240_500_000, "240 MB"),
            (1_200_000_000, "1,2 GB"),
        ] {
            assert_eq!(size(bytes), text, "{bytes}");
        }
    }

    #[test]
    fn kemajuan_dibaca_dari_pesan() {
        assert_eq!(progress("Mengunduh aset 3/6 MB"), Some(0.5));
        assert_eq!(progress("Mengunduh pustaka 1/4"), Some(0.25));
        assert_eq!(progress("Mengunduh aset 9/6 MB"), Some(1.0));
        assert_eq!(progress("1.0.0 · 3/12 · mods/a.jar"), Some(0.25));
        assert_eq!(progress("Mengunduh aset 0/0"), None);
        assert_eq!(progress("Memasang NeoForge (beberapa menit)…"), None);
        assert_eq!(progress("Masukkan kode AB/CD di https://contoh/x"), None);
        assert_eq!(progress(""), None);
    }

    #[test]
    fn unduhan_diringkas() {
        for (count, text) in [
            (0, "0"),
            (950, "950"),
            (1_000, "1 rb"),
            (12_345, "12,3 rb"),
            (999_999, "999 rb"),
            (3_400_000, "3,4 jt"),
            (162_000_000, "162 jt"),
        ] {
            assert_eq!(compact(count), text, "{count}");
        }
    }

    #[test]
    fn jenis_ikon_dikenali() {
        assert!(matches!(
            image_format(b"RIFF\0\0\0\0WEBPVP8 "),
            Some(gpui::ImageFormat::Webp)
        ));
        assert!(matches!(
            image_format(b"\x89PNG\r\n"),
            Some(gpui::ImageFormat::Png)
        ));
        assert!(image_format(b"<svg").is_none());
    }

    #[test]
    fn daftar_mod_hanya_berisi_jar() {
        let dir = tempfile::tempdir().unwrap();
        assert!(mod_files(&dir.path().join("belum-ada")).is_empty());
        for name in ["b.jar", "a.JAR", "catatan.txt"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        std::fs::create_dir(dir.path().join("folder.jar")).unwrap();
        assert_eq!(mod_files(dir.path()), ["a.JAR", "b.jar"]);
    }
}
