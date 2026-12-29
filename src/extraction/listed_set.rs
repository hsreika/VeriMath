use super::{
    after_lead, ambiguous, check_answer_history, declaration, disclaims_answer,
    may_introduce_record, pos, record_prefix, sentence_starts, without_connector,
};
use crate::{Domain, Fault};

/// Preserve the entire list. The parser must consume every box and separator
/// before any comparison with a reference. Separate conclusions cannot be joined.
pub(super) fn boxed_list<'a>(
    s: &'a str,
    first: usize,
    last: usize,
    domain: &Domain,
) -> Option<&'a str> {
    let (value, gap) = super::unbox(s, &s[first..last]).ok()?;
    if !value
        .trim()
        .trim_start_matches('-')
        .bytes()
        .all(|b| b.is_ascii_digit())
        || !gap.starts_with([',', '\\', 'a'])
    {
        return None;
    }
    let before = s[..first].trim_end();
    let (heading, close) = [(r"\[", r"\]"), ("$$", "$$"), (r"\(", r"\)")]
        .into_iter()
        .find_map(|(open, close)| Some((before.strip_suffix(open)?, close)))
        .unwrap_or((before, ""));
    let tail = s[first..].trim_end();
    let items = tail
        .strip_suffix('.')
        .unwrap_or(tail)
        .trim_end()
        .strip_suffix(close)?
        .trim_end();
    if !items.ends_with('}') || (close != r"\)" && items.contains(r"\)")) {
        return None;
    }
    check_list_intro(heading, !close.is_empty(), domain, first).ok()?;
    Some(items)
}

pub(crate) fn check_integer_list(
    source: super::AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let at = pos(input, answer);
    if !input[..at].trim_end().ends_with(r"\boxed{") {
        return Err(ambiguous("expected a boxed integer list").at(at));
    }
    check_list_intro(source.prefix(answer), true, domain, at)
}

fn check_list_intro(heading: &str, display: bool, domain: &Domain, at: usize) -> Result<(), Fault> {
    let lead = heading.trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let declared = declaration(line, domain) == Some("");
    let history = if lead.is_empty()
        || declared
        || [
            "the answers are",
            "the list is",
            "the solutions are",
            "the integer solutions are",
            "the real solutions are",
            "the numbers are",
            "the integers are",
            "the values are",
            "the final answers are",
            "the correct propositions are",
        ]
        .iter()
        .any(|s| label.eq_ignore_ascii_case(s))
    {
        prior
    } else if display && heading[lead.len()..].contains('\n') && lead.ends_with('.') {
        lead
    } else {
        return Err(ambiguous("expected a complete integer list").at(at));
    };
    // A separate derivation can contain numbered calculation steps.
    // Only an explicit final declaration closes such a derivation. Retain
    // all checks on the actual introduction and on earlier answer claims.
    if declared
        && let Some((work, introduction)) = history.trim_end().rsplit_once("\n\n")
        && work.contains('=')
        && !work.contains(['~', '`', '≈'])
        && !work.lines().any(super::binding::part_heading)
        && !super::domain_intro::uses_conditional_language(work, |_| false)
    {
        let lower = work.to_ascii_lowercase();
        if !lower.split(|c: char| !c.is_alphabetic()).any(|word| {
            disclaims_answer(word)
                || super::binding::uncertain_result(word)
                || matches!(
                    word,
                    "answer"
                        | "answers"
                        | "part"
                        | "parts"
                        | "example"
                        | "case"
                        | "cases"
                        | "alternative"
                        | "alternatively"
                        | "suppose"
                        | "quote"
                        | "quoted"
                        | "hypothetical"
                        | "discard"
                        | "ignore"
                        | "instead"
                        | "assume"
                        | "earlier"
                )
        }) && ![
            "result is",
            "solution is",
            "values are",
            "solutions are",
            "numbers are",
            "final:",
            "result:",
            "i got ",
        ]
        .iter()
        .any(|cue| lower.contains(cue))
        {
            check_answer_history(history, domain, at)?;
            return super::binding::check_structured_history(introduction, domain, at);
        }
    }
    super::binding::check_structured_history(history, domain, at)
}

fn set_label(s: &str) -> bool {
    let s = s.trim();
    let s = s
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| s.strip_prefix('$').and_then(|s| s.strip_suffix('$')))
        .unwrap_or(s)
        .trim();
    matches!(s.as_bytes(), [b'A'..=b'Z'])
}

const OPERATORS: [(&str, &str); 6] = [
    (r"\cap", "intersection"),
    ("∩", "intersection"),
    (r"\cup", "union"),
    ("∪", "union"),
    (r"\setminus", "difference"),
    ("∖", "difference"),
];

struct Operation<'a> {
    name: &'static str,
    left: u8,
    right: u8,
    result: &'a str,
}

// Require the prose and the complete infix expression to describe the same operation.
fn operation_record(line: &str) -> Option<Operation<'_>> {
    let (subject, named_op) = [
        ("the union", "union"),
        ("the intersection", "intersection"),
        ("the difference", "difference"),
        ("the result of", ""),
    ]
    .into_iter()
    .find_map(|(intro, op)| Some((after_lead(line, &[intro])?, op)))?;
    let (span, close) = if let Some(span) = subject.strip_prefix(r"\(") {
        (span, r"\)")
    } else {
        (subject.strip_prefix('$')?, "$")
    };
    // A single-letter binary expression needs no unbounded delimiter search.
    let end = span[..span.floor_char_boundary(64.min(span.len()))].find(close)?;
    let (expression, tail) = span.split_at(end);
    let tail = tail.strip_prefix(close)?;
    let (op, left, right) = OPERATORS.into_iter().find_map(|(sign, op)| {
        let (left, right) = expression.split_once(sign)?;
        if sign.starts_with('\\') && !right.starts_with(char::is_whitespace) {
            return None;
        }
        Some((op, left.trim().as_bytes(), right.trim().as_bytes()))
    })?;
    if (!named_op.is_empty() && op != named_op)
        || !matches!(left, [b'A'..=b'Z'])
        || !matches!(right, [b'A'..=b'Z'])
    {
        return None;
    }
    Some(Operation {
        name: op,
        left: left[0],
        right: right[0],
        result: after_lead(tail.trim_start(), &["is"])?,
    })
}

fn qualified_operation_history(prior: &str, operation: &Operation<'_>) -> bool {
    // Reject a different task, a compound operand or an earlier result equation.
    let other_expression = OPERATORS.iter().any(|(sign, name)| {
        prior.match_indices(sign).any(|(at, _)| {
            let a = prior[..at].trim_end().as_bytes().last().copied();
            let rest = prior[at + sign.len()..].trim_start();
            let Some((b, tail)) = rest.split_at_checked(1) else {
                return true;
            };
            let names = (a, b.as_bytes()[0]);
            if *name != operation.name
                || !(names == (Some(operation.left), operation.right)
                    || (operation.name != "difference"
                        && names == (Some(operation.right), operation.left)))
            {
                return true;
            }
            let tail = tail.trim_start();
            let tail = tail
                .strip_prefix(r"\)")
                .or_else(|| tail.strip_prefix(r"\]"))
                .or_else(|| tail.strip_prefix('$'))
                .unwrap_or(tail)
                .trim_start();
            tail.starts_with('=') || after_lead(tail, &["is", "equals"]).is_some()
        })
    });
    let prior = prior.to_ascii_lowercase();
    other_expression
        || prior.contains(['`', '~'])
        || prior
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|word| {
                disclaims_answer(word)
                    || (matches!(word, "union" | "intersection" | "difference" | "complement")
                        && word != operation.name)
                    || matches!(
                        word,
                        "if" | "when"
                            | "under"
                            | "unless"
                            | "assuming"
                            | "suppose"
                            | "provided"
                            | "partial"
                            | "subset"
                            | "alternatively"
                            | "instead"
                            | "only"
                            | "hypothetical"
                            | "discard"
                            | "quote"
                            | "quoted"
                            | "conditional"
                            | "hypothetically"
                            | "part"
                            | "parts"
                            | "otherwise"
                    )
            })
}

fn record(line: &str) -> Option<&str> {
    let headings = [
        "the set is",
        "the solution set is",
        "the union is",
        "the intersection is",
        "the difference is",
        "the complement is",
        "the result is",
    ];
    if let Some(tail) = after_lead(line, &headings) {
        return Some(tail);
    }
    let subject = after_lead(
        line,
        &["the intersection of", "the union of", "the difference of"],
    )?;
    let subject = after_lead(subject, &["sets"]).unwrap_or(subject);
    let split = subject.to_ascii_lowercase().find(" is")?;
    let (names, rest) = subject.split_at(split);
    let (left, right) = names.split_once(" and ")?;
    if set_label(left) && set_label(right) {
        return after_lead(rest.trim_start(), &["is"]);
    }
    None
}

// A displayed set following prose can be an operand or a partial solution.
// Locate the beginning of its framing in the original visible text.
pub(crate) fn check_listed_set<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
) -> Result<Option<&'a str>, Fault> {
    let lead = record_prefix(input, answer)?;
    // A boxed display can start on the line after the heading.
    let trimmed = lead.trim_end();
    let operation_line = trimmed.lines().next_back().unwrap_or("");
    let operation =
        operation_record(without_connector(operation_line.trim())).filter(|o| o.result.is_empty());
    let symbolic = operation.is_some();
    let lead = if symbolic { trimmed } else { lead };
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let heading = symbolic
        || line.trim().is_empty()
        || declaration(line, domain) == Some("")
        || record(without_connector(line.trim())) == Some("");
    let mut repeated = None;
    let mut competing = false;
    for line in prior.lines() {
        let line = without_connector(line.trim());
        if record(line).is_some_and(|value| !value.is_empty()) {
            competing = true;
            break;
        }
        for sentence in std::iter::once(line)
            .chain(sentence_starts(line).map(|(_, tail)| without_connector(tail)))
        {
            if let Some(value) = operation_record(sentence)
                .map(|o| o.result)
                .filter(|v| !v.is_empty())
            {
                let value = after_lead(value, &["the set of elements", "the set"]).unwrap_or(value);
                let value = value.strip_suffix('.').unwrap_or(value).trim_end();
                let value = value
                    .strip_prefix(r"\(")
                    .and_then(|v| v.strip_suffix(r"\)"))
                    .or_else(|| value.strip_prefix('$')?.strip_suffix('$'))
                    .unwrap_or(value)
                    .trim();
                if symbolic || repeated.replace(value).is_some() {
                    competing = true;
                    break;
                }
            } else if symbolic && record(sentence).is_some_and(|v| !v.is_empty()) {
                competing = true;
                break;
            }
        }
        let field = line
            .trim_start_matches('$')
            .trim_start_matches(r"\[")
            .trim_start_matches(r"\(")
            .trim_start();
        let field = field.strip_prefix(r"\left").unwrap_or(field).trim_start();
        if competing
            || field.starts_with(r"\{")
            || field.starts_with(r"\emptyset")
            || field.starts_with(r"\varnothing")
            || field.starts_with('∅')
        {
            competing = true;
            break;
        }
    }
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    if !heading
        || operation.is_some_and(|op| qualified_operation_history(prior, &op))
        || competing
        || prior.contains(r"\boxed")
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected an unconditional declaration of the complete set").at(at));
    }
    Ok(repeated)
}
