//! Local qualifications and withdrawals of a boxed scalar.
use super::super::{binding, calculation, lowercase};
use super::{Fault, after_lead, ambiguous, pos, without_connector, without_stop};

enum Statement<'a> {
    Ordinary,
    Warning,
    Excluded(&'a str),
}

// A subject can put a qualification on the same line as "is".
// Inspect only its explicit label, never words inside the subject
// like "the number of invalid solutions".
pub(super) fn qualified_title(title: &str) -> bool {
    // Explicit labels end in a colon or the comma in "for example,"
    // and "for instance,". A lone earlier connector cannot qualify a subject.
    let Some(mark) = memchr::memrchr2(b':', b',', title.as_bytes()) else {
        return false;
    };
    if mark < "for example".len()
        && title.as_bytes()[mark] == b','
        && memchr::memchr(b':', &title.as_bytes()[..mark]).is_none()
    {
        return false;
    }
    let title = without_connector(title);
    if matches!(title.as_bytes().first(), Some(b'F' | b'f'))
        && after_lead(title, &["for example,", "for instance,"]).is_some()
    {
        return true;
    }
    if let Some((label, rest)) = title.split_once(':')
        && !rest.trim().is_empty()
    {
        return !matches!(classify(&title[..=label.len()]), Statement::Ordinary);
    }
    false
}

#[inline]
pub(super) fn previous<'a>(
    text: &'a str,
    last: Option<&'a str>,
    title: &str,
    at: usize,
) -> Result<Option<&'a str>, Fault> {
    if text.is_empty() {
        return Ok(None);
    }
    // A display ending on its own line can contain a warning
    // only if its final command ends in a text group.
    if let Some(open) = text.strip_suffix("\n\\]") {
        let body = open.trim_end();
        if !body
            .strip_suffix('.')
            .unwrap_or(body)
            .trim_end()
            .ends_with('}')
        {
            return Ok(None);
        }
    }
    check(
        text,
        last.unwrap_or_else(|| super::last_record(text).1),
        title,
        at,
    )
}

// A final heading cannot endorse an immediately preceding example or
// withdrawal. A specifically excluded value must differ from the result.
// Pass its original span back to the caller for an exact, budgeted check.
pub(super) fn check<'a>(
    text: &'a str,
    last: &'a str,
    title: &str,
    at: usize,
) -> Result<Option<&'a str>, Fault> {
    let Some(line) = content(text, last) else {
        return Ok(None);
    };
    let statement = without_connector(line);
    if !statement
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
    {
        return Ok(None);
    }
    match classify(statement) {
        Statement::Ordinary => Ok(None),
        Statement::Excluded(expr) => Ok(Some(expr)),
        Statement::Warning => {
            // A rejected trial in a derivation can concern a different
            // proposed value of the same named parameter.
            if line.len() != statement.len()
                && !statement.ends_with(':')
                && after_lead(statement, &["this solution is", "this solution was"]).is_some_and(
                    |p| after_lead(p, &["invalid", "incorrect", "rejected", "wrong"]) == Some(""),
                )
                && let Some(trial) = earlier_trial(text, last, title)
            {
                return Ok(Some(trial));
            }
            Err(ambiguous("the preceding statement qualifies the submitted answer").at(at))
        }
    }
}

fn content<'a>(text: &'a str, last: &'a str) -> Option<&'a str> {
    let mut line = last;
    if matches!(
        line.as_bytes().first(),
        Some(b'\\' | b'$' | b'0'..=b'9' | b'*' | b'#' | b'-' | b'+' | b'>' | 0xe2)
    ) {
        if line.starts_with(['*', '#']) {
            line = line.trim_start_matches(['#', '*']).trim_start();
        }
        if let Some(b'-' | b'+' | b'>' | b'0'..=b'9' | 0xe2) = line.as_bytes().first()
            && let Some((marker, body)) = line.split_once(char::is_whitespace)
            && (matches!(marker, "-" | "+" | "•" | ">")
                || marker.strip_suffix(['.', ')']).is_some_and(|s| {
                    (1..=3).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())
                }))
        {
            line = body.trim_start();
        }
        // Only text-only math can be a qualification here. Keep the
        // operand of e.g. "I withdraw \(2\)" for the comparison below.
        if matches!(line.as_bytes().first(), Some(b'\\' | b'$')) {
            let raw = if matches!(line, r"\]" | r"\)" | "$$" | "$") {
                let pre = text[..pos(text, line)].trim_end();
                if !pre
                    .strip_suffix('.')
                    .unwrap_or(pre)
                    .trim_end()
                    .ends_with('}')
                {
                    return None;
                }
                without_stop(text)
            } else {
                let inner = line
                    .strip_prefix(r"\[")
                    .or_else(|| line.strip_prefix(r"\("))
                    .or_else(|| line.strip_prefix("$$"))
                    .or_else(|| line.strip_prefix('$'))
                    .unwrap_or(line)
                    .trim_start();
                if !inner.starts_with(r"\text{") && !inner.starts_with(r"\mathrm{") {
                    return None;
                }
                line
            };
            let math = match calculation::terminal_math(raw) {
                Some((_, math)) => math,
                None => line,
            };
            let body = math
                .strip_prefix(r"\text{")
                .or_else(|| math.strip_prefix(r"\mathrm{"))
                .and_then(|s| s.strip_suffix('}'))?;
            line = without_stop(body.trim());
        }
    }
    Some(line.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '#' | '!')))
}

fn earlier_trial<'a>(text: &'a str, last: &str, title: &str) -> Option<&'a str> {
    let name = binding::subject_spelling(title)?;
    if name.len() != 1 || !name.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    let previous = text[..pos(text, last)].rsplit('\n').next()?.trim_end();
    if !previous.ends_with('.') || previous.matches('=').count() != 1 {
        return None;
    }
    let (_, body) = previous.rsplit_once(r"\(")?;
    let (math, _) = body.split_once(r"\)")?;
    let (subject, value) = math.split_once('=')?;
    (subject.trim() == name).then_some(value.trim())
}

fn word(s: &str) -> (&str, &str) {
    s.split_once(char::is_whitespace)
        .map_or((s, ""), |(w, rest)| (w, rest.trim_start()))
}

fn classify(phrase: &str) -> Statement<'_> {
    let phrase = after_lead(phrase, &["please", "before submitting,"]).unwrap_or(phrase);
    let phrase = after_lead(phrase, &["note that"]).unwrap_or(phrase);
    let s = phrase.trim_end_matches(':').trim_end();
    let (first, rest) = word(s);
    let mut buf = [0; 16];
    if first.len() > buf.len() {
        return Statement::Ordinary;
    }
    let first = lowercase(first.trim_end_matches(','), &mut buf);
    let warning = match first.as_ref() {
        "only" if after_lead(rest, &["if", "when"]).is_some() => {
            phrase.ends_with(':') || !has_conclusion(rest)
        }
        "pending" => after_lead(rest, &["confirmation", "approval", "verification"]) == Some(""),
        // A condition ending in a colon can introduce the answer.
        // A completed case such as "When x = 2: 2 + 1 = 3" has
        // its own consequence, not an open condition on the box.
        "if" | "when" | "assuming" => {
            !rest.contains(',')
                && (phrase.ends_with(':')
                    || rest.split_once(':').is_some_and(|(_, conclusion)| {
                        conclusion
                            .as_bytes()
                            .last_chunk::<3>()
                            .is_some_and(|end| end.eq_ignore_ascii_case(b" is"))
                    }))
        }
        "none" => after_lead(rest, &["of the following", "of these"]).is_some_and(|p| {
            after_lead(
                p,
                &[
                    "is my answer",
                    "is my final answer",
                    "is correct",
                    "are correct",
                ],
            ) == Some("")
        }),
        "this" | "the" | "my" | "our" => {
            let subject = after_lead(rest, &["following", "next"]).unwrap_or(rest);
            let subject = after_lead(subject, &["final", "proposed"]).unwrap_or(subject);
            let predicate = after_lead(
                subject,
                &["answer", "result", "solution", "submission", "example"],
            )
            .unwrap_or(subject);
            let predicate = after_lead(predicate, &["below", "that follows"]).unwrap_or(predicate);
            after_lead(predicate, &["is", "was", "has been", "should"]).is_some_and(disclaimer)
        }
        "here" => after_lead(rest, &["is"]).is_some_and(|noun| {
            disclaimer(noun) || after_lead(noun, &["an example of", "a sample of"]).is_some()
        }),
        "i" | "we" => {
            if let Some(what) = after_lead(rest, &["am", "are"]) {
                return speaker_status(what);
            } else if let Some(maybe) = after_lead(rest, &["might", "may"]) {
                after_lead(maybe, &["choose this", "submit this", "use this"]) == Some("")
            } else {
                let (verb, target) = word(after_lead(rest, &["have"]).unwrap_or(rest));
                let mut verb_buf = [0; 16];
                return withdrawal(&lowercase(verb, &mut verb_buf), target);
            }
        }
        "i'm" | "i’m" | "we're" | "we’re" => return speaker_status(rest),
        "for" if after_lead(rest, &["example,", "instance,"]).is_some() => {
            phrase.ends_with(':') || after_lead(rest, &["example,", "instance,"]) == Some("")
        }
        "for" | "example" | "illustration" | "as" | "not" | "an" | "a" | "only" | "just"
        | "sample" | "guess" | "tentative" | "hypothetical" | "illustrative" | "approximation"
        | "wrong" | "counterexample" | "unverified" | "rejected" | "withdrawn" | "retracted" => {
            disclaimer(s)
        }
        verb => return withdrawal(verb, rest),
    };
    if warning {
        Statement::Warning
    } else {
        Statement::Ordinary
    }
}

// An assertion such as "Only when ... do the roots agree" has its
// own conclusion. A standalone condition can still qualify a submission.
fn has_conclusion(clause: &str) -> bool {
    let mut words = clause.split_whitespace();
    let mut previous = "";
    while let Some(w) = words.next() {
        if w.eq_ignore_ascii_case("the")
            && ["do", "does", "did"]
                .iter()
                .any(|v| previous.eq_ignore_ascii_case(v))
        {
            return true;
        }
        if previous.ends_with(',') && w.eq_ignore_ascii_case("the") {
            return words.any(|s| {
                ["is", "are", "was", "were"]
                    .iter()
                    .any(|v| s.eq_ignore_ascii_case(v))
            });
        }
        previous = w;
    }
    false
}

fn speaker_status(s: &str) -> Statement<'_> {
    if let Some(t) = after_lead(
        s,
        &[
            "withdrawing",
            "retracting",
            "rescinding",
            "rejecting",
            "not submitting",
            "not endorsing",
        ],
    ) {
        withdrawal("withdraw", t)
    } else if disclaimer(s) {
        Statement::Warning
    } else {
        Statement::Ordinary
    }
}

fn withdrawal<'a>(verb: &str, rest: &'a str) -> Statement<'a> {
    let target = match verb {
        "ignore" | "disregard" | "discard" | "skip" | "reject" | "withdraw" | "withdrew"
        | "withdrawn" | "retract" | "retracted" | "rescind" | "rescinded" => rest,
        "take" if after_lead(rest, &["this back", "it back"]) == Some("") => {
            return Statement::Warning;
        }
        "do" | "did" | "will" | "don't" | "won't" | "didn't" | "don’t" | "won’t" | "didn’t"
        | "never" => {
            let action = if matches!(verb, "do" | "did" | "will") {
                let Some(action) = after_lead(rest, &["not"]) else {
                    return Statement::Ordinary;
                };
                action
            } else {
                rest
            };
            let Some(t) = after_lead(
                action,
                &[
                    "use", "submit", "choose", "select", "accept", "grade", "copy", "count",
                    "consider", "include", "enter", "trust", "endorse", "rely on", "stand by",
                ],
            ) else {
                return Statement::Ordinary;
            };
            t
        }
        _ => return Statement::Ordinary,
    };
    if target.is_empty()
        || after_lead(
            target,
            &[
                "this",
                "that",
                "the following",
                "the next",
                "the final",
                "the answer",
                "the result",
                "the submission",
                "my answer",
                "my final",
                "my submission",
                "our answer",
                "our submission",
                "it",
                "what follows",
            ],
        )
        .is_some()
    {
        return Statement::Warning;
    }
    // "Ignore the first case" names no mathematical operand. Require
    // a comparison for a direct formula, even if it is spelled differently.
    let math = match calculation::terminal_math(target) {
        Some(("", expr)) => expr,
        _ => target,
    };
    if let Some((subject, rhs)) = math.split_once('=')
        && subject
            .trim()
            .parse::<char>()
            .is_ok_and(|c| c.is_ascii_alphabetic())
    {
        // "Reject x = 3" excludes the indicated value. Check the
        // whole right-hand side, including any extra equality.
        return Statement::Excluded(rhs.trim());
    }
    if math.len() != target.len() {
        return Statement::Excluded(math);
    }
    if target.starts_with(['+', '-', '−', '\\', '$', '√', 'π', '(', '.', '{'])
        || target.as_bytes().first().is_some_and(u8::is_ascii_digit)
        || target.starts_with("sqrt")
        || target.starts_with("cbrt")
        || target.eq_ignore_ascii_case("pi")
    {
        return Statement::Excluded(target);
    }
    Statement::Ordinary
}

fn disclaimer(s: &str) -> bool {
    let label = s.split_once(':').map_or(s, |(label, _)| label.trim_end());
    let label = after_lead(label, &["only", "just"]).unwrap_or(label);
    let label = after_lead(label, &["a", "an"]).unwrap_or(label);
    let mut buf = [0; 64];
    let lower = lowercase(label, &mut buf);
    let label = lower.as_ref();
    matches!(
        label,
        "not sure"
            | "not confident"
            | "not a submission"
            | "not a final answer"
            | "not the answer"
            | "not the final answer"
            | "not my result"
            | "not a result"
            | "not correct"
            | "not endorsed"
            | "not submitting this"
            | "not for grading"
            | "not be submitted"
            | "wrong"
            | "withdrawn"
            | "retracted"
            | "rescinded"
            | "invalid"
            | "incorrect"
            | "rejected"
            | "undecided"
            | "hypothetical"
            | "for example"
            | "for instance"
            | "as an example"
            | "example"
            | "example only"
            | "illustration"
            | "unverified example"
            | "example would be"
            | "illustrative example"
            | "hypothetical example"
            | "counterexample"
            | "sample"
            | "sample answer"
            | "sample answer only"
            | "sample solution"
            | "for illustration only"
            | "for demonstration only"
            | "illustration only"
            | "approximation"
            | "guess"
            | "tentative"
            | "tentative result"
            | "tentative answer"
            | "tentative solution"
            | "wrong answer"
            | "not my answer"
            | "not my final answer"
            | "not my solution"
            | "not my submission"
            | "not an answer"
            | "not a solution"
    ) || binding::uncertain_result(label)
        || label.ends_with(", not my answer")
        || label.ends_with(", not the answer")
}
