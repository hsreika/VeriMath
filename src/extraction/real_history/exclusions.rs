//! Parse complete displayed exclusions. No part of a list may be
//! silently dropped, and no extracted condition supplies an answer.
use super::super::{DELIMITERS, after_lead, ambiguous, open_range, without_connector};
use super::{SOLVED_LEADS, statement_tail};
use crate::Fault;

// The same variable may be a later field in a mixed list. Recognize
// that ambiguity without assigning a new meaning to the first field.
pub(super) fn later_subject(mut fields: &str, name: char) -> bool {
    while let Some((_, rest)) = delimited(fields) {
        let Some(next) = next_exclusion(rest) else {
            break;
        };
        fields = next;
        let field = delimited(fields).map_or(fields, |(v, _)| v);
        if statement_tail(field.trim(), name).is_some_and(|s| s.starts_with('=')) {
            return true;
        }
    }
    false
}

pub(super) fn exclusion_body(line: &str) -> Option<&str> {
    if !matches!(
        line.as_bytes().first().map(u8::to_ascii_lowercase),
        Some(b'e' | b'a' | b't' | b'w' | b'h')
    ) {
        return None;
    }
    after_lead(
        line,
        &[
            "excluding",
            "exclude",
            "we exclude",
            "except for",
            "except",
            "after excluding",
            "thus excluding",
            "hence excluding",
            "therefore excluding",
            "the solution set excluding",
            "the solution set is, excluding",
        ],
    )
}

pub(super) fn delimited(field: &str) -> Option<(&str, &str)> {
    DELIMITERS
        .into_iter()
        .find_map(|(left, right)| field.strip_prefix(left)?.split_once(right))
}

fn next_exclusion(tail: &str) -> Option<&str> {
    let tail = tail.trim_start();
    let comma = tail.strip_prefix(',').map(str::trim_start);
    after_lead(comma.unwrap_or(tail), &["and"]).or_else(|| {
        // A comma may introduce another calculation. Only skip it if
        // the next field begins with a delimiter or an assignment.
        comma.filter(|s| {
            s.starts_with(['\\', '$'])
                || s.strip_prefix(char::is_alphabetic)
                    .is_some_and(|r| r.trim_start().starts_with('='))
        })
    })
}

fn exclusion_reason(note: &str) -> Option<()> {
    // Commentary cannot change or retract the claimed exclusion.
    let reason = after_lead(note.trim(), &["as", "because", "since", "where"])?;
    let subject = after_lead(reason, &["it"]).or_else(|| {
        let noun = after_lead(reason, &["the original", "the"])?;
        after_lead(
            noun,
            &[
                "function",
                "expression",
                "equation",
                "inequality",
                "denominator",
            ],
        )
    })?;
    let state = after_lead(subject, &["is", "was", "would be"])?;
    [
        "undefined",
        "undefined there",
        "zero",
        "zero there",
        "excluded from the domain",
    ]
    .iter()
    .any(|s| state.eq_ignore_ascii_case(s))
    .then_some(())
}

// An adjacent statement of the form "since f(1/2)=-1" may name an
// independent quantity. Accept no second equation or qualifier there.
fn separate_calculation(note: &str, name: char, point: &str) -> bool {
    let Some(why) = after_lead(note, &["as", "because", "since", "where"]) else {
        return false;
    };
    let Some((value, "")) = delimited(why) else {
        return false;
    };
    let Some((lhs, rhs)) = value.split_once('=') else {
        return false;
    };
    let lhs = lhs.trim();
    let Some(other) = lhs.chars().next() else {
        return false;
    };
    if !other.is_ascii_alphabetic() || other == name {
        return false;
    }
    let arg = lhs[1..].trim();
    rhs.trim().parse::<i64>().is_ok()
        && (arg.is_empty()
            || arg
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|s| s.trim() == point))
}

// This is only an introductory range calculation. Another assertion
// or exclusion in the display requires full review.
fn further_restriction(s: &str) -> bool {
    s.contains(['=', '≠', '∖', '∉', '!', ';'])
        || [
            r"\ne",
            r"\not",
            r"\setminus",
            r"\backslash",
            r"\smallsetminus",
            r"\text",
        ]
        .iter()
        .any(|cmd| s.contains(cmd))
}

// Separate a subsequent result from the exclusions. An unfinished
// list or an unrecognized continuation cannot discharge a restriction.
fn exclusion_end(tail: &str, name: char, point: &str) -> bool {
    let tail = tail
        .strip_suffix(['.', ';', '。', '；'])
        .unwrap_or(tail)
        .trim();
    if tail.is_empty() {
        return true;
    }
    let (why, rest) = if let Some(t) = after_lead(
        tail,
        &[
            "from this interval",
            "from the interval",
            "from an interval",
        ],
    ) {
        if let Some((range, rest)) = delimited(t) {
            if further_restriction(range) || !rest.trim_start().starts_with(',') {
                return false;
            }
            ("", rest.trim_start()[1..].trim())
        } else {
            return ["gives", "yields"]
                .iter()
                .any(|s| t.trim_end_matches(':').eq_ignore_ascii_case(s));
        }
    } else if let Some((why, rest)) = tail.split_once(',') {
        (why.trim(), rest.trim())
    } else {
        return false;
    };
    if !why.is_empty() {
        let note = why
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(why);
        if exclusion_reason(note).is_none() && !separate_calculation(note.trim(), name, point) {
            return false;
        }
    }
    let (role, display) = super::super::calculation::terminal_math(rest).unwrap_or((rest, ""));
    if further_restriction(display) {
        return false;
    }
    let role = role.trim().trim_end_matches(':').trim_end();
    if open_range::typed_heading(role)
        || SOLVED_LEADS.iter().any(|s| role.eq_ignore_ascii_case(s))
        || role.eq_ignore_ascii_case("the solution intervals are")
    {
        return true;
    }
    if let Some(result) = after_lead(role, &["we get", "we obtain", "we find"]) {
        if result.is_empty() {
            return !display.is_empty();
        }
        return after_lead(result, &["the final", "the"]).is_some_and(|n| {
            ["solution", "domain", "interval", "solution set"]
                .iter()
                .any(|s| n.eq_ignore_ascii_case(s))
        });
    }
    display.is_empty()
        && after_lead(
            role,
            &["the valid intervals", "the intervals", "the solutions"],
        )
        .is_some_and(|s| s.eq_ignore_ascii_case("remain the same"))
}

// An exclusion has to be part of a complete solution heading. Only a
// plain prose parenthesis may follow the independently delimited value.
pub(super) fn excluded_value(heading: &str, at: usize) -> Result<Option<&str>, Fault> {
    let Some(rest) = after_lead(
        without_connector(heading.trim()),
        &["excluding", "except for"],
    ) else {
        return Ok(None);
    };
    let bad = || ambiguous("expected a single exclusion before the solution heading").at(at);
    let Some((subj, role)) = rest.rsplit_once(',') else {
        return Ok(None);
    };
    if !open_range::solution_heading(role) {
        return Ok(None);
    }
    for (left, right) in DELIMITERS {
        if let Some(body) = subj.trim().strip_prefix(left) {
            let (value, after) = body.split_once(right).ok_or_else(bad)?;
            let after = after.trim();
            if !after.is_empty() {
                let note = after
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .ok_or_else(bad)?;
                exclusion_reason(note).ok_or_else(bad)?;
            }
            return Ok(Some(value.trim()));
        }
    }
    // A comment about critical points in general has no solved value.
    let field = subj.trim();
    Ok(field
        .strip_prefix(|c: char| c.is_alphabetic())
        .is_some_and(|rest| rest.trim_start().starts_with('='))
        .then_some(field))
}

// An earlier calculation can explicitly exclude several points. This
// supplies only a veto: each displayed point must be outside the final
// answer. It cannot contribute extra solutions or repair an interval.
pub(super) fn remember_exclusions<'a>(claim: &'a str, name: char, out: &mut Vec<&'a str>) -> bool {
    let Some(mut body) = exclusion_body(without_connector(claim.trim())) else {
        return false;
    };
    loop {
        let Some((value, rest)) = delimited(body) else {
            return false;
        };
        if out.len() >= open_range::MAX_PRIOR || value.trim().is_empty() {
            return false;
        }
        out.push(value.trim());
        if let Some(next) = next_exclusion(rest) {
            body = next;
        } else {
            let point = value.split_once('=').map_or("", |(_, v)| v.trim());
            return exclusion_end(rest.trim(), name, point);
        }
    }
}
