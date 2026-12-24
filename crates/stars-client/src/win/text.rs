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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_breaks_at_spaces() {
        let text = "one two three";
        let width = Font::Dialog.width("one two");
        assert_eq!(lines(text, Font::Dialog, width), ["one two", "three"]);
        assert_eq!(lines("a\nb", Font::Dialog, 100), ["a", "b"]);
    }
}
