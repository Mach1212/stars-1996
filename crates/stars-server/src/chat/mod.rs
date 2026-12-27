//! The chatbot. It answers questions about Stars! from the Player's Guide and from Stars! websites, tries
//! things out in a Stars! of its own, compares them with the original in DOSBox, and reports the bugs that
//! people tell it of.

mod answer;
mod dosbox;
mod guide;
mod issues;
mod lab;
mod model;
#[cfg(test)]
mod tests;
mod tools;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use stars_formats::resources::pack::Pack;
use stars_formats::FormatError;
use stars_protocol::{Id, Time};
use tokio::sync::{mpsc, Notify};
use tokio::time::{timeout, Instant};

use self::answer::Answer;
use self::dosbox::{Dosbox, DosboxError};
use self::guide::Guide;
use self::issues::Issues;
use self::lab::Lab;
use self::model::Model;
use self::tools::Which;
use crate::config::ChatConfig;
use crate::hall::{random_word, refuse, Refusal};
use crate::service::{now, unforeseen};
use crate::store::{Store, StoreError};

/// Conversations by their id, and the list each person has of theirs.
const CONVERSATIONS: &str = "chat";
const LISTS: &str = "chat_list";
const DAY: Time = 24 * 60 * 60 * 1000;
/// How long a question waits for the answer before it to end.
const PATIENCE: Duration = Duration::from_secs(5);
const MOST_LETTERS: usize = 4000;
const TITLE_LETTERS: usize = 80;

const NOT_THERE: &str = "There is no such conversation.";
const NOT_SAVED: &str = "This answer could not be saved.";

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("the Player's Guide: {0}")]
    Guide(#[from] FormatError),
    #[error("the way to the AI service or to GitHub: {0}")]
    Http(#[from] reqwest::Error),
    #[error("the original in DOSBox: {0}")]
    Dosbox(#[from] DosboxError),
}

pub struct Chat {
    model: Model,
    guide: Guide,
    lab: Lab,
    /// Where it reports bugs, if it may.
    issues: Option<Issues>,
    store: Arc<Store>,
    questions_a_day: u32,
    asked: Daily,
    reported: Daily,
    /// The conversations an answer is coming to.
    answering: Mutex<HashSet<Id>>,
    /// That an answer has ended.
    ended: Notify,
    /// Held while someone's list is changed.
    listing: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Id,
    /// The beginning of the first question.
    pub title: String,
    pub turns: Vec<Turn>,
}

/// A question and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub question: String,
    /// Markdown.
    pub answer: String,
    pub sources: Vec<Source>,
    /// Which Stars! it was tried out in.
    pub tested: Vec<Which>,
    /// The bugs that were reported.
    pub reports: Vec<Source>,
    /// Lines about the answer that are not part of it.
    pub notes: Vec<String>,
    pub outcome: Outcome,
}

/// Where an answer comes from: a page on the web, or a topic of the Player's Guide. Or where a bug was
/// reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    /// Why.
    Failed(String),
    /// The person did not want the rest of it.
    Stopped,
    /// The server stopped before the answer ended.
    Interrupted,
    /// It is still coming, to another page.
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub id: Id,
    pub title: String,
    /// When the last question was asked.
    pub at: Time,
}

/// What a page is told while an answer comes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Started {
        id: Id,
        title: String,
    },
    /// What the chatbot does right now.
    Status(String),
    /// More of the answer.
    Text(String),
    Source(Source),
    Report(Source),
    /// The screen of a test Stars!, as PNG in base64.
    Screen {
        game: Which,
        png: String,
    },
    Note(String),
    /// The last one.
    Ended(Outcome),
}

impl Chat {
    pub fn new(
        mut config: ChatConfig,
        pack: Arc<Pack>,
        store: Arc<Store>,
    ) -> Result<Self, ChatError> {
        let dosbox = config.dosbox.take().map(Dosbox::new).transpose()?;
        let guide = Guide::read(pack.help().to_vec())?;
        Self::with(config, guide, Lab::new(pack, dosbox), store)
    }

    fn with(
        mut config: ChatConfig,
        guide: Guide,
        lab: Lab,
        store: Arc<Store>,
    ) -> Result<Self, ChatError> {
        Ok(Self {
            questions_a_day: config.questions_a_day,
            issues: config.issues.take().map(Issues::new).transpose()?,
            model: Model::new(config)?,
            guide,
            lab,
            store,
            asked: Daily::default(),
            reported: Daily::default(),
            answering: Mutex::default(),
            ended: Notify::new(),
            listing: tokio::sync::Mutex::default(),
        })
    }

    /// Someone's conversations, the one they asked in last first.
    pub async fn list(&self, who: &str) -> Result<Vec<Summary>, Refusal> {
        let list = self.store.record(LISTS, who).await;
        Ok(list
            .map_err(|error| unforeseen(&error))?
            .unwrap_or_default())
    }

    pub async fn open(&self, who: &str, id: &str) -> Result<Conversation, Refusal> {
        let kept = self.kept_of(who, id).await?;
        let mut conversation = kept.ok_or_else(|| Refusal(NOT_THERE.into()))?;
        if self.answering().contains(id) {
            if let Some(turn) = conversation.turns.last_mut() {
                turn.outcome = Outcome::Elsewhere;
            }
        }
        Ok(conversation)
    }

    pub async fn delete(&self, who: &str, id: &str) -> Result<(), Refusal> {
        self.open(who, id).await?;
        let forgotten = async {
            self.store.forget(CONVERSATIONS, id).await?;
            self.change_list(who, id, None).await
        };
        forgotten.await.map_err(|error| unforeseen(&error))
    }

    /// Asks a question, in a new conversation or in one there is. The answer goes on for as long as
    /// someone listens to it.
    pub async fn ask(
        self: &Arc<Self>,
        who: Id,
        id: Option<Id>,
        question: &str,
    ) -> Result<mpsc::Receiver<Event>, Refusal> {
        let question = question.trim();
        if question.is_empty() {
            return refuse("Ask a question first.");
        }
        if question.chars().count() > MOST_LETTERS {
            return refuse("This question is too long. Ask it in fewer words.");
        }
        let earlier = id.is_some();
        let answering = Answering::begin(self, id.unwrap_or_else(|| random_word(20))).await?;
        let mut conversation = if earlier {
            let kept = self.kept_of(&who, &answering.id).await?;
            kept.ok_or_else(|| Refusal(NOT_THERE.into()))?
        } else {
            Conversation {
                id: answering.id.clone(),
                title: shortened(question, TITLE_LETTERS),
                turns: Vec::new(),
            }
        };
        if !self.asked.count(&who, self.questions_a_day) {
            return refuse("That was the last question for today. Ask again tomorrow.");
        }
        conversation.turns.push(Turn {
            question: question.to_string(),
            answer: String::new(),
            sources: Vec::new(),
            tested: Vec::new(),
            reports: Vec::new(),
            notes: Vec::new(),
            // Until it has ended.
            outcome: Outcome::Interrupted,
        });
        let summary = Summary {
            id: conversation.id.clone(),
            title: conversation.title.clone(),
            at: now(),
        };
        let kept = async {
            self.keep(&who, &conversation).await?;
            self.change_list(&who, &summary.id, Some(summary.clone()))
                .await
        };
        kept.await.map_err(|error| unforeseen(&error))?;
        let (events, listener) = mpsc::channel(64);
        tokio::spawn(answering.answer(who, conversation, events));
        Ok(listener)
    }

    fn answering(&self) -> MutexGuard<'_, HashSet<Id>> {
        self.answering
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A conversation if it is this person's.
    async fn kept_of(&self, who: &str, id: &str) -> Result<Option<Conversation>, Refusal> {
        let kept = self.kept(id).await.map_err(|error| unforeseen(&error))?;
        Ok(kept.filter(|(of, _)| of == who).map(|(_, kept)| kept))
    }

    /// A conversation with the id of whose it is.
    async fn kept(&self, id: &str) -> Result<Option<(Id, Conversation)>, StoreError> {
        self.store.record(CONVERSATIONS, id).await
    }

    async fn keep(&self, who: &str, conversation: &Conversation) -> Result<(), StoreError> {
        let record = (who, conversation);
        self.store
            .keep(CONVERSATIONS, &conversation.id, &record)
            .await
    }

    /// Puts a conversation first in someone's list, or takes it out.
    async fn change_list(
        &self,
        who: &str,
        id: &str,
        summary: Option<Summary>,
    ) -> Result<(), StoreError> {
        let _alone = self.listing.lock().await;
        let list: Option<Vec<Summary>> = self.store.record(LISTS, who).await?;
        let others = list.into_iter().flatten().filter(|other| other.id != id);
        let list: Vec<Summary> = summary.into_iter().chain(others).collect();
        self.store.keep(LISTS, who, &list).await
    }
}

/// How often each person did something on a day since 1970.
#[derive(Default)]
struct Daily(Mutex<HashMap<Id, (Time, u32)>>);

impl Daily {
    /// Counts one more, unless that is one too many for a day.
    fn count(&self, who: &str, most: u32) -> bool {
        let today = now() / DAY;
        let mut counts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        counts.retain(|_, (day, _)| *day == today);
        let (_, count) = counts.entry(who.to_string()).or_insert((today, 0));
        let fits = *count < most;
        *count += u32::from(fits);
        fits
    }
}

/// That an answer is coming to a conversation.
struct Answering {
    chat: Arc<Chat>,
    id: Id,
}

impl Answering {
    /// Waits a little for the answer before it, which ends soon after nobody listens to it any more.
    async fn begin(chat: &Arc<Chat>, id: Id) -> Result<Self, Refusal> {
        let free = async {
            loop {
                let ended = chat.ended.notified();
                if chat.answering().insert(id.clone()) {
                    break;
                }
                ended.await;
            }
        };
        if timeout(PATIENCE, free).await.is_err() {
            return refuse("The last question of this conversation is still being answered.");
        }
        Ok(Self {
            chat: Arc::clone(chat),
            id,
        })
    }

    async fn answer(self, who: Id, mut conversation: Conversation, events: mpsc::Sender<Event>) {
        let begun = Instant::now();
        let chat = &self.chat;
        let mut answer = Answer::new(events.clone());
        let started = Event::Started {
            id: conversation.id.clone(),
            title: conversation.title.clone(),
        };
        answer.tell(started).await;
        let outcome = tokio::select! {
            outcome = answer.write(chat, &who, &conversation.turns) => match outcome {
                Ok(()) => Outcome::Done,
                Err(failure) => {
                    tracing::error!("the chatbot: {failure}");
                    Outcome::Failed(failure.words().to_string())
                }
            },
            () = events.closed() => Outcome::Stopped,
        };
        answer.log(&outcome, begun.elapsed());
        if let Some(turn) = conversation.turns.last_mut() {
            answer.fill(turn);
            turn.outcome = outcome.clone();
        }
        let kept = async {
            // It may have been deleted meanwhile.
            match chat.kept(&self.id).await? {
                Some(_) => chat.keep(&who, &conversation).await,
                None => Ok(()),
            }
        };
        if let Err(error) = kept.await {
            tracing::error!("keeping an answer: {error}");
            let _ = events.send(Event::Note(NOT_SAVED.into())).await;
        }
        // Whoever hears that it ended may ask the next question at once.
        drop(self);
        let _ = events.send(Event::Ended(outcome)).await;
    }
}

impl Drop for Answering {
    fn drop(&mut self) {
        self.chat.answering().remove(&self.id);
        self.chat.ended.notify_waiters();
    }
}

fn shortened(text: &str, most: usize) -> String {
    let mut letters = text.chars();
    let mut short: String = letters.by_ref().take(most).collect();
    if letters.next().is_some() {
        short.push('…');
    }
    short
}
