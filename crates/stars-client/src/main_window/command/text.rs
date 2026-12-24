//! Texts of the original with their gaps filled in.

use std::fmt::Display;

/// A text with each `%d`, `%ld`, `%s`, `%c` or `%u` replaced by the next of `with`, a number as
/// wide as the text asks for, and `%%` by a percent sign.
#[must_use]
pub fn fill(text: &str, with: &[&dyn Display]) -> String {
    let mut filled = String::new();
    let mut with = with.iter();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter != '%' {
            filled.push(letter);
            continue;
        }
        let mut width = String::new();
        for letter in letters.by_ref() {
            match letter {
                'l' => {}
                digit if digit.is_ascii_digit() => width.push(digit),
                'd' | 'u' | 's' | 'c' => {
                    let value = with.next().map(ToString::to_string).unwrap_or_default();
                    let wide = width.trim_start_matches('0').parse().unwrap_or(0);
                    let pad = if width.starts_with('0') { '0' } else { ' ' };
                    let short = wide - value.chars().count().min(wide);
                    filled.extend(std::iter::repeat_n(pad, short));
                    filled.push_str(&value);
                    break;
                }
                other => {
                    filled.push(other);
                    break;
                }
            }
        }
    }
    filled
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
    fn gaps_are_filled_in_their_order() {
        assert_eq!(fill("%d of %d", &[&133, &146]), "133 of 146");
        assert_eq!(fill("%ldkT", &[&755]), "755kT");
        assert_eq!(fill("%d%%", &[&9]), "9%");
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
