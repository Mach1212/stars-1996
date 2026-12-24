//! Clerk, which keeps the accounts: checking the token a browser signs in with, and reading a person's
//! email address.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::config::ClerkConfig;

const API: &str = "https://api.clerk.com/v1";
/// How long Clerk's signing keys are trusted, and the least time between two looks at them.
const KEYS_LAST: Duration = Duration::from_secs(60 * 60);
const KEYS_PAUSE: Duration = Duration::from_secs(60);
/// How far this clock and Clerk's may differ, in seconds. A token is good for a minute.
const LEEWAY: u64 = 5;

#[derive(Debug, thiserror::Error)]
pub enum ClerkError {
    #[error("the token is not good: {0}")]
    Token(String),
    #[error("Clerk: {0}")]
    Http(#[from] reqwest::Error),
}

pub struct Clerk {
    http: reqwest::Client,
    config: ClerkConfig,
    public_url: String,
    keys: RwLock<Keys>,
}

#[derive(Default)]
struct Keys {
    by_id: HashMap<String, DecodingKey>,
    tried: Option<Instant>,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    /// The site the token was made for.
    azp: Option<String>,
    /// "pending" while the person still has something to do before they are signed in.
    sts: Option<String>,
}

impl Clerk {
    pub fn new(config: ClerkConfig, public_url: String) -> Result<Self, ClerkError> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
            config,
            public_url,
            keys: RwLock::default(),
        })
    }

    /// The id of the person a token belongs to.
    pub async fn verify(&self, token: &str) -> Result<String, ClerkError> {
        let bad = |why: &str| ClerkError::Token(why.to_string());
        let header = decode_header(token).map_err(|error| bad(&error.to_string()))?;
        let id = header.kid.ok_or_else(|| bad("it names no key"))?;
        let key = self.key(&id).await?;
        let key = key.ok_or_else(|| bad("Clerk did not sign it"))?;
        check(token, &key, &self.config.host, &self.public_url)
    }

    async fn key(&self, id: &str) -> Result<Option<DecodingKey>, ClerkError> {
        let due = |keys: &Keys| {
            keys.tried.is_none_or(|at| {
                let age = at.elapsed();
                age > KEYS_LAST || (age > KEYS_PAUSE && !keys.by_id.contains_key(id))
            })
        };
        {
            let keys = self.keys.read().await;
            if !due(&keys) {
                return Ok(keys.by_id.get(id).cloned());
            }
        }
        let mut keys = self.keys.write().await;
        if due(&keys) {
            keys.tried = Some(Instant::now());
            let url = format!("https://{}/.well-known/jwks.json", self.config.host);
            let answer = self.http.get(url).send().await?.error_for_status()?;
            let set: JwkSet = answer.json().await?;
            let read = |jwk: &jsonwebtoken::jwk::Jwk| {
                Some((jwk.common.key_id.clone()?, DecodingKey::from_jwk(jwk).ok()?))
            };
            keys.by_id = set.keys.iter().filter_map(read).collect();
        }
        Ok(keys.by_id.get(id).cloned())
    }

    /// The email address that a person proved to be theirs.
    pub async fn email(&self, id: &str) -> Result<Option<String>, ClerkError> {
        let request = self.http.get(format!("{API}/users/{id}"));
        let answer = request.bearer_auth(&self.config.secret_key).send().await?;
        let user: User = answer.error_for_status()?.json().await?;
        Ok(user.email())
    }
}

/// Checks a token against the key that signed it.
fn check(token: &str, key: &DecodingKey, host: &str, site: &str) -> Result<String, ClerkError> {
    let bad = |why: &str| ClerkError::Token(why.to_string());
    let mut rules = Validation::new(Algorithm::RS256);
    rules.leeway = LEEWAY;
    rules.validate_nbf = true;
    // Clerk's tokens have no audience.
    rules.validate_aud = false;
    rules.set_issuer(&[format!("https://{host}")]);
    rules.set_required_spec_claims(&["exp", "iss", "sub"]);
    let claims = decode::<Claims>(token, key, &rules).map_err(|e| bad(&e.to_string()))?;
    let claims = claims.claims;
    if claims.sts.as_deref() == Some("pending") {
        return Err(bad("the person is not signed in yet"));
    }
    if claims.azp.as_deref().is_some_and(|party| party != site) {
        return Err(bad("it is for another site"));
    }
    // The id goes into addresses and keys.
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if claims.sub.is_empty() || claims.sub.len() > 64 || !claims.sub.chars().all(plain) {
        return Err(bad("its id is not one of Clerk's"));
    }
    Ok(claims.sub)
}

#[derive(Deserialize)]
struct User {
    primary_email_address_id: Option<String>,
    #[serde(default)]
    email_addresses: Vec<Email>,
}

#[derive(Deserialize)]
struct Email {
    id: String,
    email_address: String,
    verification: Option<Verification>,
}

#[derive(Deserialize)]
struct Verification {
    status: Option<String>,
}

impl User {
    /// Only the primary one counts: anyone can add another that is not theirs.
    fn email(&self) -> Option<String> {
        let id = self.primary_email_address_id.as_ref()?;
        let email = self.email_addresses.iter().find(|email| email.id == *id)?;
        let status = email.verification.as_ref()?.status.as_deref();
        (status == Some("verified")).then(|| email.email_address.trim().to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use aws_lc_rs::rand::SystemRandom;
    use aws_lc_rs::rsa::{KeyPair, KeySize};
    use aws_lc_rs::signature::{self, KeyPair as _};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use serde_json::{json, Value};

    use super::*;

    const HOST: &str = "clerk.example.com";
    const SITE: &str = "https://stars.example.com";

    /// A key of its own, in the place of Clerk's.
    struct Signer(KeyPair);

    impl Signer {
        fn new() -> Self {
            Self(KeyPair::generate(KeySize::Rsa2048).unwrap())
        }

        fn key(&self) -> DecodingKey {
            let public = self.0.public_key();
            DecodingKey::from_rsa_raw_components(
                public.modulus().big_endian_without_leading_zero(),
                public.exponent().big_endian_without_leading_zero(),
            )
        }

        fn token(&self, claims: &Value) -> String {
            let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
            let text = format!("{}.{}", part(&json!({ "alg": "RS256" })), part(claims));
            let mut signature = vec![0; self.0.public_modulus_len()];
            let random = SystemRandom::new();
            let scheme = &signature::RSA_PKCS1_SHA256;
            self.0
                .sign(scheme, &random, text.as_bytes(), &mut signature)
                .unwrap();
            format!("{text}.{}", URL_SAFE_NO_PAD.encode(signature))
        }
    }

    fn claims(change: impl FnOnce(&mut Value)) -> Value {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let mut claims = json!({
            "sub": "user_1", "iss": "https://clerk.example.com", "azp": SITE,
            "nbf": now - 10, "exp": now + 50,
        });
        change(&mut claims);
        claims
    }

    #[test]
    fn a_token_has_to_be_clerks_and_for_this_site() {
        let signer = Signer::new();
        let public = signer.key();
        let verdict = |claims: Value| check(&signer.token(&claims), &public, HOST, SITE).ok();
        assert_eq!(verdict(claims(|_| {})).as_deref(), Some("user_1"));
        assert_eq!(verdict(claims(|c| c["exp"] = json!(1_700_000_000))), None);
        assert_eq!(
            verdict(claims(|c| c["iss"] = json!("https://evil.example.com"))),
            None
        );
        assert_eq!(
            verdict(claims(|c| c["azp"] = json!("https://evil.example.com"))),
            None
        );
        assert_eq!(verdict(claims(|c| c["sts"] = json!("pending"))), None);
        assert_eq!(verdict(claims(|c| c["sub"] = json!("../admin"))), None);
        let token = Signer::new().token(&claims(|_| {}));
        assert!(check(&token, &public, HOST, SITE).is_err());
    }

    #[test]
    fn only_a_verified_primary_address_counts() {
        let user = |status: &str, primary: &str| -> User {
            serde_json::from_value(json!({
                "primary_email_address_id": primary,
                "email_addresses": [
                    { "id": "a", "email_address": "Ada@Example.com", "verification": { "status": status } },
                    { "id": "b", "email_address": "eve@example.com", "verification": null },
                ],
            }))
            .unwrap()
        };
        assert_eq!(
            user("verified", "a").email().as_deref(),
            Some("ada@example.com")
        );
        assert_eq!(user("unverified", "a").email(), None);
        assert_eq!(user("verified", "b").email(), None);
    }
}
