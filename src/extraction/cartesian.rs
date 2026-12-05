use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    record_prefix, without_connector,
};
use crate::{Domain, Fault};

fn line_record(line: &str) -> Option<&str> {
    let line = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    after_lead(
        line,
        &[
            "the equation of the line is",
            "the equation of the straight line is",
            "the equation of the tangent line is",
            "the equation of the normal line is",
            "the equation of the directrix is",
            "the tangent line is",
            "the boundary line is",
        ],
    )
}

pub(crate) fn check_cartesian_line(
    input: &str,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let lead = record_prefix(input, answer)?.trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let at = pos(input, answer);
    if prior.trim().is_empty() && (line.trim().is_empty() || declaration(line, domain) == Some(""))
    {
        return Ok(());
    }
    check_answer_history(prior, domain, at)?;
    // A line through a point extends in both directions. A segment, ray or
    // branch can have the same affine formula with a different set of points.
    let qualified = super::domain_intro::has_domain_relation(prior)
        || super::domain_intro::uses_conditional_language(prior, |w| matches!(w, "x" | "y"))
        || prior.split(|c: char| !c.is_alphabetic()).any(|word| {
            [
                "segment",
                "segments",
                "ray",
                "rays",
                "branch",
                "branches",
                "arc",
                "interval",
                "between",
                "endpoints",
                "within",
                "restrict",
                "restriction",
                "quadrant",
                "bounded",
                "positive",
                "negative",
                "nonpositive",
                "nonnegative",
                "only",
                "case",
                "cases",
                "suppose",
                "quote",
                "quoted",
                "pretend",
                "example",
                "alternative",
                "alternatives",
                "both",
                "either",
                "part",
                "parts",
                "discard",
                "ignore",
            ]
            .iter()
            .any(|s| word.eq_ignore_ascii_case(s))
        });
    let previous_line = prior.lines().any(|row| {
        if line_record(row).is_some() {
            return true;
        }
        let field = row
            .trim()
            .trim_start_matches('$')
            .trim_start_matches(r"\[")
            .trim_start_matches(r"\(")
            .trim_start();
        field
            .strip_prefix('y')
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    });
    if line_record(line) != Some("")
        || qualified
        || previous_line
        || prior.contains(r"\boxed")
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected a complete unrestricted Cartesian line equation").at(at));
    }
    Ok(())
}
