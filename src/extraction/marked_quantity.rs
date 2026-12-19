use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    record_prefix, without_connector,
};
use crate::units::{Dimension, Unit};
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
    check_labelled_result(
        prefix,
        pos(input, magnitude),
        domain,
        percent_heading,
        "expected one complete exact percentage answer",
    )
}

pub(crate) fn check_measurement(
    input: &str,
    magnitude: &str,
    domain: &Domain,
    base: Unit,
) -> Result<(), Fault> {
    let prefix = record_prefix(input, magnitude)?.trim_end();
    check_labelled_result(
        prefix,
        pos(input, magnitude),
        domain,
        |line| measurement_heading(line, base),
        "expected one complete exact physical measurement",
    )
}

fn measurement_heading(line: &str, base: Unit) -> Option<&str> {
    let line = without_connector(line.trim());
    let (article, rest) = line.split_at_checked(4)?;
    if !article.eq_ignore_ascii_case("the ") {
        return None;
    }
    let names: &[&str] = match base {
        Unit::Scaled(Dimension::Length, _) => &[
            "length",
            "distance",
            "radius",
            "diameter",
            "height",
            "depth",
            "width",
            "perimeter",
        ],
        Unit::Scaled(Dimension::Area, _) => &["area", "surface area"],
        Unit::Cubic(_) => &["volume"],
        Unit::Scaled(Dimension::Time, _) => &["duration", "elapsed time", "travel time"],
        Unit::Scaled(Dimension::Speed, _) => &["speed", "average speed"],
        Unit::Scaled(Dimension::Mass, _) => &["mass"],
        _ => return None,
    };
    let after = names.iter().find_map(|name| {
        let (head, tail) = rest.split_at_checked(name.len())?;
        (head.eq_ignore_ascii_case(name) && tail.starts_with(char::is_whitespace))
            .then(|| tail.trim_start())
    })?;
    if let Some(value) = after_lead(after, &["is"]) {
        return Some(value);
    }
    let of = after.strip_prefix("of ")?;
    let (object, value) = of.split_once(" is")?;
    let object = object.strip_prefix("the ").unwrap_or(object);
    // Subject names establish what the box measures. A condition, second
    // quantity or free-form introduction does not complete this grammar.
    let (noun, label) = object.split_once(' ').unwrap_or((object, ""));
    let name = label
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| label.strip_prefix('$').and_then(|s| s.strip_suffix('$')))
        .unwrap_or(label)
        .trim();
    let geometric = matches!(
        noun,
        "segment"
            | "side"
            | "diagonal"
            | "triangle"
            | "rectangle"
            | "circle"
            | "square"
            | "hexagon"
            | "polygon"
            | "arc"
            | "sector"
            | "sphere"
            | "cylinder"
            | "cone"
            | "cube"
            | "prism"
    );
    let named = geometric
        && (label.is_empty()
            || (!name.is_empty()
                && name.len() <= 8
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')));
    let physical = matches!(
        object,
        "train" | "tunnel" | "tank" | "oil tank" | "container" | "journey" | "trip"
    );
    if !(named || physical)
        || !(value.is_empty() || value.starts_with(':') || value.starts_with(char::is_whitespace))
    {
        return None;
    }
    let value = value.trim_start();
    Some(value.strip_prefix(':').unwrap_or(value).trim())
}

fn check_labelled_result(
    prefix: &str,
    at: usize,
    domain: &Domain,
    result_heading: impl Fn(&str) -> Option<&str>,
    message: &'static str,
) -> Result<(), Fault> {
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    check_answer_history(prior, domain, at)?;
    let heading = line.trim().is_empty()
        || declaration(line, domain) == Some("")
        || result_heading(line) == Some("");
    // Check competing declarations first for diagnostic precedence, but
    // avoid a full qualification scan for an already invalid heading.
    if !heading {
        return Err(ambiguous(message).at(at));
    }
    let approximate = (!prior.is_ascii() && prior.contains(['≈', '≃', '≅']))
        || prior.contains(r"\approx")
        || prior.contains(r"\simeq")
        || prior
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphabetic())
            .any(|word| {
                matches!(
                    word,
                    "approximate"
                        | "approximately"
                        | "about"
                        | "roughly"
                        | "nearly"
                        | "around"
                        | "estimate"
                        | "estimated"
                        | "approximation"
                        | "rounded"
                        | "rounding"
                        | "round"
                        | "error"
                        | "tolerance"
                        | "margin"
                        | "assume"
                        | "suppose"
                        | "pretend"
                        | "ignore"
                        | "discard"
                        | "conditional"
                        | "interpretation"
                        | "interpretations"
                        | "likely"
                        | "possible"
                        | "alternatively"
                        | "instead"
                        | "if"
                        | "unless"
                        | "otherwise"
                )
            });
    if approximate
        || prior.contains(r"\boxed")
        || prior
            .lines()
            .any(|row| result_heading(row).is_some_and(|value| !value.is_empty()))
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous(message).at(at));
    }
    Ok(())
}
