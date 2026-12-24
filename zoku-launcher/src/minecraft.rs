use crate::{account::Game, crash, setup};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

fn java_ok(settings: &str) -> bool {
    let has = |key: &str, value: &str| {
        settings
            .lines()
            .any(|line| line.trim() == format!("{key} = {value}"))
    };
    has("java.specification.version", "21")
        && has("sun.arch.data.model", "64")
        && (has("os.arch", "amd64") || has("os.arch", "x86_64"))
}
/// Java 21 x64 milik sistem (JAVA_HOME atau PATH), bila ada.
pub fn system_java() -> Option<PathBuf> {
    let java = env::var_os("JAVA_HOME")
        .map(|dir| {
            PathBuf::from(dir).join(if cfg!(windows) {
                "bin/java.exe"
            } else {
                "bin/java"
            })
        })
        .unwrap_or_else(|| "java".into());
    check_java(&java).ok().map(|()| java)
}
/// Proses Java tanpa jendela konsol sendiri.
pub fn java_command(java: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(java);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
pub fn check_java(java: &Path) -> Result<()> {
    let check = java_command(java)
        .args(["-XshowSettings:properties", "-version"])
        .output()
        .context("Java 21 tidak bisa dijalankan")?;
    ensure!(
        check.status.success() && java_ok(&String::from_utf8_lossy(&check.stderr)),
        "Diperlukan Java 21 x64"
    );
    Ok(())
}
/// Java sistem, atau yang sudah dipasang launcher.
pub fn java() -> Result<PathBuf> {
    if let Some(java) = system_java() {
        return Ok(java);
    }
    let managed = setup::java_path_in(&setup::home()?);
    check_java(&managed).context("Java 21 belum ada. Pilih Unduh Instance.")?;
    Ok(managed)
}
pub fn scrub(command: &mut Command) {
    for (key, _) in env::vars_os() {
        if key.to_str().is_some_and(|s| {
            s.contains("TOKEN")
                || s.contains("SECRET")
                || s.contains("PASSWORD")
                || s.contains("PRIVATE")
                || s == "DATABASE_URL"
        }) {
            command.env_remove(key);
        }
    }
}
pub fn allowed(item: &Value) -> bool {
    let Some(rules) = item["rules"].as_array() else {
        return true;
    };
    let mut allow = false;
    for rule in rules {
        if !rule["features"].is_null() {
            continue;
        }
        let os = &rule["os"];
        if let Some(name) = os["name"].as_str() {
            if name != env::consts::OS {
                continue;
            }
        }
        if let Some(arch) = os["arch"].as_str() {
            if !matches!(arch, "x86_64" | "amd64") {
                continue;
            }
        }
        if !os["version"].is_null() {
            continue;
        }
        allow = rule["action"] == "allow";
    }
    allow
}
fn args(doc: &Value, kind: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(items) = doc["arguments"][kind].as_array() {
        for item in items {
            if !allowed(item) {
                continue;
            }
            let value = if item.is_string() {
                item
            } else {
                &item["value"]
            };
            if let Some(arg) = value.as_str() {
                out.push(arg.to_string())
            }
            if let Some(items) = value.as_array() {
                out.extend(items.iter().filter_map(Value::as_str).map(str::to_owned))
            }
        }
    }
    out
}
fn path_str(p: &Path) -> Result<&str> {
    p.to_str().context("Jalur bukan UTF-8")
}

fn java_path(path: &Path) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};

        // Java cannot load JARs from verbatim drive or UNC classpath entries.
        if let Some(Component::Prefix(prefix)) = canonical.components().next() {
            match prefix.kind() {
                Prefix::VerbatimDisk(_) => return Ok(PathBuf::from(&path_str(&canonical)?[4..])),
                Prefix::VerbatimUNC(..) => {
                    return Ok(PathBuf::from(format!(r"\\{}", &path_str(&canonical)?[8..])));
                }
                _ => {}
            }
        }
    }
    Ok(canonical)
}

pub fn play(root: &Path, player: &Game, ram: u8, extra: &[String]) -> Result<()> {
    ensure!((2..=16).contains(&ram), "Batas memori tidak valid");
    let java = java()?;
    let home =
        java_path(&setup::home()?).context("Minecraft belum dipasang. Pilih Unduh Instance.")?;
    let game = java_path(&root.join("game"))?;
    let read = |id: &str| -> Result<Value> {
        Ok(serde_json::from_slice(
            &fs::read(home.join(format!("versions/{id}/{id}.json")))
                .context("Metadata Minecraft atau NeoForge belum tersedia")?,
        )?)
    };
    let loader_id = "neoforge-21.1.268";
    let vanilla = read("1.21.1")?;
    let loader = read(loader_id)?;
    ensure!(
        loader["inheritsFrom"] == "1.21.1"
            && loader["id"] == loader_id
            && vanilla["id"] == "1.21.1",
        "Versi NeoForge tidak sesuai"
    );
    let libs = home.join("libraries");
    let assets = home.join("assets");
    let natives = game.join("natives");
    fs::create_dir_all(&natives)?;
    let index = vanilla["assetIndex"]["id"]
        .as_str()
        .context("Indeks aset kosong")?;
    ensure!(
        assets.join(format!("indexes/{index}.json")).is_file(),
        "Instal aset Minecraft 1.21.1 dahulu"
    );
    let mut seen = HashSet::new();
    let mut paths = vec![];
    for doc in [&loader, &vanilla] {
        for lib in doc["libraries"]
            .as_array()
            .context("Metadata pustaka hilang")?
        {
            if !allowed(lib) {
                continue;
            }
            let name = lib["name"].as_str().context("Pustaka tanpa nama")?;
            let parts: Vec<_> = name.split(':').collect();
            ensure!(parts.len() >= 3, "Koordinat pustaka salah");
            let suffix = parts.get(3).map(|v| format!("-{v}")).unwrap_or_default();
            if !seen.insert((parts[0], parts[1], suffix.clone())) {
                continue;
            }
            let default = format!(
                "{}/{}/{}/{}-{}{}.jar",
                parts[0].replace('.', "/"),
                parts[1],
                parts[2],
                parts[1],
                parts[2],
                suffix
            );
            let file = libs.join(
                lib["downloads"]["artifact"]["path"]
                    .as_str()
                    .unwrap_or(&default),
            );
            ensure!(file.is_file(), "Pustaka belum dipasang: {name}");
            paths.push(file);
        }
    }
    let jar = home.join("versions/1.21.1/1.21.1.jar");
    ensure!(jar.is_file(), "Minecraft 1.21.1 belum dipasang");
    // NeoForge loads the patched client through its production client provider.
    // The vanilla client on the classpath would export the same packages twice.
    let cp = env::join_paths(paths)?
        .into_string()
        .map_err(|_| anyhow::anyhow!("Classpath tidak valid"))?;
    let mut command = java_command(&java);
    // Keluaran Java disimpan supaya penyebab crash bisa dibaca.
    let output = game.join(crash::OUTPUT);
    fs::create_dir_all(game.join("logs"))?;
    let file = fs::File::create(&output).context("Log game tidak bisa ditulis")?;
    command
        .current_dir(&game)
        .stdout(Stdio::from(file.try_clone()?))
        .stderr(Stdio::from(file));
    scrub(&mut command);
    command.arg(format!("-Xmx{ram}G"));
    let jvm = args(&vanilla, "jvm")
        .into_iter()
        .chain(args(&loader, "jvm"))
        .map(|arg| (arg, true));
    // Argumen pemain diteruskan apa adanya, setelah argumen bawaan.
    let extra = extra.iter().map(|arg| (arg.clone(), false));
    let rest = [loader["mainClass"]
        .as_str()
        .context("Main class tidak ada")?
        .to_string()]
    .into_iter()
    .chain(args(&vanilla, "game"))
    .chain(args(&loader, "game"))
    .map(|arg| (arg, true));
    for (mut arg, template) in jvm.chain(extra).chain(rest) {
        if !template {
            command.arg(arg);
            continue;
        }
        for (key, value) in [
            ("library_directory", path_str(&libs)?),
            ("classpath_separator", if cfg!(windows) { ";" } else { ":" }),
            ("classpath", &cp),
            ("natives_directory", path_str(&natives)?),
            ("launcher_name", "ZokuLauncher"),
            ("launcher_version", env!("CARGO_PKG_VERSION")),
            ("auth_player_name", &player.name),
            ("auth_uuid", &player.uuid),
            ("auth_access_token", player.access.as_deref().unwrap_or("0")),
            (
                "user_type",
                if player.access.is_some() {
                    "msa"
                } else {
                    "legacy"
                },
            ),
            ("version_name", loader_id),
            ("game_directory", path_str(&game)?),
            ("assets_root", path_str(&assets)?),
            ("assets_index_name", index),
            ("version_type", "release"),
            ("clientid", ""),
            ("auth_xuid", ""),
            ("user_properties", "{}"),
        ] {
            arg = arg.replace(&format!("\u{24}{{{key}}}"), value);
        }
        ensure!(
            !arg.contains("\u{24}{"),
            "Metadata memerlukan parameter yang belum didukung"
        );
        command.arg(arg);
    }
    let started = SystemTime::now();
    let status = command.status().context("Gagal memulai Java")?;
    match crash::inspect(&game, &libs, started, status.code()) {
        Some(found) => Err(crash::Crashed(found).into()),
        None => Ok(()),
    }
}

#[test]
fn java_version() {
    let v = "java.specification.version = 21\nsun.arch.data.model = 64\nos.arch = amd64";
    assert!(java_ok(v));
    assert!(!java_ok(&v.replace("21", "17")));
    assert!(!java_ok(&v.replace("amd64", "aarch64")));
}

#[test]
#[ignore = "requires the F3 Java probe"]
fn process_probe() -> Result<()> {
    let root = tempfile::tempdir()?;
    let game = root.path().join("game");
    fs::create_dir(&game)?;
    play(
        root.path(),
        &Game::offline("Steve")?,
        4,
        &["-Dzoku.uji=${apa adanya}".into()],
    )?;
    assert_eq!(fs::read_to_string(game.join("result"))?, "Steve");
    Ok(())
}
