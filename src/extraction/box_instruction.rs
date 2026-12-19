//! A leading formatting instruction may illustrate the required syntax with
//! an empty box. It must occupy its own line and precede one explicit result.
//! Keep the whole input for every ordinary history, operand and suffix check.
use super::{
    binding, calculation, choice_subject, declaration, disclaims_answer, option_review,
    without_connector,
};
use crate::{AnswerType, Domain};

fn format_request(line: &str) -> bool {
    if !line.ends_with([' ', '\t']) {
        return false;
    }
    let text = line.trim().to_ascii_lowercase();
    let mut words = text.split_ascii_whitespace().rev();
    if !matches!(words.next(), Some("in" | "inside" | "within")) || words.next() != Some("answer") {
        return false;
    }
    let mut words = words.peekable();
    words.next_if_eq(&"final");
    if words.next() != Some("your")
        || !matches!(words.next(), Some("put" | "place" | "enclose" | "write"))
    {
        return false;
    }
    if words.next_if_eq(&"and").is_some()
        && !(matches!(words.next(), Some("step," | "step"))
            && words.next() == Some("by")
            && words.next() == Some("step")
            && matches!(words.next(), Some("reason" | "think" | "work")))
    {
        return false;
    }
    words.next_if_eq(&"please");
    // No arbitrary quotation, example, or preceding claim.
    words.peek().is_none()
        || (matches!(words.next(), Some("problem." | "question."))
            && words.eq(["a", "given", "be", "will", "you"]))
}

fn competing_line(line: &str) -> bool {
    let s = line.trim_start_matches([' ', '\t', '#', '*', '-']);
    let rest = s.trim_start_matches(|c: char| c.is_ascii_digit());
    // Numbered problem statements and step headings can occur in the work.
    // A separate short numbered answer or a subpart is ambiguous.
    if rest.len() != s.len()
        && let Some(tail) = rest.strip_prefix(['.', ')'])
        && tail.starts_with(char::is_whitespace)
        && !tail.contains(['=', ':', '?', '\\', '$'])
    {
        return true;
    }
    matches!(s.as_bytes(), [b'a'..=b'z', b')' | b'.', b' ', ..])
        || binding::part_heading(s)
        || [
            "solution is ",
            "solution was ",
            "solution equals ",
            "selection is ",
            "choice was ",
            "result is ",
            "value is ",
            "i got ",
            "i get ",
            "result:",
            "write:",
            "only for ",
            "final:",
        ]
        .iter()
        .any(|claim| s.contains(claim))
        || (s.contains("value of ") && s.trim_end().contains(" is "))
}

pub(super) fn standalone(
    text: &str,
    first: usize,
    last: usize,
    answer: &str,
    tail: &str,
    domain: &Domain,
) -> bool {
    if first > 192
        || last > 16_384
        || !matches!(domain, Domain::Math('x', AnswerType::Auto))
        || !text[first..last].starts_with(r"\boxed{}")
        || !matches!(
            tail.strip_suffix('.').unwrap_or(tail).trim_end(),
            "" | "$" | "$$" | r"\)" | r"\]"
        )
        || !calculation::closed_constant(answer.trim())
    {
        return false;
    }
    let Some((stop, body)) = text[first + r"\boxed{}".len()..last].split_once('\n') else {
        return false;
    };
    let request = text[..first].trim_start();
    if !matches!(stop.trim(), "" | ":" | ".")
        || request.contains(['\n', '\r'])
        || !format_request(request)
    {
        return false;
    }
    scalar_declaration(body, domain, Some(answer.trim()))
}

// A leading empty template and a separate duplicate display both require
// a complete declaration, free of competing claims or qualifications.
pub(super) fn declared_scalar(body: &str, domain: &Domain) -> bool {
    scalar_declaration(body, domain, None)
}

// A formatting prompt can be followed by a numbered fill-in question.
// Only the initial "if" of a complete "if ..., then the ... is [blank]"
// belongs to that question. Keep the givens in the answer history.
fn fill_in(line: &str) -> Option<(&str, &str)> {
    if line.len() > 1024 || !line.contains(['$', '\\']) || line.contains(['?', '!', ':']) {
        return None;
    }
    let (number, problem) = line.trim().split_once(". ")?;
    if !(1..=4).contains(&number.len()) || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (given, goal) = problem.split_once(" then ")?;
    let given = given.strip_suffix([',', '.'])?;
    if !["if ", "given ", "let "]
        .iter()
        .any(|p| given.starts_with(p))
        || competing_line(given)
        || given.contains(" then ")
        || !given.matches('$').count().is_multiple_of(2)
        || !super::choices::complete_boundaries(given)
    {
        return None;
    }
    let goal = goal.strip_suffix('.').unwrap_or(goal).trim_end();
    let heading = [r"\(\qquad\)", r"$\qquad$", r"\(\quad\)", r"$\quad$"]
        .iter()
        .find_map(|blank| goal.strip_suffix(blank))
        .unwrap_or(goal)
        .trim_end();
    quantity_heading(heading).then_some((given, heading))
}

fn scalar_declaration(body: &str, domain: &Domain, template_answer: Option<&str>) -> bool {
    let template = template_answer.is_some();
    if body.len() > 16_384
        || body.contains(r"\boxed")
        || super::has_code_mark(body)
        || memchr::memchr2(b'"', b'%', body.as_bytes()).is_some()
        || (!body.is_ascii() && body.contains(['“', '”', '≈', '°']))
    {
        return false;
    }
    let body = body.trim_end();
    let context = [r"\(", r"\[", "$$", "$"]
        .iter()
        .find_map(|d| body.strip_suffix(d))
        .unwrap_or(body)
        .trim_end();
    let (work, heading) = context.rsplit_once('\n').unwrap_or(("", context));
    let heading = heading.trim();
    let named = without_connector(heading).trim_end_matches(':').trim_end();
    if declaration(heading, domain) != Some("") && !quantity_heading(named) {
        return false;
    }
    let lower = context.to_ascii_lowercase();
    // The only earlier answer marker allowed is a pending heading immediately
    // before the named result. Even mid-sentence claims are competing answers.
    let prior = work.trim_end();
    let (before, previous) = prior.rsplit_once('\n').unwrap_or(("", prior));
    let history = if declaration(previous, domain) == Some("") {
        before
    } else {
        prior
    };
    let mut subject = choice_subject::named(heading);
    let mut initial_if = None;
    let mut first_step = 0;
    if template
        && let Some(line) = lower[..work.len()].lines().next()
        && let Some((given, goal)) = fill_in(line)
    {
        let start = super::pos(&lower, given);
        initial_if = given.starts_with("if ").then_some(start);
        let at = super::pos(&lower, goal);
        if let Some(requested) = choice_subject::named(&work[at..at + goal.len()]) {
            if subject.is_some_and(|s| !calculation::same_subject(s, requested)) {
                return false;
            }
            subject = Some(requested);
        }
        // Check the givens and all subsequent work independently. The
        // empty space after the requested quantity supplies no value.
        if subject.is_some_and(|s| {
            calculation::earlier_value(&work[start..start + given.len()], given, s)
        }) {
            return false;
        }
        first_step = line.len();
    }
    if lower[..history.len()].contains("answer")
        || lower[first_step..work.len()].lines().any(competing_line)
        || work.contains(['Ⅰ', 'Ⅱ', 'Ⅲ', 'Ⅳ'])
        || subject.is_some_and(|s| {
            calculation::competing_value(
                &work[first_step..],
                &lower[first_step..work.len()],
                s,
                template_answer,
            )
        })
        || super::domain_intro::has_domain_relation(previous)
    {
        return false;
    }
    !lower
        .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
        .any(|w| {
            disclaims_answer(w)
                || binding::uncertain_result(w)
                || (binding::disowns_calculation(&lower, w) && !initial_question(&lower, w))
                || (option_review::qualified(w) && initial_if != Some(super::pos(&lower, w)))
                || matches!(
                    w,
                    "part"
                        | "parts"
                        | "answers"
                        | "previous"
                        | "earlier"
                        | "case"
                        | "cases"
                        | "otherwise"
                        | "alternatively"
                        | "demonstration"
                        | "sample"
                        | "respectively"
                        | "degree"
                        | "degrees"
                        | "radians"
                        | "radian"
                        | "angle"
                        | "angles"
                        | "circ"
                        | "approximately"
                        | "approx"
                        | "approximation"
                        | "rounded"
                        | "partial"
                        | "response"
                        | "proposed"
                        | "invalid"
                        | "next"
                        | "later"
                        | "no"
                        | "tentatively"
                        | "hesitant"
                        | "submit"
                        | "avoid"
                        | "conditional"
                )
        })
}

// A single leading question identifier can belong to the echoed prompt.
// Keep any later numbered heading and any freestanding part in review.
fn initial_question(lower: &str, word: &str) -> bool {
    if word != "question" {
        return false;
    }
    let i = super::pos(lower, word);
    let rest = lower[i + word.len()..].trim_start_matches(' ');
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let prefix = lower[..i].trim_start();
    let suffix = match prefix {
        "" => after.strip_prefix(", "),
        "【" => after.strip_prefix('】'),
        _ => None,
    };
    rest.len() > after.len()
        && suffix.is_some_and(|s| s.trim_start_matches(' ').starts_with(char::is_alphabetic))
}

fn quantity_heading(heading: &str) -> bool {
    if !super::boxed_subject(heading)
        || !heading.ends_with(" is")
        || !heading.matches('$').count().is_multiple_of(2)
        || !super::choices::complete_boundaries(heading)
    {
        return false;
    }
    let lower = heading.to_ascii_lowercase();
    let Some(subject) = lower.strip_prefix("the ") else {
        return false;
    };
    !lower.contains("answer")
        && [
            "value",
            "number",
            "result",
            "area",
            "volume",
            "total",
            "sum",
            "product",
            "definite integral",
            "ratio",
            "solution",
            "eccentricity",
            "minimum",
            "maximum",
            "last non-zero digit",
        ]
        .iter()
        .any(|s| {
            subject
                .strip_prefix(s)
                .is_some_and(|rest| rest.starts_with(' '))
        })
}
