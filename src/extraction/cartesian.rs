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

fn restricted(prior: &str) -> bool {
    // A line through a point extends in both directions. A segment, ray or
    // branch can have the same affine formula with a different set of points.
    super::domain_intro::has_domain_relation(prior)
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
        })
}

/// A display before a boxed conclusion must be verified under the same
/// polynomial grammar and budget. Return its original slice for diagnostics.
pub(crate) fn check_equation<'a>(
    input: &'a str,
    answer: &str,
    domain: &Domain,
) -> Result<Option<&'a str>, Fault> {
    let prefix = record_prefix(input, answer)?;
    let lead = prefix.trim();
    // A standalone boxed display can also repeat the immediately preceding
    // display with no intervening heading. Both must be complete equations.
    let unlabelled = lead.ends_with(r"\]") || lead.ends_with("$$");
    if unlabelled && !prefix[prefix.trim_end().len()..].contains('\n') {
        return Err(
            ambiguous("separate the repeated equation from the preceding display")
                .at(pos(input, answer)),
        );
    }
    let (prior, line) = if unlabelled {
        (lead, "")
    } else {
        lead.rsplit_once('\n').unwrap_or(("", lead))
    };
    let at = pos(input, answer);
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    if prior.is_empty()
        && (lead.is_empty()
            || declaration(line, domain) == Some("")
            || label.eq_ignore_ascii_case("the equation is"))
    {
        return Ok(None);
    }
    let plane = matches!(domain, Domain::Multivariate(fields) if fields.len() == 2
        && fields.contains_word("x") && fields.contains_word("y"));
    let headings = [
        "the equation of the line is",
        "the equation of the circle is",
        "the equation of the parabola is",
        "the equation of the ellipse is",
        "the equation of the hyperbola is",
        "the standard equation of the circle is",
        "the standard equation of the parabola is",
        "the standard equation of the ellipse is",
        "the standard equation of the hyperbola is",
        "the equation of the line in implicit form is",
        "the equation of the line in standard form is",
        "the equation of the line in general form is",
        "the equation of the tangent line is",
        "the equation of the normal line is",
        "the equation of the straight line is",
        "the equation of the directrix is",
        "the tangent line is",
        "the standard equation is",
        "the equation is",
    ];
    let review = || ambiguous("expected a standalone unconditional equation").at(at);
    if !plane
        || !(unlabelled
            || headings.iter().any(|s| label.eq_ignore_ascii_case(s))
            || declaration(line, domain) == Some(""))
    {
        return Err(review());
    }
    if prior.is_empty() {
        return Ok(None);
    }
    check_answer_history(prior, domain, at)?;
    let preceding = prior.trim_end();
    let Some((work, display)) = [(r"\[", r"\]"), ("$$", "$$")]
        .into_iter()
        .find_map(|(open, close)| preceding.strip_suffix(close)?.rsplit_once(open))
    else {
        return Err(review());
    };
    let work = work.trim_end().to_ascii_lowercase();
    if !input[..at].trim_end().ends_with(r"\boxed{")
        || (!work.is_empty() && !work.ends_with(':'))
        || restricted(&work)
        || work.lines().any(|line| {
            let row = line.trim_start();
            row.contains('=')
                && row.contains('x')
                && row.contains('y')
                && row.split(|c: char| !c.is_alphabetic()).all(|word| {
                    matches!(
                        word,
                        "" | "x"
                            | "y"
                            | "frac"
                            | "dfrac"
                            | "tfrac"
                            | "left"
                            | "right"
                            | "cdot"
                            | "times"
                    )
                })
        })
        || work.contains(r"\boxed")
        || work.split(|c: char| !c.is_alphabetic()).any(|word| {
            super::disclaims_answer(word)
                || matches!(word, "answer" | "example" | "illustration" | "hypothetical")
        })
        || headings.iter().any(|s| {
            work.split_once(s)
                .is_some_and(|(_, tail)| !label.eq_ignore_ascii_case(s) || tail.trim() != ":")
        })
    {
        return Err(review());
    }
    Ok(Some(display.trim()))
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
        || restricted(prior)
        || previous_line
        || prior.contains(r"\boxed")
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected a complete unrestricted Cartesian line equation").at(at));
    }
    Ok(())
}
