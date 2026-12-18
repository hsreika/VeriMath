use super::{
    after_lead, ambiguous, check_field_history, declaration, may_introduce_record, pos,
    record_prefix, without_connector,
};
use crate::{Domain, Fault};

/// A point label is part of the answer. It can be attached to the tuple
/// itself or supplied by a complete coordinate heading, never guessed.
pub(crate) fn point_label(
    input: &str,
    answer: &str,
    attached: Option<char>,
    domain: &Domain,
) -> Result<Option<char>, Fault> {
    let lead = record_prefix(input, answer)?.trim();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let heading = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let name = after_lead(heading, &["the coordinates of point", "the coordinates of"]);
    if attached.is_none() && name.is_none() {
        return Ok(None);
    }
    let at = pos(input, answer);
    let review = || ambiguous("expected a single unqualified point label").at(at);
    check_field_history(prior, domain, at)?;
    if !prior.trim().is_empty() {
        return Err(review());
    }
    if let Some(tail) = name {
        let (label, verb) = tail.rsplit_once(char::is_whitespace).ok_or_else(review)?;
        let label = label.trim();
        let label = label
            .strip_prefix(r"\(")
            .and_then(|s| s.strip_suffix(r"\)"))
            .or_else(|| label.strip_prefix('$').and_then(|s| s.strip_suffix('$')))
            .unwrap_or(label)
            .trim()
            .parse::<char>()
            .map_err(|_| review())?;
        if !label.is_ascii_uppercase()
            || !verb.eq_ignore_ascii_case("are")
            || attached.is_some_and(|c| c != label)
        {
            return Err(review());
        }
        return Ok(Some(label));
    }
    if !heading.is_empty() && declaration(line, domain) != Some("") {
        return Err(review());
    }
    Ok(attached)
}

fn tuple_names_in_heading(line: &str) -> Option<&str> {
    let heading = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let (tail, arity) = [
        ("the only ordered pair", 2),
        ("the only pair", 2),
        ("the ordered pair", 2),
        ("the pair", 2),
        ("the only ordered triple", 3),
        ("the only triple", 3),
        ("the ordered triple", 3),
        ("the triple", 3),
    ]
    .into_iter()
    .find_map(|(label, arity)| Some((after_lead(heading, &[label])?, arity)))?;
    let (span, end) = if let Some(s) = tail.strip_prefix(r"\(") {
        s.split_once(r"\)")?
    } else {
        tail.strip_prefix('$')?.split_once('$')?
    };
    if ![
        "is",
        "that satisfies the conditions is",
        "that satisfies the equation is",
    ]
    .iter()
    .any(|s| end.trim().eq_ignore_ascii_case(s))
    {
        return None;
    }
    let names = span.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    (names.len() <= 256 && names.split(',').count() == arity).then_some(names)
}

pub(crate) fn tuple_heading_names<'a>(input: &'a str, answer: &str) -> Option<&'a str> {
    tuple_names_in_heading(
        record_prefix(input, answer)
            .ok()?
            .trim_end()
            .lines()
            .next_back()?,
    )
}

pub(crate) fn check_named_tuple(input: &str, answer: &str, domain: &Domain) -> Result<bool, Fault> {
    let lead = record_prefix(input, answer)?.trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let at = pos(input, answer);
    check_field_history(prior, domain, at)?;
    let heading = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let positive = heading.eq_ignore_ascii_case("the only positive integer solution is");
    let selected = [
        "the only solution is",
        "the unique solution is",
        "the only real solution is",
    ]
    .iter()
    .any(|s| heading.eq_ignore_ascii_case(s));
    let qualified = prior.contains(['`', '~'])
        || prior.split(|c: char| !c.is_alphabetic()).any(|w| {
            [
                "alternatively",
                "alternative",
                "another",
                "permutation",
                "permutations",
                "conditional",
                "hypothetical",
                "quoted",
                "example",
                "examples",
                "candidates",
                "partial",
                "instead",
                "discard",
                "assuming",
                "pretend",
                "suppose",
                "otherwise",
                "unless",
                "or",
            ]
            .iter()
            .any(|bad| w.eq_ignore_ascii_case(bad))
        });
    let earlier = prior.contains('=')
        && prior.match_indices('(').any(|(i, _)| {
            let tail = &prior[i + 1..];
            tail.bytes()
                .take(257)
                .position(|b| b == b')')
                .is_some_and(|end| {
                    tail[..end].contains(',') && tail[end + 1..].trim_start().starts_with('=')
                })
        });
    let lower = prior.to_ascii_lowercase();
    let other_claim = lower.lines().any(|line| {
        let mentions_tuple = [
            "the pair ",
            "the ordered pair ",
            "the triple ",
            "the ordered triple ",
        ]
        .iter()
        .any(|prefix| line.contains(prefix));
        mentions_tuple
            && [" is ", " equals ", " has coordinates "]
                .iter()
                .any(|mark| line.contains(mark))
    });
    let restricted = [
        "only if",
        "only when",
        "only for",
        "provided that",
        "under the assumption",
        "in this case only",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase));
    let conditional = lower.lines().any(|line| {
        let starts_condition = |sentence: &str| {
            let words = sentence.trim_start_matches(|c: char| !c.is_alphabetic());
            ["if ", "when ", "provided ", "under this assumption"]
                .iter()
                .any(|intro| words.starts_with(intro))
        };
        starts_condition(line)
            || super::sentence_starts(line).any(|(_, tail)| starts_condition(tail))
    });
    if qualified
        || conditional
        || other_claim
        || restricted
        || earlier
        || lower.contains("solution is")
        || lower.contains("solutions are")
        || !may_introduce_record(prior, domain, true)
        || !(heading.is_empty()
            || declaration(line, domain) == Some("")
            || selected
            || positive
            || tuple_names_in_heading(line).is_some())
    {
        return Err(ambiguous("expected one unconditional named solution").at(at));
    }
    Ok(positive)
}
