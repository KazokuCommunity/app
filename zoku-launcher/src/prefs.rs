//! Setelan yang disimpan antar sesi, argumen Java, dan batas memori.
use crate::lang::{t, tr};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Prefs {
    pub language: crate::lang::Lang,
    pub theme: crate::theme::Theme,
    pub offline_name: Option<String>,
    /// Akun Microsoft terakhir. Tokennya tidak di sini, melainkan di penyimpanan rahasia sistem.
    pub account: Option<Account>,
    /// Kosong berarti mengikuti saran menurut RAM komputer.
    pub variant: Option<Variant>,
    pub profiles: BTreeMap<Variant, Profile>,
    pub minimize: bool,
    /// Tanggal terakhir pembaruan diperiksa otomatis, misalnya "2026-12-29".
    pub checked: String,
    /// Versi Ketentuan Layanan yang sudah disetujui.
    pub terms: u32,
    // Setelan launcher sebelum 0.2.0, ketika semua profil memakai nilai yang sama.
    #[serde(skip_serializing)]
    ram: Option<u8>,
    #[serde(skip_serializing)]
    java_args: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Account {
    pub name: String,
    pub uuid: String,
}

/// Setelan satu profil modpack.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Profile {
    /// Kosong berarti mengikuti saran untuk profil ini.
    pub ram: Option<u8>,
    pub tuning: Tuning,
    pub java_args: String,
    /// Java pilihan pemain; kosong berarti Java 21 milik launcher atau sistem.
    pub java: Option<PathBuf>,
    pub window: Option<(u16, u16)>,
    pub fullscreen: bool,
    /// Langsung masuk ke server setelah game terbuka.
    pub join: bool,
}

/// Cara Java membersihkan memori.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tuning {
    #[default]
    Default,
    Smooth,
    Zgc,
}

impl Tuning {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Default => &[],
            // Jeda G1 dipendekkan, untuk modpack yang tersendat saat memuat chunk.
            Self::Smooth => &[
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=50",
                "-XX:G1HeapRegionSize=16M",
                "-XX:InitiatingHeapOccupancyPercent=20",
            ],
            Self::Zgc => &["-XX:+UseZGC", "-XX:+ZGenerational"],
        }
    }
}

impl Profile {
    /// Semua argumen Java pemain, yang ditulis sendiri paling akhir supaya menang.
    pub fn args(&self) -> Result<Vec<String>> {
        let own = parse_java_args(&self.java_args)?;
        // Dua pembersih memori sekaligus membuat Java menolak menyala.
        let chosen = own
            .iter()
            .any(|arg| arg.starts_with("-XX:+Use") && arg.ends_with("GC"));
        let tuned = if chosen { &[] } else { self.tuning.args() };
        Ok(tuned.iter().map(ToString::to_string).chain(own).collect())
    }
}

/// Versi modpack yang bisa masuk server yang sama.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Minimal,
    Regular,
    HighEnd,
}

impl Variant {
    pub const ALL: [Self; 3] = [Self::Minimal, Self::Regular, Self::HighEnd];
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|variant| variant.name() == name)
    }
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

/// RAM yang disarankan untuk satu profil, tanpa mengambil semua RAM komputer.
pub fn suggested_ram(variant: Variant, total_bytes: Option<u64>) -> u8 {
    let wanted = match variant {
        Variant::Minimal => 4,
        Variant::Regular => 6,
        Variant::HighEnd => 8,
    };
    let share = total_bytes.map_or(wanted, |bytes| {
        ((bytes.div_ceil(1 << 30) * 6 / 10).clamp(2, 16)) as u8
    });
    wanted.min(share)
}

/// Berkas yang hilang atau rusak dianggap setelan bawaan.
pub fn load(path: &Path) -> Prefs {
    let mut prefs: Prefs = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if prefs.profiles.is_empty() && (prefs.ram.is_some() || !prefs.java_args.is_empty()) {
        let old = Profile {
            // 4 GB adalah nilai bawaan lama, bukan pilihan pemain.
            ram: prefs.ram.filter(|gb| *gb != 4),
            java_args: prefs.java_args.clone(),
            ..Profile::default()
        };
        prefs.profiles = Variant::ALL.map(|variant| (variant, old.clone())).into();
    }
    (prefs.ram, prefs.java_args) = (None, String::new());
    prefs
}

pub fn save(path: &Path, prefs: &Prefs) -> Result<()> {
    let dir = path.parent().context(t(
        "The settings folder is not valid",
        "Folder setelan tidak valid",
    ))?;
    std::fs::create_dir_all(dir)?;
    // Ditulis ke berkas sementara agar setelan lama tidak rusak bila terputus.
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&serde_json::to_vec_pretty(prefs)?)?;
    file.persist(path)?;
    Ok(())
}

/// Memecah teks argumen Java; tanda kutip ganda menjaga spasi.
pub fn parse_java_args(text: &str) -> Result<Vec<String>> {
    ensure!(
        text.len() <= 2000,
        t(
            "The Java arguments are too long",
            "Argumen Java terlalu panjang"
        )
    );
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
    ensure!(
        !quoted,
        t("A quotation mark isn't closed", "Tanda kutip belum ditutup")
    );
    if started {
        args.push(word);
    }
    for arg in &args {
        // Tanpa awalan "-", Java membacanya sebagai nama kelas atau berkas argumen.
        if !arg.starts_with('-') {
            bail!(
                "{}",
                tr!(
                    "\"{arg}\" doesn't start with -. Join its value with =.",
                    "\"{arg}\" tidak diawali tanda -. Gabungkan nilainya dengan =."
                )
            );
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
        ensure!(
            !blocked,
            "{}",
            tr!(
                "The argument {name} isn't allowed",
                "Argumen {name} tidak diizinkan"
            )
        );
    }
    Ok(args)
}

/// Batas atas slider dalam GB: RAM komputer, di antara 2 dan 16.
pub fn ram_max(total_bytes: Option<u64>) -> u8 {
    total_bytes.map_or(16, |bytes| bytes.div_ceil(1 << 30).clamp(2, 16) as u8)
}

/// Tanggal hari ini menurut jam komputer, "2026-12-29".
#[cfg(windows)]
pub fn today() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut time = [0u16; 8];
    // SAFETY: SYSTEMTIME terdiri dari delapan u16.
    unsafe { GetLocalTime(&mut time) };
    format!("{:04}-{:02}-{:02}", time[0], time[1], time[3])
}
#[cfg(not(windows))]
pub fn today() -> String {
    // SAFETY: tm diisi oleh localtime_r dari waktu yang sah.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    };
    format!(
        "{:04}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    )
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
            theme: crate::theme::Theme::Light,
            offline_name: Some("lazy".into()),
            account: Some(Account {
                name: "Steve".into(),
                uuid: "5627dd98e6be3c21b8a8e92344183641".into(),
            }),
            variant: Some(Variant::Minimal),
            profiles: [(
                Variant::HighEnd,
                Profile {
                    ram: Some(8),
                    tuning: Tuning::Zgc,
                    window: Some((1920, 1080)),
                    ..Profile::default()
                },
            )]
            .into(),
            checked: "2026-12-29".into(),
            terms: 1,
            ..Prefs::default()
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
        // Setelan launcher 0.1.x berlaku untuk semua profil.
        std::fs::write(&path, r#"{"ram":8,"java_args":"-Xss1M","lain":true}"#).unwrap();
        let old = load(&path);
        assert_eq!(old.theme, crate::theme::Theme::Dark);
        assert_eq!(old.profiles.len(), 3);
        for profile in old.profiles.values() {
            assert_eq!(
                (profile.ram, profile.java_args.as_str()),
                (Some(8), "-Xss1M")
            );
        }
        save(&path, &old).unwrap();
        assert_eq!(load(&path), old);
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
    fn argumen_profil_tidak_bentrok() {
        let mut profile = Profile {
            tuning: Tuning::Smooth,
            java_args: "-Dfoo=bar".into(),
            ..Profile::default()
        };
        let args = profile.args().unwrap();
        assert_eq!(args[0], "-XX:+UseG1GC");
        assert_eq!(args.last().unwrap(), "-Dfoo=bar");
        profile.java_args = "-XX:+UseZGC".into();
        assert_eq!(profile.args().unwrap(), ["-XX:+UseZGC"]);
        profile.java_args = "salah".into();
        assert!(profile.args().is_err());
    }

    #[test]
    fn ram_disarankan_per_profil() {
        let gib = 1u64 << 30;
        assert_eq!(suggested_ram(Variant::HighEnd, Some(gib * 32)), 8);
        assert_eq!(suggested_ram(Variant::Regular, Some(gib * 16)), 6);
        assert_eq!(suggested_ram(Variant::HighEnd, Some(gib * 8)), 4);
        assert_eq!(suggested_ram(Variant::Minimal, Some(gib * 4)), 2);
        assert_eq!(suggested_ram(Variant::Minimal, None), 4);
    }

    #[test]
    fn tanggal_hari_ini_terbaca() {
        let today = today();
        assert_eq!(today.len(), 10);
        assert!(today.as_str() > "2026-12-01", "{today}");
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
