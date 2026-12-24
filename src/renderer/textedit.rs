//! Pure text-editing helpers: grapheme/word/line boundaries and insertion or
//! deletion at a char-index selection.

use super::*;

/// Insert text replacing [anchor, focus) in `value`; returns (next_value, caret_char_idx).
pub(super) fn insert_at_selection(
    value: &str,
    sel: [usize; 2],
    insert: &str,
    multiline: bool,
) -> (String, usize) {
    let lo = sel[0].min(sel[1]);
    let hi = sel[0].max(sel[1]);
    let b0 = char_to_byte(value, lo);
    let b1 = char_to_byte(value, hi);
    let mut ins = String::new();
    for c in insert.chars() {
        if c == '\r' {
            continue;
        }
        if c == '\n' && !multiline {
            continue;
        }
        if !c.is_control() || (c == '\n' && multiline) {
            ins.push(c);
        }
    }
    let next = format!("{}{}{}", &value[..b0], ins, &value[b1..]);
    let caret = byte_to_char(&next, b0 + ins.len());
    (next, caret)
}

pub(super) fn delete_char_range(value: &str, from_char: usize, to_char: usize) -> String {
    let b0 = char_to_byte(value, from_char);
    let b1 = char_to_byte(value, to_char);
    format!("{}{}", &value[..b0], &value[b1..])
}

/// Char index of the previous word boundary (allocation-free).
pub(super) fn word_prev_char(s: &str, pos: usize) -> usize {
    let byte = char_to_byte(s, pos);
    let mut i = s[..byte].chars().count();
    let mut it = s[..byte].chars().rev().peekable();
    while it.peek().is_some_and(|c| c.is_whitespace()) {
        it.next();
        i -= 1;
    }
    while it.peek().is_some_and(|c| !c.is_whitespace()) {
        it.next();
        i -= 1;
    }
    i
}

/// Word segment (char range) around `char_idx`, for double-click selection.
pub(super) fn word_range(s: &str, char_idx: usize) -> (usize, usize) {
    let mut n = 0usize;
    let mut fallback = (char_idx, char_idx);
    for seg in s.split_word_bounds() {
        let len = seg.chars().count();
        if len == 0 {
            continue;
        }
        if char_idx >= n && char_idx < n + len {
            return (n, n + len);
        }
        fallback = (n, n + len);
        n += len;
    }
    fallback
}

/// Logical line (char range, without the trailing newline), for triple-click.
pub(super) fn line_range(s: &str, char_idx: usize) -> (usize, usize) {
    let byte = char_to_byte(s, char_idx);
    let starts = line_starts(s);
    let line = starts.iter().rposition(|&st| st <= byte).unwrap_or(0);
    let start = starts[line];
    let mut end = starts.get(line + 1).copied().unwrap_or(s.len());
    if end > start && s.as_bytes()[end - 1] == b'\n' {
        end -= 1;
    }
    (byte_to_char(s, start), byte_to_char(s, end))
}

/// Char index of the previous grapheme-cluster boundary (emoji/combining marks
/// move and delete as one unit).
pub(super) fn prev_grapheme_char(s: &str, pos: usize) -> usize {
    let byte = char_to_byte(s, pos);
    let mut prev = 0;
    for (b, _) in s.grapheme_indices(true) {
        if b >= byte {
            break;
        }
        prev = b;
    }
    byte_to_char(s, prev)
}

/// Char index of the next grapheme-cluster boundary.
pub(super) fn next_grapheme_char(s: &str, pos: usize) -> usize {
    let byte = char_to_byte(s, pos);
    for (b, _) in s.grapheme_indices(true) {
        if b > byte {
            return byte_to_char(s, b);
        }
    }
    char_len(s)
}

/// Char index of the next word boundary (allocation-free).
pub(super) fn word_next_char(s: &str, pos: usize) -> usize {
    let byte = char_to_byte(s, pos);
    let mut i = s[..byte].chars().count();
    let mut it = s[byte..].chars().peekable();
    while it.peek().is_some_and(|c| !c.is_whitespace()) {
        it.next();
        i += 1;
    }
    while it.peek().is_some_and(|c| c.is_whitespace()) {
        it.next();
        i += 1;
    }
    i
}
