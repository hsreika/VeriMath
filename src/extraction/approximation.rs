use super::{declaration, disclaims_answer, without_connector};
use crate::Domain;

fn allows_approximation(domain: &Domain) -> bool {
    use num_traits::Zero;
    matches!(domain, Domain::Numeric { tolerance: Some(t), .. } if !t.is_zero())
}

fn after_approximately(text: &str) -> Option<&str> {
    let (word, rest) = text.split_at_checked("approximately".len())?;
    if !word.eq_ignore_ascii_case("approximately")
        || !(rest.is_empty() || rest.starts_with(':') || rest.starts_with(char::is_whitespace))
    {
        return None;
    }
    let rest = rest.trim_start();
    Some(rest.strip_prefix(':').unwrap_or(rest).trim_start())
}

pub(super) fn marked_approximation<'a>(text: &'a str, domain: &Domain) -> Option<&'a str> {
    allows_approximation(domain)
        .then(|| after_approximately(text))
        .flatten()
}

// Read a single inline math span as the subject of a sentence. It never supplies
// the submitted value or overrides the caller's tolerance.
fn inline_math(text: &str) -> Option<&str> {
    let inner = if let Some(open) = text.strip_prefix(r"\(") {
        open.strip_suffix(r"\)")?
    } else {
        text.strip_prefix('$')?.strip_suffix('$')?
    };
    let math = inner.trim();
    if math.is_empty()
        || math.contains('$')
        || [r"\(", r"\)", r"\[", r"\]"]
            .iter()
            .any(|d| math.contains(d))
    {
        return None;
    }
    // Prose and TeX text or macro commands cannot establish a numeric subject.
    let symbolic = math.split(|c: char| !c.is_alphabetic()).all(|w| {
        w.chars().nth(1).is_none()
            || matches!(
                w,
                "frac"
                    | "dfrac"
                    | "tfrac"
                    | "sqrt"
                    | "pi"
                    | "int"
                    | "sum"
                    | "prod"
                    | "infty"
                    | "cdot"
                    | "left"
                    | "right"
                    | "dx"
                    | "dy"
                    | "dt"
            )
    });
    symbolic.then_some(math)
}

fn is_written_bound(text: &str) -> bool {
    let magnitude = inline_math(text).unwrap_or(text);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((whole, fraction)) = magnitude.split_once('.') {
        return (whole.is_empty() || digits(whole)) && digits(fraction);
    }
    if let Some((n, d)) = magnitude
        .strip_prefix(r"\frac{")
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.split_once("}{"))
    {
        return digits(n) && digits(d) && d.bytes().any(|b| b != b'0');
    }
    digits(magnitude)
}

fn approximate_subject(subject: &str) -> bool {
    let line = subject.to_ascii_lowercase();
    let subject = line.as_str();
    let subject = if let Some((subject, bound)) = subject.split_once(" with ") {
        if ![
            "accuracy ",
            "accuracy of ",
            "an accuracy of ",
            "an error estimate of ",
            "an estimate error of ",
        ]
        .iter()
        .filter_map(|lead| bound.strip_prefix(lead))
        .any(is_written_bound)
        {
            return false;
        }
        subject
    } else {
        subject
    };
    if [
        "the answer",
        "the final answer",
        "the value",
        "the result",
        "the sum",
        "the estimate",
    ]
    .contains(&subject)
    {
        return true;
    }
    let Some(object) = subject
        .strip_prefix("the value of ")
        .or_else(|| subject.strip_prefix("the sum of "))
    else {
        return false;
    };
    for noun in ["the integral", "the series"] {
        if object == noun {
            return true;
        }
        if let Some(math) = object
            .strip_prefix(noun)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            return inline_math(math).is_some();
        }
    }
    inline_math(object).is_some()
}

// An approximate answer cannot complete a request to withhold, guess or illustrate
// the next value. Read past a pending answer heading to check the preceding line.
pub(super) fn may_start_approximation(prior: &str) -> bool {
    let last = prior
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && declaration(line) != Some(""));
    last.is_none_or(|line| {
        if matches!(line, r"\]" | r"\)" | "$$") {
            return true;
        }
        if !line.ends_with(['.', '!']) {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        !lower
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
            .any(|word| {
                disclaims_answer(word)
                    || matches!(
                        word,
                        "if" | "unless" | "hypothetical" | "discard" | "ignore"
                    )
            })
    })
}

// Return the original value slice so diagnostics retain the source byte offset.
pub(super) fn completion_declaration<'a>(
    line: &'a str,
    domain: &Domain,
) -> Option<(&'a str, bool)> {
    let allow = allows_approximation(domain);
    if let Some(value) = declaration(line) {
        if allow && let Some(value) = after_approximately(value) {
            return Some((value, true));
        }
        return Some((value, false));
    }
    if !allow {
        return None;
    }
    let line = without_connector(line.trim());
    if !line
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("the "))
    {
        return None;
    }
    for (i, _) in line.match_indices(' ') {
        let Some((verb, tail)) = line[i..].split_at_checked(4) else {
            continue;
        };
        if verb.eq_ignore_ascii_case(" is ")
            && let Some(value) = after_approximately(tail)
        {
            return approximate_subject(&line[..i]).then_some((value, true));
        }
    }
    None
}

pub(super) fn approximate_box_history<'a>(context: &'a str, domain: &Domain) -> Option<&'a str> {
    if !allows_approximation(domain) {
        return None;
    }
    let context = context.trim_end();
    let (prior, line) = context.rsplit_once('\n').unwrap_or(("", context));
    (completion_declaration(line, domain) == Some(("", true)) && may_start_approximation(prior))
        .then_some(prior)
}
