//! Emails: that someone is invited, a game starts, a year begins, a game ends.

use std::time::Duration;

use lettre::message::header::{HeaderName, HeaderValue};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::PoolConfig;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::SmtpConfig;

const TRIES: u32 = 4;
/// A mail server may turn away someone who logs in once for each player of a game.
const CONNECTIONS: u32 = 2;

pub struct Mailer {
    from: Mailbox,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

/// An email before it is written out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    pub to: String,
    pub subject: String,
    /// Paragraphs of plain text.
    pub text: Vec<String>,
    /// What the button says, and where it leads.
    pub button: (&'static str, String),
    /// Why they get it, and the link that ends it.
    pub because: &'static str,
    pub stop: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error("the address: {0}")]
    Address(#[from] lettre::address::AddressError),
    #[error("the email: {0}")]
    Message(#[from] lettre::error::Error),
    #[error("the mail server: {0}")]
    Server(#[from] lettre::transport::smtp::Error),
}

impl Mailer {
    pub fn new(config: SmtpConfig) -> Result<Self, MailError> {
        let builder = if config.port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?
        };
        let transport = builder
            .port(config.port)
            .credentials(Credentials::new(config.username, config.password))
            .timeout(Some(Duration::from_secs(30)))
            .pool_config(PoolConfig::new().max_size(CONNECTIONS))
            .build();
        Ok(Self {
            from: config.from,
            transport,
        })
    }

    /// Whether the mail server lets this server in.
    pub async fn check(&self) -> Result<bool, MailError> {
        Ok(self.transport.test_connection().await?)
    }

    /// Sends a letter, again after a while if the mail server is away.
    pub async fn send(&self, letter: &Letter) -> Result<(), MailError> {
        let message = self.write(letter)?;
        let mut pause = Duration::from_secs(5);
        for _ in 1..TRIES {
            match self.transport.send(message.clone()).await {
                Err(error) if !error.is_permanent() => tracing::warn!("email: {error}"),
                sent => return Ok(sent.map(drop)?),
            }
            tokio::time::sleep(pause).await;
            pause *= 6;
        }
        self.transport.send(message).await?;
        Ok(())
    }

    fn write(&self, letter: &Letter) -> Result<Message, MailError> {
        let mut builder = Message::builder()
            .from(self.from.clone())
            .message_id(None)
            .to(Mailbox::new(None, letter.to.parse::<Address>()?))
            .subject(&letter.subject);
        if let Some(stop) = &letter.stop {
            let header =
                |name, value: String| HeaderValue::new(HeaderName::new_from_ascii_str(name), value);
            builder = builder
                .raw_header(header("List-Unsubscribe", format!("<{stop}>")))
                .raw_header(header(
                    "List-Unsubscribe-Post",
                    "List-Unsubscribe=One-Click".to_string(),
                ));
        }
        let parts = MultiPart::alternative_plain_html(letter.plain(), letter.html());
        Ok(builder.multipart(parts)?)
    }
}

impl Letter {
    fn plain(&self) -> String {
        let (label, link) = &self.button;
        let mut text = self.text.join("\n\n");
        text += &format!("\n\n{label}: {link}\n\n--\n{}", self.because);
        if let Some(stop) = &self.stop {
            text += &format!("\nNo more email from Stars!: {stop}");
        }
        text
    }

    /// A small gray window, like the game's own.
    fn html(&self) -> String {
        let (label, link) = &self.button;
        let paragraphs = self.text.iter().map(|p| format!("<p>{}</p>", escape(p)));
        let stop = self.stop.as_ref().map_or_else(String::new, |stop| {
            format!(
                " <a href=\"{}\">No more email from Stars!</a>",
                escape(stop)
            )
        });
        format!(
            "<!doctype html><html><body style=\"margin:0;padding:24px;background:#000\">\
             <table role=\"presentation\" align=\"center\" width=\"480\" cellspacing=\"0\" cellpadding=\"0\" \
             style=\"max-width:480px;width:100%;background:#c0c0c0;color:#000;\
             font:15px/1.5 Arial,Helvetica,sans-serif;border:2px solid;\
             border-color:#fff #808080 #808080 #fff\">\
             <tr><td style=\"background:#000080;color:#fff;font-weight:bold;text-align:center;\
             padding:4px\">Stars!</td></tr>\
             <tr><td style=\"padding:8px 20px 20px\">{}\
             <p style=\"text-align:center;margin:20px 0 8px\"><a href=\"{}\" style=\"display:inline-block;\
             padding:6px 20px;background:#c0c0c0;border:2px solid;border-color:#fff #808080 #808080 #fff;\
             outline:1px solid #000;color:#000;font-weight:bold;text-decoration:none\">{}</a></p></td></tr>\
             </table><p style=\"max-width:480px;margin:16px auto;color:#808080;\
             font:12px/1.5 Arial,Helvetica,sans-serif;\
             text-align:center\">{}{}</p></body></html>",
            paragraphs.collect::<String>(),
            escape(link),
            escape(label),
            escape(self.because),
            stop.replace("<a ", "<a style=\"color:#808080\" "),
        )
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_players_write_stays_text() {
        let letter = Letter {
            to: "ada@example.com".into(),
            subject: "Come".into(),
            text: vec!["<script>x</script> & co".into()],
            button: ("Open", "https://stars.example.com/?a=1&b=\"2\"".into()),
            because: "You were invited.",
            stop: None,
        };
        let html = letter.html();
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;x&lt;/script&gt; &amp; co"));
        assert!(html.contains("a=1&amp;b=&quot;2&quot;"));
    }
}
