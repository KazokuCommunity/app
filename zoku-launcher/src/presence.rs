use anyhow::{Result, ensure};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde_json::json;
use std::{sync::mpsc, thread, time::Duration};

const APPLICATION_ID: &str = "1588380274155200594";

#[derive(Clone, PartialEq, Eq)]
pub struct Presence {
    pub playing: bool,
    pub player: Option<String>,
    pub profile: &'static str,
}

impl Presence {
    fn details(&self) -> &'static str {
        if self.playing {
            "Playing Minecraft · Kazoku Survival SMP"
        } else {
            "Browsing ZokuLauncher"
        }
    }

    fn state(&self) -> String {
        self.player.as_ref().map_or_else(
            || format!("{} modpack", self.profile),
            |player| format!("{player} · {}", self.profile),
        )
    }
}

fn connect(client: &mut DiscordIpcClient) -> Result<()> {
    client.connect_ipc()?;
    client.send(json!({"v": 1, "client_id": APPLICATION_ID}), 0)?;
    let (opcode, response) = client.recv()?;
    ensure!(
        opcode == 1 && response["evt"] == "READY",
        "Discord rejected the Rich Presence handshake"
    );
    Ok(())
}

fn publish(client: &mut DiscordIpcClient, presence: &Presence) -> Result<()> {
    let nonce = uuid::Uuid::new_v4().to_string();
    client.send(
        json!({
            "cmd": "SET_ACTIVITY",
            "nonce": nonce,
            "args": {
                "pid": std::process::id(),
                "activity": {
                    "type": 0,
                    "details": presence.details(),
                    "state": presence.state(),
                },
            },
        }),
        1,
    )?;
    loop {
        let (opcode, response) = client.recv()?;
        ensure!(opcode != 2, "Discord closed the Rich Presence connection");
        if opcode == 3 {
            client.send(response, 4)?;
        } else if response["nonce"] == nonce {
            ensure!(
                opcode == 1 && response["cmd"] == "SET_ACTIVITY" && response["evt"].is_null(),
                "Discord rejected SET_ACTIVITY: {}",
                response["data"]["message"]
                    .as_str()
                    .unwrap_or("unexpected reply")
            );
            return Ok(());
        }
    }
}

pub fn start() -> mpsc::Sender<Presence> {
    let (send, receive) = mpsc::channel::<Presence>();
    thread::spawn(move || {
        let Ok(mut presence) = receive.recv() else {
            return;
        };
        let mut connection = None;
        loop {
            if connection.is_none() {
                let mut client = DiscordIpcClient::new(APPLICATION_ID);
                if connect(&mut client).is_ok() {
                    connection = Some(client);
                }
            }
            if let Some(client) = connection.as_mut()
                && publish(client, &presence).is_err()
            {
                let _ = client.close();
                connection = None;
            }
            match receive.recv_timeout(Duration::from_secs(15)) {
                Ok(next) => presence = next,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        if let Some(mut client) = connection {
            let _ = client.clear_activity();
            let _ = client.close();
        }
    });
    send
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a running Discord desktop client and briefly sets presence"]
    fn live_discord_acknowledges_launcher_and_game_presence() -> Result<()> {
        let mut client = DiscordIpcClient::new(APPLICATION_ID);
        connect(&mut client)?;
        let browsing = Presence {
            playing: false,
            player: None,
            profile: "Regular",
        };
        publish(&mut client, &browsing)?;
        publish(
            &mut client,
            &Presence {
                playing: true,
                ..browsing
            },
        )?;
        client.clear_activity()?;
        client.close()?;
        Ok(())
    }
}
