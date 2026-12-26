//! The language model, behind any service that speaks OpenAI's Responses API: an answer comes as
//! server-sent events, each a JSON object.

use std::collections::VecDeque;
use std::time::Duration;

use reqwest::{redirect, StatusCode};
use serde_json::Value;

use crate::config::ChatConfig;

const CONNECT_PATIENCE: Duration = Duration::from_secs(5);
/// How long the service may say nothing. An answer as a whole takes as long as it takes.
const READ_PATIENCE: Duration = Duration::from_secs(60);

/// None of these holds the key, a question or an answer, so they can be logged.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("the AI service refused with {status} ({code:?})")]
    Refused {
        status: StatusCode,
        code: Option<String>,
    },
    #[error("the AI service did not answer: {0}")]
    Unreachable(reqwest::Error),
    #[error("the AI service sent something that is not an answer")]
    Garbled,
}

pub struct Model {
    http: reqwest::Client,
    responses: String,
    config: ChatConfig,
}

impl Model {
    pub fn new(config: ChatConfig) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder()
                .connect_timeout(CONNECT_PATIENCE)
                .read_timeout(READ_PATIENCE)
                // One would take the key elsewhere.
                .redirect(redirect::Policy::none())
                .build()?,
            responses: format!("{}/responses", config.url),
            config,
        })
    }

    /// Asks with a request of the Responses API, which this completes with the model.
    pub async fn ask(&self, mut request: Value) -> Result<Events, ModelError> {
        request["model"] = self.config.model.as_str().into();
        if let Some(tier) = &self.config.tier {
            request["service_tier"] = tier.as_str().into();
        }
        let post = self.http.post(&self.responses);
        let post = post.bearer_auth(&self.config.key).json(&request);
        let response = post.send().await.map_err(unreachable)?;
        let status = response.status();
        if status == StatusCode::OK {
            return Ok(Events {
                response,
                buffer: Vec::new(),
                ready: VecDeque::new(),
                ended: false,
            });
        }
        let said: Value = response.json().await.unwrap_or_default();
        let code = said["error"]["code"].as_str().map(str::to_string);
        Err(ModelError::Refused { status, code })
    }
}

fn unreachable(error: reqwest::Error) -> ModelError {
    ModelError::Unreachable(error.without_url())
}

/// The events of one answer, as they come.
pub struct Events {
    response: reqwest::Response,
    /// What came that is not a whole event yet.
    buffer: Vec<u8>,
    ready: VecDeque<String>,
    ended: bool,
}

impl Events {
    /// The next one, or nothing once the answer is over.
    pub async fn next(&mut self) -> Result<Option<Value>, ModelError> {
        loop {
            if let Some(data) = self.ready.pop_front() {
                if data == "[DONE]" {
                    continue;
                }
                let event = serde_json::from_str(&data);
                return event.map(Some).map_err(|_| ModelError::Garbled);
            }
            if self.ended {
                return Ok(None);
            }
            match self.response.chunk().await.map_err(unreachable)? {
                Some(chunk) => self.buffer.extend_from_slice(&chunk),
                None => {
                    // The last one may come without the empty line that ends it.
                    self.ended = true;
                    self.buffer.extend_from_slice(b"\n\n");
                }
            }
            self.ready.extend(whole_events(&mut self.buffer));
        }
    }
}

/// Takes the whole events off the front of the buffer, and gives the data of each that has any.
fn whole_events(buffer: &mut Vec<u8>) -> Vec<String> {
    let mut found = Vec::new();
    // Lines may end in either way, and an empty line ends an event.
    while let Some((end, gap)) = [&b"\n\n"[..], b"\r\n\r\n"]
        .into_iter()
        .filter_map(|gap| {
            let at = buffer.windows(gap.len()).position(|window| window == gap)?;
            Some((at, gap.len()))
        })
        .min()
    {
        let event: Vec<u8> = buffer.drain(..end + gap).take(end).collect();
        let event = String::from_utf8_lossy(&event);
        let data = event.lines().filter_map(|line| line.strip_prefix("data:"));
        let data: Vec<&str> = data.map(|d| d.strip_prefix(' ').unwrap_or(d)).collect();
        if !data.is_empty() {
            found.push(data.join("\n"));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_come_in_pieces() {
        let mut buffer =
            b"event: a\r\ndata: {\"a\":1}\r\n\r\n: still here\n\ndata: {\"b\"".to_vec();
        assert_eq!(whole_events(&mut buffer), ["{\"a\":1}"]);
        buffer.extend_from_slice(b":\ndata: 2}\n\ndata: [DONE]\n\n");
        assert_eq!(whole_events(&mut buffer), ["{\"b\":\n2}", "[DONE]"]);
        assert!(buffer.is_empty());
    }
}
