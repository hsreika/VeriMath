use std::fmt::{self, Write};

use unicode_width::UnicodeWidthStr;

use crate::{MAX_INPUT_BYTES, Verdict};

// Keep TeX backslashes and quotes literal. Escape controls and invisible
// formatting characters before using operand text in a terminal.
pub(crate) fn visible(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '\\' | '\'' | '"') {
            out.push(c);
        } else {
            out.extend(c.escape_debug());
        }
    }
    out
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.status.as_str(), self.message)
    }
}

impl std::error::Error for Verdict {}

impl Verdict {
    /// Render a human-readable diagnostic. Pass the original operands to show
    /// a bounded excerpt at the UTF-8 byte offset, when one is available.
    pub fn explain(&self, expected: Option<&str>, actual: Option<&str>) -> String {
        let mut out = self.to_string();
        if let Some(witness) = self.witness {
            write!(out, "\n  witness: {witness}").unwrap();
        }
        let Some(side) = self.side else { return out };
        let source = match side {
            "expected" => expected,
            "actual" => actual,
            _ => None,
        };
        let Some(offset) = self.offset else {
            write!(out, "\n  --> {side}").unwrap();
            return out;
        };
        let Some((before, after)) = source
            .filter(|s| s.len() <= MAX_INPUT_BYTES)
            .and_then(|s| s.split_at_checked(offset))
        else {
            write!(out, "\n  --> {side} (byte {offset})").unwrap();
            return out;
        };
        let line = 1 + before.bytes().filter(|&b| b == b'\n').count();
        let prefix = before.rsplit('\n').next().unwrap_or("");
        let column = 1 + prefix.chars().count();
        let suffix = after.split('\n').next().unwrap_or("");
        // Keep at most 32 source characters on either side. Display columns
        // may differ from the logical column when the source contains Unicode.
        let start = prefix.char_indices().rev().nth(31).map_or(0, |(i, _)| i);
        let end = suffix
            .char_indices()
            .nth(32)
            .map_or(suffix.len(), |(i, _)| i);
        let mut left = if start == 0 {
            String::new()
        } else {
            "...".into()
        };
        left.push_str(&visible(&prefix[start..]));
        let right = visible(&suffix[..end]);
        let more = if end == suffix.len() { "" } else { "..." };
        let pad = " ".repeat(left.width());
        let gutter = line.to_string().len();
        write!(out, "\n  --> {side}:{line}:{column} (byte {offset})\n{line} | {left}{right}{more}\n{:gutter$} | {pad}^", "").unwrap();
        out
    }
}
