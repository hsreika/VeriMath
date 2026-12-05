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
    if !(lead.is_empty() || marked) {
        return Err(ambiguous("expected a complete unconditional affine expression").at(at));
    }
    check_expression_history(prior, domain, name, at)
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
    let has_division = prior.contains(['/', '÷', '⁄', '∕'])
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
