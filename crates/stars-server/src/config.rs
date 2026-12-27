//! The server's settings, from environment variables.

use std::path::PathBuf;

use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use lettre::message::Mailbox;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{0}: {1}")]
    Invalid(&'static str, String),
}

pub struct Config {
    /// `LISTEN`, such as `0.0.0.0:8080`.
    pub listen: String,
    /// `PUBLIC_URL`: where people open the game, for links in emails. Without a slash at its end.
    pub public_url: String,
    /// `ORIGINAL_DIR`: a folder with `STARS.exe` and `STARS!.HLP`, release 2.60i.
    pub original: PathBuf,
    /// `WEB_DIR`: the page and the client.
    pub web: PathBuf,
    /// `EXTENSIONS_DIR`: a folder for each extension.
    pub extensions: Option<PathBuf>,
    pub place: Place,
    /// Without it, people can only play alone.
    pub clerk: Option<ClerkConfig>,
    pub smtp: Option<SmtpConfig>,
    /// `DISCORD_URL`: an invitation to a Discord server, once there is one.
    pub discord: Option<String>,
    /// `STATS_KEY`: lets another program read how many people play.
    pub stats_key: Option<String>,
    /// Without it there is no chatbot.
    pub chat: Option<ChatConfig>,
}

/// Where people, games and turns are kept.
pub enum Place {
    /// `DATA_DIR`: files in a folder.
    Folder(PathBuf),
    Surreal(SurrealConfig),
}

pub struct SurrealConfig {
    pub endpoint: String,
    pub user: String,
    pub password: String,
    pub namespace: String,
    pub database: String,
}

#[derive(Clone)]
pub struct ClerkConfig {
    /// Goes to the browser.
    pub publishable_key: String,
    pub secret_key: String,
    /// The host the browser loads Clerk from, which the publishable key names.
    pub host: String,
}

pub struct SmtpConfig {
    pub host: String,
    /// 465 speaks TLS from the start, any other port switches to it.
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from: Mailbox,
}

/// The language model of the chatbot.
pub struct ChatConfig {
    /// `CHAT_API_URL`: a service that speaks OpenAI's Responses API. Without a slash at its end.
    pub url: String,
    /// `CHAT_API_KEY`
    pub key: String,
    /// `CHAT_MODEL`
    pub model: String,
    /// `CHAT_SERVICE_TIER`: how fast the service should answer, by its own name for it.
    pub tier: Option<String>,
    /// `CHAT_QUESTIONS_A_DAY`: how many questions one person may ask.
    pub questions_a_day: u32,
    /// Without it the chatbot reports no bugs.
    pub issues: Option<IssuesConfig>,
    /// Without it the chatbot has only the rebuild to try things out in.
    pub dosbox: Option<DosboxConfig>,
}

/// `CHAT_DOSBOX`, as `namespace/name`: the `PodTemplate` in the cluster this runs in that says what a pod
/// with the original in DOSBox is made of. The chart sets it.
pub struct DosboxConfig {
    pub namespace: String,
    pub template: String,
}

/// Where the chatbot reports bugs.
pub struct IssuesConfig {
    /// GitHub's, except in tests. Without a slash at its end.
    pub api: String,
    /// `CHAT_ISSUES_REPO`, as `owner/name`.
    pub repo: String,
    /// `CHAT_ISSUES_TOKEN`: has to be allowed to write issues there, and nothing else.
    pub token: String,
    /// The `PUBLIC_URL`, to say where a report comes from.
    pub site: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::read(|name| std::env::var(name).ok())
    }

    fn read(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let optional = |name: &'static str| {
            let value = lookup(name)?.trim().to_string();
            (!value.is_empty()).then_some(value)
        };
        let required = |name| optional(name).ok_or(ConfigError::Missing(name));
        let public_url = optional("PUBLIC_URL").unwrap_or_else(|| "http://localhost:8080".into());
        if !public_url.starts_with("http") {
            return Err(ConfigError::Invalid(
                "PUBLIC_URL",
                "it is not an address".into(),
            ));
        }
        Ok(Self {
            listen: optional("LISTEN").unwrap_or_else(|| "0.0.0.0:8080".into()),
            public_url: public_url.trim_end_matches('/').to_string(),
            original: required("ORIGINAL_DIR")?.into(),
            web: required("WEB_DIR")?.into(),
            extensions: optional("EXTENSIONS_DIR").map(PathBuf::from),
            place: place(&optional)?,
            clerk: clerk(&optional)?,
            smtp: smtp(&optional)?,
            discord: optional("DISCORD_URL"),
            stats_key: optional("STATS_KEY"),
            chat: chat(&optional, public_url.trim_end_matches('/'))?,
        })
    }
}

fn place(optional: &impl Fn(&'static str) -> Option<String>) -> Result<Place, ConfigError> {
    let Some(endpoint) = optional("SURREAL_ENDPOINT") else {
        let folder = optional("DATA_DIR").ok_or(ConfigError::Missing("DATA_DIR"))?;
        return Ok(Place::Folder(folder.into()));
    };
    let required = |name| optional(name).ok_or(ConfigError::Missing(name));
    let plain = |name| {
        let value: String = required(name)?;
        let ok = value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        ok.then_some(value)
            .ok_or_else(|| ConfigError::Invalid(name, "use letters, digits and underscores".into()))
    };
    // The database's web address works too, but one connection is kept open.
    let endpoint = endpoint
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    Ok(Place::Surreal(SurrealConfig {
        endpoint,
        user: required("SURREAL_USER")?,
        password: required("SURREAL_PASS")?,
        namespace: plain("SURREAL_NAMESPACE")?,
        database: plain("SURREAL_DATABASE")?,
    }))
}

fn clerk(
    optional: &impl Fn(&'static str) -> Option<String>,
) -> Result<Option<ClerkConfig>, ConfigError> {
    const KEY: &str = "CLERK_PUBLISHABLE_KEY";
    let Some(publishable_key) = optional(KEY) else {
        return Ok(None);
    };
    let secret_key =
        optional("CLERK_SECRET_KEY").ok_or(ConfigError::Missing("CLERK_SECRET_KEY"))?;
    let host = clerk_host(&publishable_key)
        .ok_or_else(|| ConfigError::Invalid(KEY, "it is not a publishable key of Clerk".into()))?;
    Ok(Some(ClerkConfig {
        publishable_key,
        secret_key,
        host,
    }))
}

/// A publishable key is `pk_test_` or `pk_live_` and the base64 of a host and a `$`.
fn clerk_host(key: &str) -> Option<String> {
    let encoded = key
        .strip_prefix("pk_test_")
        .or(key.strip_prefix("pk_live_"))?;
    let padding =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let decoded = GeneralPurpose::new(&STANDARD, padding)
        .decode(encoded)
        .ok()?;
    let host = String::from_utf8(decoded)
        .ok()?
        .strip_suffix('$')?
        .to_string();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    (host.contains('.') && host.chars().all(plain)).then_some(host)
}

fn smtp(
    optional: &impl Fn(&'static str) -> Option<String>,
) -> Result<Option<SmtpConfig>, ConfigError> {
    let Some(host) = optional("SMTP_HOST") else {
        return Ok(None);
    };
    let required = |name| optional(name).ok_or(ConfigError::Missing(name));
    let port = optional("SMTP_PORT").unwrap_or_else(|| "465".into());
    Ok(Some(SmtpConfig {
        host,
        port: port
            .parse()
            .map_err(|_| ConfigError::Invalid("SMTP_PORT", "it is not a number".into()))?,
        username: required("SMTP_USERNAME")?,
        password: required("SMTP_PASSWORD")?,
        from: required("SMTP_FROM")?.parse().map_err(|_| {
            ConfigError::Invalid("SMTP_FROM", "write it as Stars! <stars@example.com>".into())
        })?,
    }))
}

fn chat(
    optional: &impl Fn(&'static str) -> Option<String>,
    site: &str,
) -> Result<Option<ChatConfig>, ConfigError> {
    const A_DAY: &str = "CHAT_QUESTIONS_A_DAY";
    let Some(key) = optional("CHAT_API_KEY") else {
        return Ok(None);
    };
    let url = optional("CHAT_API_URL").unwrap_or_else(|| "https://api.openai.com/v1".into());
    let questions_a_day = optional(A_DAY).unwrap_or_else(|| "50".into());
    Ok(Some(ChatConfig {
        url: url.trim_end_matches('/').to_string(),
        key,
        model: optional("CHAT_MODEL").unwrap_or_else(|| "gpt-6.2-sol".into()),
        tier: optional("CHAT_SERVICE_TIER"),
        questions_a_day: questions_a_day
            .parse()
            .map_err(|_| ConfigError::Invalid(A_DAY, "it is not a number".into()))?,
        issues: issues(optional, site)?,
        dosbox: dosbox(optional)?,
    }))
}

fn dosbox(
    optional: &impl Fn(&'static str) -> Option<String>,
) -> Result<Option<DosboxConfig>, ConfigError> {
    const DOSBOX: &str = "CHAT_DOSBOX";
    let Some(given) = optional(DOSBOX) else {
        return Ok(None);
    };
    let plain = |part: &str| {
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.".contains(c);
        !part.is_empty() && part.chars().all(fits)
    };
    match given.split_once('/') {
        Some((namespace, template)) if plain(namespace) && plain(template) => {
            Ok(Some(DosboxConfig {
                namespace: namespace.into(),
                template: template.into(),
            }))
        }
        _ => Err(ConfigError::Invalid(
            DOSBOX,
            "write it as namespace/name".into(),
        )),
    }
}

fn issues(
    optional: &impl Fn(&'static str) -> Option<String>,
    site: &str,
) -> Result<Option<IssuesConfig>, ConfigError> {
    const REPO: &str = "CHAT_ISSUES_REPO";
    let Some(token) = optional("CHAT_ISSUES_TOKEN") else {
        return Ok(None);
    };
    let repo = optional(REPO).unwrap_or_else(|| "Mach1212/stars-1996".into());
    let plain = |part: &str| {
        let fits = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        !part.is_empty() && part.chars().all(fits)
    };
    let parts = repo.split_once('/');
    if !parts.is_some_and(|(owner, name)| plain(owner) && plain(name)) {
        return Err(ConfigError::Invalid(REPO, "write it as owner/name".into()));
    }
    Ok(Some(IssuesConfig {
        api: "https://api.github.com".into(),
        repo,
        token,
        site: site.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_publishable_key_names_its_host() {
        let key = "pk_test_c3RhcnMuZXhhbXBsZS5jb20k";
        assert_eq!(clerk_host(key).as_deref(), Some("stars.example.com"));
        assert_eq!(clerk_host("pk_test_ZXZpbC5jb20vcGF0aD8k"), None);
        assert_eq!(clerk_host("c3RhcnMuZXhhbXBsZS5jb20k"), None);
    }

    #[test]
    fn the_pods_of_the_original_are_named_by_their_namespace() {
        let read = |given: &'static str| dosbox(&move |_| Some(given.to_string()));
        let config = read("stars-dosbox/stars").unwrap().unwrap();
        assert_eq!(
            (config.namespace.as_str(), config.template.as_str()),
            ("stars-dosbox", "stars")
        );
        for wrong in ["stars", "a/b/c", "a/", "a/../b", "A/b"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_server_needs_little_to_run() {
        let given = [
            ("ORIGINAL_DIR", "/original"),
            ("WEB_DIR", "/web"),
            ("DATA_DIR", "/data"),
        ];
        let lookup = |name: &str| {
            given
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.to_string())
        };
        let config = Config::read(lookup).unwrap();
        assert!(config.clerk.is_none() && config.smtp.is_none() && config.chat.is_none());
        assert!(matches!(config.place, Place::Folder(_)));
    }
}
