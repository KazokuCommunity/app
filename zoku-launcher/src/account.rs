use crate::lang::{t, tr};
use crate::problem::Problem;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use url::Url;

/// Satu agen untuk semua permintaan, supaya sambungan HTTPS yang sudah terbuka dipakai lagi.
pub fn agent() -> ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT
        .get_or_init(|| {
            ureq::AgentBuilder::new()
                .redirects(0)
                .timeout(Duration::from_secs(60))
                .max_idle_connections_per_host(8)
                .build()
        })
        .clone()
}
fn response(r: Result<ureq::Response, ureq::Error>) -> Result<Value> {
    match r {
        Ok(res) => Ok(res.into_json()?),
        Err(ureq::Error::Status(code, _)) => {
            bail!(
                "{}",
                tr!(
                    "HTTP {code}. Check your session, access, and the active release.",
                    "HTTP {code}. Periksa sesi, hak akses dan rilis aktif."
                )
            )
        }
        Err(_) => bail!(t(
            "Connection failed. Try again.",
            "Koneksi gagal. Coba lagi."
        )),
    }
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().filter(|s| !s.is_empty()).context(t(
        "The identity response is incomplete",
        "Respons identitas tidak lengkap",
    ))
}
#[derive(Clone)]
pub struct Client {
    token: String,
    pub name: String,
    pub support: bool,
    pub id: String,
}
impl Client {
    /// Pemain tanpa ZokuAccount: unduhan modpack terbuka, jadi tidak ada token.
    pub fn public() -> Self {
        Self {
            token: String::new(),
            name: String::new(),
            support: false,
            id: String::new(),
        }
    }
    fn authorize(&self, req: ureq::Request) -> ureq::Request {
        if self.token.is_empty() {
            req
        } else {
            req.set("Authorization", &format!("Bearer {}", self.token))
        }
    }
    pub fn get(&self, path: &str) -> Result<ureq::Request> {
        Ok(self.authorize(agent().get(&format!("{}{path}", origin()?))))
    }

    pub fn api(&self, path: &str, body: Option<Value>) -> Result<Value> {
        let url = format!("{}/api/v1/{path}", origin()?);
        let http = agent();
        let req = self.authorize(http.request(if body.is_some() { "POST" } else { "GET" }, &url));
        let data = response(if let Some(value) = body {
            req.send_json(value)
        } else {
            req.call()
        })?;
        Ok(data["data"].clone())
    }
    pub fn revoke(&self) -> Result<()> {
        agent()
            .post(&format!("{}/api/v1/auth/logout", origin()?))
            .set("Authorization", &format!("Bearer {}", self.token))
            .call()?;
        Ok(())
    }
    pub fn login(stop: &AtomicBool, report: impl Fn(String)) -> Result<Self> {
        let http = agent();
        let api = origin()?;
        let endpoint = format!("{api}/api/v1/auth/token");
        let d = response(
            http.post(&format!("{api}/api/v1/auth/device"))
                .send_form(&[("client_id", "launcher")]),
        )?;
        let uri = text(&d, "verification_uri")?;
        let link = Url::parse(uri)?;
        ensure!(
            (link.scheme() == "https"
                || (api.starts_with("http://127.0.0.1:")
                    && link.origin().ascii_serialization() == "http://localhost:5173"))
                && link.path() == "/auth/device"
                && link.username().is_empty()
                && link.password().is_none()
                && link.query().is_none()
                && link.fragment().is_none(),
            t(
                "The ZokuAccount verification address is not safe",
                "Alamat verifikasi ZokuAccount tidak aman"
            )
        );
        report(tr!(
            "Enter code {} at {uri}",
            "Masukkan kode {} di {uri}",
            text(&d, "user_code")?
        ));
        #[cfg(not(test))]
        let _ = open::that(uri);
        let mut interval = d["interval"].as_u64().unwrap_or(5).clamp(1, 60);
        let expiry =
            Instant::now() + Duration::from_secs(d["expires_in"].as_u64().unwrap_or(300).min(900));
        while Instant::now() < expiry {
            for _ in 0..interval * 4 {
                ensure!(
                    !stop.load(Ordering::Relaxed),
                    t("Sign-in cancelled", "Login dibatalkan")
                );
                thread::sleep(Duration::from_millis(250));
            }
            let res = http.post(&endpoint).send_form(&[
                ("client_id", "launcher"),
                ("device_code", text(&d, "device_code")?),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ]);
            if let Err(ureq::Error::Status(400, reply)) = res {
                let error: Value = reply.into_json()?;
                match error["error"].as_str() {
                    Some("authorization_pending") => continue,
                    Some("slow_down") => {
                        interval += 5;
                        continue;
                    }
                    _ => bail!(t(
                        "Sign-in was rejected or has expired",
                        "Login ditolak atau kedaluwarsa"
                    )),
                }
            }
            let token = response(res)?;
            let mut result = Self {
                token: text(&token, "access_token")?.into(),
                name: String::new(),
                support: false,
                id: String::new(),
            };
            let profile = result.api("me", None).context(t(
                "ZokuAccount session is not available",
                "Sesi ZokuAccount tidak tersedia",
            ))?;
            result.id = text(&profile, "account_id")?.into();
            result.name = text(&profile, "display_name")?.into();
            result.support = profile["support_active"].as_bool().unwrap_or(false);
            return Ok(result);
        }
        bail!(t("The code has expired", "Kode kedaluwarsa"))
    }
}

/// ID publik aplikasi Microsoft: dari lingkungan (lab) atau ditanam saat build installer.
fn microsoft_id(runtime: Option<String>, built: Option<&str>) -> Option<String> {
    runtime
        .or_else(|| built.map(str::to_owned))
        .filter(|id| !id.is_empty())
}

#[derive(Clone)]
pub struct Game {
    pub name: String,
    pub uuid: String,
    /// Akun Microsoft; `false` berarti nama offline.
    pub microsoft: bool,
    pub access: Option<String>,
    /// Token Minecraft berlaku sekitar 24 jam.
    pub until: Option<Instant>,
    /// Pengganti kata sandi untuk masuk lagi. Hanya disimpan di penyimpanan rahasia sistem.
    pub refresh: Option<String>,
}
impl std::fmt::Debug for Game {
    // Token tidak pernah ikut tertulis di log atau pesan tes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Game({}, microsoft: {})", self.name, self.microsoft)
    }
}
pub fn name_rule() -> &'static str {
    t(
        "Names must be 3–16 letters, numbers, or _",
        "Nama harus 3–16 huruf, angka, atau _",
    )
}
pub fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Alamat layanan login; diganti server tiruan saat diuji.
struct Login {
    microsoft: &'static str,
    xbox: &'static str,
    xsts: &'static str,
    minecraft: &'static str,
}
const LOGIN: Login = Login {
    microsoft: "https://login.microsoftonline.com/consumers/oauth2/v2.0",
    xbox: "https://user.auth.xboxlive.com",
    xsts: "https://xsts.auth.xboxlive.com",
    minecraft: "https://api.minecraftservices.com",
};
const SCOPE: &str = "XboxLive.signin offline_access";
fn failed() -> &'static str {
    t("Microsoft sign-in failed", "Login Microsoft gagal")
}

/// Jawaban HTTP apa adanya, supaya tiap langkah bisa menjelaskan penolakannya.
fn send(reply: Result<ureq::Response, ureq::Error>) -> Result<(u16, Value)> {
    let res = match reply {
        Ok(res) | Err(ureq::Error::Status(_, res)) => res,
        Err(ureq::Error::Transport(e)) => {
            return Err(Problem::new(
                t("No connection", "Tidak ada koneksi"),
                t("Microsoft's sign-in service can't be reached. Check your internet connection, then try again.", "Layanan login Microsoft tidak bisa dihubungi. Periksa internet, lalu coba lagi."),
            )
            .technical(e.kind().to_string())
            .into());
        }
    };
    let status = res.status();
    let body = res.into_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&body).unwrap_or(Value::Null)))
}

/// Penolakan Xbox Live menurut kode XErr.
fn xbox_problem(status: u16, reply: &Value) -> Problem {
    let code = reply["XErr"].as_u64().unwrap_or(0);
    let problem = match code {
        2_148_916_233 => Problem::new(
            t("This account has no Xbox profile", "Akun belum punya profil Xbox"),
            t("Create a free Xbox profile with the same Microsoft account, then sign in again.", "Buat profil Xbox gratis dengan akun Microsoft yang sama, lalu login lagi."),
        )
        .link(t("Create Xbox profile", "Buat profil Xbox"), "https://www.xbox.com/live"),
        2_148_916_235 => Problem::new(
            t("Xbox Live isn't available in this account's country", "Xbox Live tidak tersedia di negara akun ini"),
            t("Check the country listed on your Microsoft account.", "Periksa negara yang tercantum di akun Microsoft Anda."),
        )
        .link(t("Open Microsoft account", "Buka akun Microsoft"), "https://account.microsoft.com/profile"),
        2_148_916_236 | 2_148_916_237 => Problem::new(
            t("This account needs age verification", "Akun perlu verifikasi usia"),
            t("Finish age verification on the Xbox site, then sign in again.", "Selesaikan verifikasi usia di halaman Xbox, lalu login lagi."),
        )
        .link(t("Open Xbox", "Buka Xbox"), "https://www.xbox.com/live"),
        2_148_916_238 => Problem::new(
            t("Child accounts must be in a family", "Akun anak harus masuk keluarga"),
            t("This account is registered as under 18. Ask a parent to add it to Microsoft Family, then sign in again.", "Akun ini terdaftar di bawah 18 tahun. Minta orang tua menambahkannya ke Microsoft Family, lalu login lagi."),
        )
        .link(t("Open Microsoft Family", "Buka Microsoft Family"), "https://family.microsoft.com"),
        2_148_916_227 => Problem::new(
            t("This Xbox account is banned", "Akun Xbox diblokir"),
            t("Xbox Live has suspended this account. See the reason on the Xbox enforcement page.", "Xbox Live menangguhkan akun ini. Lihat alasannya di halaman penegakan Xbox."),
        )
        .link(t("Open Xbox", "Buka Xbox"), "https://enforcement.xbox.com"),
        _ => Problem::new(failed(), t("Xbox Live rejected this account. Try again in a few minutes.", "Xbox Live menolak akun ini. Coba lagi beberapa menit lagi.")),
    };
    problem.technical(format!("Xbox HTTP {status}, XErr {code}"))
}

/// Penolakan layanan Minecraft setelah akun Microsoft dan Xbox diterima.
fn minecraft_problem(status: u16, reply: &Value) -> Problem {
    let reason = ["errorMessage", "error", "path"]
        .iter()
        .filter_map(|key| reply[*key].as_str())
        .collect::<Vec<_>>()
        .join(" · ");
    let problem = match status {
        403 => Problem::new(
            t(
                "Mojang hasn't approved ZokuLauncher yet",
                "ZokuLauncher belum disetujui Mojang",
            ),
            t(
                "Your account is fine. Mojang still has to approve ZokuLauncher before Microsoft sign-in works. For now, play with an offline name.",
                "Akun Anda tidak bermasalah. Mojang masih harus menyetujui ZokuLauncher sebelum login Microsoft bisa dipakai. Sementara ini, mainkan dengan nama offline.",
            ),
        ),
        429 => Problem::new(
            t(
                "Too many sign-in attempts",
                "Terlalu banyak percobaan login",
            ),
            t(
                "Mojang is limiting sign-ins for now. Wait a few minutes, then try again.",
                "Mojang membatasi login untuk sementara. Tunggu beberapa menit, lalu coba lagi.",
            ),
        ),
        500.. => Problem::new(
            t(
                "Minecraft services are having problems",
                "Layanan Minecraft sedang terganggu",
            ),
            t(
                "The problem is at Mojang, not on your computer. Try again later.",
                "Gangguan ada di Mojang, bukan di komputer Anda. Coba lagi nanti.",
            ),
        ),
        _ => Problem::new(
            failed(),
            t(
                "Minecraft services rejected this sign-in. Try signing in again.",
                "Layanan Minecraft menolak login ini. Coba login ulang.",
            ),
        ),
    };
    problem.technical(format!("Minecraft HTTP {status} {reason}"))
}

/// Penolakan Microsoft saat menukar kode atau memperbarui sesi.
fn microsoft_problem(status: u16, reply: &Value) -> Problem {
    let code = reply["error"]
        .as_str()
        .unwrap_or(t("no code", "tanpa kode"));
    let problem = match code {
        "invalid_grant" => Problem::new(
            t(
                "Your Microsoft session has ended",
                "Sesi Microsoft berakhir",
            ),
            t(
                "The saved sign-in is no longer valid, for example because the password changed. Sign in once more.",
                "Login yang tersimpan sudah tidak berlaku, misalnya karena kata sandi diganti. Masuk sekali lagi.",
            ),
        ),
        "unauthorized_client" | "invalid_client" => Problem::new(
            t("Microsoft rejected the app", "Aplikasi ditolak Microsoft"),
            t(
                "ZokuLauncher's app settings at Microsoft don't match. Let an admin know.",
                "Pengaturan aplikasi ZokuLauncher di Microsoft tidak cocok. Beri tahu admin.",
            ),
        ),
        _ => Problem::new(
            failed(),
            t(
                "Microsoft rejected this sign-in. Try again.",
                "Microsoft menolak login ini. Coba lagi.",
            ),
        ),
    };
    problem.technical(format!("Microsoft HTTP {status}, {code}"))
}

/// Sesi tersimpan yang ditolak harus dihapus; gangguan jaringan tidak.
pub fn session_ended(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<Problem>()
        .is_some_and(|problem| problem.technical.ends_with("invalid_grant"))
}

impl Game {
    pub fn offline(name: &str) -> Result<Self> {
        ensure!(valid_name(name), name_rule());
        let mut id: [u8; 16] = md5::Md5::digest(format!("OfflinePlayer:{name}")).into();
        id[6] = (id[6] & 15) | 48;
        id[8] = (id[8] & 63) | 128;
        Ok(Self {
            name: name.into(),
            uuid: hex::encode(id),
            microsoft: false,
            access: None,
            until: None,
            refresh: None,
        })
    }
    /// Akun yang tersimpan dari sesi sebelumnya; tokennya diperbarui saat dibutuhkan.
    pub fn remembered(name: &str, uuid: &str) -> Option<Self> {
        let uuid = uuid::Uuid::parse_str(uuid).ok()?.simple().to_string();
        valid_name(name).then(|| Self {
            name: name.into(),
            uuid,
            microsoft: true,
            access: None,
            until: None,
            refresh: None,
        })
    }
    /// Apakah game bisa langsung dijalankan tanpa memperbarui login.
    pub fn fresh(&self) -> bool {
        !self.microsoft
            || self.access.is_some()
                && self
                    .until
                    .is_some_and(|until| until > Instant::now() + Duration::from_secs(1800))
    }
    pub fn microsoft(stop: &AtomicBool) -> Result<Self> {
        let id = microsoft_id(
            env::var("MICROSOFT_CLIENT_ID").ok(),
            option_env!("MICROSOFT_CLIENT_ID"),
        )
        .context(t(
            "Kazoku's Microsoft app isn't registered yet",
            "Aplikasi Microsoft Kazoku belum didaftarkan",
        ))?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let redirect = format!(
            "http://localhost:{}/callback",
            listener.local_addr()?.port()
        );
        let state = uuid::Uuid::new_v4().simple().to_string();
        let verifier = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = Url::parse(&format!("{}/authorize", LOGIN.microsoft))?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", SCOPE),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("prompt", "select_account"),
        ]);
        open::that(url.as_str()).map_err(|_| {
            Problem::new(
                t("Couldn't open a browser", "Browser tidak bisa dibuka"),
                t(
                    "Set a default browser in your Windows or Linux settings, then try again.",
                    "Atur browser bawaan di setelan Windows atau Linux, lalu coba lagi.",
                ),
            )
        })?;
        let code = callback(&listener, &state, stop)?;
        LOGIN.exchange(&[
            ("client_id", &id),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("grant_type", "authorization_code"),
            ("code_verifier", &verifier),
        ])
    }
    /// Masuk lagi tanpa browser memakai sesi yang tersimpan.
    pub fn resume(refresh: &str) -> Result<Self> {
        let id = microsoft_id(
            env::var("MICROSOFT_CLIENT_ID").ok(),
            option_env!("MICROSOFT_CLIENT_ID"),
        )
        .context(t(
            "Kazoku's Microsoft app isn't registered yet",
            "Aplikasi Microsoft Kazoku belum didaftarkan",
        ))?;
        LOGIN.renew(&id, refresh)
    }
}

/// Halaman yang dilihat pemain di browser setelah login.
fn callback_page(title: &str, text: &str) -> String {
    let body = format!(
        "<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title><body style=\"margin:0;display:grid;place-content:center;min-height:100vh;background:#15111a;color:#f7ecee;font:18px/1.5 'Segoe UI',sans-serif;text-align:center\"><h1 style=\"margin:0;font-size:28px\">{title}</h1><p style=\"color:#bfb0be\">{text}</p></body></html>",
        if crate::lang::indonesian() {
            "id"
        } else {
            "en"
        }
    );
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Menunggu browser kembali ke komputer ini membawa kode login.
fn callback(listener: &TcpListener, state: &str, stop: &AtomicBool) -> Result<String> {
    let until = Instant::now() + Duration::from_secs(300);
    loop {
        ensure!(
            !stop.load(Ordering::Relaxed),
            t("Sign-in cancelled", "Login dibatalkan")
        );
        if Instant::now() >= until {
            return Err(Problem::new(
                t("Sign-in wasn't finished", "Login belum selesai"),
                t(
                    "The launcher waited 5 minutes. Press Sign in with Microsoft to try again.",
                    "Launcher sudah menunggu 5 menit. Tekan Masuk Microsoft untuk mencoba lagi.",
                ),
            )
            .into());
        }
        let (mut stream, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut line = String::new();
        use std::io::Read;
        // Browser kadang membuka sambungan cadangan yang tidak mengirim apa-apa.
        if BufReader::new((&stream).take(8192))
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let Some(path) = line
            .strip_prefix("GET ")
            .and_then(|v| v.split_whitespace().next())
        else {
            continue;
        };
        let Ok(uri) = Url::parse(&format!("http://localhost{path}")) else {
            continue;
        };
        let args = uri
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        if uri.path() != "/callback" || args.get("state").map(|v| v.as_ref()) != Some(state) {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
            continue;
        }
        let code = args.get("code").map(ToString::to_string);
        let page = if code.is_some() {
            callback_page(
                t("Signed in", "Login diterima"),
                t(
                    "Go back to ZokuLauncher. You can close this page.",
                    "Kembali ke ZokuLauncher. Halaman ini boleh ditutup.",
                ),
            )
        } else {
            callback_page(
                t("Sign-in cancelled", "Login dibatalkan"),
                t(
                    "Go back to ZokuLauncher to try again.",
                    "Kembali ke ZokuLauncher untuk mencoba lagi.",
                ),
            )
        };
        let _ = stream.write_all(page.as_bytes());
        return code.ok_or_else(|| {
            let reason = args.get("error").map(|v| v.to_string()).unwrap_or_default();
            if reason == "access_denied" {
                anyhow::anyhow!(t("Sign-in cancelled", "Login dibatalkan"))
            } else {
                Problem::new(
                    failed(),
                    t(
                        "Microsoft rejected this sign-in. Try again.",
                        "Microsoft menolak login ini. Coba lagi.",
                    ),
                )
                .technical(format!("Microsoft {reason}"))
                .into()
            }
        });
    }
}

impl Login {
    fn renew(&self, id: &str, refresh: &str) -> Result<Game> {
        self.exchange(&[
            ("client_id", id),
            ("refresh_token", refresh),
            ("grant_type", "refresh_token"),
            ("scope", SCOPE),
        ])
    }
    /// Microsoft → Xbox Live → XSTS → Minecraft → profil.
    fn exchange(&self, form: &[(&str, &str)]) -> Result<Game> {
        let http = agent();
        let (status, ms) = send(
            http.post(&format!("{}/token", self.microsoft))
                .send_form(form),
        )?;
        if status != 200 {
            return Err(microsoft_problem(status, &ms).into());
        }
        let (status, xbl) = send(
            http.post(&format!("{}/user/authenticate", self.xbox))
                .set("Accept", "application/json")
                .send_json(json!({
                    "Properties": {
                        "AuthMethod": "RPS",
                        "SiteName": "user.auth.xboxlive.com",
                        "RpsTicket": format!("d={}", text(&ms, "access_token")?),
                    },
                    "RelyingParty": "http://auth.xboxlive.com",
                    "TokenType": "JWT",
                })),
        )?;
        if status != 200 {
            return Err(xbox_problem(status, &xbl).into());
        }
        let (status, xsts) = send(
            http.post(&format!("{}/xsts/authorize", self.xsts))
                .set("Accept", "application/json")
                .send_json(json!({
                    "Properties": {"SandboxId": "RETAIL", "UserTokens": [text(&xbl, "Token")?]},
                    "RelyingParty": "rp://api.minecraftservices.com/",
                    "TokenType": "JWT",
                })),
        )?;
        if status != 200 {
            return Err(xbox_problem(status, &xsts).into());
        }
        let uhs = text(&xsts["DisplayClaims"]["xui"][0], "uhs")?;
        let (status, mc) = send(
            http.post(&format!(
                "{}/authentication/login_with_xbox",
                self.minecraft
            ))
            .send_json(
                json!({"identityToken": format!("XBL3.0 x={uhs};{}", text(&xsts, "Token")?)}),
            ),
        )?;
        if status != 200 {
            return Err(minecraft_problem(status, &mc).into());
        }
        let access = text(&mc, "access_token")?;
        // Profil dipakai sebagai bukti kepemilikan: pemain Xbox Game Pass punya profil,
        // tetapi tidak muncul di daftar pembelian Mojang.
        let (status, profile) = send(
            http.get(&format!("{}/minecraft/profile", self.minecraft))
                .set("Authorization", &format!("Bearer {access}"))
                .call(),
        )?;
        if status == 404 {
            return Err(Problem::new(
                t("This account doesn't own Minecraft Java", "Akun ini belum punya Minecraft Java"),
                t("Microsoft sign-in worked, but this account hasn't bought Minecraft Java Edition or hasn't created a player name yet.", "Login Microsoft berhasil, tetapi akun ini belum membeli Minecraft Java Edition atau belum membuat nama pemain."),
            )
            .link(t("Open minecraft.net", "Buka minecraft.net"), "https://www.minecraft.net/msaprofile/mygames/editprofile")
            .technical("Minecraft HTTP 404 profil")
            .into());
        }
        if status != 200 {
            return Err(minecraft_problem(status, &profile).into());
        }
        let name = text(&profile, "name")?;
        ensure!(
            valid_name(name),
            t("The Java profile is not valid", "Profil Java tidak valid")
        );
        let seconds = mc["expires_in"].as_u64().unwrap_or(86_400).min(86_400);
        Ok(Game {
            name: name.to_owned(),
            uuid: uuid::Uuid::parse_str(text(&profile, "id")?)?
                .simple()
                .to_string(),
            microsoft: true,
            access: Some(access.to_owned()),
            until: Some(Instant::now() + Duration::from_secs(seconds)),
            refresh: ms["refresh_token"].as_str().map(str::to_owned),
        })
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Replies = Arc<Mutex<Vec<(&'static str, u16, String)>>>;

    /// Server tiruan untuk semua layanan login. Jawaban dicari menurut akhir jalurnya.
    fn mock(replies: &[(&'static str, u16, &str)]) -> (Login, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base: &'static str =
            Box::leak(format!("http://{}", listener.local_addr().unwrap()).into_boxed_str());
        let replies: Replies = Arc::new(Mutex::new(
            replies
                .iter()
                .map(|(p, s, b)| (*p, *s, b.to_string()))
                .collect(),
        ));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                std::io::Read::read_exact(&mut reader, &mut body).unwrap();
                log.lock()
                    .unwrap()
                    .push(format!("{path} {}", String::from_utf8_lossy(&body)));
                let (status, text) = replies
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|(end, ..)| path.ends_with(end))
                    .map(|(_, status, text)| (*status, text.clone()))
                    .unwrap_or((404, "{}".into()));
                let mut stream = stream;
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
            }
        });
        let login = Login {
            microsoft: base,
            xbox: base,
            xsts: base,
            minecraft: base,
        };
        (login, seen)
    }
    const MS: (&str, u16, &str) = (
        "/token",
        200,
        r#"{"access_token":"ms","refresh_token":"baru"}"#,
    );
    const XBL: (&str, u16, &str) = ("/user/authenticate", 200, r#"{"Token":"xbl"}"#);
    const XSTS: (&str, u16, &str) = (
        "/xsts/authorize",
        200,
        r#"{"Token":"xsts","DisplayClaims":{"xui":[{"uhs":"u"}]}}"#,
    );
    const MC: (&str, u16, &str) = (
        "/login_with_xbox",
        200,
        r#"{"access_token":"mc","expires_in":86400}"#,
    );
    const PROFILE: (&str, u16, &str) = (
        "/minecraft/profile",
        200,
        r#"{"id":"5627dd98e6be3c21b8a8e92344183641","name":"Steve"}"#,
    );

    fn problem(result: Result<Game>) -> Problem {
        result.unwrap_err().downcast::<Problem>().unwrap()
    }

    #[test]
    fn sesi_tersimpan_diperbarui_tanpa_browser() {
        let (login, seen) = mock(&[MS, XBL, XSTS, MC, PROFILE]);
        let game = login.renew("aplikasi", "lama").unwrap();
        assert_eq!((game.name.as_str(), game.microsoft), ("Steve", true));
        assert_eq!(game.access.as_deref(), Some("mc"));
        // Microsoft mengganti refresh token tiap kali dipakai.
        assert_eq!(game.refresh.as_deref(), Some("baru"));
        assert!(game.fresh());
        let seen = seen.lock().unwrap();
        assert!(seen[0].contains("refresh_token=lama") && seen[0].contains("offline_access"));
        assert!(seen[1].contains("d=ms") && seen[3].contains("XBL3.0 x=u;xsts"));
        assert!(!format!("{game:?}").contains("mc"), "token tertulis di log");
    }

    #[test]
    fn penolakan_dijelaskan_menurut_sebabnya() {
        let ended = mock(&[("/token", 400, r#"{"error":"invalid_grant"}"#)])
            .0
            .renew("a", "b")
            .unwrap_err();
        assert!(session_ended(&ended));

        let child = ("/xsts/authorize", 401, r#"{"XErr":2148916238}"#);
        let found = problem(mock(&[MS, XBL, child]).0.renew("a", "b"));
        assert!(found.title.contains("Akun anak"), "{found:?}");
        assert!(found.link.is_some());

        let blocked = (
            "/login_with_xbox",
            403,
            r#"{"errorMessage":"Invalid app registration"}"#,
        );
        let error = mock(&[MS, XBL, XSTS, blocked])
            .0
            .renew("a", "b")
            .unwrap_err();
        assert!(
            !session_ended(&error),
            "login tersimpan tidak boleh dihapus"
        );
        let found = problem(Err(error));
        assert!(found.title.contains("belum disetujui"), "{found:?}");
        assert!(found.technical.contains("Invalid app registration"));

        let found = problem(mock(&[MS, XBL, XSTS, MC]).0.renew("a", "b"));
        assert!(found.title.contains("belum punya Minecraft"), "{found:?}");
    }

    #[test]
    fn akun_tersimpan_perlu_diperbarui_dulu() {
        let id = "5627dd98-e6be-3c21-b8a8-e92344183641";
        let saved = Game::remembered("Steve", id).unwrap();
        assert!(saved.microsoft && !saved.fresh());
        assert!(Game::offline("Steve").unwrap().fresh());
        assert!(Game::remembered("Steve", "bukan uuid").is_none());
        assert!(Game::remembered("../x", id).is_none());
    }
}

#[test]
fn pemain_tanpa_akun_tidak_mengirim_token() {
    let req = Client::public()
        .get("/api/v1/servers/kazoku/active-release")
        .unwrap();
    assert!(req.header("Authorization").is_none());
}

#[test]
fn id_microsoft_bisa_ditanam_saat_build() {
    assert_eq!(
        microsoft_id(None, Some("bawaan")).as_deref(),
        Some("bawaan")
    );
    assert_eq!(
        microsoft_id(Some("lab".into()), Some("bawaan")).as_deref(),
        Some("lab")
    );
    assert_eq!(microsoft_id(Some(String::new()), None), None);
}

#[test]
fn offline_identity() {
    assert_eq!(
        Game::offline("Steve").unwrap().uuid,
        "5627dd98e6be3c21b8a8e92344183641"
    );
    for name in ["", "ab", "Player Name", "../bad", "12345678901234567"] {
        assert!(Game::offline(name).is_err())
    }
}

pub fn origin() -> Result<&'static str> {
    let origin = option_env!("ZOKU_API_ORIGIN").unwrap_or("http://127.0.0.1:8080");
    let u = Url::parse(origin)?;
    ensure!(
        u.origin().ascii_serialization() == origin
            && (u.scheme() == "https"
                || (u.scheme() == "http"
                    && u.host_str() == Some("127.0.0.1")
                    && u.port().is_some())),
        t("The API address is not valid", "Alamat API tidak valid")
    );
    Ok(origin)
}
fn public_data(path: &str) -> Result<Value> {
    match agent()
        .get(&format!("{}/api/v1/public/{path}", origin()?))
        .timeout(Duration::from_secs(6))
        .call()
    {
        Ok(res) => Ok(res.into_json()?),
        Err(ureq::Error::Status(code, _)) => {
            bail!(
                "{}",
                tr!(
                    "Kazoku's service is unavailable (HTTP {code}). Try again later.",
                    "Layanan Kazoku tidak tersedia (HTTP {code}). Coba lagi nanti."
                )
            )
        }
        Err(_) => bail!(t(
            "Can't connect to Kazoku's service. Check your connection, then try again.",
            "Tidak dapat terhubung ke layanan Kazoku. Periksa koneksi lalu coba lagi."
        )),
    }
}

pub struct ServerStatus {
    pub state: String,
    pub message: Option<String>,
    pub players: Option<(u32, u32)>,
    pub discord: Option<String>,
    pub join_address: Option<String>,
}

/// Tautan ini dibuka di komputer pemain, jadi hanya undangan Discord yang diterima.
fn discord_link(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    let code = match url.host_str()? {
        "discord.gg" => url.path().strip_prefix('/')?,
        "discord.com" => url.path().strip_prefix("/invite/")?,
        _ => return None,
    };
    let safe = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && !code.is_empty()
        && !code.contains('/');
    safe.then(|| value.to_owned())
}

fn parse_status(result: &Value) -> ServerStatus {
    let data = &result["data"];
    let state = match data["status"].as_str() {
        Some("online") => "Online",
        Some("offline") => "Offline",
        Some("maintenance") => "Pemeliharaan",
        _ => "Tidak tersedia",
    };
    let count = |key| {
        data["players"][key]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
    };
    ServerStatus {
        state: state.into(),
        message: data["maintenance_message"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned),
        players: count("online").zip(count("max")),
        discord: data["discord_invite"].as_str().and_then(discord_link),
        join_address: data["join_address"]
            .as_str()
            .and_then(crate::minecraft::safe_server_address)
            .map(str::to_owned),
    }
}

pub fn server_status() -> Result<ServerStatus> {
    Ok(parse_status(&public_data("servers/kazoku")?))
}

pub fn changelogs() -> Result<Value> {
    Ok(public_data("changelogs")?["data"].take())
}

#[cfg(test)]
mod status_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_server_dibaca() {
        let status = parse_status(&json!({"data": {
            "status": "online", "maintenance_message": "",
            "players": {"online": 12, "max": 50},
            "discord_invite": "https://discord.gg/abc123",
            "join_address": "zokuy.net:25565"
        }}));
        assert_eq!(status.state, "Online");
        assert_eq!(status.message, None);
        assert_eq!(status.players, Some((12, 50)));
        assert_eq!(status.discord.as_deref(), Some("https://discord.gg/abc123"));
        assert_eq!(status.join_address.as_deref(), Some("zokuy.net:25565"));

        // Service lama tidak mengirim pemain maupun undangan.
        let old = parse_status(
            &json!({"data": {"status": "offline", "maintenance_message": "Perbaikan"}}),
        );
        assert_eq!(old.state, "Offline");
        assert_eq!(old.message.as_deref(), Some("Perbaikan"));
        assert_eq!((old.players, old.discord), (None, None));
        assert_eq!(old.join_address, None);
        assert_eq!(
            parse_status(&json!({"data": {"join_address": "--demo"}})).join_address,
            None
        );
        assert_eq!(parse_status(&json!({})).state, "Tidak tersedia");
    }

    #[test]
    fn hanya_undangan_discord_yang_dibuka() {
        for ok in ["https://discord.gg/abc", "https://discord.com/invite/abc-1"] {
            assert_eq!(discord_link(ok).as_deref(), Some(ok));
        }
        for bad in [
            "",
            "http://discord.gg/abc",
            "file:///C:/Windows/System32/calc.exe",
            "https://discord.gg/",
            "https://discord.com/channels/1",
            "https://discord.gg.jahat.example/abc",
            "https://jahat.example/discord.gg/abc",
            "https://user@discord.gg/abc",
            "https://discord.gg:8443/abc",
            r"C:\Windows\System32\calc.exe",
        ] {
            assert_eq!(discord_link(bad), None, "{bad}");
        }
    }
}
