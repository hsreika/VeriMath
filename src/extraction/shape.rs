use super::{
    after_lead, ambiguous, declaration, pos, record_prefix, sentence_starts, without_connector,
};
use crate::{AnswerType, Domain, Fault};

/// Colons alone do not distinguish ratios from times or scores. Only an
/// unconditional ratio heading can confirm a literal list of integer parts.
pub(crate) fn check_ratio_heading(input: &str, answer: &str, domain: &Domain) -> Result<(), Fault> {
    let prefix = record_prefix(input, answer)?.trim_end();
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let lower = without_connector(line.trim()).to_ascii_lowercase();
    let head = lower.trim_end_matches(':').trim_end();
    let head = head
        .strip_prefix("both methods confirm that ")
        .unwrap_or(head);
    let subject = head.strip_suffix(" is").is_some_and(|s| {
        s == "the ratio"
            || s.starts_with("the ratio of ")
            || s.starts_with(r"the ratio \(")
            || s.starts_with("the ratio in which ")
    });
    let division = head.ends_with(" in the ratio")
        && head.contains(" divides ")
        && (head.starts_with("the ") || head.starts_with(r"\(") || head.starts_with("point "));
    let at = pos(input, answer);
    if !(subject || division)
        || head.len() > 512
        || !super::choices::complete_boundaries(head)
        || head.contains(['?', '!', ';', '.', '"', '“', '”', '\x60', '='])
        || head.contains(" is ")
        || head.split(|c: char| !c.is_alphabetic()).any(|w| {
            super::disclaims_answer(w)
                || super::option_review::qualified(w)
                || super::binding::uncertain_result(w)
                || matches!(
                    w,
                    "answer"
                        | "part"
                        | "parts"
                        | "approximately"
                        | "rounded"
                        | "possible"
                        | "likely"
                        | "would"
                        | "only"
                        | "provided"
                        | "under"
                )
        })
    {
        return Err(ambiguous("expected a single explicit ratio conclusion").at(at));
    }
    super::binding::check_result_history(prior, domain, at)
}

/// A bare reference provides no field names or coordinate convention.
/// Accept an isolated result or an explicit neutral heading, without
/// discarding earlier units, assignments or a competing order.
pub(crate) fn check_automatic_tuple(
    input: &str,
    answer: &str,
    domain: &Domain,
    arity: usize,
) -> Result<(), Fault> {
    let lead = record_prefix(input, answer)?.trim();
    let intro = without_connector(lead);
    let label = intro.strip_suffix(':').unwrap_or(intro).trim_end();
    if lead.is_empty()
        || (!lead.contains(['\n', '\r'])
            && (declaration(lead, domain) == Some("")
                || ["the tuple is", "the ordered tuple is"]
                    .iter()
                    .any(|s| label.eq_ignore_ascii_case(s))
                || arity == 3
                    && ["the triple is", "the ordered triple is"]
                        .iter()
                        .any(|s| label.eq_ignore_ascii_case(s))))
    {
        return Ok(());
    }
    Err(
        ambiguous("expected a standalone ordered tuple or a neutral answer heading")
            .at(pos(input, answer)),
    )
}

/// A heading can contradict an explicit rubric, but cannot supply the
/// missing type of a bare reference pair. Inspect the final claim only.
pub(crate) fn check_shape(input: &str, answer: &str, domain: &Domain) -> Result<(), Fault> {
    let prefix = record_prefix(input, answer)?.trim_end();
    let (prior, mut line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    if declaration(line.trim(), domain) == Some("")
        && let Some(previous) = prior.trim_end().lines().next_back()
        && previous.trim_end().ends_with(':')
    {
        line = previous;
    }
    let claim = sentence_starts(line)
        .next_back()
        .map_or(line, |(_, tail)| tail);
    let text = claim.to_ascii_lowercase();
    // The subject of "the range of the x-coordinate of point P" is
    // a range. A point mentioned later only qualifies that subject.
    let lower = text
        .rsplit_once(", the ")
        .map_or(text.as_str(), |(_, tail)| tail);
    let mut words = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .peekable();
    let shape = loop {
        match words.next() {
            Some("coordinates" | "point" | "tuple" | "vector") => break AnswerType::Tuple,
            Some("ordered") if matches!(words.peek(), Some(&"pair" | &"triple")) => {
                break AnswerType::Tuple;
            }
            Some("interval" | "intervals" | "range" | "domain" | "inequality") => {
                break AnswerType::Interval;
            }
            Some("solution") if words.peek() == Some(&"set") => break AnswerType::Interval,
            Some(_) => continue,
            None => return Ok(()),
        }
    };
    let expects_tuple = matches!(domain, Domain::Math(_, AnswerType::Tuple));
    if expects_tuple != (shape == AnswerType::Tuple) {
        return Err(
            ambiguous("answer heading conflicts with the requested mathematical type")
                .at(pos(input, answer)),
        );
    }
    if expects_tuple && (lower.contains("ordered pair") || lower.contains("ordered triple")) {
        let separators = answer
            .match_indices(',')
            .filter(|(i, _)| !answer[..*i].ends_with('\\'))
            .count();
        if lower.contains("ordered pair") && separators != 1
            || lower.contains("ordered triple") && separators != 2
        {
            return Err(
                ambiguous("the heading and coordinate count disagree").at(pos(input, answer))
            );
        }
    }
    if !expects_tuple && answer.contains([',', ';']) {
        let body = answer.strip_prefix(r"\left").unwrap_or(answer).trim_start();
        let half = ["half-open", "half open", "half-closed", "half closed"]
            .iter()
            .any(|s| lower.contains(s));
        let wrong_half = half && (body.starts_with('[') == body.ends_with(']'));
        let wrong_open = lower.contains("open interval")
            && !half
            && (body.starts_with('[') || body.ends_with(']'));
        let wrong_closed = lower.contains("closed interval")
            && !half
            && (body.starts_with('(') || body.ends_with(')'));
        if wrong_open || wrong_closed || wrong_half {
            return Err(
                ambiguous("interval endpoints contradict the answer heading")
                    .at(pos(input, answer)),
            );
        }
    }
    Ok(())
}

pub(crate) fn standalone_constraint(
    input: &str,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let lead = record_prefix(input, answer)?.trim();
    if lead.is_empty() || (!lead.contains('\n') && declaration(lead, domain) == Some("")) {
        return Ok(());
    }
    Err(ambiguous("expected a standalone parameter constraint").at(pos(input, answer)))
}

/// Read the name from the submission alone. After a derivation require
/// a final solved inequality as independent support for the boxed range.
pub(crate) fn parameter_heading<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
) -> Option<(char, Option<&'a str>)> {
    let at = pos(input, answer);
    if !input[..at].trim_end().ends_with(r"\boxed{") {
        return None;
    }
    let lead = record_prefix(input, answer).ok()?.trim();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let line = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end()
        .strip_suffix(" is")?;
    let subject = after_lead(
        line,
        &[
            "the range of values for the real number",
            "the range of the real number",
            "the range of values for",
            "the range of",
        ],
    )?;
    let name = subject
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| subject.strip_prefix('$').and_then(|s| s.strip_suffix('$')))?
        .trim()
        .parse::<char>()
        .ok()?;
    if !crate::assignments::parameter(name) {
        return None;
    }
    let prior = prior.trim();
    if prior.is_empty() {
        return Some((name, None));
    }
    let last = prior.trim_end_matches('.').trim_end();
    let (before, display) = if let Some(end) = last.strip_suffix(r"\]") {
        end.rsplit_once(r"\[")?
    } else {
        last.strip_suffix(r"\)")?.rsplit_once(r"\(")?
    };
    let solved = display
        .rsplit_once(r"\implies")
        .map_or(display, |(_, tail)| tail)
        .trim();
    let solved = solved.trim_end_matches('.').trim_end();
    if !solved.contains(name) {
        return None;
    }
    // Use the complete preceding text, including any earlier clauses
    // within this display. Never choose between solved bounds.
    let history = &prior[..pos(prior, solved)];
    if super::domain_intro::uses_conditional_language(history, |_| false)
        || history.contains(['∞', '∪'])
        || history.contains(r"\infty")
        || history.contains(r"\cup")
        || before.trim_end().ends_with(['<', '>', '='])
        || history.lines().any(|line| {
            let l = line.trim().to_ascii_lowercase();
            (l.contains("range") || l.contains("solution set") || l.contains("interval"))
                && !l.starts_with("to find ")
                && !l.starts_with("to determine ")
        })
        || history.match_indices(name).any(|(i, _)| {
            if history[..i].ends_with(char::is_alphanumeric)
                || history[..i].trim_end().ends_with(['+', '-', '−', '*', '×'])
            {
                return false;
            }
            let rest = history[i + 1..].trim_start();
            let tail = rest.strip_prefix(r"\)").unwrap_or(rest).trim_start();
            let head = history[..i].trim_end();
            tail.starts_with(['<', '>', '=', '≤', '≥', '∈'])
                || (rest.starts_with(r"\]") || rest.starts_with(r"\)") || rest.is_empty())
                    && (head.ends_with(['<', '>', '≤', '≥'])
                        || [r"\le", r"\ge", r"\leq", r"\geq", r"\leqslant", r"\geqslant"]
                            .iter()
                            .any(|op| head.ends_with(op)))
                || [r"\le", r"\ge", r"\in", "is ", "must be "]
                    .iter()
                    .any(|s| tail.starts_with(s))
        })
    {
        return None;
    }
    super::binding::check_binding_history(prior, domain, at, true).ok()?;
    Some((name, Some(solved)))
}
