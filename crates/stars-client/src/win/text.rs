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
/// their order and as wide as the text asks for, and a `%` for `%%`.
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
        if letters.next_if_eq(&'%').is_some() {
            out.push('%');
            continue;
        }
        let mut width = String::new();
        while let Some(digit) = letters.next_if(char::is_ascii_digit) {
            width.push(digit);
        }
        while letters.next_if(|c| matches!(c, 'l' | 'h')).is_some() {}
        letters.next();
        let value = values.next().map(ToString::to_string).unwrap_or_default();
        let wide = width.parse().unwrap_or(0);
        let pad = if width.starts_with('0') { '0' } else { ' ' };
        let short = wide - value.chars().count().min(wide);
        out.extend(std::iter::repeat_n(pad, short));
        out.push_str(&value);
    }
    out
}

/// A number with a comma before every three digits.
#[must_use]
pub fn with_commas(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut text = String::new();
    if number < 0 {
        text.push('-');
    }
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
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
        assert_eq!(fill("%ld.%02ld %s", &[&415, &7, &"l.y."]), "415.07 l.y.");
        assert_eq!(fill(" for %d year%c", &[&2, &'s']), " for 2 years");
    }

    #[test]
    fn large_numbers_get_commas() {
        assert_eq!(with_commas(146_200), "146,200");
        assert_eq!(with_commas(999), "999");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }
}
