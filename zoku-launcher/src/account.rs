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

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(60))
        .build()
}
fn response(r: Result<ureq::Response, ureq::Error>) -> Result<Value> {
    match r {
        Ok(res) => Ok(res.into_json()?),
        Err(ureq::Error::Status(code, _)) => {
            bail!("HTTP {code}. Periksa sesi, hak akses dan rilis aktif.")
        }
        Err(_) => bail!("Koneksi gagal. Coba lagi."),
    }
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .context("Respons identitas tidak lengkap")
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
            "Alamat verifikasi ZokuAccount tidak aman"
        );
        report(format!("Masukkan kode {} di {uri}", text(&d, "user_code")?));
        #[cfg(not(test))]
        let _ = open::that(uri);
        let mut interval = d["interval"].as_u64().unwrap_or(5).clamp(1, 60);
        let expiry =
            Instant::now() + Duration::from_secs(d["expires_in"].as_u64().unwrap_or(300).min(900));
        while Instant::now() < expiry {
            for _ in 0..interval * 4 {
                ensure!(!stop.load(Ordering::Relaxed), "Login dibatalkan");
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
                    _ => bail!("Login ditolak atau kedaluwarsa"),
                }
            }
            let token = response(res)?;
            let mut result = Self {
                token: text(&token, "access_token")?.into(),
                name: String::new(),
                support: false,
                id: String::new(),
            };
            let profile = result
                .api("me", None)
                .context("Sesi ZokuAccount tidak tersedia")?;
            result.id = text(&profile, "account_id")?.into();
            result.name = text(&profile, "display_name")?.into();
            result.support = profile["support_active"].as_bool().unwrap_or(false);
            return Ok(result);
        }
        bail!("Kode kedaluwarsa")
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
    pub access: Option<String>,
}
pub fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
impl Game {
    pub fn offline(name: &str) -> Result<Self> {
        ensure!(
            valid_name(name),
            "Gunakan 3–16 huruf, angka atau garis bawah"
        );
        let mut id: [u8; 16] = md5::Md5::digest(format!("OfflinePlayer:{name}")).into();
        id[6] = (id[6] & 15) | 48;
        id[8] = (id[8] & 63) | 128;
        Ok(Self {
            name: name.into(),
            uuid: hex::encode(id),
            access: None,
        })
    }
    pub fn microsoft(stop: &AtomicBool) -> Result<Self> {
        let id = microsoft_id(
            env::var("MICROSOFT_CLIENT_ID").ok(),
            option_env!("MICROSOFT_CLIENT_ID"),
        )
        .context("Aplikasi Microsoft Kazoku belum didaftarkan")?;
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
        let mut url =
            Url::parse("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize")?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", "XboxLive.signin"),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("prompt", "select_account"),
        ]);
        open::that(url.as_str()).map_err(|_| anyhow::anyhow!("Browser tidak dapat dibuka"))?;
        let until = Instant::now() + Duration::from_secs(180);
        let code = loop {
            ensure!(
                !stop.load(Ordering::Relaxed) && Instant::now() < until,
                "Login dibatalkan atau kedaluwarsa"
            );
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            stream.set_read_timeout(Some(Duration::from_secs(3)))?;
            let mut line = String::new();
            use std::io::Read;
            BufReader::new((&stream).take(8192)).read_line(&mut line)?;
            let Some(path) = line
                .strip_prefix("GET ")
                .and_then(|v| v.split_whitespace().next())
            else {
                continue;
            };
            let uri = Url::parse(&format!("http://localhost{path}"))?;
            let args = uri
                .query_pairs()
                .collect::<std::collections::HashMap<_, _>>();
            if uri.path() != "/callback"
                || args.get("state").map(|v| v.as_ref()) != Some(state.as_str())
            {
                continue;
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nKembali ke ZokuLauncher.")?;
            break args
                .get("code")
                .context("Login Microsoft ditolak")?
                .to_string();
        };
        let http = agent();
        let ms = response(
            http.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
                .send_form(&[
                    ("client_id", &id),
                    ("code", &code),
                    ("redirect_uri", &redirect),
                    ("grant_type", "authorization_code"),
                    ("code_verifier", &verifier),
                ]),
        )?;
        let xbl=response(http.post("https://user.auth.xboxlive.com/user/authenticate").set("Accept","application/json").send_json(json!({"Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={}",text(&ms,"access_token")?)},"RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"})))?;
        let xsts=response(http.post("https://xsts.auth.xboxlive.com/xsts/authorize").set("Accept","application/json").send_json(json!({"Properties":{"SandboxId":"RETAIL","UserTokens":[text(&xbl,"Token")?]},"RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"})))?;
        let uhs = text(&xsts["DisplayClaims"]["xui"][0], "uhs")?;
        let mc = response(
            http.post("https://api.minecraftservices.com/authentication/login_with_xbox")
                .send_json(
                    json!({"identityToken":format!("XBL3.0 x={uhs};{}",text(&xsts,"Token")?)}),
                ),
        )?;
        let access = text(&mc, "access_token")?;
        let auth = format!("Bearer {access}");
        let rights = response(
            http.get("https://api.minecraftservices.com/entitlements/mcstore")
                .set("Authorization", &auth)
                .call(),
        )?;
        ensure!(
            rights["items"]
                .as_array()
                .is_some_and(|a| a.iter().any(|i| matches!(
                    i["name"].as_str(),
                    Some("game_minecraft" | "product_minecraft")
                ))),
            "Hak bermain Minecraft Java belum terverifikasi"
        );
        let profile = response(
            http.get("https://api.minecraftservices.com/minecraft/profile")
                .set("Authorization", &auth)
                .call(),
        )?;
        let name = text(&profile, "name")?;
        ensure!(valid_name(name), "Profil Java tidak valid");
        Ok(Self {
            name: name.to_owned(),
            uuid: uuid::Uuid::parse_str(text(&profile, "id")?)?
                .simple()
                .to_string(),
            access: Some(access.to_owned()),
        })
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
        "Alamat API tidak valid"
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
            bail!("Layanan Kazoku tidak tersedia (HTTP {code}). Coba lagi nanti.")
        }
        Err(_) => bail!("Tidak dapat terhubung ke layanan Kazoku. Periksa koneksi lalu coba lagi."),
    }
}

pub struct ServerStatus {
    pub state: String,
    pub message: Option<String>,
    pub players: Option<(u32, u32)>,
    pub discord: Option<String>,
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
            "discord_invite": "https://discord.gg/abc123"
        }}));
        assert_eq!(status.state, "Online");
        assert_eq!(status.message, None);
        assert_eq!(status.players, Some((12, 50)));
        assert_eq!(status.discord.as_deref(), Some("https://discord.gg/abc123"));

        // Service lama tidak mengirim pemain maupun undangan.
        let old = parse_status(
            &json!({"data": {"status": "offline", "maintenance_message": "Perbaikan"}}),
        );
        assert_eq!(old.state, "Offline");
        assert_eq!(old.message.as_deref(), Some("Perbaikan"));
        assert_eq!((old.players, old.discord), (None, None));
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
