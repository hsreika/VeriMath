use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    without_connector, without_reasoning,
};
use crate::{Domain, Fault};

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
pub(crate) fn check_listed_set(input: &str, answer: &str, domain: &Domain) -> Result<(), Fault> {
    let visible = without_reasoning(input)?;
    let mut lead = &visible[..pos(visible, answer)];
    for wrapper in [r"\boxed{", r"\(", r"\[", "$$", "$"] {
        if let Some(prior) = lead.trim_end().strip_suffix(wrapper) {
            lead = prior;
        }
    }
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let heading = line.trim().is_empty()
        || declaration(line, domain) == Some("")
        || record(without_connector(line.trim())) == Some("");
    let competing = prior.lines().any(|line| {
        let line = without_connector(line.trim());
        if record(line).is_some_and(|value| !value.is_empty()) {
            return true;
        }
        let field = line
            .trim_start_matches('$')
            .trim_start_matches(r"\[")
            .trim_start_matches(r"\(")
            .trim_start();
        let field = field.strip_prefix(r"\left").unwrap_or(field).trim_start();
        field.starts_with(r"\{")
            || field.starts_with(r"\emptyset")
            || field.starts_with(r"\varnothing")
            || field.starts_with('∅')
    });
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    if !heading
        || competing
        || prior.contains(r"\boxed")
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected an unconditional declaration of the complete set").at(at));
    }
    Ok(())
}
