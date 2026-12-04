use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    record_prefix, without_connector,
};
use crate::{Domain, Fault};

fn percent_heading(line: &str) -> Option<&str> {
    after_lead(
        without_connector(line.trim()),
        &[
            "the percentage is",
            "the probability is",
            "the discount is",
            "the discount rate is",
            "the interest rate is",
            "the growth rate is",
            "the average monthly growth rate is",
            "the average annual growth rate is",
            "the percentage change is",
            "the percentage increase is",
            "the percentage decrease is",
        ],
    )
}

pub(crate) fn check_percentage(input: &str, magnitude: &str, domain: &Domain) -> Result<(), Fault> {
    let prefix = record_prefix(input, magnitude)?;
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let at = pos(input, magnitude);
    check_answer_history(prior, domain, at)?;
    let heading = line.trim().is_empty()
        || declaration(line, domain) == Some("")
        || percent_heading(line) == Some("");
    let approximate = prior.contains(['≈', '≃', '≅'])
        || prior.contains(r"\approx")
        || prior.contains(r"\simeq")
        || prior.split(|c: char| !c.is_alphabetic()).any(|word| {
            [
                "approximate",
                "approximately",
                "about",
                "roughly",
                "nearly",
                "around",
                "estimate",
                "estimated",
                "approximation",
                "rounded",
                "rounding",
                "round",
                "error",
                "tolerance",
                "margin",
                "assume",
                "suppose",
                "pretend",
                "ignore",
                "discard",
                "conditional",
                "interpretation",
                "interpretations",
                "likely",
                "possible",
                "alternatively",
                "instead",
                "if",
                "unless",
                "otherwise",
            ]
            .iter()
            .any(|s| word.eq_ignore_ascii_case(s))
        });
    if !heading
        || approximate
        || prior.contains(r"\boxed")
        || prior
            .lines()
            .any(|row| percent_heading(row).is_some_and(|value| !value.is_empty()))
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected one complete exact percentage answer").at(at));
    }
    Ok(())
}
