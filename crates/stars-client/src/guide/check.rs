//! Goes through every topic of the file and says what the guide would not show as the file means it.

use stars_formats::help::{Block, HelpFile, Jump, Run};

use super::layout::{Ink, Layout, Page, Symbol, MARGIN};
use super::Loaded;

/// The tops of the pieces of one line differ by less than this, the lines by more.
const SAME_LINE: i32 = 6;

pub struct Complaint {
    pub topic: i32,
    pub title: String,
    pub kind: &'static str,
    pub detail: String,
}

pub struct Report {
    pub topics: usize,
    pub pictures: usize,
    pub complaints: Vec<Complaint>,
}

/// Lays every titled topic out in a window `width` wide and collects the complaints.
#[must_use]
pub fn check(file: HelpFile, width: i32) -> Report {
    let loaded = Loaded::new(file);
    let text_width = width - 2 * MARGIN;
    let mut report = Report {
        topics: 0,
        pictures: 0,
        complaints: Vec::new(),
    };
    let titled: Vec<(i32, String)> = loaded.file.titled_topics().to_vec();
    for (offset, title) in titled {
        let mut complain = |kind, detail: String| {
            report.complaints.push(Complaint {
                topic: offset,
                title: title.clone(),
                kind,
                detail,
            });
        };
        let topic = match loaded.file.topic(offset) {
            Ok(topic) => topic,
            Err(error) => {
                complain("topic does not read", error.to_string());
                continue;
            }
        };
        report.topics += 1;
        let blocks: Vec<&Block> = topic.band.iter().chain(&topic.body).collect();
        for block in &blocks {
            let paragraphs: Vec<_> = match block {
                Block::Text(paragraphs) => paragraphs.iter().collect(),
                Block::Table(table) => table
                    .rows
                    .iter()
                    .flat_map(|row| row.iter().flat_map(|cell| cell.paragraphs.iter()))
                    .collect(),
            };
            for paragraph in paragraphs {
                for run in &paragraph.runs {
                    match run {
                        Run::Text {
                            font, text, jump, ..
                        } => {
                            let Some(face) = loaded.file.font(*font) else {
                                complain("unknown font", format!("font {font}"));
                                continue;
                            };
                            let symbolic = !matches!(face.face.as_str(), "Arial" | "Helv");
                            let unknown = text
                                .chars()
                                .filter(|c| Symbol::of(&face.face, *c).is_none());
                            if let (true, Some(letter)) = (symbolic, unknown.clone().next()) {
                                complain(
                                    "symbol not drawn",
                                    format!("{:?} in {}", letter, face.face),
                                );
                            }
                            match jump {
                                Some(Jump::Missing) => complain("jump to nowhere", text.clone()),
                                Some(Jump::Macro(name)) => complain("macro", name.clone()),
                                Some(Jump::Topic(t) | Jump::Popup(t))
                                    if loaded.file.topic(*t).is_err() =>
                                {
                                    complain("jump to a topic that does not read", text.clone());
                                }
                                _ => {}
                            }
                        }
                        Run::Picture { number, .. } => match loaded.image(*number) {
                            Some(_) => report.pictures += 1,
                            None => complain("picture not drawn", format!("bm{number}")),
                        },
                        Run::Tab | Run::Break => {}
                    }
                }
            }
        }
        let band = Layout::new(&loaded).lay(&topic.band, text_width);
        let body = Layout::new(&loaded).lay(&topic.body, text_width);
        for (name, page) in [("band", &band), ("body", &body)] {
            let beyond: Vec<&str> = page
                .pieces
                .iter()
                .filter_map(|p| match &p.ink {
                    Ink::Text { text, look, .. } => {
                        let shown = text.trim_end_matches(' ');
                        let right = p.area.left + look.font.width(shown);
                        (right > text_width || p.area.left < 0).then_some(shown)
                    }
                    Ink::Picture(_) => (p.area.right > text_width).then_some("a picture"),
                    _ => None,
                })
                .collect();
            if let Some(first) = beyond.first() {
                complain(
                    "beyond the edge",
                    format!("{} piece(s) of the {name}, first {first:?}", beyond.len()),
                );
            }
            for hot in &page.hot {
                if matches!(hot.jump, Jump::Missing) {
                    complain("hotspot to nowhere", format!("at {:?}", hot.area));
                }
            }
            for (line_top, stop) in &page.tabs {
                let across = page.pieces.iter().find_map(|p| match &p.ink {
                    Ink::Text { text, look, .. } => {
                        let on_line = p.area.top >= *line_top && p.area.top < line_top + SAME_LINE;
                        let right = p.area.left + look.font.width(text.trim_end_matches(' '));
                        (on_line && p.area.left < *stop && right > *stop).then_some(text.as_str())
                    }
                    _ => None,
                });
                if let Some(text) = across {
                    complain(
                        "text written across a tab",
                        format!("{text:?} in the {name}"),
                    );
                }
            }
        }
        let meant = plain_letters(&topic.band) + &plain_letters(&topic.body);
        let shown = laid_letters(&band) + &laid_letters(&body);
        if meant != shown {
            complain(
                "text lost",
                format!("{} letters meant, {} shown", meant.len(), shown.len()),
            );
        }
    }
    report
}

/// The letters of the text, spaces left out, as the file means them.
fn plain_letters(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut take = |paragraph: &stars_formats::help::Paragraph| {
        for run in &paragraph.runs {
            if let Run::Text { text, .. } = run {
                out.extend(text.chars().filter(|c| *c != ' '));
            }
        }
    };
    for block in blocks {
        match block {
            Block::Text(paragraphs) => paragraphs.iter().for_each(&mut take),
            Block::Table(table) => {
                for row in &table.rows {
                    for cell in row {
                        cell.paragraphs.iter().for_each(&mut take);
                    }
                }
            }
        }
    }
    out
}

/// The same letters as they were laid out.
fn laid_letters(page: &Page) -> String {
    let mut out = String::new();
    for piece in &page.pieces {
        match &piece.ink {
            Ink::Text { text, .. } => out.extend(text.chars().filter(|c| *c != ' ')),
            Ink::Symbol(symbol, _) => out.push(match symbol {
                Symbol::Diamond => '¨',
                Symbol::DoubleArrow => 'Þ',
                Symbol::Degree => '°',
                Symbol::ArrowHead => 'Ø',
            }),
            Ink::Picture(_) | Ink::Rule => {}
        }
    }
    out
}
