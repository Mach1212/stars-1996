//! The Player's Guide as the chatbot reads it: searched by words, and one topic at a time.

use std::cmp::Reverse;

use serde::Serialize;
use stars_formats::help::HelpFile;
use stars_formats::FormatError;

/// How many topics a search finds.
const MOST: usize = 8;
/// How many letters of a topic a search shows, and how many of them stand before the word it found.
const SHOWN: usize = 240;
const BEFORE: usize = 60;
/// More words in one topic make it no better.
const ENOUGH: usize = 50;

pub struct Guide {
    topics: Vec<Topic>,
}

struct Topic {
    title: String,
    text: String,
    /// Both in small letters, each word after a space.
    title_words: String,
    words: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    pub id: usize,
    pub title: String,
    pub snippet: String,
}

impl Guide {
    pub fn read(help: Vec<u8>) -> Result<Self, FormatError> {
        let file = HelpFile::read(help)?;
        let topics = file.titled_topics().iter().map(|(topic, title)| {
            let text = file.topic(*topic)?.plain_text();
            Ok((title.clone(), text))
        });
        Ok(Self::of(topics.collect::<Result<Vec<_>, FormatError>>()?))
    }

    pub fn of(topics: Vec<(String, String)>) -> Self {
        let topics = topics.into_iter().map(|(title, text)| Topic {
            title_words: spaced(&title),
            words: spaced(&text),
            title,
            text,
        });
        Self {
            topics: topics.collect(),
        }
    }

    /// A topic's title and text.
    pub fn topic(&self, id: usize) -> Option<(&str, &str)> {
        let topic = self.topics.get(id)?;
        Some((&topic.title, &topic.text))
    }

    /// The topics with words that begin as those asked for do: first those with the most of them,
    /// then those with them in the title.
    pub fn search(&self, query: &str) -> Vec<Found> {
        let mut starts: Vec<String> = words(query)
            .filter(|word| word.chars().nth(1).is_some())
            .map(|word| format!(" {}", word.to_lowercase()))
            .collect();
        starts.sort();
        starts.dedup();
        let mut ranked = Vec::new();
        for (id, topic) in self.topics.iter().enumerate() {
            let (mut distinct, mut titles, mut hits) = (0, 0, 0);
            for start in &starts {
                let in_title = topic.title_words.contains(start);
                let count = topic.words.matches(start).take(ENOUGH).count();
                distinct += usize::from(in_title || count > 0);
                titles += usize::from(in_title);
                hits += count;
            }
            if distinct > 0 {
                ranked.push((Reverse((distinct, titles, hits.min(ENOUGH))), id));
            }
        }
        ranked.sort_unstable();
        let best = ranked.into_iter().take(MOST);
        best.map(|(_, id)| Found {
            id,
            title: self.topics[id].title.clone(),
            snippet: snippet(&self.topics[id].text, &starts),
        })
        .collect()
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn spaced(text: &str) -> String {
    words(text)
        .map(|word| format!(" {}", word.to_lowercase()))
        .collect()
}

/// The part of a text around the first of the words.
fn snippet(text: &str, starts: &[String]) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    let before = starts.iter().find_map(|start| lower.split_once(start));
    let from = before.map_or(0, |(before, _)| {
        before.chars().count().saturating_sub(BEFORE)
    });
    let mut letters = text.chars().skip(from);
    let shown: String = letters.by_ref().take(SHOWN).collect();
    let dots = |cut| if cut { "…" } else { "" };
    format!(
        "{}{shown}{}",
        dots(from > 0),
        dots(letters.next().is_some())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_the_topic_with_the_most_of_the_words_first() {
        let topic = |title: &str, text: &str| (title.to_string(), text.to_string());
        let guide = Guide::of(vec![
            topic("Mines", "Mines dig minerals."),
            topic("Minefields", "Fields of mines decay each year."),
            topic("Stargates", "Gates move fleets."),
        ]);
        let found = guide.search("How do minefields decay?");
        let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Minefields"]);
        let found = guide.search("mine decay");
        let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Minefields", "Mines"]);
        assert!(guide.search("a ?").is_empty());
    }
}
