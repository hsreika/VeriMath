use super::{
    after_lead, ambiguous, check_field_history, declaration, may_introduce_record, pos,
    record_prefix, without_connector,
};
use crate::{Domain, Fault};

/// A complete calculation may be typeset on one line or between two
/// delimiter lines. This exception is local to checked bindings.
pub(super) fn check_binding_history(
    prior: &str,
    domain: &Domain,
    at: usize,
    allow_bound: bool,
) -> Result<(), Fault> {
    let kind = if allow_bound {
        History::Bound
    } else {
        History::Binding
    };
    check_history(prior, domain, at, kind)
}

#[derive(Clone, Copy, PartialEq)]
enum History {
    Binding,
    Scalar,
    Bound,
    ClosedValue,
}

// In a calculation, "the imaginary part" names a quantity. A section
// marker such as "Part II" must still block a single-field conclusion.
pub(super) fn mathematical_part(lower: &str, word: &str) -> bool {
    if !matches!(word, "part" | "parts") {
        return false;
    }
    let (before, after) = lower.split_at(pos(lower, word));
    let adjective = before
        .strip_suffix(' ')
        .and_then(|s| s.rsplit(|c: char| !c.is_alphabetic()).next());
    matches!(
        adjective,
        Some("real" | "imaginary" | "integer" | "fractional" | "numerical")
    ) && !after[word.len()..]
        .trim_start()
        .starts_with(|c: char| c.is_ascii_digit() || c == '(')
}

fn check_history(prior: &str, domain: &Domain, at: usize, kind: History) -> Result<(), Fault> {
    let mut buf = [0; 128];
    let lower = super::lowercase(prior, &mut buf);
    check_lower_history(prior, &lower, domain, at, kind)
}

fn check_lower_history(
    prior: &str,
    lower: &str,
    domain: &Domain,
    at: usize,
    kind: History,
) -> Result<(), Fault> {
    let mut after_for = false;
    let mut conditional = false;
    // A key for one parameter cannot grade a whole multipart answer.
    // Treat parenthesized section labels as scope boundaries, even when
    // the last section is the only one with a box.
    if prior.lines().any(part_heading)
        || super::has_code_mark(prior)
        || (!prior.is_ascii() && prior.contains(['≈', '≠']))
        || super::any_word(lower, false, |word| {
            // Collect scalar conditions during the same walk. A competing
            // answer still takes diagnostic precedence over a condition.
            if kind == History::Scalar && !conditional {
                conditional = super::domain_intro::conditional_marker(word)
                    || (after_for && super::domain_intro::quantifier(word));
                after_for = word == "for";
            }
            if kind == History::ClosedValue {
                if mathematical_part(lower, word) {
                    return false;
                }
                if super::option_review::qualified(word)
                    || uncertain_result(word)
                    || matches!(word, "whenever" | "provided" | "otherwise" | "restricted")
                {
                    return true;
                }
            }
            super::disclaims_answer(word)
                || matches!(
                    word,
                    "alternatively"
                        | "examples"
                        | "quote"
                        | "quoted"
                        | "discard"
                        | "ignore"
                        | "instead"
                        | "possible"
                        | "case"
                        | "cases"
                        | "part"
                        | "parts"
                        | "hypothetical"
                        | "suppose"
                        | "assume"
                        | "approximately"
                        | "approx"
                        | "answer"
                        | "answers"
                )
        })
    {
        return Err(ambiguous("competing or qualified bindings").at(at));
    }
    let last = prior.trim_end().lines().next_back().unwrap_or("").trim();
    if let Some(display) = last.strip_prefix(r"\[").and_then(|s| s.strip_suffix(r"\]"))
        && (display.contains('=')
            || kind == History::Bound
                && (display.contains(['<', '>', '≤', '≥'])
                    || display.contains(r"\le")
                    || display.contains(r"\ge")))
        && !display.contains(r"\]")
        && !display.contains(r"\[")
        && !display.contains(r"\text")
        && !prior.contains(r"\boxed{")
    {
        super::check_answer_history(prior, domain, at)?;
    } else {
        check_field_history(prior, domain, at)?;
        if !may_introduce_record(prior, domain, true) {
            return Err(ambiguous("expected an unconditional binding").at(at));
        }
    }
    if conditional {
        return Err(ambiguous("competing or qualified parameter assignments").at(at));
    }
    Ok(())
}

#[inline]
pub(super) fn uncertain_result(word: &str) -> bool {
    matches!(
        word,
        "retract"
            | "withdraw"
            | "withhold"
            | "unsure"
            | "uncertain"
            | "doubt"
            | "guessing"
            | "approximate"
            | "counterexample"
            | "assume"
            | "pretend"
            | "choose"
    )
}

// A short instruction can apply to all the work that follows it. This
// check is shared by the prose rules that use the visible derivation.
#[inline]
pub(super) fn disowns_calculation(lower: &str, word: &str) -> bool {
    match word {
        "unconvinced" | "unreliable" | "incomplete" | "revoke" | "revoked" | "misleading"
        | "mistaken" | "mistake" | "forget" | "unverified" | "untrusted" | "disavow"
        | "retracted" | "invalid" | "ignore" | "untrue" | "correction" | "error" | "failed"
        | "disputed" | "doubtful" | "provisional" | "cancelled" | "canceled" | "speculative"
        | "unconfirmed" | "skip" | "skipped" | "withdrawn" | "abandon" | "abandoned" | "draft"
        | "disown" | "disowned" | "superseded" | "unrelated" | "estimate" | "estimated" => true,
        "comparison" => lower[pos(lower, word)..].starts_with("comparison only"),
        // Discarding an extraneous root can be part of a valid calculation.
        "discarded" => {
            let lead = &lower[..pos(lower, word)];
            [
                "this was ",
                "i ",
                "calculation was ",
                "work was ",
                "solution was ",
            ]
            .iter()
            .any(|phrase| lead.ends_with(phrase))
        }
        "mind" => {
            let lead = &lower[..pos(lower, word)];
            lead.ends_with("change of ") || lead.ends_with("changed my ")
        }
        "question" | "problem" | "subproblem" => {
            let tail = &lower[pos(lower, word) + word.len()..];
            let next = tail.trim_start_matches([' ', '\t', '#', '(']);
            lower[..pos(lower, word)].ends_with("different ")
                || next.starts_with(|c: char| c.is_ascii_digit())
                || matches!(
                    next.split(|c: char| !c.is_alphabetic()).next(),
                    Some("i" | "ii" | "iii" | "iv" | "a" | "b" | "c" | "d")
                )
        }
        _ => false,
    }
}

// A definition in earlier work ("where n = ...") need not qualify a
// closed literal. Check the introduction and reject competing results.
pub(super) fn check_result_history(prior: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    let mut buf = [0; 256];
    let lower = super::lowercase(prior, &mut buf);
    check_closed_history(prior, &lower, domain, at)
}

// ASCII case folding preserves lines, punctuation and UTF-8 byte offsets.
// Keep the original text for boundaries and the final introduction.
fn check_closed_history(prior: &str, lower: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    let introduction = prior.trim_end().lines().next_back().unwrap_or("");
    if super::domain_intro::uses_conditional_language(introduction, |_| false)
        || lower.lines().any(|line| {
            let lower = without_connector(line.trim());
            let field = lower.trim_end_matches('.').trim_end();
            let literal = super::approximation::inline_math(field).unwrap_or(field);
            let bare = (literal.contains(':') || literal.contains('i'))
                && literal.contains(|c: char| c.is_ascii_digit())
                && literal.chars().all(|c| {
                    c.is_ascii_digit()
                        || c.is_whitespace()
                        || matches!(c, 'i' | ':' | '-' | '−' | '+' | '*')
                });
            bare || lower.contains(" in the ratio ")
                || lower.starts_with("my result")
                || lower.starts_with("i got ")
                || lower.starts_with("another result")
                || ([
                    "the ratio ",
                    "the complex number ",
                    "the conjugate of ",
                    "the value of ",
                    "the result ",
                ]
                .iter()
                .any(|lead| lower.starts_with(lead))
                    && lower.contains(" is "))
        })
    {
        return Err(ambiguous("conditional or competing result").at(at));
    }
    check_lower_history(prior, lower, domain, at, History::ClosedValue)
}

/// A list or symbolic rule must be one unconditional final submission.
pub(super) fn check_structured_history(
    prior: &str,
    domain: &Domain,
    at: usize,
) -> Result<(), Fault> {
    if super::domain_intro::uses_conditional_language(prior, |_| false)
        || super::domain_intro::has_domain_relation(prior)
    {
        return Err(ambiguous("competing or qualified structured answer").at(at));
    }
    let mut buf = [0; 256];
    let lower = super::lowercase(prior, &mut buf);
    if lower.lines().any(|row| {
        let line =
            row.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '#' | '-'));
        let tail = line.trim_start_matches(|c: char| c.is_ascii_digit());
        if tail.len() != line.len()
            && tail
                .strip_prefix(['.', ')'])
                .is_some_and(|s| s.starts_with(char::is_whitespace))
        {
            return true;
        }

        line.starts_with("earlier:")
            || line.starts_with("final:")
            || [
                "solution is",
                "proposed solution",
                "values are",
                "numbers are",
                "solutions are",
                "result is",
                "instead",
            ]
            .iter()
            .any(|s| line.contains(s))
    }) {
        return Err(ambiguous("competing or qualified structured answer").at(at));
    }
    check_closed_history(prior, &lower, domain, at)
}

pub(super) fn part_heading(line: &str) -> bool {
    let line =
        line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '#' | '-' | '>'));
    let Some((tag, _)) = line.strip_prefix('(').and_then(|s| s.split_once(')')) else {
        return false;
    };
    let tag = tag.trim();
    (1..=4).contains(&tag.len())
        && (tag.bytes().all(|b| b.is_ascii_digit())
            || tag
                .bytes()
                .all(|b| matches!(b.to_ascii_lowercase(), b'i' | b'v' | b'x'))
            || tag.len() == 1 && tag.as_bytes()[0].is_ascii_alphabetic())
}

pub(super) fn subject_spelling(line: &str) -> Option<&str> {
    let heading = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let subject = after_lead(
        heading.strip_suffix(" is")?,
        &[
            "the value of the real number",
            "the value of the parameter",
            "the value of",
            "the real number",
            "the parameter",
            "the coefficient",
        ],
    )?
    .trim();
    Some(
        subject
            .strip_prefix(r"\(")
            .and_then(|s| s.strip_suffix(r"\)"))
            .or_else(|| subject.strip_prefix('$').and_then(|s| s.strip_suffix('$')))?
            .trim(),
    )
}

/// Only a complete, independently named conclusion supplies a field.
/// Never infer the name of a boxed number from the reference answer.
#[derive(Clone, Copy)]
pub(crate) struct ScalarLabel<'a> {
    prior: &'a str,
    name: char,
    answer: &'a str,
    at: usize,
}

impl ScalarLabel<'_> {
    pub(crate) fn confirmed(self, domain: &Domain) -> Option<char> {
        check_scalar_history(self.prior, self.name, self.answer, domain, self.at).ok()?;
        Some(self.name)
    }
}

pub(super) fn scalar_label<'a>(
    lead: &'a str,
    answer: &'a str,
    at: usize,
) -> Option<ScalarLabel<'a>> {
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let name = subject_spelling(line)?.parse::<char>().ok()?;
    crate::assignments::parameter(name).then_some(ScalarLabel {
        prior,
        name,
        answer,
        at,
    })
}

pub(crate) fn check_single(
    source: super::AnswerSource<'_>,
    answer: &str,
    name: char,
    rhs: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let lead = source.prefix(answer).trim();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let at = pos(input, answer);
    if !line.is_empty() && declaration(line, domain) != Some("") {
        return Err(ambiguous("expected a single unconditional assignment").at(at));
    }
    check_scalar_history(prior, name, rhs, domain, at)
}

fn check_scalar_history(
    prior: &str,
    name: char,
    rhs: &str,
    domain: &Domain,
    at: usize,
) -> Result<(), Fault> {
    check_history(prior, domain, at, History::Scalar)?;
    let review = || ambiguous("competing or qualified parameter assignments").at(at);
    let mut unsolved = false;
    for (i, _) in prior.match_indices(name) {
        if prior[..i].ends_with(char::is_alphabetic) {
            continue;
        }
        let tail = prior[i + 1..].trim_start();
        let tail = tail
            .strip_prefix(r"\)")
            .or_else(|| tail.strip_prefix('$'))
            .unwrap_or(tail)
            .trim_start();
        // "Solve for \(a\):" introduces the calculation, whereas
        // "a: 4" is a separate claim about the value.
        let solving = tail.starts_with(':') && {
            let open = prior[..i].trim_end();
            let prompt = open
                .strip_suffix(r"\(")
                .or_else(|| open.strip_suffix('$'))
                .unwrap_or(open)
                .trim_end();
            ["solve for", "solving for"].iter().any(|phrase| {
                prompt
                    .get(prompt.len().saturating_sub(phrase.len())..)
                    .is_some_and(|s| s.eq_ignore_ascii_case(phrase))
            }) && tail.lines().next().is_some_and(|line| line.trim() == ":")
        };
        if after_lead(tail, &["is", "equals", "was", "must be", "could be"]).is_some()
            || (tail.starts_with(':') && !solving)
            || tail.starts_with(['≠', '≈'])
            || tail.starts_with(r"\ne")
            || tail.starts_with(r"\approx")
        {
            return Err(review());
        }
        // An earlier solved form must repeat the complete value. Do not
        // match a prefix of a longer expression or a different assignment.
        if let Some(value) = tail.strip_prefix('=') {
            // A coefficient or a sign makes this a term on the left of
            // an equation, not a solved binding. Require a subsequent
            // explicit solved form before relying on the conclusion.
            let before = &prior[..i];
            if before.ends_with(|c: char| {
                c.is_ascii_digit() || matches!(c, '+' | '-' | '−' | '*' | '/' | '×')
            }) {
                unsolved = true;
                continue;
            }
            let rest = value
                .trim_start()
                .strip_prefix(rhs)
                .ok_or_else(review)?
                .trim_start();
            let rest = rest.strip_prefix('.').unwrap_or(rest).trim_start();
            if !rest.is_empty()
                && !rest.starts_with(r"\)")
                && !rest.starts_with(r"\]")
                && !rest.starts_with('$')
            {
                return Err(review());
            }
            unsolved = false;
        }
    }
    if unsolved { Err(review()) } else { Ok(()) }
}

/// A point label is part of the answer. It can be attached to the tuple
/// itself or supplied by a complete coordinate heading, never guessed.
pub(crate) fn point_label<'a>(
    input: &'a str,
    answer: &str,
    attached: Option<char>,
    domain: &Domain,
) -> Result<Option<(char, &'a str)>, Fault> {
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
    check_binding_history(prior, domain, at, false)?;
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
        if !prior.is_empty()
            && (!input[..at].trim_end().ends_with(r"\boxed{")
                || prior.lines().any(qualified_point_line)
                || super::domain_intro::has_domain_relation(prior))
        {
            return Err(review());
        }
        return Ok(Some((label, prior)));
    }
    if !prior.is_empty() || (!heading.is_empty() && declaration(line, domain) != Some("")) {
        return Err(review());
    }
    Ok(attached.map(|label| (label, "")))
}

/// Collect every explicit occurrence of the requested point as a definition.
/// A name in a vector such as PQ is not a definition of Q. Never choose
/// between multiple definitions, even if one of them is in the final display.
pub(crate) fn point_claims<'a>(
    text: &'a str,
    name: char,
    calculations: &[&str],
) -> Result<Vec<&'a str>, Fault> {
    let target = calculations.is_empty();
    let mut claims = Vec::new();
    let review = || ambiguous("expected complete, consistent point calculations");
    for (i, _) in text.match_indices(name) {
        // The B in Q=A+B=(...) is an operand, not a new definition.
        // Only skip spans that the vector parser consumes in full.
        if calculations.iter().any(|claim| {
            let start = pos(text, claim);
            (start..start + claim.len()).contains(&i)
        }) {
            continue;
        }
        let before = &text[..i];
        let after = &text[i + name.len_utf8()..];
        if before.ends_with(char::is_alphabetic) || after.starts_with(char::is_alphabetic) {
            continue;
        }
        let tail = after.trim_start();
        let intro = tail
            .strip_prefix(r"\)")
            .or_else(|| tail.strip_prefix('$'))
            .unwrap_or(tail)
            .trim_start();
        if intro.starts_with(['≠', '≈'])
            || intro.starts_with(r"\ne")
            || intro.starts_with(r"\approx")
            || (intro.starts_with('=') && !tail.starts_with('='))
            || (target
                || !(intro.starts_with("is the midpoint of ")
                    || intro.starts_with("are found by ")))
                && ["is", "are", "has coordinates", "equals", "was", "or"]
                    .iter()
                    .any(|s| after_lead(intro, &[*s]).is_some())
        {
            return Err(review());
        }
        if !tail.starts_with(['=', '(']) && !tail.starts_with(r"\left(") {
            continue;
        }
        let before = before.trim_end();
        let close = if before.ends_with(r"\[") {
            r"\]"
        } else if before.ends_with(r"\(") {
            r"\)"
        } else if before.ends_with("$$") {
            "$$"
        } else if before.ends_with('$') {
            "$"
        } else {
            return Err(review());
        };
        let (claim, rest) = tail.split_once(close).ok_or_else(review)?;
        if rest
            .trim_start()
            .starts_with(['=', '+', '-', '*', '/', '≠', '≈'])
            || (target && !claim.starts_with('='))
        {
            return Err(review());
        }
        if claims.len() >= 4 || claim.trim().contains(['\r', '\n']) {
            return Err(review());
        }
        claims.push(claim.strip_prefix('=').unwrap_or(claim).trim());
    }
    Ok(claims)
}

// "where A(...) and B(...)" can introduce the two given endpoints
// of a line. Keep all other restrictions, including a trailing condition.
fn qualified_point_line(line: &str) -> bool {
    fn given(text: &str) -> Option<char> {
        let body = text.trim().strip_prefix(r"\(")?.strip_suffix(r"\)")?.trim();
        let (name, entries) = body.strip_suffix(')')?.split_once('(')?;
        let name = name.trim().parse::<char>().ok()?;
        let count = entries.split(',').count();
        (name.is_ascii_uppercase()
            && matches!(count, 2 | 3)
            && entries.split(',').all(|s| s.trim().parse::<i64>().is_ok()))
        .then_some(name)
    }
    let line = if let Some((lead, rest)) = line.split_once(" where ")
        && let Some((a, b)) = rest.trim_end_matches([':', '.']).split_once(" and ")
        && let (Some(p), Some(q)) = (given(a), given(b))
        && p != q
    {
        lead
    } else {
        line
    };
    super::domain_intro::uses_conditional_language(line, |_| false)
}
