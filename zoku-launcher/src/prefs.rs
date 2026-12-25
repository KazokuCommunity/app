//! Setelan yang disimpan antar sesi, argumen Java, dan batas memori.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Prefs {
    pub ram: Option<u8>,
    pub java_args: String,
    pub offline_name: Option<String>,
    /// Kosong berarti mengikuti saran menurut RAM komputer.
    pub variant: Option<Variant>,
}

/// Versi modpack yang bisa masuk server yang sama.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Minimal,
    Regular,
    HighEnd,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Regular => "regular",
            Self::HighEnd => "highend",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Regular => "Regular",
            Self::HighEnd => "High End",
        }
    }
}

/// PC 8 GB atau kurang disarankan memakai modpack minimal. Batasnya 9 GiB
/// karena kapasitas yang dilaporkan sistem tidak selalu tepat. High End tidak pernah
/// disarankan otomatis, karena RAM tidak menunjukkan kemampuan kartu grafis.
pub fn recommended(total_bytes: Option<u64>) -> Variant {
    match total_bytes {
        Some(bytes) if bytes < 9 << 30 => Variant::Minimal,
        _ => Variant::Regular,
    }
}

/// Varian yang dipasang: pilihan pemain, atau yang tersedia bila belum terbit.
pub fn offered(wanted: Variant, published: &[&str]) -> Variant {
    use Variant::*;
    // Pengganti yang paling mendekati lebih dulu.
    let others = match wanted {
        Minimal => [Regular, HighEnd],
        Regular => [Minimal, HighEnd],
        HighEnd => [Regular, Minimal],
    };
    [wanted]
        .into_iter()
        .chain(others)
        .find(|variant| published.contains(&variant.name()))
        .unwrap_or(wanted)
}

/// Apakah catatan versi terpasang ("1.2.0 (regular)", lalu varian yang diminta di
/// baris kedua) memenuhi pilihan pemain.
pub fn matches_variant(record: &str, wanted: Variant) -> bool {
    let mut lines = record.lines().map(str::trim);
    lines
        .next()
        .is_some_and(|label| label.ends_with(&format!("({})", wanted.name())))
        || lines.next() == Some(wanted.name())
}

/// Berkas yang hilang atau rusak dianggap setelan bawaan.
pub fn load(path: &Path) -> Prefs {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, prefs: &Prefs) -> Result<()> {
    let dir = path.parent().context("Folder setelan tidak valid")?;
    std::fs::create_dir_all(dir)?;
    // Ditulis ke berkas sementara agar setelan lama tidak rusak bila terputus.
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&serde_json::to_vec_pretty(prefs)?)?;
    file.persist(path)?;
    Ok(())
}

/// Memecah teks argumen Java; tanda kutip ganda menjaga spasi.
pub fn parse_java_args(text: &str) -> Result<Vec<String>> {
    ensure!(text.len() <= 2000, "Argumen Java terlalu panjang");
    let (mut args, mut word, mut quoted, mut started) = (Vec::new(), String::new(), false, false);
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
            started = true;
        } else if c.is_whitespace() && !quoted {
            if started {
                args.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(c);
            started = true;
        }
    }
    ensure!(!quoted, "Tanda kutip belum ditutup");
    if started {
        args.push(word);
    }
    for arg in &args {
        // Tanpa awalan "-", Java membacanya sebagai nama kelas atau berkas argumen.
        if !arg.starts_with('-') {
            bail!("\"{arg}\" tidak diawali tanda -. Gabungkan nilainya dengan =.");
        }
        let name = arg.split('=').next().unwrap_or(arg);
        let blocked = matches!(
            name,
            "-cp"
                | "-classpath"
                | "--class-path"
                | "-jar"
                | "-p"
                | "--module-path"
                | "-m"
                | "--module"
                | "-XX:VMOptionsFile"
                | "-XX:Flags"
        );
        ensure!(!blocked, "Argumen {name} tidak diizinkan");
    }
    Ok(args)
}

/// Batas atas slider dalam GB: RAM komputer, di antara 2 dan 16.
pub fn ram_max(total_bytes: Option<u64>) -> u8 {
    total_bytes.map_or(16, |bytes| bytes.div_ceil(1 << 30).clamp(2, 16) as u8)
}

/// RAM terpasang menurut sistem; `None` bila tidak bisa dibaca.
#[cfg(windows)]
pub fn total_memory() -> Option<u64> {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total_physical: u64,
        rest: [u64; 6],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status {
        length: size_of::<Status>() as u32,
        load: 0,
        total_physical: 0,
        rest: [0; 6],
    };
    // SAFETY: struktur cocok dengan MEMORYSTATUSEX dan panjangnya sudah diisi.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.total_physical)
}

#[cfg(not(windows))]
pub fn total_memory() -> Option<u64> {
    meminfo_total(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

#[cfg(any(not(windows), test))]
fn meminfo_total(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kib * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setelan_tersimpan_dan_terbaca_lagi() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/launcher.json");
        assert_eq!(load(&path), Prefs::default());
        let prefs = Prefs {
            ram: Some(6),
            java_args: "-XX:+UseZGC".into(),
            offline_name: Some("lazy".into()),
            variant: Some(Variant::Minimal),
        };
        save(&path, &prefs).unwrap();
        assert_eq!(load(&path), prefs);
        save(&path, &Prefs::default()).unwrap();
        assert_eq!(load(&path), Prefs::default());
    }

    #[test]
    fn setelan_rusak_tidak_menghentikan_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher.json");
        std::fs::write(&path, "bukan json").unwrap();
        assert_eq!(load(&path), Prefs::default());
        std::fs::write(&path, r#"{"ram":8,"lain":true}"#).unwrap();
        assert_eq!(load(&path).ram, Some(8));
    }

    #[test]
    fn argumen_java_dipecah() {
        assert!(parse_java_args("  ").unwrap().is_empty());
        assert_eq!(
            parse_java_args("  -XX:+UseZGC\n -Dfoo=bar ").unwrap(),
            ["-XX:+UseZGC", "-Dfoo=bar"]
        );
        assert_eq!(
            parse_java_args(r#"-Dpath="C:\Program Files\x" -Xss1M"#).unwrap(),
            [r"-Dpath=C:\Program Files\x", "-Xss1M"]
        );
    }

    #[test]
    fn argumen_java_berbahaya_ditolak() {
        for bad in [
            "-cp x.jar",
            "-classpath",
            "--class-path=x",
            "-jar",
            "-p mods",
            "--module-path=x",
            "-m",
            "--module=x",
            "-XX:VMOptionsFile=x",
            "-XX:Flags=x",
            "@args.txt",
            "Utama",
            r#"-Dfoo="belum ditutup"#,
        ] {
            assert!(parse_java_args(bad).is_err(), "{bad}");
        }
        assert!(parse_java_args(&format!("-D{}", "a".repeat(2000))).is_err());
        // Awalan yang mirip tetapi bukan opsi terlarang tetap boleh.
        assert!(parse_java_args("-Dcp=1 -XX:+UseStringDeduplication").is_ok());
    }

    #[test]
    fn batas_memori_mengikuti_komputer() {
        let gib = 1u64 << 30;
        assert_eq!(ram_max(Some(gib * 78 / 10)), 8);
        assert_eq!(ram_max(Some(gib * 154 / 10)), 16);
        assert_eq!(ram_max(Some(gib * 32)), 16);
        assert_eq!(ram_max(Some(gib)), 2);
        assert_eq!(ram_max(None), 16);
    }

    #[test]
    fn varian_disarankan_menurut_ram() {
        let gib = 1u64 << 30;
        // PC "8 GB" melapor sedikit di bawah atau di atas 8 GiB.
        for small in [gib * 4, gib * 77 / 10, gib * 8, gib * 83 / 10] {
            assert_eq!(recommended(Some(small)), Variant::Minimal, "{small}");
        }
        for large in [gib * 115 / 10, gib * 154 / 10] {
            assert_eq!(recommended(Some(large)), Variant::Regular, "{large}");
        }
        assert_eq!(recommended(None), Variant::Regular);
    }

    #[test]
    fn varian_yang_belum_terbit_diganti() {
        use Variant::*;
        assert_eq!(offered(Minimal, &["minimal", "regular"]), Minimal);
        assert_eq!(offered(Minimal, &["regular"]), Regular);
        assert_eq!(offered(Regular, &["minimal"]), Minimal);
        assert_eq!(offered(Minimal, &[]), Minimal);
        assert_eq!(offered(HighEnd, &["minimal", "regular"]), Regular);
        assert_eq!(offered(HighEnd, &["minimal"]), Minimal);
        assert_eq!(offered(Minimal, &["highend", "regular"]), Regular);
        assert_eq!(offered(Regular, &["highend"]), HighEnd);
        assert_eq!(serde_json::to_string(&HighEnd).unwrap(), "\"highend\"");
    }

    #[test]
    fn modpack_terpasang_dikenali() {
        use Variant::*;
        let both = "1.2.0 (regular)\nhighend";
        // High End diminta tetapi belum terbit, jadi yang terpasang Regular.
        assert!(matches_variant(both, HighEnd));
        assert!(matches_variant(both, Regular));
        assert!(!matches_variant(both, Minimal));
        // Ditulis launcher sebelum 0.1.1.
        assert!(matches_variant("1.2.0 (minimal)\n", Minimal));
        assert!(!matches_variant("1.2.0 (minimal)", Regular));
        assert!(!matches_variant("", Regular));
    }

    #[test]
    fn memori_terbaca() {
        assert_eq!(
            meminfo_total("MemTotal:       16318412 kB\nMemFree: 1 kB\n"),
            Some(16318412 * 1024)
        );
        assert_eq!(meminfo_total("kosong"), None);
        assert!(total_memory().is_some_and(|bytes| bytes > 1 << 30));
    }
}
