//! The original in DOSBox, which is the source of truth: a pod for each person who has it tried out,
//! made of what the chart says such a pod is. `crates/stars-dosbox` is what runs in it.

use std::path::PathBuf;
use std::time::Duration;

use reqwest::{redirect, Certificate, Method, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::{json, Value};
use stars_protocol::play::{Action, Files};
use tokio::time::{sleep, Instant};

use crate::config::DosboxConfig;
use crate::hall::random_word;

/// What Kubernetes gives a pod to speak with it.
const ACCOUNT: &str = "/var/run/secrets/kubernetes.io/serviceaccount";
const API: &str = "https://kubernetes.default.svc";
const CORE: &str = "api/v1";
const BATCH: &str = "apis/batch/v1";
/// How long connecting within the cluster may take. Nothing answers at the address of a pod that is gone.
const CONNECT_PATIENCE: Duration = Duration::from_secs(3);
const PATIENCE: Duration = Duration::from_secs(10);
/// How long a pod may take until it is up. The first one on a node has to fetch the image.
const POD_PATIENCE: Duration = Duration::from_secs(150);
const AGAIN: Duration = Duration::from_millis(500);
/// How long the original may take to start, or to do one thing.
const WORK_PATIENCE: Duration = Duration::from_secs(120);
/// The pod ends by itself when nobody has used it for ten minutes.
const IDLE: Duration = Duration::from_secs(9 * 60);
/// It ends after this many seconds in any case, and is gone this many after it ended.
const LONGEST: u32 = 4 * 60 * 60;
const GONE_AFTER: u32 = 60;

#[derive(Debug, thiserror::Error)]
pub enum DosboxError {
    #[error("the account for the cluster: {0}")]
    Account(#[from] std::io::Error),
    #[error("{0}")]
    Http(reqwest::Error),
    #[error("refused with {0}: {1}")]
    Refused(StatusCode, String),
    #[error("as many run as may")]
    Full,
    #[error("the pod did not come up")]
    NotUp,
    /// Something was asked of the original that makes no sense.
    #[error("the original: {0}")]
    Said(String),
}

impl From<reqwest::Error> for DosboxError {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}

impl DosboxError {
    /// What the model is told.
    pub fn words(&self) -> String {
        match self {
            Self::Full => "Too many people are trying out the original right now. Answer without \
                           it, and say so."
                .into(),
            Self::Said(why) => format!("The original: {why}."),
            _ => "The original cannot be started right now. Answer without it, and say so.".into(),
        }
    }
}

type Result<T, E = DosboxError> = std::result::Result<T, E>;

pub struct Dosbox {
    cluster: reqwest::Client,
    api: String,
    token: PathBuf,
    config: DosboxConfig,
    pods: reqwest::Client,
}

/// One that runs.
pub struct Original {
    address: String,
    key: String,
    used: Instant,
}

impl Original {
    pub fn goes_on(&self) -> bool {
        self.used.elapsed() < IDLE
    }
}

impl Dosbox {
    pub fn new(config: DosboxConfig) -> Result<Self> {
        let account = PathBuf::from(ACCOUNT);
        let authority = Certificate::from_pem(&std::fs::read(account.join("ca.crt"))?)?;
        let cluster = reqwest::Client::builder().tls_certs_only([authority]);
        Self::with(config, cluster, API.into(), account.join("token"))
    }

    pub fn with(
        config: DosboxConfig,
        cluster: reqwest::ClientBuilder,
        api: String,
        token: PathBuf,
    ) -> Result<Self> {
        let bounded = |client: reqwest::ClientBuilder, patience| {
            let client = client.connect_timeout(CONNECT_PATIENCE).timeout(patience);
            client.redirect(redirect::Policy::none()).no_proxy().build()
        };
        Ok(Self {
            cluster: bounded(cluster, PATIENCE)?,
            api,
            token,
            config,
            pods: bounded(reqwest::Client::builder(), WORK_PATIENCE)?,
        })
    }

    /// Makes a pod for the original, and waits until it is up.
    pub async fn create(&self) -> Result<Original> {
        let (key, job) = (random_word(40), format!("stars-dosbox-{}", random_word(10)));
        let template = format!("podtemplates/{}", self.config.template);
        let template = self.call(Method::GET, CORE, &template).await?;
        let mut pod = answer(template).await?["template"].take();
        if let Some(settings) = pod["spec"]["containers"][0]["env"].as_array_mut() {
            settings.push(json!({ "name": "KEY", "value": key }));
        }
        let manifest = json!({
            "apiVersion": "batch/v1",
            "kind": "Job",
            "metadata": { "name": job },
            "spec": {
                "backoffLimit": 0,
                "activeDeadlineSeconds": LONGEST,
                "ttlSecondsAfterFinished": GONE_AFTER,
                "template": pod,
            },
        });
        let made = self.call(Method::POST, BATCH, "jobs").await?;
        answer(made.json(&manifest)).await?;
        match self.come_up(&job).await {
            Ok(address) => Ok(Original {
                address,
                key,
                used: Instant::now(),
            }),
            Err(error) => {
                let job = format!("jobs/{job}?propagationPolicy=Background");
                answer(self.call(Method::DELETE, BATCH, &job).await?).await?;
                Err(error)
            }
        }
    }

    /// Where the pod of a job answers, once it does.
    async fn come_up(&self, job: &str) -> Result<String> {
        let pods = format!("pods?labelSelector=batch.kubernetes.io%2Fjob-name%3D{job}");
        let begun = Instant::now();
        while begun.elapsed() < POD_PATIENCE {
            let found = answer(self.call(Method::GET, CORE, &pods).await?).await?;
            let pod = &found["items"][0];
            let conditions = pod["status"]["conditions"].as_array();
            let ready = conditions
                .into_iter()
                .flatten()
                .any(|condition| condition["type"] == "Ready" && condition["status"] == "True");
            let port = &pod["spec"]["containers"][0]["ports"][0]["containerPort"];
            match pod["status"]["podIP"].as_str() {
                Some(ip) if ready && ip.contains(':') => {
                    return Ok(format!("http://[{ip}]:{port}"))
                }
                Some(ip) if ready => return Ok(format!("http://{ip}:{port}")),
                _ if pod["status"]["phase"] == "Failed" => break,
                _ => sleep(AGAIN).await,
            }
        }
        Err(DosboxError::NotUp)
    }

    /// Starts the original anew with these files. Gives its screen as PNG, as `act` does.
    pub async fn start(&self, original: &mut Original, files: &Files) -> Result<Vec<u8>> {
        self.ask(original, "start", Some(files)).await
    }

    pub async fn act(&self, original: &mut Original, action: &Action) -> Result<Vec<u8>> {
        self.ask(original, "act", Some(action)).await
    }

    pub async fn files(&self, original: &mut Original) -> Result<Files> {
        let files = self.ask(original, "files", None::<&()>).await?;
        serde_json::from_slice(&files).map_err(|error| DosboxError::Said(error.to_string()))
    }

    async fn ask(
        &self,
        original: &mut Original,
        what: &str,
        body: Option<&impl Serialize>,
    ) -> Result<Vec<u8>> {
        let address = format!("{}/{what}", original.address);
        let request = match body {
            Some(body) => self.pods.post(address).json(body),
            None => self.pods.get(address),
        };
        let response = request.bearer_auth(&original.key).send().await?;
        original.used = Instant::now();
        match response.status() {
            StatusCode::OK => Ok(response.bytes().await?.to_vec()),
            StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY => {
                Err(DosboxError::Said(response.text().await?))
            }
            // Among them that another pod has its address now, which knows another key.
            status => Err(DosboxError::Refused(status, response.text().await?)),
        }
    }

    /// A request to the cluster about something in the namespace of the pods.
    async fn call(&self, method: Method, group: &str, what: &str) -> Result<RequestBuilder> {
        // Kubernetes changes it every hour.
        let token = tokio::fs::read_to_string(&self.token).await?;
        let (api, namespace) = (&self.api, &self.config.namespace);
        let address = format!("{api}/{group}/namespaces/{namespace}/{what}");
        let request = self.cluster.request(method, address);
        Ok(request.bearer_auth(token.trim()))
    }
}

async fn answer(request: RequestBuilder) -> Result<Value> {
    let response = request.send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response.json().await?);
    }
    let said: Value = response.json().await.unwrap_or_default();
    let said = said["message"].as_str().unwrap_or_default();
    // The chart sets how many there may be.
    if status == StatusCode::FORBIDDEN && said.contains("exceeded quota") {
        return Err(DosboxError::Full);
    }
    Err(DosboxError::Refused(status, said.to_string()))
}
