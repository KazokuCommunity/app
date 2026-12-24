//! Keputusan tampilan yang bisa diuji tanpa membuka jendela.
use crate::Action;

/// Label dan aksi tombol utama di bilah bawah.
pub fn primary(
    busy: Option<Action>,
    playing: bool,
    signed: bool,
    ready: bool,
    has_game: bool,
) -> (&'static str, Option<Action>) {
    match busy {
        Some(_) if playing => ("BERMAIN", None),
        Some(_) => ("BATAL", Some(Action::Pause)),
        None if !signed => ("MASUK", Some(Action::Login)),
        None if !ready => ("UNDUH", Some(Action::Install)),
        None if !has_game => ("MAIN", Some(Action::Account)),
        None => ("MAIN", Some(Action::Play)),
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

/// Nama berkas JAR di folder mod, berurutan; kosong bila folder belum ada.
pub fn mod_files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.to_ascii_lowercase().ends_with(".jar"))
        .collect();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(state: (&'static str, Option<Action>)) -> (&'static str, bool) {
        (state.0, state.1.is_some())
    }

    #[test]
    fn tombol_utama_mengikuti_keadaan() {
        assert!(matches!(
            primary(Some(Action::Install), false, true, false, false),
            ("BATAL", Some(Action::Pause))
        ));
        assert_eq!(
            labels(primary(Some(Action::Play), true, true, true, true)),
            ("BERMAIN", false)
        );
        assert!(matches!(
            primary(None, false, false, false, false),
            ("MASUK", Some(Action::Login))
        ));
        assert!(matches!(
            primary(None, false, true, false, true),
            ("UNDUH", Some(Action::Install))
        ));
        assert!(matches!(
            primary(None, false, true, true, false),
            ("MAIN", Some(Action::Account))
        ));
        assert!(matches!(
            primary(None, false, true, true, true),
            ("MAIN", Some(Action::Play))
        ));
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
