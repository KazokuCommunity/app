//! Membaca log dan laporan crash, lalu menjelaskan penyebabnya dengan bahasa biasa.
use crate::lang::{t, tr};
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Keluaran Java yang ditangkap launcher, relatif terhadap folder game.
pub const OUTPUT: &str = "logs/launcher-output.log";

#[derive(Clone, Debug)]
pub struct Crash {
    pub cause: String,
    pub advice: String,
    /// Nama berkas atau ID mod yang muncul di jejak galat.
    pub suspects: Vec<String>,
    pub excerpt: Vec<String>,
    pub report: Option<PathBuf>,
}

/// Galat yang membawa penjelasan crash dari proses game ke antarmuka.
#[derive(Debug)]
pub struct Crashed(pub Crash);
impl std::fmt::Display for Crashed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&tr!(
            "Minecraft stopped: {}",
            "Minecraft berhenti: {}",
            self.0.cause
        ))
    }
}
impl std::error::Error for Crashed {}

/// Baris log tanpa kode warna terminal dan tanpa token akun.
pub fn clean(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
        } else if c == '\t' || !c.is_control() {
            out.push(c);
        }
    }
    const FLAG: &str = "--accessToken";
    if let Some(at) = out.find(FLAG) {
        let rest = &out[at + FLAG.len()..];
        let value = rest.trim_start_matches([',', ' ', '=']);
        let start = out.len() - value.len();
        let len = value.find([',', ' ', ']']).unwrap_or(value.len());
        if len > 0 {
            out.replace_range(start..start + len, "***");
        }
    }
    out
}

/// Paling banyak `size` byte terakhir sebuah berkas.
pub fn last_bytes(path: &Path, size: u64) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(size)))?;
    let mut bytes = Vec::new();
    file.take(size).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Paling banyak `lines` baris terakhir sebuah berkas.
pub fn tail(path: &Path, lines: usize) -> Vec<String> {
    let Ok(bytes) = last_bytes(path, 1 << 20) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..]
        .iter()
        .map(|line| clean(line).chars().take(600).collect())
        .collect()
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

/// Log yang paling baru ditulis di folder game.
pub fn newest_log(game: &Path) -> Option<PathBuf> {
    [game.join("logs/latest.log"), game.join(OUTPUT)]
        .into_iter()
        .filter_map(|path| Some((modified(&path)?, path)))
        .max_by_key(|(time, _)| *time)
        .map(|(_, path)| path)
}

/// Laporan crash Minecraft atau Java yang ditulis sejak game dijalankan.
fn new_report(game: &Path, since: SystemTime) -> Option<PathBuf> {
    let files = |dir: PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten();
    files(game.join("crash-reports"))
        .chain(files(game.to_path_buf()).filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("hs_err_pid")
        }))
        .filter_map(|entry| Some((modified(&entry.path())?, entry.path())))
        .filter(|(time, _)| *time >= since)
        .max_by_key(|(time, _)| *time)
        .map(|(_, path)| path)
}

/// Teks yang dicari, penyebab, dan saran. Urutannya dari yang paling pasti.
type Pair = (&'static str, &'static str);
const RULES: &[(&[&str], Pair, Pair)] = &[
    (
        &[
            "Could not reserve enough space",
            "insufficient memory for the Java",
        ],
        (
            "Minecraft asked for more memory than is available",
            "Memori yang diminta lebih besar dari yang tersedia",
        ),
        (
            "Lower Game memory in Profile settings or close other apps, then try again.",
            "Turunkan Memori game di Pengaturan profil atau tutup aplikasi lain, lalu coba lagi.",
        ),
    ),
    (
        &["OutOfMemoryError"],
        (
            "Minecraft ran out of memory",
            "Memori untuk Minecraft habis",
        ),
        (
            "Raise Game memory in Profile settings, for example to 4–6 GB, and close other apps.",
            "Naikkan Memori game di Pengaturan profil, misalnya ke 4–6 GB, dan tutup aplikasi lain.",
        ),
    ),
    (
        &[
            "Unrecognized VM option",
            "Unrecognized option",
            "Could not create the Java Virtual Machine",
        ],
        (
            "Java didn't recognize an argument",
            "Argumen Java tidak dikenali",
        ),
        (
            "Clear or fix the Java arguments in Profile settings.",
            "Kosongkan atau perbaiki Argumen Java di Pengaturan profil.",
        ),
    ),
    (
        &[
            "mandatory dependencies",
            "MissingModsException",
            "is not installed",
        ],
        (
            "A mod needs another mod that is missing or has the wrong version",
            "Ada mod yang membutuhkan mod lain yang belum ada atau versinya tidak cocok",
        ),
        (
            "Install the mod named below from the Library, or turn off the mod that needs it.",
            "Pasang mod yang disebut di bawah lewat Pustaka, atau matikan mod yang memintanya.",
        ),
    ),
    (
        &[
            "duplicate mods",
            "Duplicate mods",
            "DuplicateModsFoundException",
        ],
        (
            "The same mod is installed twice",
            "Ada mod yang sama terpasang dua kali",
        ),
        (
            "Remove one of them on the Installed page.",
            "Hapus salah satu di halaman Terpasang.",
        ),
    ),
    (
        &[
            "MixinTransformerError",
            "MixinApplyError",
            "InvalidMixinException",
            "Mixin apply failed",
        ],
        (
            "A mod isn't compatible with this game version or with another mod",
            "Ada mod yang tidak cocok dengan versi game atau mod lain",
        ),
        (
            "Turn off the extra mods you installed recently, then try again.",
            "Matikan mod tambahan yang baru dipasang, lalu coba lagi.",
        ),
    ),
    (
        &["UnsupportedClassVersionError"],
        (
            "One of the mods needs a different Java version",
            "Versi Java tidak cocok dengan salah satu mod",
        ),
        (
            "Turn off the extra mods you installed recently. The launcher uses Java 21.",
            "Matikan mod tambahan yang baru dipasang. Launcher memakai Java 21.",
        ),
    ),
    (
        &[
            "GLFW error",
            "support OpenGL",
            "Pixel format not accelerated",
            "nvoglv64.dll",
            "atio6axx.dll",
            "ig9icd64.dll",
        ],
        (
            "There's a problem with the graphics driver",
            "Masalah pada driver grafis",
        ),
        (
            "Update your graphics driver, then restart the computer.",
            "Perbarui driver kartu grafis, lalu nyalakan ulang komputer.",
        ),
    ),
    (
        &[
            "zip END header not found",
            "invalid CEN header",
            "ZipException",
        ],
        ("A file is damaged", "Ada berkas yang rusak"),
        (
            "Run Verify files in Profile settings. If the file belongs to an extra mod, remove it and install it again.",
            "Jalankan Verifikasi berkas di Pengaturan profil. Bila berasal dari mod tambahan, hapus lalu pasang lagi.",
        ),
    ),
    (
        &[
            "NoClassDefFoundError",
            "NoSuchMethodError",
            "NoSuchFieldError",
            "ClassNotFoundException: net.minecraft",
        ],
        (
            "A mod isn't compatible with this game version or with another mod",
            "Ada mod yang tidak cocok dengan versi game atau mod lain",
        ),
        (
            "Turn off the extra mods you installed recently, then try again.",
            "Matikan mod tambahan yang baru dipasang, lalu coba lagi.",
        ),
    ),
    (
        &["ModLoadingException", "LoadingFailedException"],
        (
            "One of the mods failed to load",
            "Salah satu mod gagal dimuat",
        ),
        (
            "Turn off the extra mods you installed recently, then try again.",
            "Matikan mod tambahan yang baru dipasang, lalu coba lagi.",
        ),
    ),
    (
        &["fatal error has been detected by the Java Runtime"],
        ("Java stopped suddenly", "Java berhenti mendadak"),
        (
            "Update your graphics driver and try again. If it keeps happening, send the log to an admin.",
            "Perbarui driver kartu grafis dan coba lagi. Bila terulang, kirim log ke admin.",
        ),
    ),
];

/// Nama jar di baris jejak galat dan "Mod File:", tanpa jar bawaan game.
fn suspects(lines: &[String], libraries: &Path) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in lines {
        // "Mod ID: 'balm', Requested by: 'waystones', ..."
        let quoted = |after: &str| line.split_once(after)?.1.split('\'').next();
        if let (Some(id), Some(by)) = (quoted("Mod ID: '"), quoted("Requested by: '")) {
            found.push(tr!("{by} needs {id}", "{by} membutuhkan {id}"));
            continue;
        }
        let trace =
            line.trim_start().starts_with("at ") || line.to_ascii_lowercase().contains("mod file:");
        if !trace {
            continue;
        }
        for part in line.split(['[', ']', '/', '\\', ' ', '%', '!', '~', '(', ')', '#']) {
            if part.ends_with(".jar") {
                found.push(part.to_string());
            }
        }
    }
    let mut unique = Vec::new();
    for name in found {
        if !unique.contains(&name) {
            unique.push(name);
        }
    }
    if unique.iter().any(|name| name.ends_with(".jar")) {
        let mut game = std::collections::HashSet::new();
        let mut folders = vec![libraries.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    game.insert(entry.file_name().to_string_lossy().into_owned());
                }
            }
        }
        unique.retain(|name| !game.contains(name));
    }
    unique.truncate(4);
    unique
}

/// `None` bila game ditutup dengan wajar.
pub fn inspect(
    game: &Path,
    libraries: &Path,
    since: SystemTime,
    code: Option<i32>,
) -> Option<Crash> {
    let report = new_report(game, since);
    if code == Some(0) && report.is_none() {
        return None;
    }
    // Laporan crash dipotong sebelum rincian sistem, yang memuat daftar semua mod.
    let mut reported: Vec<String> = report
        .as_deref()
        .map(|path| tail(path, 4000))
        .unwrap_or_default();
    if let Some(end) = reported
        .iter()
        .position(|l| l.contains("-- System Details --"))
    {
        reported.truncate(end);
    }
    let mut lines = reported.clone();
    // Batas tiap sumber, supaya kutipan tidak menyambung ke berkas lain.
    let mut ends = vec![lines.len()];
    for path in [game.join(OUTPUT), game.join("logs/latest.log")] {
        if modified(&path).is_some_and(|time| time >= since) {
            lines.extend(tail(&path, 400));
            ends.push(lines.len());
        }
    }
    let rule = RULES.iter().find_map(|(needles, cause, advice)| {
        let at = lines
            .iter()
            .position(|line| needles.iter().any(|needle| line.contains(needle)))?;
        Some((at, t(cause.0, cause.1), t(advice.0, advice.1)))
    });
    let description = reported
        .iter()
        .find_map(|line| line.strip_prefix("Description: "));
    let exception = |line: &String| {
        !line.trim_start().starts_with("at ")
            && (line.contains("Exception") || line.contains("Error") || line.contains("/FATAL]"))
    };
    // Laporan NeoForge menjelaskan masalah tiap mod di bagiannya sendiri.
    let issue = reported
        .iter()
        .position(|line| line.starts_with("-- Mod loading issue"));
    let start = match rule {
        _ if issue.is_some() => issue,
        Some((at, ..)) => Some(at),
        None if description.is_some() => reported.iter().position(|line| {
            !line.starts_with("//") && !line.starts_with("----") && exception(line)
        }),
        None => lines.iter().rposition(exception),
    };
    let from = start.unwrap_or_else(|| lines.len().saturating_sub(8));
    let end = ends.iter().find(|end| **end > from).copied();
    let excerpt = &lines[from..end.unwrap_or(from).min(from + 8)];
    let (cause, advice) = match rule {
        Some((_, cause, advice)) => (cause.to_string(), advice),
        None => (
            match description {
                Some(description) => format!("Minecraft crash: {description}"),
                None => tr!(
                    "The cause isn't recognized yet (code {})",
                    "Penyebabnya belum dikenali (kode {})",
                    code.map_or("?".into(), |code| code.to_string())
                ),
            },
            t(
                "Open the log to see the error. If you have extra mods, turn them off first, then try again.",
                "Buka log untuk melihat baris galatnya. Bila ada mod tambahan, matikan dulu lalu coba lagi.",
            ),
        ),
    };
    Some(Crash {
        cause,
        advice: advice.to_string(),
        suspects: suspects(&lines, libraries),
        excerpt: excerpt.to_vec(),
        report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};

    fn game(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }
    fn before() -> SystemTime {
        SystemTime::now() - Duration::from_secs(60)
    }
    fn crash(output: &str) -> Crash {
        let dir = game(&[
            (OUTPUT, output),
            ("libraries/a/client-1.21.1-srg.jar", ""),
            ("libraries/b/neoforge-21.1.268-universal.jar", ""),
        ]);
        inspect(dir.path(), &dir.path().join("libraries"), before(), Some(1)).unwrap()
    }

    #[test]
    fn penyebab_umum_dikenali() {
        for (log, cause) in [
            ("java.lang.OutOfMemoryError: Java heap space", "Memori"),
            (
                "Error occurred during initialization of VM\nCould not reserve enough space for 16777216KB object heap",
                "Memori",
            ),
            (
                "Unrecognized VM option 'UseZGCx'\nError: Could not create the Java Virtual Machine.",
                "Argumen Java",
            ),
            (
                "[main/ERROR]: Missing or unsupported mandatory dependencies:",
                "membutuhkan mod lain",
            ),
            (
                "net.neoforged.fml.ModLoadingException: Found duplicate mods",
                "dua kali",
            ),
            (
                "org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: x",
                "tidak cocok",
            ),
            (
                "java.lang.UnsupportedClassVersionError: Foo has been compiled by",
                "Versi Java",
            ),
            (
                "[Render thread/ERROR]: GLFW error 65542: WGL: The driver does not appear to support OpenGL",
                "grafis",
            ),
            (
                "java.util.zip.ZipException: zip END header not found",
                "rusak",
            ),
            ("sesuatu yang aneh", "belum dikenali"),
        ] {
            let found = crash(log);
            assert!(found.cause.contains(cause), "{log} -> {}", found.cause);
            assert!(!found.advice.is_empty());
        }
    }

    #[test]
    fn mod_yang_kurang_dan_yang_dicurigai_disebut() {
        let found = crash(
            "Missing or unsupported mandatory dependencies:\n\tMod ID: 'balm', Requested by: 'waystones', Expected range: '[21,)', Actual version: '[MISSING]'",
        );
        assert_eq!(found.suspects, ["waystones membutuhkan balm"]);

        let found = crash(
            "java.lang.NullPointerException: boom\n\tat a.B.c(B.java:1) ~[sodium-neoforge-0.8.15+mc1.21.1.jar%23120!/:?]\n\tat d.E.f(E.java:2) ~[client-1.21.1-srg.jar%23188!/:?]\n\tat g.H.i(H.java:3) ~[neoforge-21.1.268-universal.jar%2390!/:?]",
        );
        assert_eq!(found.suspects, ["sodium-neoforge-0.8.15+mc1.21.1.jar"]);
        assert!(found.excerpt[0].contains("NullPointerException"));
    }

    #[test]
    fn laporan_crash_dipakai_dan_yang_lama_diabaikan() {
        let report = "---- Minecraft Crash Report ----\nDescription: Rendering overlay\n\njava.lang.IllegalStateException: rusak parah\n\tat x.Y.z(Y.java:1)";
        let dir = game(&[("crash-reports/crash-client.txt", report)]);
        // Keluar dengan kode 0 tetapi ada laporan baru: tetap dianggap crash.
        let found = inspect(dir.path(), dir.path(), before(), Some(0)).unwrap();
        assert!(found.cause.contains("Rendering overlay"), "{}", found.cause);
        assert!(found.report.unwrap().ends_with("crash-client.txt"));
        assert!(found.excerpt.iter().any(|l| l.contains("rusak parah")));

        let later = SystemTime::now() + Duration::from_secs(60);
        assert!(inspect(dir.path(), dir.path(), later, Some(0)).is_none());
        assert!(
            inspect(
                game(&[(OUTPUT, "Stopping!")]).path(),
                dir.path(),
                before(),
                Some(0)
            )
            .is_none()
        );
    }

    #[test]
    fn kutipan_tidak_menyambung_ke_berkas_lain() {
        let dir = game(&[
            (OUTPUT, "awal\nUnrecognized VM option 'x'"),
            ("logs/latest.log", "baris lain yang tidak berhubungan"),
        ]);
        let found = inspect(dir.path(), dir.path(), before(), Some(1)).unwrap();
        assert_eq!(found.excerpt, ["Unrecognized VM option 'x'"]);
    }

    #[test]
    fn laporan_neoforge_asli_dikutip_dari_masalah_modnya() {
        // Bentuk laporan NeoForge 21.1.268 saat mod yang dibutuhkan tidak ada.
        let report = "---- Minecraft Crash Report ----\nDescription: Mod loading failures have occurred; consult the issue messages for more details\n\nnet.neoforged.neoforge.logging.CrashReportExtender$ModLoadingCrashException: Mod loading has failed\n\n-- Mod loading issue for: ujicrash --\nDetails:\n\tMod file: /C:/x/game/mods/ujicrash-1.0.0.jar\n\tFailure message: Mod ujicrash requires balm 21 or above\n\t\tCurrently, balm is not installed\n\n-- System Details --\nDetails:\n\tMod List: lain.jar";
        let dir = game(&[("crash-reports/crash-fml.txt", report)]);
        let found = inspect(dir.path(), dir.path(), before(), Some(0)).unwrap();
        assert!(
            found.cause.contains("membutuhkan mod lain"),
            "{}",
            found.cause
        );
        assert_eq!(found.suspects, ["ujicrash-1.0.0.jar"]);
        assert!(found.excerpt[0].contains("Mod loading issue for: ujicrash"));
        assert!(
            found
                .excerpt
                .iter()
                .any(|l| l.contains("balm is not installed"))
        );
    }

    #[test]
    fn baris_dibersihkan_dan_dipotong() {
        assert_eq!(clean("\u{1b}[31mgalat\u{1b}[m"), "galat");
        assert_eq!(
            clean("args [--accessToken, rahasia123, --userType, msa]"),
            "args [--accessToken, ***, --userType, msa]"
        );
        assert_eq!(
            clean("--accessToken rahasia123 --x"),
            "--accessToken *** --x"
        );
        let dir = game(&[("logs/latest.log", "a\nb\nc\n")]);
        let path = newest_log(dir.path()).unwrap();
        assert_eq!(tail(&path, 2), ["b", "c"]);
        assert!(tail(&dir.path().join("tidak-ada"), 2).is_empty());
    }
}
