//! Breaking texts into lines, and filling in the blanks of the original's.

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

/// Puts `values` in for the `%d`, `%ld`, `%s` and the like of one of the original's texts, in
/// their order, and a `%` for `%%`.
#[must_use]
pub fn fill(pattern: &str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut values = values.iter();
    let mut letters = pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '%' {
            out.push(letter);
            continue;
        }
        if letters.peek() == Some(&'%') {
            letters.next();
            out.push('%');
            continue;
        }
        while letters.next_if(|c| !c.is_ascii_alphabetic()).is_some() {}
        while letters.next_if(|c| matches!(c, 'l' | 'h')).is_some() {}
        letters.next();
        if let Some(value) = values.next() {
            out.push_str(&value.to_string());
        }
    }
    out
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

    #[test]
    fn blanks_are_filled_in_order() {
        assert_eq!(fill("%d of %ld", &[&1, &2]), "1 of 2");
        assert_eq!(fill("%d%%/%d%%", &[&5, &10]), "5%/10%");
        assert_eq!(fill("Cost of one %s%s", &[&"Scout"]), "Cost of one Scout");
    }
}
