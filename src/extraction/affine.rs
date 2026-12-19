use super::{
    after_lead, ambiguous, check_answer_history, declaration, disclaims_answer, domain_intro,
    may_introduce_record, pos, record_prefix, sentence_starts, without_connector,
};
use crate::{Domain, Fault};

pub(super) fn affine_record(line: &str) -> Option<&str> {
    after_lead(
        without_connector(line.trim()),
        &[
            "the simplified expression is",
            "the resulting expression is",
            "the expression is",
            "the general term of the arithmetic sequence is",
            "the general term of the sequence is",
        ],
    )
}

pub(crate) fn check_affine_expression(
    input: &str,
    answer: &str,
    domain: &Domain,
    name: char,
) -> Result<(), Fault> {
    let lead = record_prefix(input, answer)?.trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let at = pos(input, answer);
    let marked = declaration(line, domain) == Some("") || affine_record(line) == Some("");
    if name == 'i' {
        return check_cartesian_value(lead, prior, line, marked, domain, at);
    }
    if !(lead.is_empty() || marked) {
        return Err(ambiguous("expected a complete unconditional affine expression").at(at));
    }
    check_expression_history(prior, domain, name, at)
}

// A Cartesian literal is already closed under the complex
// interpretation. Do not apply the affine cancellation rule to the working.
fn check_cartesian_value(
    lead: &str,
    prior: &str,
    line: &str,
    marked: bool,
    domain: &Domain,
    at: usize,
) -> Result<(), Fault> {
    let lower = without_connector(line.trim()).to_ascii_lowercase();
    let heading = lower.trim_end_matches(':').trim_end();
    let heading = heading
        .strip_prefix("both methods confirm that ")
        .unwrap_or(heading);
    let named = heading
        .strip_suffix(" is")
        .or_else(|| heading.strip_suffix(" simplifies to"))
        .is_some_and(cartesian_subject);
    if !(lead.is_empty() || marked || named) {
        return Err(ambiguous("expected a single unconditional Cartesian value").at(at));
    }
    // An intermediate binding for a different point or vector is not a
    // conclusion. Check bare literals and explicit result headings.
    if prior.lines().any(|row| {
        let lower = without_connector(row.trim()).to_ascii_lowercase();
        let field = lower.trim_end_matches('.').trim_end();
        let value = field
            .rsplit_once(" is ")
            .or_else(|| field.rsplit_once(" simplifies to "))
            .filter(|(subject, _)| {
                matches!(*subject, "the value" | "the final value" | "the product")
                    || cartesian_subject(subject)
            })
            .map(|(_, value)| value)
            .or_else(|| affine_record(field))
            .or_else(|| field.strip_prefix("we get "))
            .unwrap_or(field)
            .trim();
        crate::parser::affine::cartesian_literal(
            super::approximation::inline_math(value).unwrap_or(value),
        )
    }) {
        return Err(ambiguous("competing Cartesian value").at(at));
    }
    super::binding::check_result_history(prior, domain, at)
}

fn cartesian_subject(s: &str) -> bool {
    matches!(
        s,
        "the complex number" | "the value of the complex number" | "the value of the expression"
    ) || after_lead(
        s,
        &[
            "the complex number corresponding to point",
            "the complex number",
            "the conjugate of the complex number",
            "the conjugate of",
            "the value of",
            "the product",
            "the result of",
        ],
    )
    .and_then(super::approximation::inline_math)
    .is_some_and(|math| {
        !math.contains(['=', ',', ';', ':', '?'])
            && !domain_intro::has_domain_relation(math)
            && super::choices::complete_boundaries(math)
    })
}

pub(super) fn check_expression_history(
    prior: &str,
    domain: &Domain,
    name: char,
    at: usize,
) -> Result<(), Fault> {
    check_answer_history(prior, domain, at)?;
    let lower = prior.to_ascii_lowercase();
    // Cancellation can hide a hole in the original expression even when
    // the terminal affine forms have identical coefficients.
    let has_division = domain_intro::has_division_sign(prior)
        || [r"\frac", r"\dfrac", r"\tfrac", r"\div", r"\over"]
            .iter()
            .any(|mark| prior.contains(mark));
    let qualified = has_division
        || prior.contains("```")
        || prior.contains("~~~")
        || domain_intro::has_domain_relation(prior)
        || domain_intro::uses_conditional_language(prior, |s| s.len() == 1 && s.starts_with(name))
        || lower
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|w| {
                disclaims_answer(w)
                    || matches!(
                        w,
                        "for"
                            | "odd"
                            | "even"
                            | "case"
                            | "cases"
                            | "branch"
                            | "partial"
                            | "part"
                            | "parts"
                            | "both"
                            | "only"
                            | "suppose"
                            | "supposing"
                            | "assume"
                            | "instead"
                            | "ignore"
                            | "discard"
                            | "quote"
                            | "quoted"
                            | "pretend"
                            | "no"
                            | "sample"
                            | "approximately"
                            | "approximate"
                            | "denominator"
                            | "denominators"
                            | "divide"
                            | "divided"
                            | "division"
                            | "undefined"
                            | "modulo"
                            | "mod"
                            | "bmod"
                            | "pmod"
                            | "congruent"
                    )
            });
    let prior_field = prior.lines().any(|row| {
        affine_record(row).is_some()
            || sentence_starts(row).any(|(_, tail)| affine_record(tail).is_some())
    });
    if prior_field || qualified || !may_introduce_record(prior, domain, true) {
        return Err(ambiguous("affine expression follows a competing or qualified result").at(at));
    }
    Ok(())
}
