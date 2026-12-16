use crate::i18n::{Key, Lang};
use crate::models::AppError;
use std::cmp::Ordering;

const AZ_ALPHABET: &str = "abcçdeəfgğhxıijkqlmnoöprsştuüvyz";

pub fn normalize_display(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn normalize_key(input: &str) -> String {
    let display = normalize_display(input);
    let mut out = String::with_capacity(display.len());
    for ch in display.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            '\u{0307}' => {}
            _ => {
                for lower in ch.to_lowercase() {
                    out.push(lower);
                }
            }
        }
    }
    out
}

fn char_rank(ch: char) -> (u8, u32) {
    let lower = ch.to_lowercase().next().unwrap_or(ch);
    if lower.is_ascii_digit() {
        return (0, lower as u32);
    }
    if let Some(pos) = AZ_ALPHABET.chars().position(|c| c == lower) {
        return (1, pos as u32);
    }
    (2, lower as u32)
}

pub fn az_compare(a: &str, b: &str) -> Ordering {
    let mut left = a.chars().map(char_rank);
    let mut right = b.chars().map(char_rank);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(l), Some(r)) => {
                let ord = l.cmp(&r);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

pub fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Normalizes an Azerbaijani phone number to the canonical `+994 XX XXX XX XX`.
/// Returns `Some("")` for an empty/whitespace-only input and `None` for invalid input.
pub fn normalize_phone(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let body = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if body
        .chars()
        .any(|ch| !(ch.is_ascii_digit() || ch.is_whitespace() || matches!(ch, '(' | ')' | '-')))
    {
        return None;
    }
    let digits: String = body.chars().filter(|ch| ch.is_ascii_digit()).collect();
    let national = match digits.len() {
        9 => digits,
        10 if digits.starts_with('0') => digits[1..].to_string(),
        12 if digits.starts_with("994") => digits[3..].to_string(),
        _ => return None,
    };
    if national.len() != 9 {
        return None;
    }
    Some(format!(
        "+994 {} {} {} {}",
        &national[0..2],
        &national[2..5],
        &national[5..7],
        &national[7..9]
    ))
}

/// Validates optional phone input while preserving the distinction between
/// `None` (omitted, keep existing value) and `Some("")` (explicit clear).
pub fn validate_phone_opt(raw: Option<&str>, lang: Lang) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(value) => normalize_phone(value)
            .map(Some)
            .ok_or_else(|| AppError::validation_key(lang, Key::InvalidPhone)),
    }
}

pub fn validate_display_name(
    raw: &str,
    max: usize,
    lang: Lang,
    empty_key: Key,
) -> Result<String, AppError> {
    let display = normalize_display(raw);
    if display.is_empty() {
        return Err(AppError::validation_key(lang, empty_key));
    }
    if display.chars().count() > max {
        return Err(AppError::validation_key1(lang, Key::NameTooLong, max));
    }
    Ok(display)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_display_trims_and_collapses_whitespace() {
        assert_eq!(
            normalize_display("  A5   Journal \t 2026\n"),
            "A5 Journal 2026"
        );
        assert_eq!(normalize_display("   "), "");
    }

    #[test]
    fn normalize_key_folds_azerbaijani_i_graphemes() {
        assert_eq!(normalize_key("İSTANBUL"), "istanbul");
        assert_eq!(normalize_key("IŞIQ"), "işiq");
        assert_eq!(normalize_key("ılıq"), "iliq");
        assert_eq!(normalize_key("I\u{0307}STANBUL"), "istanbul");
        assert_eq!(normalize_key("  Jurnal   A5 "), "jurnal a5");
    }

    #[test]
    fn az_compare_orders_digits_before_letters_then_other() {
        assert_eq!(az_compare("2", "a"), Ordering::Less);
        assert_eq!(az_compare("a", "b"), Ordering::Less);
        assert_eq!(az_compare("ç", "d"), Ordering::Less);
        assert_eq!(az_compare("ə", "f"), Ordering::Less);
        assert_eq!(az_compare("ğ", "h"), Ordering::Less);
        assert_eq!(az_compare("ı", "i"), Ordering::Less);
        assert_eq!(az_compare("i", "j"), Ordering::Less);
        assert_eq!(az_compare("q", "l"), Ordering::Less);
        assert_eq!(az_compare("s", "ş"), Ordering::Less);
        assert_eq!(az_compare("u", "ü"), Ordering::Less);
        assert_eq!(az_compare("z", "1"), Ordering::Greater);
        assert_eq!(az_compare("a", "a"), Ordering::Equal);
    }

    #[test]
    fn escape_like_escapes_sql_wildcards() {
        assert_eq!(escape_like("100%_\\"), "100\\%\\_\\\\");
        assert_eq!(escape_like("plain"), "plain");
    }

    #[test]
    fn normalize_phone_accepts_local_and_international_forms() {
        let expected = "+994 50 123 45 67";
        for input in [
            "501234567",
            "0501234567",
            "994501234567",
            "+994501234567",
            "+994 50 123 45 67",
            "+994 (50) 123-45-67",
            "  +994 50 123 45 67  ",
        ] {
            assert_eq!(normalize_phone(input).as_deref(), Some(expected), "{input}");
        }
        assert_eq!(normalize_phone(expected).as_deref(), Some(expected));
    }

    #[test]
    fn normalize_phone_empty_and_invalid() {
        assert_eq!(normalize_phone("").as_deref(), Some(""));
        assert_eq!(normalize_phone("   ").as_deref(), Some(""));
        for input in [
            "12345",
            "05012345",
            "+994 50 123 45",
            "+994 50 123 45 678",
            "+995 50 123 45 67",
            "abc501234567",
            "00 50 123 45 67",
            "+994 50 abc 45 67",
        ] {
            assert!(normalize_phone(input).is_none(), "{input}");
        }
    }

    #[test]
    fn validate_phone_opt_distinguishes_missing_empty_and_invalid() {
        assert_eq!(validate_phone_opt(None, Lang::En).unwrap(), None);
        assert_eq!(
            validate_phone_opt(Some(""), Lang::En).unwrap().as_deref(),
            Some("")
        );
        assert_eq!(
            validate_phone_opt(Some("0501234567"), Lang::En)
                .unwrap()
                .as_deref(),
            Some("+994 50 123 45 67")
        );
        let err = validate_phone_opt(Some("123"), Lang::En).unwrap_err();
        assert_eq!(err.code, "validation");
    }
}
