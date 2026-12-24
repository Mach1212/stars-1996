//! Where people, games and turns are kept: in a folder, or in SurrealDB.
//!
//! Records are JSON by the name of their table and their key. Files are bytes by a path such as
//! `<game>/2401/hst`.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use surrealdb::engine::any::{connect, Any};
use surrealdb::opt::auth::Root;
use surrealdb::types::{Bytes, RecordId};
use surrealdb::Surreal;
use tokio::sync::RwLock;
use tokio::time::timeout;

use crate::config::{Place, SurrealConfig};

const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the folder: {0}")]
    Folder(#[from] std::io::Error),
    #[error("the database: {0}")]
    Database(#[from] surrealdb::Error),
    #[error("the database took too long to answer")]
    Slow,
    #[error("a record is not what it should be: {0}")]
    Broken(#[from] serde_json::Error),
}

type Result<T, E = StoreError> = std::result::Result<T, E>;

pub enum Store {
    Folder(PathBuf),
    Surreal(Box<Database>),
}

pub struct Database {
    config: SurrealConfig,
    client: RwLock<Option<Surreal<Any>>>,
}

impl Store {
    pub async fn open(place: Place) -> Result<Self> {
        match place {
            Place::Folder(folder) => {
                tokio::fs::create_dir_all(&folder).await?;
                Ok(Self::Folder(folder))
            }
            Place::Surreal(config) => {
                let database = Database {
                    config,
                    client: RwLock::new(None),
                };
                database.client().await?;
                Ok(Self::Surreal(Box::new(database)))
            }
        }
    }

    pub async fn records<T: DeserializeOwned>(&self, table: &str) -> Result<Vec<T>> {
        let values: Vec<Value> = match self {
            Self::Folder(folder) => {
                let mut values = Vec::new();
                for path in files_in(&folder.join(table)).await? {
                    values.push(serde_json::from_slice(&tokio::fs::read(path).await?)?);
                }
                values
            }
            Self::Surreal(database) => {
                let query = format!("SELECT VALUE data FROM {table}");
                database
                    .run(|client| {
                        let query = query.clone();
                        async move { client.query(query).await?.take(0) }
                    })
                    .await?
            }
        };
        let read = values.into_iter().map(serde_json::from_value);
        Ok(read.collect::<Result<_, _>>()?)
    }

    pub async fn keep(&self, table: &str, key: &str, record: &impl Serialize) -> Result<()> {
        match self {
            Self::Folder(folder) => {
                let path = folder.join(table).join(format!("{}.json", file_name(key)));
                write(&path, &serde_json::to_vec_pretty(record)?).await
            }
            Self::Surreal(database) => {
                let data = serde_json::to_value(record)?;
                let id = RecordId::new(table, key);
                database
                    .run(|client| {
                        let (id, data) = (id.clone(), data.clone());
                        async move {
                            let query = "UPSERT $id SET data = $data, kept = time::now()";
                            let query = client.query(query).bind(("id", id));
                            query.bind(("data", data)).await?.check().map(drop)
                        }
                    })
                    .await
            }
        }
    }

    pub async fn forget(&self, table: &str, key: &str) -> Result<()> {
        match self {
            Self::Folder(folder) => {
                let path = folder.join(table).join(format!("{}.json", file_name(key)));
                gone(tokio::fs::remove_file(path).await)
            }
            Self::Surreal(database) => {
                let id = RecordId::new(table, key);
                database
                    .run(|client| {
                        let id = id.clone();
                        async move {
                            let query = client.query("DELETE $id").bind(("id", id));
                            query.await?.check().map(drop)
                        }
                    })
                    .await
            }
        }
    }

    pub async fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
        match self {
            Self::Folder(folder) => write(&folder.join("file").join(path), bytes).await,
            Self::Surreal(database) => {
                let id = RecordId::new("file", path);
                let bytes = Bytes::from(bytes.to_vec());
                database
                    .run(|client| {
                        let (id, bytes) = (id.clone(), bytes.clone());
                        async move {
                            let query = "UPSERT $id SET bytes = $bytes, kept = time::now()";
                            let query = client.query(query).bind(("id", id));
                            query.bind(("bytes", bytes)).await?.check().map(drop)
                        }
                    })
                    .await
            }
        }
    }

    pub async fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Folder(folder) => match tokio::fs::read(folder.join("file").join(path)).await {
                Ok(bytes) => Ok(Some(bytes)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error.into()),
            },
            Self::Surreal(database) => {
                let id = RecordId::new("file", path);
                let bytes: Option<Bytes> = database
                    .run(|client| {
                        let id = id.clone();
                        async move {
                            let query = client.query("SELECT VALUE bytes FROM $id");
                            query.bind(("id", id)).await?.take(0)
                        }
                    })
                    .await?;
                Ok(bytes.map(|bytes| bytes.into_inner().to_vec()))
            }
        }
    }

    /// Removes every file in a folder, such as `<game>` or `<game>/2401`.
    pub async fn remove(&self, folder: &str) -> Result<()> {
        match self {
            Self::Folder(root) => {
                gone(tokio::fs::remove_dir_all(root.join("file").join(folder)).await)
            }
            Self::Surreal(database) => {
                // Every path in the folder sorts between it with a slash and with the next sign.
                let (from, to) = (format!("{folder}/"), format!("{folder}0"));
                database
                    .run(|client| {
                        let (from, to) = (from.clone(), to.clone());
                        async move {
                            let query = "DELETE file WHERE record::id(id) >= $from \
                                         AND record::id(id) < $to";
                            let query = client.query(query).bind(("from", from));
                            query.bind(("to", to)).await?.check().map(drop)
                        }
                    })
                    .await
            }
        }
    }
}

impl Database {
    async fn client(&self) -> Result<Surreal<Any>> {
        if let Some(client) = self.client.read().await.as_ref() {
            return Ok(client.clone());
        }
        let mut slot = self.client.write().await;
        if let Some(client) = slot.as_ref() {
            return Ok(client.clone());
        }
        let client = timeout(PATIENCE, self.open())
            .await
            .map_err(|_| StoreError::Slow)??;
        *slot = Some(client.clone());
        Ok(client)
    }

    async fn open(&self) -> Result<Surreal<Any>, surrealdb::Error> {
        let config = &self.config;
        let client = connect(config.endpoint.as_str()).await?;
        let root = Root {
            username: config.user.clone(),
            password: config.password.clone(),
        };
        client.signin(root).await?;
        // The settings let only plain names through.
        let (namespace, database) = (&config.namespace, &config.database);
        let query = format!(
            "DEFINE NAMESPACE IF NOT EXISTS {namespace};
             USE NS {namespace};
             DEFINE DATABASE IF NOT EXISTS {database};"
        );
        client.query(query).await?.check()?;
        client.use_ns(namespace).use_db(database).await?;
        let tables = "DEFINE TABLE IF NOT EXISTS person;
             DEFINE TABLE IF NOT EXISTS game;
             DEFINE TABLE IF NOT EXISTS bond;
             DEFINE TABLE IF NOT EXISTS file;";
        client.query(tables).await?.check()?;
        Ok(client)
    }

    /// Runs one call, and once more over a new connection if this one is gone. Every call here can
    /// be made twice without harm.
    async fn run<T, F, Fut>(&self, call: F) -> Result<T>
    where
        F: Fn(Surreal<Any>) -> Fut,
        Fut: Future<Output = Result<T, surrealdb::Error>>,
    {
        let first = match timeout(PATIENCE, call(self.client().await?)).await {
            Ok(Ok(value)) => return Ok(value),
            // This is what a login that ran out looks like.
            Ok(Err(error)) if error.is_connection() || error.is_not_allowed() => error.to_string(),
            Ok(Err(error)) => return Err(error.into()),
            Err(_) => StoreError::Slow.to_string(),
        };
        tracing::warn!("connecting to the database again: {first}");
        *self.client.write().await = None;
        let second = timeout(PATIENCE, call(self.client().await?)).await;
        Ok(second.map_err(|_| StoreError::Slow)??)
    }
}

/// Keys are ids of Clerk and random words, and pairs of them.
fn file_name(key: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-~".contains(c);
    key.chars()
        .map(|c| if plain(c) { c } else { '_' })
        .collect()
}

async fn files_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut entries = match tokio::fs::read_dir(folder).await {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(paths),
        entries => entries?,
    };
    while let Some(entry) = entries.next_entry().await? {
        if entry.path().extension().is_some_and(|e| e == "json") {
            paths.push(entry.path());
        }
    }
    Ok(paths)
}

/// Writes a whole file or nothing.
async fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    let new = path.with_extension("new");
    tokio::fs::write(&new, bytes).await?;
    Ok(tokio::fs::rename(new, path).await?)
}

fn gone(result: std::io::Result<()>) -> Result<()> {
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn keeps_and_forgets(store: Store) {
        let table = "person";
        store.forget(table, "ada").await.unwrap();
        store.keep(table, "ada", &("ada", 1)).await.unwrap();
        store.keep(table, "ada", &("ada", 2)).await.unwrap();
        let records: Vec<(String, u8)> = store.records(table).await.unwrap();
        assert_eq!(records, [("ada".to_string(), 2)]);
        store.forget(table, "ada").await.unwrap();
        let records: Vec<(String, u8)> = store.records(table).await.unwrap();
        assert!(records.is_empty());

        let large: Vec<u8> = (0..300_000).map(|n: u32| n.to_le_bytes()[0]).collect();
        store.write("game/1/hst", &large).await.unwrap();
        store.write("game/10/hst", b"ten").await.unwrap();
        store.write("game2/1/hst", b"other").await.unwrap();
        assert_eq!(store.read("game/1/hst").await.unwrap(), Some(large));
        store.remove("game/1").await.unwrap();
        assert_eq!(store.read("game/1/hst").await.unwrap(), None);
        assert!(store.read("game/10/hst").await.unwrap().is_some());
        store.remove("game").await.unwrap();
        assert_eq!(store.read("game/10/hst").await.unwrap(), None);
        assert!(store.read("game2/1/hst").await.unwrap().is_some());
        store.remove("game2").await.unwrap();
    }

    #[tokio::test]
    async fn a_folder_keeps_and_forgets() {
        let folder = std::env::temp_dir().join(format!("stars-store-{}", std::process::id()));
        let store = Store::open(Place::Folder(folder.clone())).await.unwrap();
        keeps_and_forgets(store).await;
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Needs a database: `TEST_SURREAL` is `<endpoint> <user> <password>`.
    #[tokio::test]
    async fn surreal_keeps_and_forgets() {
        let Ok(given) = std::env::var("TEST_SURREAL") else {
            return;
        };
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let [endpoint, user, password] = given.split(' ').collect::<Vec<_>>()[..] else {
            panic!("TEST_SURREAL is <endpoint> <user> <password>");
        };
        let config = SurrealConfig {
            endpoint: endpoint.into(),
            user: user.into(),
            password: password.into(),
            namespace: "stars_test".into(),
            database: "store".into(),
        };
        keeps_and_forgets(Store::open(Place::Surreal(config)).await.unwrap()).await;
    }
}
