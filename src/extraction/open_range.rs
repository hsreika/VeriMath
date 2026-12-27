//! Explicit, repeated range claims. Every visible preceding record must
//! match the same mathematical role; arbitrary derivations are not consumed.
use super::{after_lead, record_prefix, without_connector};
use crate::{AnswerType, Domain, Fault};

const MAX_PRIOR: usize = 8;

/// An explicitly named, single-letter range heading. Parse its components
/// rather than enumerating every ordering of the optional real-value phrase.
fn named_range_heading(label: &str) -> Option<char> {
    let subject = after_lead(label.strip_suffix(" is")?, &["the range of"])?;
    let subject = after_lead(
        subject,
        &[
            "real values for",
            "real values of",
            "values for",
            "values of",
        ],
    )
    .unwrap_or(subject);
    let subject = after_lead(subject, &["the real number", "real number"]).unwrap_or(subject);
    let name = subject
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| subject.strip_prefix('$').and_then(|s| s.strip_suffix('$')))?
        .trim()
        .parse::<char>()
        .ok()?;
    name.is_ascii_lowercase().then_some(name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Range(Option<char>),
    Domain,
    Solution,
    Interval,
}

pub(super) fn range_parameter(line: &str) -> Option<char> {
    match role(line)? {
        Role::Range(name) => name,
        _ => None,
    }
}

pub(super) fn typed_heading(line: &str) -> bool {
    role(line).is_some()
}

fn role(heading: &str) -> Option<Role> {
    let label = without_connector(heading.trim())
        .trim_end_matches(':')
        .trim_end();
    if let Some(name) = named_range_heading(label) {
        return Some(Role::Range(Some(name)));
    }
    if [
        "the solution set is",
        "the solution set of the inequality is",
        "the solution to the inequality is",
    ]
    .iter()
    .any(|s| label.eq_ignore_ascii_case(s))
    {
        Some(Role::Solution)
    } else if ["the domain is", "the domain of the function is"]
        .iter()
        .any(|s| label.eq_ignore_ascii_case(s))
    {
        Some(Role::Domain)
    } else if label.eq_ignore_ascii_case("the range is") {
        Some(Role::Range(None))
    } else if label.eq_ignore_ascii_case("the interval is") {
        Some(Role::Interval)
    } else {
        None
    }
}

const DELIMITERS: [(&str, &str); 4] = [(r"\[", r"\]"), ("$$", "$$"), (r"\(", r"\)"), ("$", "$")];

fn inline_claim(line: &str) -> Option<(Role, &str)> {
    let line = line.trim_end();
    let line = line.strip_suffix('.').unwrap_or(line).trim_end();
    DELIMITERS.into_iter().find_map(|(open, close)| {
        let (heading, body) = line.strip_suffix(close)?.rsplit_once(open)?;
        let body = body.trim();
        (!body.is_empty()).then_some((role(heading)?, body))
    })
}

fn following_display(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    for (open, close) in DELIMITERS {
        let Some(display) = rest.strip_prefix(open) else {
            continue;
        };
        let (body, after) = display.split_once(close)?;
        let body = body.trim();
        // A separately displayed record contains one complete expression.
        // Multiple visible math lines are outside the proof grammar.
        if body.is_empty() || body.contains(['\n', '\r']) {
            return None;
        }
        let after = after.trim_start_matches([' ', '\t', '\r']);
        let after = after
            .strip_prefix('.')
            .unwrap_or(after)
            .trim_start_matches([' ', '\t', '\r']);
        return (after.is_empty() || after.starts_with('\n')).then_some((body, after.trim_start()));
    }
    None
}

pub(crate) struct OpenRangeHistory<T> {
    pub(crate) variable: char,
    pub(crate) claims: Vec<T>,
}

/// Consume the *entire* earlier visible prefix as explicitly typed claims.
/// The box must have the same type/subject or be an isolated echo on a new
/// line. There is no interpretation of intermediate prose or hidden context.
pub(crate) fn open_range_history<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
) -> Result<Option<OpenRangeHistory<&'a str>>, Fault> {
    let Domain::Math(declared, AnswerType::Auto) = domain else {
        return Ok(None);
    };
    let prefix = record_prefix(input, answer)?;
    let standalone = prefix.trim_end_matches([' ', '\t', '\r']).ends_with('\n');
    let mut rest = prefix.trim();
    let mut previous_role = None;
    let mut final_role = None;
    let mut claims = Vec::new();
    while !rest.is_empty() {
        let (line, tail) = rest.split_once('\n').unwrap_or((rest, ""));
        let (claim_role, body, tail) = if let Some((claim_role, body)) = inline_claim(line) {
            (claim_role, body, tail.trim_start())
        } else if let Some(heading) = role(line) {
            if tail.trim().is_empty() {
                final_role = Some(heading);
                break;
            }
            let Some((body, after)) = following_display(tail) else {
                return Ok(None);
            };
            (heading, body, after)
        } else {
            return Ok(None);
        };
        if claims.len() == MAX_PRIOR || previous_role.is_some_and(|p| p != claim_role) {
            return Ok(None);
        }
        previous_role = Some(claim_role);
        claims.push(body);
        rest = tail;
    }
    let Some(previous_role) = previous_role else {
        return Ok(None);
    };
    if final_role.is_some_and(|r| r != previous_role) || final_role.is_none() && !standalone {
        return Ok(None);
    }
    let variable = match previous_role {
        Role::Range(Some(name)) => name,
        _ => *declared,
    };
    Ok(Some(OpenRangeHistory { variable, claims }))
}

// A derivation asking us to "rearrange" is not an earlier range claim.
pub(super) fn mentions_range(line: &str) -> bool {
    super::any_word(line, false, |word| {
        matches!(
            word,
            "range"
                | "ranges"
                | "subrange"
                | "subranges"
                | "interval"
                | "intervals"
                | "subinterval"
                | "subintervals"
        )
    })
}

// Both the named and unnamed paths must reject a separate answer before
// the last range. A solved bound is handled mathematically below.
pub(super) fn competing_claim(lower: &str) -> bool {
    let lead = without_connector(lower.trim());
    let instruction = after_lead(lead, &["use", "take", "submit"]).is_some_and(|s| {
        matches!(
            s.trim_end_matches(['.', '!']).trim().as_bytes(),
            [b'a'..=b'z']
        )
    });
    instruction
        || super::any_word(lower, true, |word| {
            super::disclaims_answer(word)
                || super::binding::uncertain_result(word)
                || super::binding::disowns_calculation(lower, word)
                || super::option_review::qualified(word)
                || matches!(
                    word,
                    "answer"
                        | "option"
                        | "choice"
                        | "choose"
                        | "chose"
                        | "chosen"
                        | "select"
                        | "selected"
                        | "pick"
                        | "picked"
                        | "vote"
                        | "voted"
                        | "guessed"
                        | "suspect"
                        | "probably"
                        | "likely"
                        | "assumption"
                        | "predicted"
                        | "approximately"
                        | "illustrate"
                )
        })
        || [
            "the value is",
            "the result is",
            "the final value is",
            "the final result is",
            "the set is",
            "the solution is",
            "the maximum is",
            "the minimum is",
            "the domain is",
        ]
        .iter()
        .any(|claim| lower.contains(claim))
        || lower.contains("the value of ") && lower.contains(" is ")
}

const COMPARISONS: &[&str] = &[
    "<",
    ">",
    "≤",
    "≥",
    "⩽",
    "⩾",
    "≠",
    "!=",
    r"\ne",
    r"\neq",
    r"\lt",
    r"\gt",
    r"\le",
    r"\ge",
    r"\leq",
    r"\geq",
    r"\leqslant",
    r"\geqslant",
];

/// Also reject embedded assertions we cannot verify as complete lines.
pub(super) fn possible_bound(history: &str, name: char) -> bool {
    bound_at(history, name).is_some()
}

fn bound_at(history: &str, name: char) -> Option<usize> {
    history.match_indices(name).find_map(|(i, spelling)| {
        let before = &history[..i];
        let head = before.trim_end();
        if before.ends_with(char::is_alphanumeric)
            || head.ends_with(['+', '-', '−', '×'])
            || head.ends_with('*') && !head.ends_with("**")
        {
            return None;
        }
        let suffix = &history[i + spelling.len()..];
        let rest = suffix.trim_start();
        let tail = rest
            .strip_prefix(r"\)")
            .or_else(|| rest.strip_prefix('$'))
            .unwrap_or(rest)
            .trim_start();
        let head = head
            .strip_suffix(r"\(")
            .or_else(|| head.strip_suffix('$'))
            .unwrap_or(head)
            .trim_end();
        // Examine only the adjacent characters and whitespace, even on
        // lines containing thousands of occurrences of the parameter.
        let standalone = rest.is_empty()
            || rest.starts_with(['.', ',', ';', ':', '$', ')', ']'])
            || rest.starts_with("**")
            || rest.starts_with(r"\]")
            || rest.starts_with(r"\)")
            || suffix[..suffix.len() - rest.len()].contains('\n')
            || rest.len() < suffix.len() && rest.starts_with(char::is_alphabetic);
        let left = head
            .strip_suffix('=')
            .is_some_and(|lhs| !variable_alias(lhs, name))
            || COMPARISONS.iter().any(|op| head.ends_with(op));
        let right = tail.starts_with(['=', '∈', '∉', '–'])
            || COMPARISONS.iter().any(|op| tail.starts_with(op))
            || [
                r"\in", r"\not", r"\!", r"\ ", r"\,", r"\;", r"\quad", "in ", "is ", "must be ",
                "equals ",
            ]
            .iter()
            .any(|s| tail.starts_with(s));
        (right || standalone && left).then_some(i)
    })
}

// A coordinate substitution such as \(x = a\) does not assign a
// numerical value to a. Only exempt a single other variable at the
// start of a math span or line. A coefficient, a sign or an earlier
// equality leaves the assignment ambiguous.
fn variable_alias(lhs: &str, name: char) -> bool {
    let lhs = lhs.trim_end_matches([' ', '\t']);
    let Some(lead) = lhs.strip_suffix(|c: char| {
        c.is_ascii_alphabetic()
            && !c.eq_ignore_ascii_case(&name)
            && !matches!(c.to_ascii_lowercase(), 'e' | 'i' | 'j')
    }) else {
        return false;
    };
    let lead = lead.trim_end_matches([' ', '\t']);
    lead.is_empty() || lead.ends_with(['\n', '$']) || lead.ends_with(r"\(") || lead.ends_with(r"\[")
}

fn adjacent_bound(body: &str, variable: char) -> bool {
    body.match_indices(variable).any(|(at, _)| {
        let before = body[..at].trim_end();
        let after = body[at + variable.len_utf8()..].trim_start();
        let left = before.is_empty()
            || before.ends_with('=')
            || COMPARISONS
                .iter()
                .any(|operator| before.ends_with(operator));
        let right = after.is_empty()
            || after.starts_with('=')
            || COMPARISONS
                .iter()
                .any(|operator| after.starts_with(operator))
            || after.starts_with('∈')
            || after.starts_with(r"\in");
        left && right && !(before.is_empty() && after.is_empty())
    })
}

fn closed_bound_surface(body: &str, variable: char) -> bool {
    let mut buffer = [0; 4];
    let name: &str = variable.encode_utf8(&mut buffer);
    body.split(|ch: char| !ch.is_alphabetic())
        .filter(|word| !word.is_empty())
        .all(|word| {
            word == name
                || matches!(
                    word,
                    "frac"
                        | "dfrac"
                        | "tfrac"
                        | "sqrt"
                        | "left"
                        | "right"
                        | "in"
                        | "inf"
                        | "infty"
                        | "le"
                        | "ge"
                        | "leq"
                        | "geq"
                        | "leqslant"
                        | "geqslant"
                        | "cdot"
                        | "times"
                        | "pi"
                        | "π"
                )
        })
}

pub(crate) struct Bound<'a> {
    pub(crate) text: &'a str,
    pub(crate) premise: bool,
}

/// A condition introduced as a premise (e.g. "since \(k>0\)") can
/// contain the answer strictly. A solved conclusion still needs equality.
/// At most one such span per line. Any second assertion forces review.
fn embedded_bound(line: &str, variable: char, at: usize) -> Option<Bound<'_>> {
    if let Some((left, right)) = line.rsplit_once(r"\implies")
        && !possible_bound(left, variable)
        && adjacent_bound(right, variable)
        && closed_bound_surface(right, variable)
    {
        return Some(Bound {
            text: right.trim(),
            premise: false,
        });
    }

    let (lead, _) = line[..at].rsplit_once(r"\(")?;
    let (text, tail) = line[lead.len() + 2..].split_once(r"\)")?;
    if text.contains(r"\(")
        || possible_bound(tail, variable)
        || !closed_bound_surface(text, variable)
        || !adjacent_bound(text, variable)
    {
        return None;
    }
    let intro = lead.split_whitespace().next_back()?.trim_start_matches('(');
    ["with", "since", "implying"]
        .iter()
        .any(|s| intro.eq_ignore_ascii_case(s))
        .then_some(Bound {
            text: text.trim(),
            premise: true,
        })
}

/// Look for complete solved bounds on the named subject anywhere in the
/// preceding lines. A bound might be an intermediate condition, so it can
/// block a decision but cannot authorize a new extraction.
pub(crate) fn prior_bounds<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
) -> Result<Option<OpenRangeHistory<Bound<'a>>>, Fault> {
    let Domain::Math(declared, AnswerType::Auto) = domain else {
        return Ok(None);
    };
    let prefix = record_prefix(input, answer)?.trim();
    let Some((prior, heading)) = prefix.rsplit_once('\n') else {
        return Ok(None);
    };
    let variable = match role(heading) {
        Some(Role::Range(Some(name))) => name,
        _ => *declared,
    };
    let mut claims = Vec::new();
    for line in prior.lines() {
        let text = without_connector(line.trim());
        let text = after_lead(
            text,
            &[
                "we have",
                "we get",
                "we find",
                "we obtain",
                "it follows that",
            ],
        )
        .unwrap_or(text);
        let text = text.strip_suffix('.').unwrap_or(text).trim_end();
        let body = DELIMITERS
            .into_iter()
            .find_map(|(open, close)| text.strip_prefix(open)?.strip_suffix(close))
            .unwrap_or(text)
            .trim();
        let bound = if adjacent_bound(body, variable) && closed_bound_surface(body, variable) {
            Bound {
                text: body,
                premise: false,
            }
        } else if let Some(at) = bound_at(body, variable) {
            embedded_bound(body, variable, at).ok_or_else(|| {
                super::ambiguous("an earlier bound needs review").at(super::pos(input, body))
            })?
        } else {
            continue;
        };
        if claims.len() == MAX_PRIOR || bound.text.len() > 256 {
            return Err(super::ambiguous("too many or too long preceding bounds")
                .at(super::pos(input, bound.text)));
        }
        claims.push(bound);
    }
    Ok((!claims.is_empty()).then_some(OpenRangeHistory { variable, claims }))
}
