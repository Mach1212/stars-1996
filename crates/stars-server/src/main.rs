//! Serves the game to browsers, and hosts games between people.

mod chat;
mod clerk;
mod config;
mod engine;
mod extensions;
mod hall;
mod letters;
mod mail;
mod pictures;
mod service;
mod store;
mod web;

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use stars_formats::resources::pack::Pack;
use tracing_subscriber::EnvFilter;

use crate::chat::Chat;
use crate::clerk::Clerk;
use crate::config::Config;
use crate::extensions::Extensions;
use crate::mail::Mailer;
use crate::service::Service;
use crate::store::Store;
use crate::web::{page_config, router, Assets, Site};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();
    // Several of the libraries speak TLS and none of them may choose for the others.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let config = Config::from_env()?;
    let extensions = match &config.extensions {
        Some(folder) => Extensions::read(folder)?,
        None => Extensions::default(),
    };
    let mut assets = Assets::default();
    assets.add_folder(&config.web, "")?;
    if let Some(folder) = &config.extensions {
        assets.add_folder(folder, "/extensions")?;
    }
    let pack = pack(&config.original)?;
    let resources = stars_core::host::Resources::from_pack(&pack)?;
    assets.add("/pack", pack.to_bytes());
    match pictures::draw(&pack, &resources) {
        Ok(pictures) => {
            for (name, picture) in pictures {
                assets.add(&format!("/pictures/{name}.png"), picture);
            }
        }
        Err(error) => tracing::error!("the homepage has no pictures: {error}"),
    }
    assets.add(
        "/config.json",
        page_config(&config, &extensions).into_bytes(),
    );

    let clerk = config
        .clerk
        .map(|clerk| Clerk::new(clerk, config.public_url.clone()));
    let mailer = config.smtp.map(Mailer::new).transpose()?;
    if mailer.is_none() {
        tracing::info!("there are no SMTP settings, so nobody gets email");
    }
    let store = Arc::new(Store::open(config.place).await?);
    let chat = match config.chat {
        Some(chat) => Some(Arc::new(Chat::new(
            chat,
            Arc::new(pack),
            Arc::clone(&store),
        )?)),
        None => None,
    };
    let service = Service::start(
        store,
        clerk.transpose()?,
        mailer,
        config.public_url.clone(),
        extensions,
        resources,
    )
    .await?;

    let checked = Arc::clone(&service);
    tokio::spawn(async move {
        let Some(mailer) = &checked.mailer else {
            return;
        };
        match mailer.check().await {
            Ok(true) => tracing::info!("the mail server lets us in"),
            Ok(false) => tracing::error!("the mail server does not answer"),
            Err(error) => tracing::error!("the mail server: {error}"),
        }
    });

    let app = router(Site {
        service,
        assets,
        stats_key: config.stats_key,
        chat,
    });
    let listener = tokio::net::TcpListener::bind(&config.listen).await?;
    tracing::info!(
        "Stars! is at {} (listening on {})",
        config.public_url,
        config.listen
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(stopped())
        .await?;
    Ok(())
}

/// The pictures and texts of the original, which whoever runs the server has a copy of.
fn pack(folder: &Path) -> Result<Pack, Box<dyn Error>> {
    let read = |name: &str| {
        let path = folder.join(name);
        std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let pack = Pack::from_original(&read("STARS.exe")?, read("STARS!.HLP")?)?;
    Ok(pack)
}

async fn stopped() {
    use tokio::signal::unix::{signal, SignalKind};
    match signal(SignalKind::terminate()) {
        Ok(mut signal) => {
            tokio::select! {
                _ = signal.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        }
        Err(error) => tracing::error!("{error}"),
    }
}
