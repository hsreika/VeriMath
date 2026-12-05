use super::affine::{affine_record, check_expression_history};
use super::{
    after_lead, ambiguous, declaration, pos, record_prefix, sentence_starts, without_connector,
};
use crate::parser::power::coefficients;
use crate::{Budget, Domain, Fault};

fn has_name(text: &str, name: char) -> bool {
    text.match_indices(name).any(|(i, c)| {
        !text[..i].ends_with(char::is_alphabetic)
            && !text[i + c.len()..].starts_with(char::is_alphabetic)
    })
}

fn check_work(input: &str, mut prior: &str, name: char, budget: &mut Budget) -> Result<(), Fault> {
    // An equation involving the parameter can also be a local binding.
    // Certify each displayed equality as an identity in the same polynomial ring.
    if prior.is_empty() {
        return Ok(());
    }
    let at = prior.as_ptr() as usize - input.as_ptr() as usize;
    let ambiguous = || {
        Fault::new(
            crate::Status::Inconclusive,
            "the derivation may restrict the polynomial parameter",
        )
        .at(at)
    };
    budget.charge(prior.len() as u64)?;
    while !prior.is_empty() {
        let mark = prior.match_indices(['\\', '$']).find_map(|(i, _)| {
            [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]
                .into_iter()
                .find(|(open, _)| prior[i..].starts_with(open))
                .map(|(open, close)| (i, open, close))
        });
        let (prose, span) = if let Some((i, open, close)) = mark {
            let (math, tail) = prior[i + open.len()..]
                .split_once(close)
                .ok_or_else(ambiguous)?;
            let words = &prior[..i];
            prior = tail;
            (words, Some(math))
        } else {
            let words = prior;
            prior = "";
            (words, None)
        };
        if prose.contains('=')
            || prose.split(|c: char| !c.is_alphabetic()).any(|w| {
                [
                    "let",
                    "set",
                    "substitute",
                    "substituting",
                    "plug",
                    "plugging",
                    "assume",
                    "suppose",
                    "specialize",
                    "fixed",
                    "assign",
                    "assigned",
                    "denotes",
                    "represents",
                    "restrict",
                    "restricted",
                ]
                .iter()
                .any(|kw| w.eq_ignore_ascii_case(kw))
            })
            || prose.match_indices(name).any(|(i, _)| {
                let before = &prose[..i];
                let after = &prose[i + name.len_utf8()..];
                if before.ends_with(char::is_alphabetic) || !after.starts_with(char::is_whitespace)
                {
                    return false;
                }
                let word = after
                    .trim_start()
                    .split(|c: char| !c.is_alphabetic())
                    .next()
                    .unwrap_or("");
                ["is", "be", "equals", "denotes", "represents", "ranges"]
                    .iter()
                    .any(|w| word.eq_ignore_ascii_case(w))
            })
        {
            return Err(ambiguous());
        }
        if span.is_some_and(|math| {
            math.trim().len() == name.len_utf8() && math.trim().starts_with(name)
        }) && ["is ", "be ", "equals ", "in "].iter().any(|w| {
            prior
                .trim_start()
                .get(..w.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(w))
        }) {
            return Err(ambiguous());
        }
        if let Some(math) = span
            && math.contains('=')
            && has_name(math, name)
        {
            let mut pieces = math.split('=');
            let first = coefficients(
                input,
                pieces.next().expect("nonempty split").trim(),
                name,
                budget,
            )?;
            for piece in pieces {
                if coefficients(input, piece.trim(), name, budget)? != first {
                    return Err(ambiguous());
                }
            }
        }
    }
    Ok(())
}

const SUBJECT_HEADERS: &[(&str, bool)] = &[
    ("the factorized form of", true),
    ("the factorization of", true),
    ("the factorised form of", true),
    ("the factorisation of", true),
    ("the value of", false),
    ("the result of", false),
];

/// Read the explicitly named operand of an algebraic calculation. Returning a
/// slice lets the parser certify the operand with its own byte offsets.
fn polynomial_subject(line: &str) -> Option<(&str, bool)> {
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let end = label.len().checked_sub(3)?;
    if !label.get(end..)?.eq_ignore_ascii_case(" is") {
        return None;
    }
    let head = &label[..end];
    let (field, factorized) = SUBJECT_HEADERS
        .iter()
        .copied()
        .find_map(|(start, factored)| Some((after_lead(head, &[start])?, factored)))?;
    let math = field
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| field.strip_prefix('$')?.strip_suffix('$'))?;
    Some((math.trim(), factorized))
}

pub(crate) fn check_polynomial_expression<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
    name: char,
    budget: &mut Budget,
) -> Result<Option<(&'a str, bool)>, Fault> {
    let lead = record_prefix(input, answer)?.trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let subject = polynomial_subject(line);
    let at = pos(input, answer);
    if !lead.is_empty()
        && subject.is_none()
        && declaration(line, domain) != Some("")
        && affine_record(line) != Some("")
    {
        return Err(ambiguous("expected an unconditional polynomial answer").at(at));
    }
    check_expression_history(prior, domain, name, at)?;
    if prior.lines().any(|row| {
        let mentions = |sentence: &str| {
            let intro = without_connector(sentence.trim());
            SUBJECT_HEADERS
                .iter()
                .any(|(start, _)| after_lead(intro, &[*start]).is_some())
        };
        mentions(row) || sentence_starts(row).any(|(_, tail)| mentions(tail))
    }) {
        return Err(ambiguous("the derivation states another polynomial result").at(at));
    }
    check_work(input, prior, name, budget)?;
    Ok(subject)
}
