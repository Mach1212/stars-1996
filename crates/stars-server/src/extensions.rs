//! Extensions: a folder each, with an `extension.json`. One can bring a script that runs with the
//! client, files for it, and addresses that hear what happens in games. `docs/extensions.md` says how
//! to write one.

use std::path::Path;

use aws_lc_rs::hmac;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::hall::{Hall, Mail};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Extension {
    /// The name of its folder.
    #[serde(skip_deserializing)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// A JavaScript module in the folder.
    pub script: Option<String>,
    #[serde(default, skip_serializing)]
    pub hooks: Vec<Hook>,
}

/// An address that is told what happens.
#[derive(Debug, Clone, Deserialize)]
pub struct Hook {
    pub url: String,
    /// Signs what is sent, so that the address knows it is from here.
    pub secret: String,
}

#[derive(Default)]
pub struct Extensions {
    pub all: Vec<Extension>,
    http: reqwest::Client,
}

impl Extensions {
    /// Reads every folder that has an `extension.json`.
    pub fn read(folder: &Path) -> std::io::Result<Self> {
        let mut all = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let Ok(text) = std::fs::read(entry.path().join("extension.json")) else {
                continue;
            };
            let mut extension: Extension = serde_json::from_slice(&text)?;
            extension.id = entry.file_name().to_string_lossy().into_owned();
            tracing::info!("extension {}: {}", extension.id, extension.name);
            all.push(extension);
        }
        all.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self {
            all,
            http: reqwest::Client::new(),
        })
    }

    /// Tells every address what happened to a game.
    pub fn tell(&self, hall: &Hall, mail: &Mail) {
        let (event, id) = match mail {
            Mail::Invited { .. } => return,
            Mail::Started { game } => ("started", game),
            Mail::NewYear { game } => ("new_year", game),
            Mail::Ended { game } => ("ended", game),
        };
        let Some(game) = hall.games.get(id) else {
            return;
        };
        // As someone sees it who is not in it: without its code.
        let body = json!({ "event": event, "game": hall.game_for("", game) }).to_string();
        for hook in self.all.iter().flat_map(|extension| &extension.hooks) {
            let key = hmac::Key::new(hmac::HMAC_SHA256, hook.secret.as_bytes());
            let tag = hmac::sign(&key, body.as_bytes());
            let tag: String = tag
                .as_ref()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let request = self
                .http
                .post(&hook.url)
                .header("content-type", "application/json")
                .header("x-stars-signature", format!("sha256={tag}"))
                .body(body.clone());
            let url = hook.url.clone();
            tokio::spawn(async move {
                let sent = request
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status);
                if let Err(error) = sent {
                    tracing::warn!("telling {url}: {error}");
                }
            });
        }
    }
}
