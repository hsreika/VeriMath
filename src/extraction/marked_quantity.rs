use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    visible_prefix, without_connector,
};
use crate::tolerance::Magnitude;
use crate::units::{Dimension, Unit};
use crate::{Budget, Domain, Fault};

pub(crate) fn check_measurement(
    input: &str,
    visible: &str,
    magnitude: &str,
    domain: &Domain,
    base: Unit,
    value: &Magnitude,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let prefix = visible_prefix(visible, magnitude).trim_end();
    if prefix.is_empty() {
        return Ok(());
    }
    let at = pos(input, magnitude);
    let message = "expected one complete exact physical measurement";
    // An explicit pair of endpoints denotes a nonnegative length. Require
    // a standalone heading, with no other visible work or earlier answer.
    let heading = if matches!(domain, Domain::Numeric { .. })
        && let Some((lead, last)) = prefix.rsplit_once('\n')
        && declaration(last, domain) == Some("")
    {
        lead.trim()
    } else {
        prefix.trim_start()
    };
    if distance_heading(heading) {
        if !matches!(base, Unit::Scaled(Dimension::Length, _)) {
            return Err(ambiguous(message).at(at));
        }
        let negative = match value {
            Magnitude::Rational(q) => q.is_negative(),
            Magnitude::Irrational(c) => c.sign(budget).map_err(|e| e.at(at))?.is_lt(),
        };
        return if negative {
            Err(ambiguous(message).at(at))
        } else {
            Ok(())
        };
    }
    // A declared unit already disambiguates ordinary quantities. It
    // cannot pick between a named distance and another conclusion.
    if matches!(domain, Domain::Numeric { .. }) {
        return if earlier_distance(heading) {
            Err(ambiguous(message).at(at))
        } else {
            Ok(())
        };
    }
    let (work, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    if measurement_heading(line, base).is_none()
        && let Some(role) = quantity(line, base)
    {
        if !role.ends_with("velocity") && negative(value, budget, at)? {
            return Err(ambiguous(message).at(at));
        }
        return super::calculation::confirm_display(
            input,
            work,
            magnitude,
            domain,
            Some((base, role)),
            budget,
        );
    }
    let prior = labelled_history(
        prefix,
        at,
        domain,
        |line| measurement_heading(line, base),
        message,
    )?;
    if !may_introduce_record(prior, domain, true) || earlier_distance(prior) {
        return Err(ambiguous(message).at(at));
    }
    Ok(())
}

fn negative(value: &Magnitude, budget: &mut Budget, at: usize) -> Result<bool, Fault> {
    Ok(match value {
        Magnitude::Rational(q) => q.is_negative(),
        Magnitude::Irrational(c) => c.sign(budget).map_err(|e| e.at(at))?.is_lt(),
    })
}

// Consume a complete word with a mandatory separator. Do not case-fold the
// two labels or accept a prefix of a longer name, subscript or expression.
fn word<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (head, rest) = text.split_at_checked(name.len())?;
    (head.eq_ignore_ascii_case(name) && rest.starts_with(char::is_whitespace))
        .then(|| rest.trim_start())
}

fn endpoint(text: &str) -> Option<(u8, &str)> {
    let (text, close) = if let Some(t) = text.strip_prefix(r"\(") {
        (t.trim_start(), r"\)")
    } else if let Some(t) = text.strip_prefix('$') {
        (t.trim_start(), "$")
    } else {
        (text, "")
    };
    let &name = text.as_bytes().first().filter(|c| c.is_ascii_uppercase())?;
    let tail = &text[1..];
    let rest = if close.is_empty() {
        tail
    } else {
        tail.trim_start().strip_prefix(close)?
    };
    Some((name, rest))
}

// Return the original slice after a complete pair, before its predicate.
// A plural noun binds both labels. Otherwise repeat the same singular noun.
fn distance_pair(line: &str) -> Option<(bool, &str)> {
    let s = word(line, "distance")?;
    let (first, join) = if let Some(between) = word(s, "between") {
        (between, "and")
    } else {
        (word(s, "from")?, "to")
    };
    let plural = word(first, "the").unwrap_or(first);
    let (first, repeat) = if join == "and"
        && let Some(first) = word(plural, "points").or_else(|| word(plural, "locations"))
    {
        (first, None)
    } else if let Some(first) = word(first, "point") {
        (first, Some("point"))
    } else if let Some(first) = word(first, "location") {
        (first, Some("location"))
    } else {
        (first, None)
    };
    let (a, rest) = endpoint(first)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let second = word(rest.trim_start(), join)?;
    let second = if let Some(noun) = repeat {
        word(second, noun)?
    } else {
        second
    };
    let (b, tail) = endpoint(second)?;
    Some((a != b, tail))
}

fn distance_heading(line: &str) -> bool {
    let Some((true, pair)) = word(without_connector(line), "the").and_then(distance_pair) else {
        return false;
    };
    pair.starts_with(char::is_whitespace)
        && after_lead(pair.trim_start(), &["is"]) == Some("")
        && !line.contains([
            '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
        ])
}

// A variable definition or a description of the method need not state a
// value. Require a complete sentence, without a trailing equality or unit.
fn defines_distance(value: &str) -> bool {
    let Some(method) = ["represented", "denoted", "computed", "calculated"]
        .iter()
        .find_map(|verb| word(value, verb))
        .and_then(|rest| word(rest, "by"))
    else {
        return false;
    };
    let method = word(method, "the")
        .or_else(|| word(method, "a"))
        .unwrap_or(method);
    // The definition must end the visible work. In particular a second
    // line assigning a value to the name is not part of this exception.
    let Some(name) = method.strip_suffix('.').filter(|s| s.len() <= 32) else {
        return false;
    };
    let name = name.trim_end();
    let variable = name
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| name.strip_prefix('$').and_then(|s| s.strip_suffix('$')))
        .unwrap_or(name)
        .trim();
    name == "formula" || (variable.len() == 1 && variable.starts_with(char::is_alphabetic))
}

// Check sentence and Markdown boundaries as well as earlier lines. A
// separate distance claim still competes with a generic final heading.
fn earlier_distance(prior: &str) -> bool {
    let prior = prior.trim_end();
    memchr::memchr2_iter(b'D', b'd', prior.as_bytes()).any(|at| {
        if prior[..at].ends_with(char::is_alphanumeric) {
            return false;
        }
        let Some((_, tail)) = distance_pair(&prior[at..]) else {
            return false;
        };
        let predicate = tail.trim_start();
        if predicate.starts_with([':', '=']) {
            return true;
        }
        if !tail.starts_with(char::is_whitespace) {
            return false;
        }
        ["is", "equals", "was", "has value", "has the value"]
            .iter()
            .any(|verb| {
                let Some((head, after)) = predicate.split_at_checked(verb.len()) else {
                    return false;
                };
                head.eq_ignore_ascii_case(verb)
                    && !after.starts_with(char::is_alphanumeric)
                    && !defines_distance(after.trim_start())
            })
    })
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

// Only the submitted unit selects a dimension. A heading must also
// name an object for which that measure makes sense.
fn quantity(line: &str, unit: Unit) -> Option<&str> {
    let statement = word(without_connector(line.trim()), "the")?;
    let statement = statement
        .trim_end_matches(':')
        .trim_end()
        .strip_suffix(" is")?;
    let (name, object) = statement.split_once(" of ")?;
    let object = word(object, "the").unwrap_or(object);
    let mut role = name;
    let flat = [
        "triangle",
        "square",
        "rectangle",
        "parallelogram",
        "rhombus",
        "trapezoid",
        "sector",
        "circle",
        "polygon",
    ];
    let solid = [
        "cone", "cylinder", "frustum", "pyramid", "prism", "sphere", "cube", "cuboid",
    ];
    let figure = |text: &str, shapes: &[&str]| {
        let (shape, label) = text.split_once(' ').unwrap_or((text, ""));
        shapes.contains(&shape)
            && (label.is_empty()
                || label
                    .strip_prefix(r"\(")
                    .and_then(|v| v.strip_suffix(r"\)"))
                    .is_some_and(|label| {
                        (1..=4).contains(&label.len())
                            && label.bytes().all(|b| b.is_ascii_uppercase())
                    }))
    };
    let plane = || {
        let text = ["right ", "equilateral ", "isosceles "]
            .iter()
            .find_map(|p| object.strip_prefix(p));
        text.map_or_else(|| figure(object, &flat), |s| figure(s, &["triangle"]))
    };
    let accepted = match (unit, name) {
        (Unit::Scaled(Dimension::Length, _), "length") => match object {
            "arc of the sector" => {
                role = "arc length";
                true
            }
            "edge of the cube" => {
                role = "edge length";
                true
            }
            "side of the square" | "side of the rhombus" | "side of the equilateral triangle" => {
                role = "side length";
                true
            }
            _ => {
                let body = object
                    .strip_prefix(r"\(")
                    .and_then(|s| s.strip_suffix(r"\)"))
                    .or_else(|| object.strip_prefix('$')?.strip_suffix('$'))?
                    .trim();
                let label = body
                    .strip_prefix(r"\overline{")
                    .and_then(|s| s.strip_suffix('}'))
                    .unwrap_or(body);
                let [a, b] = label.as_bytes() else {
                    return None;
                };

                a != b && a.is_ascii_uppercase() && b.is_ascii_uppercase()
            }
        },
        (Unit::Scaled(Dimension::Length, _), "perimeter") => plane(),
        (Unit::Scaled(Dimension::Length, _), "slant height") => {
            matches!(object, "cone" | "frustum")
        }
        (Unit::Scaled(Dimension::Length, _), "edge length") => object == "cube",
        (Unit::Scaled(Dimension::Length, _), "side length") => {
            matches!(object, "square" | "rhombus" | "equilateral triangle")
        }
        (Unit::Scaled(Dimension::Length, _), "arc length") => object == "sector",
        (Unit::Scaled(Dimension::Length, _), "radius" | "diameter") => {
            matches!(object, "ball" | "sphere" | "circle")
        }
        (Unit::Scaled(Dimension::Length, _), "height") => {
            figure(object, &solid)
                || matches!(
                    object,
                    "tower" | "building" | "tree" | "wall" | "flagpole" | "pole"
                )
        }
        (Unit::Scaled(Dimension::Area, _), "area") => plane(),
        (Unit::Scaled(Dimension::Area, _), "lateral surface area") => matches!(
            object,
            "cone" | "frustum" | "pyramid" | "cylinder" | "prism"
        ),
        (Unit::Scaled(Dimension::Area, _), "surface area") | (Unit::Cubic(_), "volume") => {
            figure(object, &solid)
        }
        (Unit::Cubic(_), "capacity") => {
            matches!(object, "bucket" | "tank" | "container" | "bottle")
        }
        (
            Unit::Scaled(Dimension::Speed, _),
            "instantaneous velocity" | "average velocity" | "velocity" | "speed",
        ) => matches!(
            object,
            "car" | "diver" | "train" | "cyclist" | "vehicle" | "object"
        ),
        _ => false,
    };
    accepted.then_some(role)
}

pub(super) fn labelled_history<'a>(
    prefix: &'a str,
    at: usize,
    domain: &Domain,
    result_heading: impl Fn(&str) -> Option<&str>,
    message: &'static str,
) -> Result<&'a str, Fault> {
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
    {
        return Err(ambiguous(message).at(at));
    }
    Ok(prior)
}
