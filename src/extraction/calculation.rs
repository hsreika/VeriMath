//! Bounded syntax and literal comparisons for evidence in a derivation.
//! The verifier reads the submitted conclusion separately.
mod bounds;
mod deduction;
use super::choices;
use bounds::{check_bounds, neighboring_field};

// An implication can finish a calculation in the same display. Consume
// every link. An arrow starting a new branch or replacing another solved
// value for the requested subject is not a single deduction.
pub(super) fn derived_equation<'a>(text: &'a str, subject: &str) -> Option<(&'a str, &'a str)> {
    let (_, value) = text.rsplit_once('=')?;
    // Match from the left so a row break followed by a TeX command
    // (for example "\\\lambda") retains the command's own backslash.
    if let Some((end, separator)) = text.match_indices(r"\\").last() {
        let rows = &text[..end];
        let last = &text[end + separator.len()..];
        // A line break alone implies no relationship. A change of left
        // side needs a linear equation with the same unique solution.
        let (lhs, rhs) = last.trim().split_once('=')?;
        let value = value.trim();
        if !same_subject(lhs, subject)
            || !literal(value)
            || !rhs.split('=').all(|s| same_literal(s.trim(), value))
            || !rows.split(r"\\").enumerate().all(|(i, row)| {
                i < 15
                    && row.split_once('=').is_some_and(|(a, b)| {
                        if subject.contains('_') && same_subject(a, subject) {
                            // Repeated indexed formulas retain the same
                            // checks as single-line reductions.
                            reduction_step(b.trim(), value).is_some()
                        } else {
                            linear_step(a.trim(), b.trim(), subject, value) == Some(true)
                        }
                    })
            })
        {
            return None;
        }
        return Some((lhs, rhs));
    }
    derivation_tail(text, subject, value.trim())?.split_once('=')
}

// Recognize up to eight signed integer terms, each constant or a multiple
// of one symbol. The 9-digit coefficient cap and small_ratio's 18-digit
// bound keep both cross products within i128.
fn linear_side(mut text: &str, symbol: &str) -> Option<(i128, i128)> {
    let (mut slope, mut constant) = (0, 0);
    for i in 0..8 {
        let sign = match text.as_bytes().first()? {
            b'-' => -1,
            b'+' => 1,
            _ if i == 0 => 1,
            _ => return None,
        };
        let term = text.strip_prefix(['+', '-']).unwrap_or(text).trim_start();
        let tail = term.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = &term[..term.len() - tail.len()];
        if digits.len() > 9 {
            return None;
        }
        text = tail.trim_start();
        if !digits.is_empty()
            && let Some(rest) = text
                .strip_prefix('*')
                .or_else(|| text.strip_prefix(r"\cdot"))
                .or_else(|| text.strip_prefix(r"\times"))
        {
            if !text.starts_with('*') && rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
                return None;
            }
            text = rest.trim_start();
            if !text.starts_with(symbol) {
                return None;
            }
        }
        if let Some(rest) = text.strip_prefix(symbol) {
            slope += sign
                * if digits.is_empty() {
                    1
                } else {
                    digits.parse::<i128>().ok()?
                };
            text = rest.trim_start();
        } else {
            constant += sign * digits.parse::<i128>().ok()?;
        }
        if text.is_empty() {
            return Some((slope, constant));
        }
    }
    None
}

// Unsupported algebra supplies no proof. A recognized row must have a
// nonzero net coefficient and satisfy the exact value from the submission.
fn linear_step(lhs: &str, rhs: &str, symbol: &str, value: &str) -> Option<bool> {
    // A product or an indexed quantity must occur as the complete,
    // already named subject. Never infer a new grouping of its terms.
    if !literal(value)
        || !(deduction::calculation_symbol(symbol).is_some()
            || matches!(
                symbol.as_bytes(),
                [b'a'..=b'z', b'a'..=b'z']
                    | [b'a'..=b'z', b'a'..=b'z', b'a'..=b'z']
                    | [b'a'..=b'z', b'_', b'0'..=b'9']
                    | [b'a'..=b'z', b'_', b'{', b'0'..=b'9', b'}']
            ))
    {
        return None;
    }
    if lhs == symbol && literal(rhs) {
        return Some(same_literal(rhs, value));
    }
    let (a, b) = linear_side(lhs, symbol)?;
    let (c, d) = linear_side(rhs, symbol)?;
    let (n, q) = small_ratio(value)?;
    Some(a != c && (a - c) * n == (d - b) * q)
}

// Consume a bounded sequence of complete equations. When a previous
// calculation repeats the result, its prefix must stop at the last arrow.
fn derivation_tail<'a>(text: &'a str, subject: &str, value: &str) -> Option<&'a str> {
    for arrow in deduction::ARROWS {
        if !text.contains(arrow) {
            continue;
        }
        let mut steps = text.split(arrow).peekable();
        for _ in 0..16 {
            let step = steps.next()?.trim();
            let Some(next) = steps.peek() else {
                return Some(step);
            };
            let (lhs, rhs) = step.split_once('=')?;
            if (arrow.starts_with('\\') && next.starts_with(|c: char| c.is_ascii_alphabetic()))
                || !field(lhs.trim())
                || !field(rhs.trim())
                || same_subject(lhs, subject)
                || linear_step(lhs.trim(), rhs.trim(), subject, value) == Some(false)
            {
                return None;
            }
            if let Some(rest) = lhs.trim().strip_prefix(['-', '+'])
                && same_subject(rest, subject)
                && !(lhs.starts_with('-')
                    && scaled_binding("-", subject, rhs.trim(), value) == Some(true))
            {
                return None;
            }
        }
        return None;
    }
    Some(text)
}

pub(super) const DISPLAY_BYTES: usize = 512;

pub(super) fn terminal_math(prior: &str) -> Option<(&str, &str)> {
    let end = prior.trim_end();
    let end = end.strip_suffix('.').unwrap_or(end).trim_end();
    for (open, close) in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")] {
        if let Some(body) = end.strip_suffix(close) {
            let (work, math) = body.rsplit_once(open)?;
            if math.len() > DISPLAY_BYTES || work.ends_with('$') || math.contains(close) {
                return None;
            }
            let math = math.trim();
            return Some((work, math.strip_suffix('.').unwrap_or(math).trim_end()));
        }
    }
    None
}

pub(super) fn same_subject(left: &str, right: &str) -> bool {
    let unspaced = |c: &char| !c.is_whitespace();
    left.chars()
        .filter(unspaced)
        .eq(right.chars().filter(unspaced))
}

// A rejection test only. Redundant grouping or TeX layout can disguise
// another assignment, e.g. (x) = 3 or a_{2} = 4. Ignoring the grouping can
// also conflate distinct expressions, so never use this to prove equality.
pub(super) fn possible_binding(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    if different_initial(left, right) {
        return false;
    }
    fn significant(c: &char) -> bool {
        !c.is_whitespace() && !matches!(c, '(' | ')' | '{' | '}' | '[' | ']')
    }
    if !left.contains('\\') && !right.contains('\\') {
        return left
            .chars()
            .filter(significant)
            .eq(right.chars().filter(significant));
    }
    // Compare lazily. A different first symbol of a TeX expression
    // rules out a match without searching for the next backslash.
    fn symbols(mut rest: &str) -> impl Iterator<Item = char> {
        std::iter::from_fn(move || {
            loop {
                let c = rest.chars().next()?;
                rest = &rest[c.len_utf8()..];
                if c == '\\' {
                    rest = match rest.as_bytes().first() {
                        Some(b'l') => rest.strip_prefix("left"),
                        Some(b'r') => rest.strip_prefix("right"),
                        Some(b'q') => rest
                            .strip_prefix("quad")
                            .or_else(|| rest.strip_prefix("qquad")),
                        Some(b',' | b';' | b':' | b'!') => Some(&rest[1..]),
                        _ => None,
                    }
                    .unwrap_or(rest);
                } else if significant(&c) {
                    return Some(c);
                }
            }
        })
    }
    symbols(left).eq(symbols(right))
}

// Neither grouping nor TeX spacing can change a leading ASCII letter
// or digit. Most of the equations refer to other quantities.
fn different_initial(left: &str, right: &str) -> bool {
    matches!((left.as_bytes().first(), right.as_bytes().first()),
        (Some(a), Some(b)) if a != b && a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric())
}

// A suffix of the left side is not itself the quantity being assigned.
// Require both a closed math span and a complete operand before the
// operator. A list bullet or an isolated sign cannot hide an assignment.
fn compound_left(before: &str, after: &str) -> bool {
    let before = &before[before.ceil_char_boundary(before.len().saturating_sub(512))..];
    let after = &after[..after.floor_char_boundary(after.len().min(512))];
    let prefix = before.trim_end();
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$", "$")]
        .into_iter()
        .any(|(open, close)| {
            let Some((_, lhs)) = prefix.rsplit_once(open) else {
                return false;
            };
            let Some((rhs, _)) = after.split_once(close) else {
                return false;
            };
            if lhs.contains(close) || rhs.contains(open) {
                return false;
            }
            let lhs = lhs.trim();
            // An argument of a function or an index isn't assigned the
            // result of the entire expression. Require a closed math span.
            if lhs.strip_suffix('_').is_some_and(|base| {
                base.ends_with(|c: char| c.is_ascii_alphabetic())
                    && !base.contains(['=', ',', ';', ':'])
            }) {
                return choices::complete_boundaries(rhs);
            }
            if matches!(lhs, r"\cos" | r"\sin" | r"\tan")
                || (!lhs.is_empty() && lhs.bytes().all(|b| b.is_ascii_digit()))
            {
                return numeric_result(rhs);
            }
            lhs.strip_suffix(['+', '-', '*', '/', '^', '_'])
                .is_some_and(|operand| field(operand.trim()) && numeric_result(rhs))
        })
}

// An earlier closed assignment to the same quantity can be a competing
// result. Do not choose between them, even if the last result looks simpler.
pub(super) fn earlier_value(work: &str, lower: &str, subject: &str) -> bool {
    competing_value(work, lower, subject, None)
}

pub(super) fn value_verb(verb: &str) -> Option<&str> {
    let choices: &[&str] = match verb.as_bytes().first()? {
        b'i' => &["is equal to", "is assigned", "is"],
        b'w' => &["was found to be", "was"],
        b'e' => &["equals", "evaluates to"],
        b'h' => &["has numerical value", "has value", "has the value"],
        b'y' => &["yields"],
        b'm' => &["must be"],
        b't' => &["takes the value"],
        _ => return None,
    };
    choices.iter().find_map(|s| verb.strip_prefix(s))
}

fn without_equality(rest: &str) -> &str {
    rest.strip_prefix("or equal to ").unwrap_or(rest)
}

// A prose assertion can use a plain name or a math-delimited name. Only
// match a numeric predicate, so "x is real" remains a description.
pub(super) fn numeric_predicate(rest: &str, delimited: bool) -> bool {
    // Most closing delimiters are followed by punctuation or another
    // operation. Only decode a whitespace run for a potential predicate.
    if rest
        .as_bytes()
        .first()
        .is_none_or(|b| b.is_ascii() && !matches!(b, b'\t'..=b'\r' | b' ' | b':' | b'='))
    {
        return false;
    }
    let verb = rest.trim_start();
    // Prose inequalities are evidence of a restriction, but do not
    // have the unambiguous operand boundaries of a displayed formula.
    let bound = verb.strip_prefix("is ").unwrap_or(verb);
    let tail = if rest.len() != verb.len()
        && let Some(value) = match bound.as_bytes().first() {
            Some(b'g') => bound.strip_prefix("greater than ").map(without_equality),
            Some(b'l') => bound.strip_prefix("less than ").map(without_equality),
            Some(b'a') => bound
                .strip_prefix("at least ")
                .or_else(|| bound.strip_prefix("at most ")),
            _ => None,
        } {
        value
    } else if delimited && let Some(value) = verb.strip_prefix('=') {
        value
    } else if let Some(value) = verb.strip_prefix(':') {
        if value
            .trim_start_matches([' ', '\t'])
            .starts_with(['\r', '\n'])
        {
            return false;
        }
        value
    } else if rest.len() != verb.len()
        && let Some(value) = value_verb(verb)
        && value.starts_with(char::is_whitespace)
    {
        value
    } else {
        return false;
    };
    let lead = tail.trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '$' | '\\' | '(' | '[' | '-' | '−' | '+')
    });
    if !lead.starts_with(|c: char| c.is_ascii_digit())
        && !["frac", "tfrac", "dfrac", "sqrt", "pi"]
            .iter()
            .any(|s| lead.starts_with(s))
    {
        return false;
    }
    // A distance in a sequence describes a position, not a value.
    let relation = lead.trim_start_matches(|c: char| c.is_ascii_digit());
    !relation.starts_with(" terms after ") && !relation.starts_with(" terms before ")
}

fn field_start(mut text: &str) -> &str {
    loop {
        let cmd = match text.as_bytes().first() {
            Some(b' ' | b'\t' | b'&') => {
                text = &text[1..];
                continue;
            }
            Some(b'\\') => &text[1..],
            _ => return text,
        };
        let Some(rest) = cmd.strip_prefix([',', ':', ';', '!']).or_else(|| {
            ["quad", "qquad", "displaystyle"]
                .iter()
                .find_map(|name| cmd.strip_prefix(name))
                .filter(|s| !s.starts_with(|c: char| c.is_ascii_alphabetic()))
        }) else {
            return text;
        };
        text = rest;
    }
}

fn left_field(lhs: &str) -> Result<&str, crate::Fault> {
    preceding_field(lhs, false)
}

// Never treat a clipped prefix or suffix as a complete restriction.
// Seek a real boundary within the existing 512-byte window.
fn preceding_field(lhs: &str, keep_equalities: bool) -> Result<&str, crate::Fault> {
    let clipped = lhs.len() > 512;
    let lhs = &lhs[lhs.ceil_char_boundary(lhs.len().saturating_sub(512))..];
    let lhs =
        super::before_tex_spacing(lhs.trim_end_matches([' ', '\t', '&'])).trim_end_matches(':');
    // Stop at the nearest boundary in one pass. There can be many
    // short equations inside the same window.
    let bytes = lhs.as_bytes();
    for (i, c) in lhs.bytes().enumerate().rev() {
        match c {
            b'\n' | b'$' => {}
            b'=' if !keep_equalities => {}
            b',' | b';' if i == 0 || bytes[i - 1] != b'\\' => {}
            b'[' | b'(' | b'\\' if i > 0 && bytes[i - 1] == b'\\' => {}
            b'\\' => {
                if let Some(rest) = after_separator(&lhs[i..]) {
                    return Ok(field_start(rest.trim()));
                }
                continue;
            }
            // Only the leading byte of ⇒ can start a wide separator.
            0xe2 if lhs[i..].starts_with('⇒') => {
                return Ok(field_start(lhs[i + '⇒'.len_utf8()..].trim()));
            }
            _ => continue,
        }
        return Ok(field_start(lhs[i + 1..].trim()));
    }
    if clipped {
        return Err(super::ambiguous("incomplete operand in choice history"));
    }
    Ok(field_start(lhs.trim()))
}

// Layout and implication commands can separate assignments in a single
// display. These boundaries are only used to detect competing work.
fn after_separator(s: &str) -> Option<&str> {
    let end = match s.as_bytes().get(1)? {
        b'i' => s.strip_prefix(r"\implies")?,
        b'R' => s.strip_prefix(r"\Rightarrow")?,
        b'L' => s.strip_prefix(r"\Longrightarrow")?,
        b'b' => {
            return s
                .strip_prefix(r"\begin{aligned}")
                .or_else(|| s.strip_prefix(r"\begin{cases}"));
        }
        _ => return None,
    };
    (!end.starts_with(|c: char| c.is_ascii_alphabetic())).then_some(end)
}

fn right_field(rhs: &str) -> Result<&str, crate::Fault> {
    let clipped = rhs.len() > 512;
    let rhs = &rhs[..rhs.floor_char_boundary(rhs.len().min(512))];
    let rhs = field_start(rhs);
    let end = rhs.bytes().enumerate().find_map(|(i, c)| match c {
        b'\n' | b'$' | b'&' => Some(i),
        b',' | b';' if i == 0 || rhs.as_bytes()[i - 1] != b'\\' => Some(i),
        b'\\'
            if rhs[i + 1..].starts_with([']', ')', '\\'])
                || rhs[i..].starts_with(r"\tag{")
                || rhs[i..].starts_with(r"\end{")
                || after_separator(&rhs[i..]).is_some() =>
        {
            Some(i)
        }
        0xe2 if rhs[i..].starts_with('⇒') => Some(i),
        _ => None,
    });
    if clipped && end.is_none() {
        return Err(super::ambiguous("incomplete operand in choice history"));
    }
    let right = super::before_tex_spacing(rhs[..end.unwrap_or(rhs.len())].trim()).trim_end();
    Ok(right.strip_suffix('.').unwrap_or(right))
}

// Look at the whole nearby field for a disguised or reversed assignment.
// This may veto a submission, but it never supplies a value or a label.
fn competing_layout(lhs: &str, rhs: &str, subject: &str, result: &str) -> bool {
    let last = lhs.as_bytes().last();
    let grouped = (matches!(last, Some(b')' | b'}' | b']' | b',' | b';' | b'!' | b':'))
        || lhs.ends_with(r"\quad")
        || (subject.ends_with('}') && last.is_some_and(u8::is_ascii_digit))
        || (last == subject.as_bytes().last() && subject.contains(['_', '^', '{'])))
        && !lhs.ends_with(subject);
    let reverse = (last.is_some_and(u8::is_ascii_digit)
        || lhs.ends_with(['}', ')'])
        || lhs.ends_with(r"\pi"))
        && (rhs.as_bytes().first() == subject.as_bytes().first()
            || rhs.starts_with(['(', '{', '[', '\\']));
    if !grouped && !reverse {
        return false;
    }
    let Ok(left) = left_field(lhs) else {
        return true;
    };
    let grouped = grouped && possible_binding(left, subject) && !same_subject(left, subject);
    let numeric = |s: &str| closed_constant(s) || binary_step(s).is_some();
    if !grouped && (!reverse || !numeric(left)) {
        return false;
    }
    let Ok(right) = right_field(rhs) else {
        return true;
    };
    if grouped {
        return right
            .split('=')
            .map(str::trim)
            .any(|step| numeric(step) && !same_literal(step, result));
    }
    possible_binding(right.split('=').next().unwrap_or(right), subject)
        && !same_literal(left, result)
}

pub(super) fn competing_value(
    work: &str,
    lower: &str,
    subject: &str,
    result: Option<&str>,
) -> bool {
    if let Some(value) = result
        && check_bounds(work, subject, |op, lhs, rhs| {
            let order = lhs.order(rhs, value);
            if order.is_some_and(|ord| op.holds(ord as i8)) {
                Ok(())
            } else {
                Err(super::ambiguous("unverified numeric bound"))
            }
        })
        .is_err()
    {
        return true;
    }
    competing_assignment(work, lower, subject, result)
}

pub(super) fn competing_assignment(
    work: &str,
    lower: &str,
    subject: &str,
    result: Option<&str>,
) -> bool {
    if !subject.is_empty()
        && memchr::memmem::find_iter(work.as_bytes(), subject.as_bytes()).any(|at| {
            let left = &work[..at];
            (left.is_empty() || left.ends_with(|c: char| c.is_whitespace() || c == ':'))
                && numeric_predicate(&lower[at + subject.len()..], false)
        })
    {
        return true;
    }
    // The name may end at a delimiter before the assignment itself, as in
    // "\(x\) equals 7." Check the written subject without the delimiters.
    for at in memchr::memchr3_iter(b')', b']', b'$', work.as_bytes()) {
        let (head, open) = match work.as_bytes()[at] {
            b'$' => (&work[..at], "$"),
            b')' | b']' if work[..at].ends_with('\\') => (
                &work[..at - 1],
                if work.as_bytes()[at] == b')' {
                    r"\("
                } else {
                    r"\["
                },
            ),
            _ => continue,
        };
        if !numeric_predicate(&lower[at + 1..], true) {
            continue;
        }
        if let Some((intro, name)) =
            head[head.ceil_char_boundary(head.len().saturating_sub(512))..].rsplit_once(open)
            && possible_binding(name, subject)
            && !intro.ends_with("denominator of ")
            && !intro.ends_with("numerator of ")
        {
            return true;
        }
    }
    for at in memchr::memmem::find_iter(lower.as_bytes(), b"value of ") {
        let start = at + "value of ".len();
        let tail = &lower[start..];
        let Some(end) = tail[..tail.floor_char_boundary(tail.len().min(256))].find(" is ") else {
            continue;
        };
        let name = work[start..start + end].trim();
        let math = name
            .strip_prefix(r"\(")
            .and_then(|s| s.strip_suffix(r"\)"))
            .or_else(|| name.strip_prefix('$')?.strip_suffix('$'))
            .unwrap_or(name);
        if possible_binding(math, subject) {
            return true;
        }
    }
    // An ordinary binding ends in the same token bytes. Only the less
    // common spaced variant needs two reverse Unicode iterators.
    let last = subject.trim_end().as_bytes().last();
    for (count, at) in memchr::memchr_iter(b'=', work.as_bytes()).enumerate() {
        if count >= 128 {
            return true;
        }
        let lhs = work[..at].trim_end();
        let rhs = work[at + 1..].trim_start();
        if let Some(result) = result
            && competing_layout(lhs, rhs, subject, result)
        {
            return true;
        }
        if last.is_some() && lhs.as_bytes().last() != last {
            continue;
        }
        let prefix = lhs.strip_suffix(subject);
        if prefix.is_none() {
            let mut left = lhs.chars().rev().filter(|c| !c.is_whitespace());
            if !subject
                .chars()
                .rev()
                .filter(|c| !c.is_whitespace())
                .all(|c| left.next() == Some(c))
            {
                continue;
            }
        }
        // A coefficient next to a variable is part of the left hand
        // side. For example 3x = 12 does not assign the value 12 to x.
        if let Some(prefix) = prefix
            && ((!subject.starts_with(|ch: char| ch.is_ascii_digit())
                && prefix.ends_with(|ch: char| ch.is_ascii_digit()))
                || compound_left(prefix, rhs))
        {
            continue;
        }
        // A previously solved quantity can be used in a later calculation.
        // Only a complete math span can corroborate it. A numeric prefix,
        // another equality or a different value remains a competing claim.
        if let Some(value) = result
            && let Some(before) = prefix
            && repeated_value(before, subject, rhs, value)
        {
            continue;
        }
        let rhs = rhs.split([',', ';', '\n', '$']).next().unwrap_or("");
        let end = rhs.split_once(r"\)").map_or(rhs, |(n, _)| n);
        let end = end.split_once(r"\]").map_or(end, |(n, _)| n).trim();
        let end = end.strip_suffix('.').unwrap_or(end).trim();
        // Work such as x = 2+3 = 5 assigns a value even though its first
        // link is an expression. A later reduction must not conceal it.
        if end.len() > 512
            || end.split('=').enumerate().any(|(i, item)| {
                let item = item.trim();
                if invalid_divisor(item) {
                    return true;
                }
                let operation = binary_step(item);
                // A bare literal binding must fill its own display (above).
                // Check a reduction even if a later link repeats the result.
                (closed_constant(item) || operation.is_some())
                    && ((i == 0 && operation.is_none_or(|(_, op, _)| op == '/'))
                        || result.is_none_or(|value| !same_literal(item, value)))
            })
        {
            return true;
        }
    }
    false
}

fn repeated_value(before: &str, subject: &str, rhs: &str, value: &str) -> bool {
    let before = &before[before.ceil_char_boundary(before.len().saturating_sub(512))..];
    let rhs = &rhs[..rhs.floor_char_boundary(rhs.len().min(512))];
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$", "$")]
        .into_iter()
        .any(|(open, close)| {
            let Some((_, prefix)) = before.rsplit_once(open) else {
                return false;
            };
            let Some((written, _)) = rhs.split_once(close) else {
                return false;
            };
            let written = written.trim();
            let end = prefix.trim_end();
            if end.is_empty()
                || ((end.ends_with('⇒')
                    || (end.len() < prefix.len()
                        && (end.ends_with(r"\implies") || end.ends_with(r"\Rightarrow"))))
                    && derivation_tail(prefix, subject, value) == Some(""))
            {
                return closed_constant(written) && same_literal(written, value);
            }
            scaled_binding(prefix, subject, written, value) == Some(true)
        })
}

// Check -x or c \cdot f(3) against the stated value. A sign or a factor
// does not distribute over a sum such as -x+y. Keep the operand atomic.
fn scaled_binding(prefix: &str, subject: &str, written: &str, value: &str) -> Option<bool> {
    let [b'a'..=b'z', tail @ ..] = subject.as_bytes() else {
        return None;
    };
    if !tail.is_empty()
        && !matches!(tail, [b'(', n @ .., b')'] if !n.is_empty() && n.iter().all(u8::is_ascii_digit))
    {
        return None;
    }
    if prefix.trim() == "-" {
        return Some(compare_literals(written, value, true));
    }
    // Reject fused commands such as \timesx.
    if !prefix.ends_with(char::is_whitespace) {
        return None;
    }
    let left = prefix.trim();
    let factor = left
        .strip_suffix(r"\cdot")
        .or_else(|| left.strip_suffix(r"\times"))?
        .trim();
    if ![factor, written, value].into_iter().all(literal) {
        return None;
    }
    let (a, b) = small_ratio(factor)?;
    let (c, d) = small_ratio(value)?;
    let (e, f) = small_ratio(written)?;
    Some(a != 0 && (a * c).checked_mul(f)? == (b * d).checked_mul(e)?)
}

// Keep prime marks attached to a one-letter function call. A quotation,
// a bare apostrophe and an unfinished call cannot introduce a choice.
fn function_prime(text: &str, at: usize) -> bool {
    let Some((i, name)) = text[..at].char_indices().next_back() else {
        return false;
    };
    let tail = &text[at + 1..];
    let call = tail.strip_prefix(r"\left").unwrap_or(tail);
    name.is_ascii_lowercase()
        && !text[..i].ends_with(|c: char| c.is_alphabetic() || c == '\\')
        && (call.len() == tail.len() || call.contains(r"\right)"))
        && call.strip_prefix('(').is_some_and(|inner| {
            !inner.trim_start().starts_with(')') && !inner.trim_start().starts_with(r"\right)")
        })
}

// A short juxtaposition of variables in a conventional family is common
// in a calculation. Arbitrary pairs of letters would include "or" and "if".
fn variables(word: &str) -> bool {
    word.len() == 1
        || (matches!(word.len(), 2 | 3)
            && [b"abc", b"xyz", b"uvw", b"lmn"]
                .iter()
                .any(|group| word.bytes().all(|b| group.contains(&b))))
}

// Whitespace and signs must not hide a literal zero divisor in an
// intermediate expression. This is a syntactic guard, not a domain proof.
fn invalid_divisor(text: &str) -> bool {
    let zero = |s: &str| {
        let s = s.trim_start_matches(|c: char| {
            c.is_ascii_whitespace() || matches!(c, '(' | '{' | '-' | '+')
        });
        if !s.starts_with('0') {
            return false;
        }
        let digits = s.trim_start_matches(['0', '.']);
        !digits.starts_with(|c: char| c.is_ascii_digit())
    };
    text.match_indices('/').any(|(i, _)| zero(&text[i + 1..]))
        || text.match_indices('}').any(|(i, _)| {
            text[i + 1..]
                .trim_start()
                .strip_prefix('{')
                .is_some_and(zero)
        })
}

// The caller has already checked balanced braces. A numerator on its
// own is still incomplete, even if the next equality supplies a number.
fn fraction_arguments(tail: &str) -> bool {
    let Some(body) = tail.trim_start().strip_prefix('{') else {
        return false;
    };
    let mut depth = 0;
    for i in memchr::memchr2_iter(b'{', b'}', body.as_bytes()) {
        if body.as_bytes()[i] == b'{' {
            depth += 1;
        } else if depth == 0 {
            return body[i + 1..].trim_start().starts_with('{');
        } else {
            depth -= 1;
        }
    }
    false
}

// A fraction may have two distinct moduli, one per argument. Bars cannot
// straddle an argument boundary or mix sized and plain delimiters.
fn paired_bars(mut text: &str) -> bool {
    while let Some((before, tail)) = text.split_once('|') {
        let Some((inner, rest)) = tail.split_once('|') else {
            return false;
        };
        let sized = inner.trim_end().strip_suffix(r"\right");
        let math = sized.unwrap_or(inner).trim();
        if before.trim_end().ends_with(r"\left") != sized.is_some()
            || math.is_empty()
            || !choices::complete_boundaries(math)
        {
            return false;
        }
        text = rest;
    }
    true
}

// Recognize the boundary of a calculation, without evaluating the derivation
// or mapping its numeric result to any option. No TeX prose or relation.
pub(super) fn field(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with(['*', '/', '^', '_'])
        && !invalid_divisor(text)
        && !text.contains(r"\sqrt{-")
        && !text.contains("{}")
        && !text.ends_with('\\')
        && choices::complete_boundaries(text)
        && (!text.contains('|') || paired_bars(text))
        && (!text.contains('\\')
            || text.matches(r"\left").count() == text.matches(r"\right").count())
        && text.bytes().enumerate().all(|(i, c)| {
            if matches!(c, b'*' | b'/' | b'^' | b'_') {
                return !text[..i]
                    .trim_end()
                    .ends_with(['(', '{', '+', '-', '*', '/', '^', '_']);
            }
            c.is_ascii_alphanumeric()
                || c.is_ascii_whitespace()
                || br"+-*/^_(){}\|.".contains(&c)
                || c == b'\'' && function_prime(text, i)
        })
        && text.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
            if word.is_empty() {
                return true;
            }
            let at = super::pos(text, word);
            if !text[..at].ends_with('\\') {
                return variables(word);
            }
            match word {
                "vec" | "overrightarrow" => {
                    (text.starts_with('|') || text.starts_with(r"\left|"))
                        && text.ends_with('|')
                        && matches!(
                            &text.as_bytes()[at + word.len()..],
                            [b'{', b'a'..=b'z', b'}', ..]
                        )
                }
                "lg" | "ln" | "log" | "arcsin" | "arccos" | "arctan" | "sin" | "cos" | "tan" => {
                    !text[at + word.len()..].trim().is_empty()
                }
                "frac" | "dfrac" | "tfrac" => fraction_arguments(&text[at + word.len()..]),
                "sqrt" => text[at + word.len()..]
                    .trim_start()
                    .strip_prefix('{')
                    .is_some_and(|s| !s.trim_start().starts_with('-')),
                "pi" | "cdot" | "times" | "left" | "right" | "alpha" | "beta" | "gamma"
                | "delta" | "theta" | "lambda" | "mu" | "omega" | "phi" | "varphi" | "sigma" => {
                    true
                }
                _ => false,
            }
        })
}

fn fraction(value: &str) -> Option<(&str, &str)> {
    [r"\frac{", r"\dfrac{", r"\tfrac{"]
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.rsplit_once('{'))
        .and_then(|(n, d)| Some((n.trim_end().strip_suffix('}')?.trim(), d.trim())))
}

// One operation on two written decimals is a checkable reduction, never
// a new class of final answers. Do not interpret a sign as an operator.
fn binary_step(value: &str) -> Option<(&str, char, &str)> {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value).trim_start();
    let rest = digits.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    if rest.len() == digits.len() {
        return None;
    }
    let left = &value[..value.len() - rest.len()];
    let rest = rest.trim_start();
    let (op, right) = if let Some(body) = rest
        .strip_prefix(r"\times")
        .or_else(|| rest.strip_prefix(r"\cdot"))
    {
        ('*', body)
    } else {
        let op @ ('+' | '-' | '*' | '/') = rest.chars().next()? else {
            return None;
        };
        (op, &rest[1..])
    };
    let right = right.trim_start();
    (!right.contains('\\') && literal(left) && literal(right)).then_some((left, op, right))
}

pub(super) fn literal(value: &str) -> bool {
    let value = value.strip_prefix(['-', '+']).unwrap_or(value).trim_start();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((n, d)) = fraction(value) {
        let d = d.strip_prefix('-').unwrap_or(d);
        return digits(n.strip_prefix('-').unwrap_or(n))
            && digits(d)
            && d.bytes().any(|b| b != b'0');
    }
    value.split_once('.').map_or_else(
        || digits(value),
        |(whole, tail)| digits(whole) && digits(tail),
    )
}

// A calculation may repeat its value while reducing a fraction. Compare
// each literal to the final one. The fixed digit cap bounds each factor
// by 10^18 and each cross product by 10^36, inside signed 128-bit range.
fn small_ratio(literal: &str) -> Option<(i128, i128)> {
    let sign = if literal.starts_with('-') { -1 } else { 1 };
    let body = literal
        .strip_prefix(['-', '+'])
        .unwrap_or(literal)
        .trim_start();
    if let Some((n, d)) = fraction(body) {
        if n.trim_start_matches('-').len() > 18 || d.trim_start_matches('-').len() > 18 {
            return None;
        }
        let d = d.parse::<i128>().ok()?;
        return Some((sign * n.parse::<i128>().ok()? * d.signum(), d.abs()));
    }
    let (whole, decimal) = body.split_once('.').unwrap_or((body, ""));
    if whole.len() + decimal.len() > 18 {
        return None;
    }
    let scale = 10_i128.pow(decimal.len() as u32);
    let tail = if decimal.is_empty() {
        0
    } else {
        decimal.parse::<i128>().ok()?
    };
    let n = whole.parse::<i128>().ok()? * scale + tail;
    Some((sign * n, scale))
}

// An explicit coefficient times one positive square root or pi can also
// be a closed result. There are no variables or arbitrary TeX macros here.
// Store a signed numerator, positive denominator, radicand and pi flag.
fn monomial(value: &str) -> Option<(i128, i128, i128, bool)> {
    let unsigned = |s: &str| {
        if s.is_empty() || s.len() > 9 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<i128>().ok().filter(|&n| n > 0)
    };
    let sign = if value.starts_with('-') { -1 } else { 1 };
    let body = value.strip_prefix(['-', '+']).unwrap_or(value).trim_start();
    let (body, denominator) = fraction(body).unwrap_or((body, "1"));
    let (sign, denominator) = denominator
        .strip_prefix('-')
        .map_or((sign, denominator), |d| (-sign, d));
    let (coefficient, atom) = body.split_at(body.find('\\')?);
    if crate::parser::crosses_line(coefficient) {
        return None;
    }
    let coefficient = coefficient.trim_end();
    let negative = coefficient.starts_with('-');
    if negative && !value.starts_with('\\') {
        return None;
    }
    let digits = coefficient.strip_prefix('-').unwrap_or(coefficient);
    let coefficient = if digits.is_empty() {
        1
    } else {
        unsigned(digits)?
    };
    let pi = atom == r"\pi";
    let radicand = if pi {
        1
    } else {
        unsigned(atom.strip_prefix(r"\sqrt{")?.strip_suffix('}')?)?
    };
    Some((
        if negative { -sign } else { sign } * coefficient,
        unsigned(denominator)?,
        radicand,
        pi,
    ))
}

fn same_literal(first: &str, last: &str) -> bool {
    compare_literals(first, last, false)
}

fn compare_literals(first: &str, last: &str, negate_first: bool) -> bool {
    literal_order(first, last, negate_first) == Some(std::cmp::Ordering::Equal)
}

fn literal_order(first: &str, last: &str, negate_first: bool) -> Option<std::cmp::Ordering> {
    let parts = |s| {
        if literal(s) {
            small_ratio(s).map(|(n, d)| (n, d, 1, false))
        } else if let Some((n, op, d)) = binary_step(s) {
            // At most 18 input digits across both operands. Even the sum
            // of two cross products stays below 2 * 10^18 here.
            if s.bytes().filter(u8::is_ascii_digit).count() > 18 {
                return None;
            }
            let (a, b) = small_ratio(n)?;
            let (c, d) = small_ratio(d)?;
            let (n, d) = match op {
                '+' => (a * d + b * c, b * d),
                '-' => (a * d - b * c, b * d),
                '*' => (a * c, b * d),
                '/' if c != 0 => (a * d * c.signum(), b * c.abs()),
                _ => return None,
            };
            Some((n, d, 1, false))
        } else {
            monomial(s)
        }
    };
    let (a, b, r, p) = parts(first)?;
    let (c, d, s, q) = if first == last {
        (a, b, r, p)
    } else {
        parts(last)?
    };
    let a = if negate_first { -a } else { a };
    if a.signum() != c.signum() {
        return Some(a.signum().cmp(&c.signum()));
    }
    if p != q {
        return None;
    }
    if r == s {
        return Some((a * d).cmp(&(b * c)));
    }
    // Compare squared magnitudes only after checking the signs. An
    // overflow cannot confirm that two displayed values agree.
    let square = |x: i128, y| x.checked_mul(x)?.checked_mul(y);
    let order = square(a * d, r)?.cmp(&square(b * c, s)?);
    Some(if a < 0 { order.reverse() } else { order })
}

pub(super) fn closed_constant(value: &str) -> bool {
    literal(value) || monomial(value).is_some()
}

pub(super) fn punctuated_heading(heading: &str) -> bool {
    // An intermediate object ("the value of the integral", etc.) is
    // not itself a final answer declaration.
    let heading = heading.strip_suffix(':').unwrap_or(heading).trim_end();
    [
        "the value is",
        "the sum is",
        "the product is",
        "the total is",
        "the result is",
    ]
    .iter()
    .any(|name| heading.eq_ignore_ascii_case(name))
}

// A preceding display must confirm the submitted value. Only a matching
// measurement name may label an otherwise closed calculation.
pub(super) fn confirm_display(
    input: &str,
    work: &str,
    answer: &str,
    domain: &crate::Domain,
    measure: Option<(crate::units::Unit, &str)>,
    budget: &mut crate::Budget,
) -> Result<(), crate::Fault> {
    if work.trim().is_empty() {
        return Ok(());
    }
    let conflict = || {
        super::ambiguous("expected a matching calculation before the quantity")
            .at(super::pos(input, answer))
    };
    let (head, body) = terminal_math(work).ok_or_else(conflict)?;
    if !head.trim().is_empty() {
        return Err(conflict());
    }
    // Count each written unit, and any label and its equality sign,
    // in the same budget as the arithmetic operands and links.
    let mut extra_tokens = usize::from(measure.is_some());
    let body = if let Some((unit, _)) = measure {
        let mut suffix = crate::units::Suffix::new(input, domain);
        let magnitude = suffix.peel(body)?;
        extra_tokens += usize::from(suffix.found.is_some());
        if suffix.found.is_some_and(|(label, _)| label != unit) {
            return Err(conflict());
        }
        magnitude
    } else {
        body
    };
    let (head, steps) = body.split_once('=').ok_or_else(conflict)?;
    let head = head.trim();
    let label = measure.is_some_and(|(_, name)| {
        head.strip_prefix(r"\text{")
            .and_then(|s| s.strip_suffix('}'))
            .is_some_and(|s| s.eq_ignore_ascii_case(name))
    });
    check_steps(
        input,
        if label { steps } else { body },
        answer,
        domain,
        extra_tokens + 2 * usize::from(label),
        budget,
    )
}

// A named tangent can first be written as a quotient. Require the
// same argument on all three functions and a later numerical result.
// Confirmed includes just terminal equalities proven by the bounded
// literal checker. Earlier history and measurements always need the
// original checks. No budgeted parsing can be elided.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reduction {
    Confirmed,
    Inspect,
}

pub(super) fn computed_result(subject: &str, rhs: &str) -> Option<Reduction> {
    if rhs.contains('[') {
        let mut steps = rhs.rsplit('=').map(str::trim);
        let value = steps.next().unwrap_or("");
        return (closed_constant(value)
            && steps.all(|step| {
                arithmetic_words(step)
                    && (reduction_step(step, value).is_some()
                        || bracketed_step(step)
                            && step.split_once('[').is_some_and(|(_, body)| {
                                body.trim_start()
                                    .trim_start_matches(['+', '-'])
                                    .contains(['+', '-'])
                            }))
            }))
        .then_some(Reduction::Inspect);
    }
    if let Some(arg) = subject.strip_prefix(r"\tan").map(str::trim)
        && let Some((ratio, rest)) = rhs.split_once('=')
        && let Some((n, d)) = fraction(ratio.trim())
        && let (Some(sine), Some(cosine)) = (n.strip_prefix(r"\sin"), d.strip_prefix(r"\cos"))
    {
        return (!arg.is_empty()
            && field(ratio.trim())
            && same_subject(arg, sine)
            && same_subject(arg, cosine)
            && numeric_result(rest))
        .then_some(Reduction::Inspect);
    }
    let mut parts = rhs.rsplit('=').map(str::trim);
    let value = parts.next().unwrap_or("");
    if !closed_constant(value) {
        return rhs
            .split('=')
            .map(str::trim)
            .all(closed_step)
            .then_some(Reduction::Inspect);
    }
    let mut kind = Reduction::Confirmed;
    for step in parts {
        if reduction_step(step, value)? == Reduction::Inspect {
            kind = Reduction::Inspect;
        }
    }
    Some(kind)
}

// The small-coefficient rule for a lone radical must also hold inside
// a longer calculation. Reject adjacent signs, even across whitespace.
pub(super) fn closed_step(step: &str) -> bool {
    let mut digits = 0;
    let mut sign = false;
    let mut numeric = false;
    for c in step.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c.is_ascii_digit() {
            numeric = true;
            digits += 1;
            if digits > 9 {
                return false;
            }
        } else {
            digits = 0;
        }
        let signed = matches!(c, b'+' | b'-');
        if sign && signed {
            return false;
        }
        sign = signed;
    }
    numeric && arithmetic_words(step) && field(step)
}

fn numeric_result(rhs: &str) -> bool {
    let mut parts = rhs.rsplit('=');
    let value = parts.next().unwrap_or("").trim();
    closed_constant(value) && parts.all(|step| reduction_step(step.trim(), value).is_some())
}

fn reduction_step(step: &str, value: &str) -> Option<Reduction> {
    if closed_constant(step) || binary_step(step).is_some() {
        same_literal(step, value).then_some(Reduction::Confirmed)
    } else {
        (field(step) && step.contains(|c: char| c.is_ascii_digit())).then_some(Reduction::Inspect)
    }
}

fn arithmetic_words(step: &str) -> bool {
    step.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
        matches!(
            word,
            "" | "frac" | "tfrac" | "dfrac" | "sqrt" | "pi" | "cdot" | "times" | "left" | "right"
        )
    })
}

// Leave the interpretation of the brackets to the arithmetic parser.
// This never admits a bracket as part of a name or a symbolic operand.
fn bracketed_step(step: &str) -> bool {
    step.ends_with(']')
        && step.contains('[')
        && !step.contains(',')
        && choices::complete_boundaries(step)
}

// Only a complete answer display, optionally introduced by one answer
// marker. The box can also repeat a display on its own separate line.
pub(super) fn displayed_steps<'a>(
    leading: &str,
    prefix: &'a str,
    open: &str,
    domain: &crate::Domain,
) -> Option<&'a str> {
    let (head, steps) = if !open.is_empty() {
        prefix.strip_suffix('=')?.rsplit_once(open)?
    } else {
        if !leading[prefix.len()..].contains('\n') {
            return None;
        }
        prefix
            .strip_suffix(r"\]")
            .and_then(|s| s.rsplit_once(r"\["))
            .or_else(|| prefix.strip_suffix("$$")?.rsplit_once("$$"))?
    };
    let head = head.trim();
    (head.is_empty()
        || (!head.contains(['\n', '\r']) && super::declaration(head, domain) == Some("")))
    .then_some(steps)
}

// A displayed equality can end in a boxed number. Verify
// every complete operand against that number before removing the work.
// This is independent of the reference and never parses a symbolic left side.
pub(super) fn check_display(
    input: &str,
    steps: &str,
    answer: &str,
    domain: &crate::Domain,
    budget: &mut crate::Budget,
) -> Result<(), crate::Fault> {
    check_steps(input, steps, answer, domain, 0, budget)
}

fn check_steps(
    input: &str,
    steps: &str,
    answer: &str,
    domain: &crate::Domain,
    extra_tokens: usize,
    budget: &mut crate::Budget,
) -> Result<(), crate::Fault> {
    use crate::Status;
    let conflict = |s: &str| {
        super::ambiguous("expected a consistent closed calculation before the box")
            .at(super::pos(input, s))
    };
    let parts = steps.split('=').map(str::trim);
    // One token per link, including the implicit link to a separate box.
    // All expressions share the same token and work budgets.
    let mut used = parts.clone().take(9).count();
    if used > 8 {
        return Err(conflict(steps));
    }
    used += extra_tokens;
    let mut parse = |text: &str| {
        if !closed_step(text) || text.contains(['\r', '\n']) {
            return Err(conflict(text));
        }
        crate::parser::calculation_constant(input, text, domain, None, &mut used, budget).map_err(
            |e| match e.status {
                Status::ResourceLimitExceeded | Status::Timeout | Status::Cancelled => e,
                _ => conflict(text),
            },
        )
    };
    let value = parse(answer.trim())?;
    for step in parts {
        if parse(step)? != value {
            return Err(conflict(step));
        }
    }
    Ok(())
}

// The boundary check handles direct literals and single operations.
// Check the remaining closed arithmetic against the value the response
// itself gives. Symbolic derivations are not a proof of a choice.
pub(super) fn check_arithmetic(
    input: &str,
    evidence: super::computed_choice::Calculation<'_>,
    domain: &crate::Domain,
    budget: &mut crate::Budget,
) -> Result<(), crate::Fault> {
    use crate::Status;
    let mut steps = evidence.steps.rsplit('=').map(str::trim);
    let value = steps.next().unwrap_or("");
    let mut used = 1; // The bare submitted letter consumes one token.
    let parse_exact = |s: &str,
                       point: Option<(char, &crate::constant::Constant)>,
                       used: &mut usize,
                       budget: &mut crate::Budget| {
        crate::parser::calculation_constant(input, s, domain, point, used, budget).map_err(|e| {
            match e.status {
                Status::ResourceLimitExceeded | Status::Timeout | Status::Cancelled => e,
                _ => super::ambiguous("unable to confirm numeric choice calculation")
                    .at(super::pos(input, s)),
            }
        })
    };
    let mut parse = |s: &str| parse_exact(s, None, &mut used, budget);
    let complete = evidence.reduction == Reduction::Confirmed;
    let composite = !complete && !closed_constant(value);
    let mut result = if composite { Some(parse(value)?) } else { None };
    let mut check = |step: &str| -> Result<(), crate::Fault> {
        if !composite && (closed_constant(step) || binary_step(step).is_some()) {
            if !same_literal(step, value) {
                return Err(super::ambiguous("conflicting numeric choice calculation")
                    .at(super::pos(input, step)));
            }
            return Ok(());
        }
        if !arithmetic_words(step) {
            return Ok(());
        }
        if result.is_none() {
            result = Some(parse(value)?);
        }
        if Some(&parse(step)?) != result.as_ref() {
            return Err(super::ambiguous("conflicting numeric choice calculation")
                .at(super::pos(input, step)));
        }
        Ok(())
    };
    if !complete {
        for step in steps {
            check(step)?;
        }
    }
    // The history pass has bounded the work and counted all '=' signs.
    // A previous assignment can be written in either direction. Compare
    // just complete arithmetic operands, never a prefix of a longer sum.
    let work = evidence.work;
    let mut boundary = 0;
    for at in memchr::memchr_iter(b'=', work.as_bytes()) {
        let clause = &work[boundary..at];
        boundary = at + 1;
        if work[..at].ends_with(['<', '>', '!']) {
            continue;
        }
        // The previous '=' always bounds this left operand. A short
        // interval cannot hit the clipping limit. Removing grouping
        // or TeX spacing cannot insert a missing single-letter name.
        if clause.len() < DISPLAY_BYTES
            && let [letter] = evidence.subject.as_bytes()
            && letter.is_ascii_alphabetic()
            && memchr::memchr(*letter, clause.as_bytes()).is_none()
            && different_initial(work[boundary..].trim_start(), evidence.subject)
        {
            continue;
        }
        let raw = left_field(&work[..at])?;
        if let [letter] = evidence.subject.as_bytes()
            && letter.is_ascii_alphabetic()
            && memchr::memchr(*letter, raw.as_bytes()).is_none()
            && (different_initial(work[boundary..].trim_start(), evidence.subject)
                || !raw.as_bytes().iter().any(u8::is_ascii_digit))
        {
            continue;
        }
        let left = neighboring_field(raw, true);
        if possible_binding(left, evidence.subject) {
            let right = neighboring_field(right_field(&work[at + 1..])?, false);
            for step in right
                .split('=')
                .map(str::trim)
                .filter(|s| field(s) || bracketed_step(s))
            {
                check(step)?;
            }
        } else {
            let tail = &work[at + 1..];
            if different_initial(tail.trim_start(), evidence.subject)
                || !left.as_bytes().iter().any(u8::is_ascii_digit)
            {
                continue;
            }
            let right = neighboring_field(right_field(tail)?, false);
            if possible_binding(right.split('=').next().unwrap_or(right), evidence.subject)
                && (field(left) || bracketed_step(left))
            {
                check(left)?;
            }
        }
    }
    deduction::check(input, &evidence, value, |equation, name| {
        let x = match &result {
            Some(x) => x,
            None => result.insert(parse_exact(value, None, &mut used, budget)?),
        };
        crate::parser::check_deduction(input, equation, domain, name, x, &mut used, budget).map_err(
            |e| {
                if crate::parser::must_propagate(&e) {
                    e
                } else {
                    super::ambiguous("unable to confirm deduction in choice calculation")
                        .at(super::pos(input, equation))
                }
            },
        )
    })?;
    check_bounds(work, evidence.subject, |op, lhs, rhs| {
        use bounds::Operand;
        let at = super::pos(
            input,
            if matches!(rhs, Operand::Subject) {
                lhs.source(value)
            } else {
                rhs.source(value)
            },
        );
        let order = if let Some(order) = lhs.order(rhs, value) {
            order
        } else {
            if result.is_none() {
                result = Some(parse_exact(value, None, &mut used, budget)?);
            }
            let x = result.as_ref().unwrap();
            let mut evaluate = |side: Operand<'_>| match side {
                Operand::Subject => Ok(x.clone()),
                Operand::Polynomial(s) => parse_exact(
                    s,
                    Some((evidence.subject.as_bytes()[0] as char, x)),
                    &mut used,
                    budget,
                ),
                Operand::Number(s) => {
                    // A bound can be reduced in place, for example
                    // f(9) <= 4 * 2 = 8. Verify each equality.
                    let mut links = s.split('=').map(str::trim);
                    let first = parse_exact(links.next().unwrap_or(s), None, &mut used, budget)?;
                    for link in links {
                        if parse_exact(link, None, &mut used, budget)? != first {
                            return Err(super::ambiguous("conflicting values in choice bound")
                                .at(super::pos(input, link)));
                        }
                    }
                    Ok(first)
                }
            };
            evaluate(lhs)?
                .add(evaluate(rhs)?, true, budget)
                .and_then(|d| d.sign(budget))
                .map_err(|e| e.at(at))?
        };
        if !op.holds(order as i8) {
            return Err(super::ambiguous("choice calculation violates an earlier bound").at(at));
        }
        Ok(())
    })?;
    if let Some(measurement) = evidence.measurement {
        use super::choice_subject::Measurement;
        use crate::{algebra::Q, constant::Constant};
        use num_traits::One;

        // Parse the submitted value exactly once under the shared limits.
        // For an ellipse 0 <= e < 1. For a hyperbola e > 1.
        let v = match result {
            Some(v) => v,
            None => parse_exact(value, None, &mut used, budget)?,
        };
        let at = super::pos(input, value);
        let nonnegative = !v.sign(budget).map_err(|e| e.at(at))?.is_lt();
        let valid = nonnegative
            && match measurement {
                Measurement::Nonnegative => true,
                Measurement::EllipseEccentricity | Measurement::HyperbolaEccentricity => {
                    let side = v
                        .add(Constant::rational(Q::one()), true, budget)
                        .and_then(|delta| delta.sign(budget))
                        .map_err(|e| e.at(at))?;
                    if matches!(measurement, Measurement::EllipseEccentricity) {
                        side.is_lt()
                    } else {
                        side.is_gt()
                    }
                }
            };
        if !valid {
            return Err(super::ambiguous(
                "computed choice is outside the range of the stated measurement",
            )
            .at(at));
        }
    }
    Ok(())
}
