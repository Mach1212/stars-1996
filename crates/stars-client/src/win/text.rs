//! Breaking texts into lines.

use crate::gfx::Font;

/// The lines a text takes, none wider than `width` unless one word is, broken where a space is.
#[must_use]
pub fn lines(text: &str, font: Font, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.trim_end_matches('\r').split_inclusive(' ') {
            let longer = format!("{line}{}", word.trim_end());
            if !line.is_empty() && font.width(&longer) > width {
                lines.push(line.trim_end().to_string());
                line.clear();
            }
            line.push_str(word);
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

/// A text of the original with what its `%d`, `%ld`, `%s` and `%c` stand for written in, and `%%` as
/// the one sign it means.
#[must_use]
pub fn filled(pattern: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut values = values.iter();
    let mut letters = pattern.chars();
    while let Some(letter) = letters.next() {
        if letter != '%' {
            out.push(letter);
            continue;
        }
        let kind = match letters.next() {
            Some('l') => letters.next(),
            kind => kind,
        };
        match kind {
            Some('%') => out.push('%'),
            Some('d' | 's' | 'c') => {
                if let Some(value) = values.next() {
                    out.push_str(&value.to_string());
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fills_in_what_a_text_leaves_open() {
        assert_eq!(filled("%d%% of %s", &[&5, &"all"]), "5% of all");
        assert_eq!(filled("%ld year%c", &[&2, &'s']), "2 years");
    }

    #[test]
    fn it_breaks_at_spaces() {
        let text = "one two three";
        let width = Font::Dialog.width("one two");
        assert_eq!(lines(text, Font::Dialog, width), ["one two", "three"]);
        assert_eq!(lines("a\nb", Font::Dialog, 100), ["a", "b"]);
    }
}
