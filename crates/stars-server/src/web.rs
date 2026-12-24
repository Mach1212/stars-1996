//! What browsers and programs reach over HTTP.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::digest;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{DefaultBodyLimit, State, WebSocketUpgrade};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use stars_protocol::{Answer, Ask, FromServer, Letter};
use tokio::sync::mpsc;

use crate::service::{now, Service};

/// The most one message or request may be.
const MOST: usize = 1024 * 1024;
/// How often a connection is asked whether it is still there, and how long it may stay silent.
const PING: Duration = Duration::from_secs(30);
const SILENCE: Duration = Duration::from_secs(90);
/// How many asks a connection has at once, and how many it gets back each second.
const ASKS: f64 = 40.0;
const ASKS_A_SECOND: f64 = 5.0;

/// A file that is served, compressed once at the start.
struct Asset {
    kind: &'static str,
    tag: String,
    plain: Bytes,
    small: Option<Bytes>,
}

#[derive(Default)]
pub struct Assets(HashMap<String, Asset>);

impl Assets {
    pub fn add(&mut self, path: &str, bytes: Vec<u8>) {
        let digest = digest::digest(&digest::SHA256, &bytes);
        let tag: String = digest.as_ref()[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let small = compressed(&bytes).filter(|small| small.len() < bytes.len());
        let asset = Asset {
            kind: kind(path),
            tag: format!("\"{tag}\""),
            plain: bytes.into(),
            small: small.map(Bytes::from),
        };
        self.0.insert(path.to_string(), asset);
    }

    /// Every file of a folder and the folders in it.
    pub fn add_folder(&mut self, root: &Path, at: &str) -> std::io::Result<()> {
        for entry in std::fs::read_dir(root)? {
            let entry = entry?;
            let path = format!("{at}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                self.add_folder(&entry.path(), &path)?;
            } else {
                self.add(&path, std::fs::read(entry.path())?);
            }
        }
        Ok(())
    }

    fn answer(&self, path: &str, headers: &HeaderMap) -> Option<Response> {
        let asset = self.0.get(path)?;
        let has = |name, value: &str| {
            let given = headers.get(name).and_then(|v| v.to_str().ok());
            given.is_some_and(|given| given.contains(value))
        };
        let common = [
            (header::ETAG, asset.tag.clone()),
            // Asked for each time, and sent only when it is another one.
            (header::CACHE_CONTROL, "no-cache".to_string()),
            (header::VARY, "accept-encoding".to_string()),
        ];
        if has(header::IF_NONE_MATCH, &asset.tag) {
            return Some((StatusCode::NOT_MODIFIED, common).into_response());
        }
        let kind = [(header::CONTENT_TYPE, asset.kind)];
        Some(match &asset.small {
            Some(small) if has(header::ACCEPT_ENCODING, "br") => {
                let encoding = [(header::CONTENT_ENCODING, "br")];
                (common, kind, encoding, small.clone()).into_response()
            }
            _ => (common, kind, asset.plain.clone()).into_response(),
        })
    }
}

fn compressed(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut writer = brotli::CompressorWriter::new(Vec::new(), 1 << 16, 9, 22);
    writer.write_all(bytes).ok()?;
    writer.flush().ok()?;
    Some(writer.into_inner())
}

fn kind(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "webmanifest") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

pub struct Site {
    pub service: Arc<Service>,
    pub assets: Assets,
    pub stats_key: Option<String>,
}

type Shared = State<Arc<Site>>;

pub fn router(site: Site) -> Router {
    Router::new()
        .route("/online", get(online))
        .route("/api/ask", post(ask))
        .route("/api/stats", get(stats))
        .route("/mail/stop/{token}", get(stop_mail_page).post(stop_mail))
        .route("/healthz", get(|| async { "ok" }))
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(MOST))
        .with_state(Arc::new(site))
}

/// Files, and the page itself for the links that lead into the game.
async fn asset(State(site): Shared, uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path();
    let page = path == "/" || path.starts_with("/join/") || path.starts_with("/play/");
    let path = if page { "/index.html" } else { path };
    let answer = site.assets.answer(path, &headers);
    let Some(mut answer) = answer else {
        return (StatusCode::NOT_FOUND, "There is nothing here.").into_response();
    };
    let policy = |name, value| {
        (
            header::HeaderName::from_static(name),
            header::HeaderValue::from_static(value),
        )
    };
    answer.headers_mut().extend([
        policy("x-content-type-options", "nosniff"),
        policy("x-frame-options", "DENY"),
        policy("referrer-policy", "strict-origin-when-cross-origin"),
    ]);
    answer
}

/// One ask of a program with a key.
async fn ask(State(site): Shared, headers: HeaderMap, Json(ask): Json<Ask>) -> Response {
    let key = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let key = key.and_then(|v| v.strip_prefix("Bearer "));
    let Some(who) = key.and_then(|key| site.service.by_key(key)) else {
        return (StatusCode::UNAUTHORIZED, "This key is not known.").into_response();
    };
    match site.service.ask(&who, ask).await {
        Ok(answer) => Json(answer).into_response(),
        Err(refusal) => (StatusCode::UNPROCESSABLE_ENTITY, refusal.0).into_response(),
    }
}

/// How many people and games there are, for whoever runs the server.
async fn stats(State(site): Shared, headers: HeaderMap) -> Response {
    let key = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let expected = site.stats_key.as_ref().map(|key| format!("Bearer {key}"));
    if expected.is_none() || key != expected.as_deref() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(site.service.hall().stats(now())).into_response()
}

async fn stop_mail_page() -> Html<&'static str> {
    Html(
        "<!doctype html><html lang=en><meta charset=utf-8><title>Stars!</title>\
         <link rel=stylesheet href=/style.css><body><form method=post id=notice>\
         <p>No more email from Stars!?</p><button>Stop it</button></form></body></html>",
    )
}

async fn stop_mail(
    State(site): Shared,
    axum::extract::Path(token): axum::extract::Path<String>,
) -> Html<&'static str> {
    let work = site.service.hall().stop_mail(&token);
    site.service.carry_out(work);
    Html(
        "<!doctype html><html lang=en><meta charset=utf-8><title>Stars!</title>\
         <link rel=stylesheet href=/style.css><body><p id=notice>There will be no more email from \
         Stars! You can turn it on again in the game, under Multiplayer.</p></body></html>",
    )
}

async fn online(State(site): Shared, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(MOST)
        .on_upgrade(move |socket| serve(site, socket))
}

/// One player's connection, for as long as it lasts.
async fn serve(site: Arc<Site>, mut socket: WebSocket) {
    let service = &site.service;
    let (sender, mut news) = mpsc::channel::<FromServer>(32);
    let mut who = None;
    let mut door = None;
    let mut allowance = Allowance::default();
    let mut heard = tokio::time::Instant::now();
    let mut ping = tokio::time::interval(PING);
    loop {
        let reply = tokio::select! {
            Some(news) = news.recv() => news,
            _ = ping.tick() => {
                let gone = heard.elapsed() > SILENCE;
                if gone || socket.send(Message::Ping(Bytes::new())).await.is_err() {
                    break;
                }
                continue;
            }
            message = socket.recv() => {
                heard = tokio::time::Instant::now();
                let text = match message {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => continue,
                };
                let Ok(Letter { id, ask }) = serde_json::from_str(&text) else {
                    break;
                };
                if !allowance.take() {
                    let why = "That was too much at once. Wait a moment.".to_string();
                    FromServer::Refused { id, why }
                } else {
                    let result = match (&who, ask) {
                        (_, Ask::SignIn { token }) => match service.sign_in(&token).await {
                            Ok(person) => {
                                if let Some(door) = door.take() {
                                    service.left(door);
                                }
                                door = Some(service.enter(&person, sender.clone()));
                                who = Some(person);
                                Ok(Answer::Done)
                            }
                            Err(refusal) => Err(refusal),
                        },
                        (Some(who), ask) => service.ask(who, ask).await,
                        (None, _) => crate::hall::refuse("Sign in first."),
                    };
                    match result {
                        Ok(answer) => FromServer::Answer { id, answer },
                        Err(refusal) => FromServer::Refused { id, why: refusal.0 },
                    }
                }
            }
        };
        let Ok(text) = serde_json::to_string(&reply) else {
            break;
        };
        if socket.send(Message::Text(text.into())).await.is_err() {
            break;
        }
    }
    if let Some(door) = door {
        service.left(door);
    }
}

/// Keeps one connection from asking for more than anyone could want.
struct Allowance {
    left: f64,
    at: tokio::time::Instant,
}

impl Default for Allowance {
    fn default() -> Self {
        Self {
            left: ASKS,
            at: tokio::time::Instant::now(),
        }
    }
}

impl Allowance {
    fn take(&mut self) -> bool {
        self.left = (self.left + self.at.elapsed().as_secs_f64() * ASKS_A_SECOND).min(ASKS);
        self.at = tokio::time::Instant::now();
        if self.left < 1.0 {
            return false;
        }
        self.left -= 1.0;
        true
    }
}

/// What the page needs to know of the server, as `/config.json`.
pub fn page_config(
    config: &crate::config::Config,
    extensions: &crate::extensions::Extensions,
) -> String {
    let clerk = config
        .clerk
        .as_ref()
        .map(|clerk| json!({ "key": clerk.publishable_key, "host": clerk.host }));
    json!({
        "clerk": clerk,
        "discord": config.discord,
        "extensions": extensions.all,
    })
    .to_string()
}
