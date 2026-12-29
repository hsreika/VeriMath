//! Numeric restrictions found before a calculated choice. These checks
//! can veto an inconsistent calculation. They never identify an option.
use super::{arithmetic_words, field_start, possible_binding, preceding_field, right_field};
use crate::extraction::{ambiguous, before_tex_spacing, pos};
use crate::relation::Op;

fn history_relation(text: &str) -> Option<(Op, &str)> {
    let op = if let Some(command) = text.strip_prefix('\\') {
        if !matches!(
            command.as_bytes().get(..2),
            Some(b"le" | b"lt" | b"ge" | b"gt" | b"ne" | b"eq")
        ) {
            return None;
        }
        let n = command
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(command.len());
        &text[..1 + n]
    } else if text.as_bytes().get(1) == Some(&b'=') {
        &text[..2]
    } else {
        &text[..text.chars().next()?.len_utf8()]
    };
    let relation = match op {
        // A definition or an apparent value in the work can veto the
        // result. Neither is evidence for accepting a label.
        ":" | "＝" | "≡" | r"\equiv" => Op::Eq,
        "<" | r"\lt" => Op::Lt,
        ">" | r"\gt" => Op::Gt,
        "<=" | "≤" | "⩽" | r"\le" | r"\leq" | r"\leqslant" => Op::Le,
        ">=" | "≥" | "⩾" | r"\ge" | r"\geq" | r"\geqslant" => Op::Ge,
        "!=" | "≠" | r"\ne" | r"\neq" => Op::Ne,
        _ => return None,
    };
    Some((relation, &text[op.len()..]))
}

// In a chain such as 0 < x <= 2, isolate the fields adjacent to each
// operator. A marker inside a command must not split a variable name.
pub(super) fn neighboring_field(text: &str, left: bool) -> &str {
    let mut field = text;
    // Track unmatched parentheses in the same pass as relation markers.
    // For a left field only the suffix after the last relation survives.
    // For a right field stop before the first relation.
    let mut balance = 0isize;
    // Only ASCII or the leading byte of a supported Unicode relation
    // can begin a boundary. history_relation checks the full symbol.
    for (i, c) in text.bytes().enumerate() {
        match c {
            b'(' => balance += 1,
            b')' => balance -= 1,
            b':' if i > 0 && text.as_bytes()[i - 1] == b'\\' => continue,
            b'<' | b'>' | b'!' | b':' | b'\\' | 0xe2 | 0xef => {
                if let Some((_, after)) = history_relation(&text[i..]) {
                    if !left {
                        field = before_tex_spacing(text[..i].trim_end()).trim_end();
                        break;
                    }
                    field = field_start(after);
                    balance = 0;
                }
            }
            _ => {}
        }
    }
    while let Some(prefix) = field
        .strip_suffix(r"\quad")
        .or_else(|| field.strip_suffix(r"\qquad"))
    {
        field = before_tex_spacing(prefix).trim_end();
    }
    // A display can group the whole restriction, e.g. (a > 0).
    // Preserve parentheses belonging to an actual arithmetic operand.
    if left && balance == 1 {
        return field
            .strip_prefix(r"\left(")
            .or_else(|| field.strip_prefix('('))
            .unwrap_or(field)
            .trim_start();
    }
    if !left && balance == -1 {
        return field
            .strip_suffix(r"\right)")
            .or_else(|| field.strip_suffix(')'))
            .unwrap_or(field)
            .trim_end();
    }
    field
}

// A bound may apply to a polynomial in one explicitly named letter.
// Never infer another variable, or count part of a TeX command as one.
fn polynomial_in(s: &str, subject: &str) -> bool {
    if subject.len() != 1 || !subject.as_bytes()[0].is_ascii_alphabetic() || !s.contains(subject) {
        return false;
    }
    let mut seen = false;
    for part in s.split(|c: char| !c.is_ascii_alphabetic()) {
        if part == subject && !s[..pos(s, part)].ends_with('\\') {
            seen = true;
        } else if !matches!(
            part,
            "" | "frac" | "tfrac" | "dfrac" | "left" | "right" | "cdot" | "times"
        ) {
            return false;
        }
    }
    seen
}

// Both sides of a link may depend on the calculated quantity. A
// numeric-to-numeric link matters when it belongs to the same chain.
#[derive(Clone, Copy)]
pub(super) enum Operand<'a> {
    Subject,
    Polynomial(&'a str),
    Number(&'a str),
}

fn numeric(s: &str) -> bool {
    (arithmetic_words(s) || s.contains(r"\text{") || s.contains(r"\big"))
        && (s.bytes().any(|b| b.is_ascii_digit()) || s.contains(r"\pi"))
}

impl<'a> Operand<'a> {
    fn classify(s: &'a str, subject: &str, left: bool, op: Op) -> Option<Self> {
        // Keep a numeric reduction such as 4*2=8 on either side. For
        // mixed equalities the assignment check inspects earlier values.
        if numeric(s) {
            return Some(Self::Number(s));
        }
        let shortened = op != Op::Eq && s.contains('=');
        let s = if shortened {
            if left {
                field_start(s.rsplit('=').next()?)
            } else {
                s.split('=').next()?.trim_end()
            }
        } else {
            s
        };
        // A restriction can follow a prose lead without math delimiters.
        let plain = left
            && s.strip_suffix(subject).is_some_and(|p| {
                p.ends_with(char::is_whitespace) && p.trim_end().ends_with(char::is_alphabetic)
            });
        if plain || possible_binding(s, subject) {
            Some(Self::Subject)
        } else if shortened && numeric(s) {
            Some(Self::Number(s))
        } else if op != Op::Eq && polynomial_in(s, subject) {
            Some(Self::Polynomial(s))
        } else {
            None
        }
    }

    pub(super) fn source(self, value: &'a str) -> &'a str {
        match self {
            Self::Subject => value,
            Self::Number(s) | Self::Polynomial(s) => s,
        }
    }

    pub(super) fn order(self, rhs: Self, value: &'a str) -> Option<std::cmp::Ordering> {
        if matches!(self, Self::Polynomial(_)) || matches!(rhs, Self::Polynomial(_)) {
            return None;
        }
        super::literal_order(self.source(value), rhs.source(value), false)
    }
}

// A stated numeric bound must hold at the submitted value. Keep the
// marker cap independent of how many of the bounds apply to the subject.
pub(super) fn check_bounds(
    work: &str,
    subject: &str,
    mut check: impl FnMut(Op, Operand<'_>, Operand<'_>) -> Result<(), crate::Fault>,
) -> Result<(), crate::Fault> {
    // Each restriction is independent. Search ASCII markers in bulk and
    // decode Unicode operators only when there is non-ASCII text.
    let bytes = work.as_bytes();
    let signs = memchr::memchr3_iter(b'<', b'>', b'!', bytes);
    let commands = memchr::memchr2_iter(b'\\', b':', bytes).filter(|&at| {
        if bytes[at] == b':' {
            at == 0 || bytes[at - 1] != b'\\'
        } else {
            matches!(bytes.get(at + 1), Some(b'l' | b'g' | b'n' | b'e'))
        }
    });
    let symbols = memchr::memchr2_iter(0xe2, 0xef, bytes);
    let bounds = signs
        .chain(commands)
        .chain(symbols)
        .filter_map(|at| history_relation(&work[at..]).map(|(op, tail)| (at, op, tail)));
    for (i, (at, op, tail)) in bounds.enumerate() {
        if i >= 128 {
            return Err(ambiguous("too many numeric restrictions in choice history"));
        }
        // A colon introducing a display often ends a line. Count the
        // marker above, but an empty operand cannot specify a bound.
        if op == Op::Eq && tail.trim_start_matches([' ', '\t', '\r']).starts_with('\n') {
            continue;
        }
        let before = preceding_field(work[..at].trim_end(), true)?;
        let after = right_field(tail.trim_start())?;
        if after.is_empty() {
            continue;
        }
        let lhs = neighboring_field(before, true);
        let Some(l) = Operand::classify(lhs, subject, true, op) else {
            continue;
        };
        let rhs = neighboring_field(after, false);
        let Some(r) = Operand::classify(rhs, subject, false, op) else {
            continue;
        };
        if matches!((l, r), (Operand::Number(_), Operand::Number(_)))
            && (op == Op::Eq || !before.contains(subject) && !after.contains(subject))
        {
            continue;
        }
        check(op, l, r)?;
    }
    Ok(())
}
