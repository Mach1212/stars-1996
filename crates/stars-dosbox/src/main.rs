//! Runs the original in DOSBox-X on a screen nobody sees, for the chatbot to play it over HTTP and to
//! compare the rebuild with. It ends when nobody has used it for a while.
//!
//! | | |
//! |---|---|
//! | `POST /start` | starts it with the [`Files`] on its drive S: |
//! | `POST /act` | does an [`Action`] |
//! | `GET /files` | what is on drive S: now |
//!
//! The first two answer with the screen as PNG. All of them want the key.

mod machine;
mod screen;

use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use stars_protocol::play::{Action, Files};

use crate::machine::{Machine, MachineError};
use crate::screen::Picture;

/// How long it waits for the next request until it ends.
const IDLE: Duration = Duration::from_secs(10 * 60);
const MOST: usize = 16 * 1024 * 1024;

struct Desk {
    machine: Mutex<Machine>,
    key: String,
    used: Mutex<Instant>,
}

type Shared = State<Arc<Desk>>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt().init();
    let setting = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    let original = PathBuf::from(setting("ORIGINAL_DIR")?);
    let work = PathBuf::from(setting("WORK_DIR")?);
    let desk = Arc::new(Desk {
        machine: Mutex::new(Machine::new(original, work)?),
        key: format!("Bearer {}", setting("KEY")?),
        used: Mutex::new(Instant::now()),
    });
    let app = Router::new()
        .route("/start", post(start))
        .route("/act", post(act))
        .route("/files", get(files))
        .layer(from_fn_with_state(Arc::clone(&desk), let_in))
        .route("/healthz", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(MOST))
        .with_state(Arc::clone(&desk));
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    tracing::info!("listening on {listen}");
    let mut stop = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        result = axum::serve(listener, app) => result?,
        () = left_alone(&desk) => tracing::info!("nobody has used it for a while"),
        _ = stop.recv() => {}
    }
    Ok(())
}

async fn left_alone(desk: &Desk) {
    loop {
        let used = *desk.used.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(left) = IDLE.checked_sub(used.elapsed()) else {
            return;
        };
        tokio::time::sleep(left).await;
    }
}

async fn let_in(State(desk): Shared, request: Request, next: Next) -> Response {
    let key = request.headers().get(header::AUTHORIZATION);
    if key.is_none_or(|key| key != desk.key.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let touch = || *desk.used.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    touch();
    let response = next.run(request).await;
    touch();
    response
}

async fn start(State(desk): Shared, Json(files): Json<Files>) -> Result<Response, Failure> {
    shown(desk, move |machine| machine.start(&files)).await
}

async fn act(State(desk): Shared, Json(action): Json<Action>) -> Result<Response, Failure> {
    shown(desk, move |machine| machine.act(&action)).await
}

async fn files(State(desk): Shared) -> Result<Json<Files>, Failure> {
    work(desk, |machine| machine.files()).await.map(Json)
}

async fn shown(
    desk: Arc<Desk>,
    what: impl FnOnce(&mut Machine) -> Result<Picture, MachineError> + Send + 'static,
) -> Result<Response, Failure> {
    let png = work(desk, |machine| Ok(what(machine)?.png()?)).await?;
    Ok(([(header::CONTENT_TYPE, "image/png")], png).into_response())
}

/// The machine is worked by one at a time, away from the threads that serve.
async fn work<T: Send + 'static>(
    desk: Arc<Desk>,
    what: impl FnOnce(&mut Machine) -> Result<T, MachineError> + Send + 'static,
) -> Result<T, Failure> {
    let done = tokio::task::spawn_blocking(move || {
        what(&mut desk.machine.lock().unwrap_or_else(PoisonError::into_inner))
    });
    done.await
        .map_err(|error| Failure(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| {
            tracing::error!("{error}");
            let status = match error {
                MachineError::Ended => StatusCode::CONFLICT,
                MachineError::Name(_) => StatusCode::UNPROCESSABLE_ENTITY,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            Failure(status, error.to_string())
        })
}

struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}
