//! The bugs of the rebuild that are known: issues of its public repository on GitHub.

use std::time::Duration;

use reqwest::{header, redirect, RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{shortened, Source};
use crate::config::IssuesConfig;

const PATIENCE: Duration = Duration::from_secs(15);
/// How many of them are looked at, those that changed last first. GitHub gives no more at once.
const MOST: usize = 100;
/// How much of each is shown beside its title.
const BEGINNING: usize = 160;
const TITLE_LETTERS: usize = 120;
const REPORT_LETTERS: usize = 6000;

#[derive(Debug, thiserror::Error)]
pub enum IssueError {
    #[error("GitHub refused with {0}")]
    Refused(StatusCode),
    #[error("GitHub did not answer: {0}")]
    Unreachable(reqwest::Error),
}

pub struct Issues {
    http: reqwest::Client,
    address: String,
    config: IssuesConfig,
}

#[derive(Debug, Serialize)]
pub struct Known {
    pub number: u64,
    pub title: String,
    /// `open` or `closed`.
    pub state: String,
    pub url: String,
    pub beginning: String,
}

#[derive(Deserialize)]
struct Issue {
    number: u64,
    title: String,
    state: String,
    html_url: String,
    body: Option<String>,
    /// GitHub counts pull requests among the issues.
    pull_request: Option<Value>,
}

impl Issues {
    pub fn new(config: IssuesConfig) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(PATIENCE)
                .redirect(redirect::Policy::none())
                .user_agent(concat!("stars-server/", env!("CARGO_PKG_VERSION")))
                .build()?,
            address: format!("{}/repos/{}/issues", config.api, config.repo),
            config,
        })
    }

    /// Where people report bugs by themselves.
    pub fn page(&self) -> String {
        format!("https://github.com/{}/issues/new", self.config.repo)
    }

    pub async fn known(&self) -> Result<Vec<Known>, IssueError> {
        let address = format!("{}?state=all&sort=updated&per_page={MOST}", self.address);
        let issues: Vec<Issue> = self.send(self.http.get(address)).await?;
        let issues = issues.into_iter().filter(|i| i.pull_request.is_none());
        Ok(issues
            .map(|issue| Known {
                number: issue.number,
                title: issue.title,
                state: issue.state,
                url: issue.html_url,
                beginning: shortened(&issue.body.unwrap_or_default(), BEGINNING),
            })
            .collect())
    }

    /// Files a new one. Everyone can read it.
    pub async fn report(&self, title: &str, report: &str) -> Result<Source, IssueError> {
        let (site, version) = (&self.config.site, env!("CARGO_PKG_VERSION"));
        let report = calling_nobody(&shortened(report, REPORT_LETTERS));
        let body = format!(
            "{report}\n\n---\n*Written by the chatbot of {site} from what a player told it. \
             The server is version {version}.*"
        );
        let title = calling_nobody(&shortened(title, TITLE_LETTERS));
        let issue = json!({ "title": title, "body": body, "labels": ["bug"] });
        let issue: Issue = self
            .send(self.http.post(&self.address).json(&issue))
            .await?;
        Ok(Source {
            title: format!("#{} {}", issue.number, issue.title),
            url: Some(issue.html_url),
        })
    }

    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, IssueError> {
        let lost = |error: reqwest::Error| IssueError::Unreachable(error.without_url());
        let request = request
            .bearer_auth(&self.config.token)
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28");
        let response = request.send().await.map_err(lost)?;
        if !response.status().is_success() {
            return Err(IssueError::Refused(response.status()));
        }
        response.json().await.map_err(lost)
    }
}

/// GitHub sends a message to everyone whose name stands after an `@`, unless something is between.
fn calling_nobody(text: &str) -> String {
    text.replace('@', "@\u{200b}")
}
