//! Recognize explicit properties and competing equations in the visible
//! history of a Cartesian line. A claim is always a slice of the original.
use super::{CartesianSource, after_lead, line_record, without_connector};
use crate::extraction::{ambiguous, pos, sentence_starts};
use crate::{Budget, Fault};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineFact {
    Equation,
    Calculation,
    Slope,
    PerpendicularSlope,
    YIntercept,
    XIntercept,
    UnspecifiedIntercept,
    Point,
}

// Accept only complete math wrappers. Keep trailing qualifiers in the
// slice so that parsing a number cannot hide a restriction or second claim.
fn end_of_sentence(text: &str) -> &str {
    text.strip_suffix(['.', ';', '。', '；'])
        .unwrap_or(text)
        .trim_end()
}

fn body(text: &str) -> &str {
    math_span(end_of_sentence(text))
}

pub(super) fn math_span(text: &str) -> &str {
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]
        .into_iter()
        .find_map(|(op, cl)| text.strip_prefix(op)?.strip_suffix(cl))
        .unwrap_or(text)
        .trim()
}

// Only bind m when the response itself identifies a slope. A free m=...
// can be a different requested quantity and must not create a new decision.
fn slope_symbol(rest: &str) -> Option<&str> {
    [("m", ""), (r"\(", r"\)"), ("$", "$")]
        .into_iter()
        .find_map(|(open, close)| {
            let tail = rest.strip_prefix(open)?;
            let tail = if close.is_empty() {
                tail
            } else {
                tail.trim_start()
                    .strip_prefix('m')?
                    .trim_start()
                    .strip_prefix(close)?
            };
            (tail.is_empty()
                || tail.starts_with(char::is_whitespace)
                || tail.starts_with([':', '=']))
            .then(|| tail.trim_start())
        })
}

fn slope_assignment(text: &str) -> Option<&str> {
    text.strip_prefix('m')?
        .trim_start()
        .strip_prefix('=')
        .map(str::trim_start)
}

// An equals sign or a math delimiter can directly follow a subject.
// Keep the delimiter in the source slice for the value parser.
fn claim_lead<'a>(text: &'a str, names: &[&str]) -> Option<&'a str> {
    names.iter().find_map(|&label| {
        let (name, rest) = text.split_at_checked(label.len())?;
        if !name.eq_ignore_ascii_case(label) {
            return None;
        }
        if rest.starts_with(['=', '\\', '$', '(']) {
            return Some(rest);
        }
        after_lead(text, &[label])
    })
}

fn leading_math(text: &str) -> Option<(&str, &str)> {
    for (open, close) in [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")] {
        if let Some(after) = text.strip_prefix(open) {
            let (body, rest) = after.split_once(close)?;
            return Some((body.trim(), rest.trim_start()));
        }
    }
    None
}

// A construction has already proved the stated relation between two
// lines. A named source slope belongs to the given line, even when the
// author numbers its symbol to distinguish the two slopes.
fn source_slope<'a>(original: &'a str, lower: &str) -> Option<&'a str> {
    let text = after_lead(original, &["the slope", "slope"])?;
    let start = pos(original, text);
    let lower = &lower[start..start + text.len()];
    let at = lower.find("of the given line")?;
    let symbol = text[..at].trim();
    let symbol = symbol
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(symbol);
    let name = math_span(symbol.trim());
    if !name.is_empty() && name != "m" {
        let index = name.strip_prefix("m_")?;
        let index = index
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(index);
        if !matches!(index.as_bytes(), [b'0'..=b'9']) {
            return None;
        }
    }
    let value = text[at + "of the given line".len()..].trim_start();
    value
        .strip_prefix([':', '='])
        .map(str::trim_start)
        .or_else(|| claim_lead(value, &["is", "equals"]))
}

fn math_value(text: &str) -> bool {
    text.starts_with(['(', '$']) || text.starts_with(r"\(") || text.starts_with(r"\[")
}

// Apply the same determiner and target modifiers to a line used as
// subject, as the object of a property or in an equation heading.
// "given", "other" and "original" must retain their separate roles.
fn target_name(text: &str) -> &str {
    let name = after_lead(text, &["the", "our", "my", "this", "its", "a", "an"]).unwrap_or(text);
    after_lead(
        name,
        &[
            "correct",
            "final",
            "required",
            "desired",
            "sought",
            "target",
            "resulting",
            "new",
        ],
    )
    .unwrap_or(name)
}

// The construction grammar permits a target named l. Keep an explicit
// equation or any other unrecognized symbol in the claim for review.
fn target_line(subject: &str) -> Option<&str> {
    let rest = claim_lead(
        subject,
        &[
            "line",
            "straight line",
            "tangent line",
            "normal line",
            "tangent",
            "normal",
            "it",
        ],
    )?;
    if let Some(("l", value)) = leading_math(rest) {
        Some(value)
    } else {
        Some(rest)
    }
}

// The subject is either the requested line or one of its properties.
// Keep "the slope of the given line" in its own role.
fn property(text: &str) -> Option<(LineFact, &str)> {
    // Every recognized property starts with a word. Most math displays
    // start with a delimiter, number or operator and have no heading.
    if !text.as_bytes().first()?.is_ascii_alphabetic() {
        if text.contains('m')
            && let Some((math, name)) = leading_math(text)
            && slope_assignment(math).is_some()
            && [
                "is the slope",
                "is the gradient",
                "is the slope of the line",
            ]
            .iter()
            .any(|label| end_of_sentence(name).eq_ignore_ascii_case(label))
        {
            return Some((LineFact::Slope, math));
        }
        return None;
    }
    let text = after_lead(text, &["we have", "we get", "we obtain"]).unwrap_or(text);
    let phrase = target_name(text);
    let subject = target_line(phrase);
    let property = match subject {
        Some(predicate) => {
            if let Some(point) = after_lead(
                predicate,
                &[
                    "passes through",
                    "goes through",
                    "runs through",
                    "contains the point",
                ],
            ) {
                return Some((LineFact::Point, point_body(point)));
            }
            if let Some(intersection) = after_lead(predicate, &["intersects the", "crosses the"]) {
                for (fact, label) in [
                    (LineFact::XIntercept, "x-axis at"),
                    (LineFact::YIntercept, "y-axis at"),
                ] {
                    if let Some(value) = after_lead(intersection, &[label]) {
                        return Some((fact, point_body(value)));
                    }
                }
            }
            after_lead(predicate, &["has a", "has an", "has the", "has"])?
        }
        None => phrase,
    };
    let (fact, names): (_, &[&str]) = match property.as_bytes().first()?.to_ascii_lowercase() {
        b's' => (LineFact::Slope, &["slope, m,", "slope"]),
        b'g' => (LineFact::Slope, &["gradient"]),
        b'y' => (LineFact::YIntercept, &["y-intercept", "y intercept"]),
        b'x' => (LineFact::XIntercept, &["x-intercept", "x intercept"]),
        b'i' => (LineFact::UnspecifiedIntercept, &["intercept"]),
        _ => return None,
    };
    let rest = claim_lead(property, names)?;
    let rest = if fact == LineFact::Slope {
        slope_symbol(rest).unwrap_or(rest)
    } else {
        rest
    };
    let object = after_lead(rest, &["of"])
        .map(target_name)
        .and_then(target_line);
    let rest = object.unwrap_or(rest);
    let value = if let Some(value) = claim_lead(rest, &["is equal to", "is also", "is", "equals"]) {
        value
    } else if let Some(value) = rest.strip_prefix(['=', ':']) {
        value.trim_start()
    } else if subject.is_some() {
        after_lead(rest, &["of"]).unwrap_or(rest)
    } else if math_value(rest)
        || (fact == LineFact::Slope && rest.starts_with("m_") && rest.contains('='))
        || (object.is_some()
            && rest.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && rest.contains(" is "))
        || property[..pos(property, rest)].trim_end().ends_with(':')
        || rest.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '−' | '.'))
    {
        rest
    } else {
        return None;
    };
    Some((
        fact,
        if fact == LineFact::Slope {
            value
        } else {
            point_body(value)
        },
    ))
}

fn point_body(value: &str) -> &str {
    after_lead(value, &["the point", "point"])
        .filter(|point| point.is_empty() || point.contains(','))
        .unwrap_or(value)
}

// A label ending with a colon can introduce the *next* mathematical display.
// A completed sentence about the given line cannot excuse a later conclusion.
fn given_heading(lower: &str) -> bool {
    if !lower.ends_with(':') || lower.contains('=') {
        return false;
    }
    lower.contains("given line") && super::construction::setup_cue(lower, false)
        || after_lead(
            lower,
            &[
                "given",
                "the given",
                "the original",
                "the other",
                "the curve",
                "the function",
                "the derivative",
                "derivative of",
            ],
        )
        .is_some()
}

// Recognize a label followed directly by an equation. The separate
// given-line grammar still owns "the given line" and "the other line".
fn labelled_equation(text: &str) -> Option<&str> {
    if !text.as_bytes().first()?.is_ascii_alphabetic() {
        return None;
    }
    let subject = target_name(text);
    let named = after_lead(subject, &["equation of"])
        .map(target_name)
        .and_then(target_line);
    let labels: &[&str] = match subject.as_bytes().first()?.to_ascii_lowercase() {
        b'e' => &["equation"],
        b'l' => &["line equation", "line"],
        b't' => &["tangent line", "tangent"],
        b'n' => &["normal line", "normal"],
        b'g' => &["graph of the line", "graph"],
        _ => return None,
    };
    let rest = named.or_else(|| claim_lead(subject, labels))?;
    if let Some(value) = rest
        .strip_prefix('=')
        .or_else(|| rest.strip_prefix("**=**"))
    {
        return Some(value.trim_start());
    }
    if subject[..pos(subject, rest)].trim_end().ends_with(':')
        || math_value(rest) && rest.contains('=')
    {
        return Some(rest);
    }
    claim_lead(rest, &["is", "was", "equals", "should be"])
        .or_else(|| bare_equation(body(rest)).then_some(rest))
}

fn line_heading(text: &str) -> Option<&str> {
    line_record(text)
        .or_else(|| {
            after_lead(
                text,
                &[
                    "the line has equation",
                    "the function graph is",
                    "the equation of the parabola is",
                ],
            )
        })
        .or_else(|| labelled_equation(text))
        .or_else(|| after_lead(text, &["the equation of line", "the equation of the line"]))
}

// Until the coordinate parser proves a standalone rewrite, its relationship
// to the final equation is unknown. Do not pull an equation from prose.
fn coordinate_claim(text: &str) -> bool {
    text.split_once('=').is_some_and(|(lhs, _)| {
        (text.contains('x') && text.contains('y'))
            || matches!(
                lhs.trim_start_matches(['\\', '(', '[', '$', ' ']).trim(),
                "x" | "y"
            )
    })
}

// Keep a leading minus on coordinate terms, including multi-letter
// terms such as sqrt(4). A sign can be a bullet only before prose.
fn math_word(w: &str) -> bool {
    w.bytes().all(|c| matches!(c, b'x' | b'y'))
        || matches!(
            w,
            "a" | "b"
                | "m"
                | "c"
                | "k"
                | "sin"
                | "cos"
                | "tan"
                | "log"
                | "exp"
                | "ln"
                | "pi"
                | "z"
                | "frac"
                | "dfrac"
                | "tfrac"
                | "left"
                | "right"
                | "implies"
                | "cdot"
                | "times"
                | "sqrt"
        )
}
// A calculation like "substituting x=1 into f, we get y=2" is
// about a point. A result with both coordinates may assert a line.
fn point_evaluation(lead: &str, value: &str) -> bool {
    use crate::extraction::{any_word, lowercase};
    if !lead.contains('=') {
        return false;
    }
    let mut buf = [0; 128];
    if !any_word(&lowercase(lead, &mut buf), false, |w| {
        matches!(w, "substituting" | "plugging" | "evaluating")
    }) {
        return false;
    }
    let mut x = false;
    let mut y = false;
    !any_word(value, false, |word| {
        x |= word == "x";
        y |= word == "y";
        x && y
    })
}

// A shared result introduction can name a slope, a line, or an equation.
// An intact statement signals that no safe split was possible.
fn reported_claim(text: &str) -> Option<(LineFact, &str)> {
    let value = super::rewrites::reported_equation(text)?;
    if value.len() == text.len() {
        return Some((LineFact::Equation, text));
    }
    if let Some(claim) = property(value) {
        return Some(claim);
    }
    if let Some(formula) = line_heading(value) {
        return Some((LineFact::Equation, formula));
    }
    let lhs = value.split_once('=')?.0;
    // Instructions like "we find the derivative of y=..." and a
    // position such as "at x=1" do not report a coordinate equation.
    let first = lhs.split(|c: char| !c.is_alphabetic()).next()?;
    if first.len() > 1 && !math_word(first) {
        return None;
    }
    if point_evaluation(&text[..pos(text, value)], value) {
        return None;
    }
    let axis = crate::extraction::any_word(lhs, false, |w| matches!(w, "x" | "y"));
    (axis || coordinate_claim(value)).then_some((LineFact::Equation, value))
}

pub(super) fn bare_equation(text: &str) -> bool {
    // Validate the entire statement if it starts with a coordinate
    // equation. Prose after '=' cannot erase the preceding claim.
    coordinate_claim(text)
        && text.split_once('=').is_some_and(|(lhs, _)| {
            lhs.split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .all(math_word)
        })
}

/// The implicit grammar has already checked a worked derivation or an
/// immediately preceding display. Do not consume its tokens a second time.
#[derive(Clone, Copy)]
pub(crate) enum LineHistory<'a> {
    Explicit(&'a str),
    BeforeDisplay(&'a str),
    Worked(&'a str),
    Construction {
        anchor: &'a str,
        perpendicular: bool,
    },
    Statements(&'a str),
}

// Keep signs intact. A bullet can introduce prose but can never strip a
// minus from a numeric property or the first term of a coordinate equation.
pub(super) fn statement(text: &str) -> &str {
    let text = text.trim().trim_start_matches('#').trim_start();
    // Common mathematical delimiters cannot begin a heading or a bullet.
    if text.starts_with(['\\', '$', '(', '[']) {
        return text;
    }
    let text = ["- ", "* ", "+ ", "• "]
        .into_iter()
        .find_map(|prefix| text.strip_prefix(prefix))
        .filter(|rest| {
            let rest = rest.trim_start();
            rest.starts_with("**")
                // "x" and "y" alone are mathematical terms, but either
                // letter can also introduce an explicit intercept label.
                || (rest.starts_with(['x', 'y', 'X', 'Y'])
                    && claim_lead(rest, &["x-intercept", "x intercept", "y-intercept", "y intercept"]).is_some())
                || rest
                    .split(|c: char| !c.is_alphabetic())
                    .next()
                    .is_some_and(|w| w.len() > 1 && !math_word(w))
        })
        .unwrap_or(text)
        .trim_start();
    let text = text
        .strip_prefix("**")
        .map_or(text, |t| t.strip_suffix("**").unwrap_or(t))
        .trim();
    // Even the shortest introductory word ("so", "we", "it")
    // begins with two letters. Preserve a leading coordinate unchanged.
    if !text
        .as_bytes()
        .get(..2)
        .is_some_and(|s| s.iter().all(u8::is_ascii_alphabetic))
    {
        return text;
    }
    let text = without_connector(text);
    let text = after_lead(
        text,
        &[
            "therefore",
            "thus",
            "so",
            "hence",
            "but",
            "however,",
            "also,",
        ],
    )
    .unwrap_or(text);
    after_lead(
        text,
        &[
            "we conclude that",
            "we find that",
            "we obtain that",
            "we know that",
            "it follows that",
        ],
    )
    .unwrap_or(text)
}

// A tangent or derivative *at* a given location can explain the stated
// slope. This is not an additional point on the requested line. Accept
// only a whole coordinate or a pair of integers as the external location.
fn slope_context(comment: &str) -> bool {
    let Some(rest) = after_lead(comment, &["matching", "which matches"]) else {
        return false;
    };
    let Some(location) = after_lead(
        rest,
        &["the derivative at", "the slope of the tangent line at"],
    ) else {
        return false;
    };
    let location = body(location);
    if let Some(x) = location
        .strip_prefix('x')
        .and_then(|s| s.trim_start().strip_prefix('='))
    {
        return x.trim().parse::<i32>().is_ok();
    }
    super::construction::point_coordinates(location).is_some()
}

// A point and slope can be stated together. Verify both. An accompanying
// calculation is a further obligation, never a replacement for the point.
fn append<'a>(
    claims: &mut Vec<(LineFact, &'a str)>,
    input: &'a str,
    kind: LineFact,
    value: &'a str,
    history: LineHistory<'_>,
) -> Result<(), Fault> {
    let construction = matches!(history, LineHistory::Construction { .. });
    let value = end_of_sentence(value);
    let mut add = |kind, value: &'a str| {
        if claims.len() == 16 {
            return Err(ambiguous("too many earlier line claims").at(pos(input, value)));
        }
        let mut value = math_span(value);
        if kind == LineFact::Slope
            && let Some(expression) = slope_assignment(value)
        {
            value = expression;
        }
        if kind == LineFact::Slope
            && let Some((formula, calculation)) = value.split_once('=')
            && matches!(
                formula.trim(),
                "rise/run" | r"\frac{\text{rise}}{\text{run}}"
            )
        {
            // The conventional name defines the ratio. All concrete terms
            // after it, including the denominator, still have to agree.
            value = calculation.trim();
        }
        if kind == LineFact::Point
            && let Some(rest) = value.strip_prefix(|c: char| c.is_ascii_uppercase())
            && rest.trim_start().starts_with('(')
        {
            value = rest.trim_start();
        }
        claims.push((kind, value));
        Ok(())
    };
    // A single sentence can assert the line and one of its properties.
    // Keep the complete first equation, and validate the second claim
    // under the same limits as all other earlier statements.
    let value = if let Some((equation, rest)) = leading_math(value)
        && !rest.is_empty()
        && coordinate_claim(equation)
        && let Some(rest) = match kind {
            LineFact::Equation => {
                let rest = after_lead(rest, &["is verified by checking that it"]).unwrap_or(rest);
                after_lead(
                    rest,
                    &[
                        "passes through",
                        "goes through",
                        "runs through",
                        "contains the point",
                    ],
                )
            }
            LineFact::Slope | LineFact::XIntercept | LineFact::YIntercept => {
                after_lead(rest, &["in slope-intercept form is", "is", "equals"])
            }
            _ => None,
        } {
        add(LineFact::Equation, equation)?;
        if kind == LineFact::Equation {
            let point = rest
                .strip_suffix(" and has the correct slope")
                .unwrap_or(rest);
            return add(LineFact::Point, point_body(point));
        }
        match history {
            LineHistory::Construction {
                perpendicular: true,
                ..
            } => rest
                .strip_suffix(", confirming it is perpendicular")
                .unwrap_or(rest),
            LineHistory::Construction {
                perpendicular: false,
                ..
            } => rest
                .strip_suffix(", confirming it is parallel")
                .unwrap_or(rest),
            _ => rest,
        }
    } else {
        value
    };
    match kind {
        LineFact::Equation => {
            // A chain is evidence only when every residual agrees. Keep
            // the original spans and count each step against both limits.
            for step in math_span(value).split(r"\implies") {
                let step = step.trim();
                if step.is_empty() {
                    return Err(
                        ambiguous("expected a complete line equation").at(pos(input, value))
                    );
                }
                add(kind, step)?;
            }
            return Ok(());
        }
        LineFact::Point | LineFact::Slope => {}
        _ => return add(kind, value),
    }
    let value = after_lead(value, &["confirmed to be", "given by"]).unwrap_or(value);
    let value = if let Some((first, confirmation)) = value.rsplit_once(", ")
        && let Some(equation) = after_lead(confirmation, &["confirming the equation"])
    {
        add(LineFact::Equation, equation)?;
        first
    } else if kind == LineFact::Slope
        && let Some((first, comment)) = value.split_once(", ")
        && slope_context(comment)
    {
        first
    } else if let Some((first, comment)) = value.rsplit_once(", ")
        && (comment.eq_ignore_ascii_case("which satisfies the equation")
            || comment.eq_ignore_ascii_case("which is correct"))
    {
        first
    } else {
        value
    };
    if kind == LineFact::Slope
        && matches!(
            history,
            LineHistory::Construction {
                perpendicular: true,
                ..
            }
        )
        && let Some((slope, rest)) = value.split_once(", which is the negative reciprocal of ")
    {
        add(kind, slope)?;
        return add(
            LineFact::PerpendicularSlope,
            rest.strip_suffix(", confirming perpendicularity")
                .unwrap_or(rest),
        );
    }
    if kind == LineFact::Slope
        && let Some((slope, rest)) = value.split_once(" and ")
        && let Some(point) = after_lead(
            rest,
            &[
                "the point is",
                "it passes through",
                "the line passes through",
            ],
        )
    {
        add(kind, slope)?;
        return add(LineFact::Point, point_body(point));
    }
    if kind == LineFact::Point {
        if let Some((point, rest)) = value.split_once(" and ")
            && let Some(slope) =
                after_lead(rest, &["has a slope of", "has slope", "has the same slope"])
        {
            add(kind, point)?;
            return add(LineFact::Slope, slope.strip_suffix(':').unwrap_or(slope));
        }
        if let Some((point, proof)) = value.split_once(':') {
            add(kind, point)?;
            // The construction parser has already checked the substituted
            // coordinates and the equation in their separate roles.
            let proof = proof.trim();
            let proof = if construction
                && let Some(substitution) = after_lead(proof, &["substituting"])
                && let Some((_, result)) = substitution.split_once(" gives ")
            {
                result
            } else {
                proof
            };
            return add(LineFact::Calculation, proof);
        }
    }
    add(kind, value)
}

pub(super) fn charge_history(prior: &str, at: usize, budget: &mut Budget) -> Result<(), Fault> {
    if prior.len() > 8192 {
        return Err(ambiguous("earlier line history exceeds the supported bound").at(at));
    }
    budget.charge(prior.len() as u64).map_err(|e| e.at(at))
}

fn label_word(word: &str) -> bool {
    matches!(
        word,
        "line"
            | "slope"
            | "gradient"
            | "intercept"
            | "equation"
            | "graph"
            | "tangent"
            | "normal"
            | "passes"
            | "goes"
            | "runs"
            | "contains"
            | "crosses"
            | "intersects"
            | "or"
    )
}

// A recognized sentence must contain a label word or an equals sign.
// Detect them during the existing restriction pass. Contractions and
// alternatives still go through the sentence-level qualification check.
pub(super) fn needs_history(prior: &str) -> (bool, bool) {
    let mut needs = memchr::memchr2(b'=', b'\'', prior.as_bytes()).is_some() || prior.contains('’');
    let restricted = super::restricted_with(prior, |text, word| {
        needs = needs || label_word(word);
        !needs && disowned(text, word)
    });
    (restricted, needs)
}

fn disowned(text: &str, word: &str) -> bool {
    use crate::extraction::{disclaims_answer, option_review};
    disclaims_answer(word)
        || super::disputed(text, word)
        || option_review::qualified(word)
        || word == "unclear"
}

// An equation or a colon can introduce a claim without a heading.
// A labelled line or property must also carry a label word. Keep
// apostrophes on the full path because word boundaries can differ.
struct Inspection {
    heading: bool,
    candidate: bool,
    reports: bool,
}

// Earlier retractions and tentative submissions still matter when a
// calculation separates them from the final heading. "Or" in a derivation
// only signals a competing line if the sentence itself names that subject.
fn inspect_statement(input: &str, text: &str, lower: &str) -> Result<Inspection, Fault> {
    use crate::extraction::any_word;
    let mut alternative = false;
    let mut line = false;
    let mut reports = false;
    // Every possible declaration has a label, an equation, or a colon
    // (including a given heading). Keep apostrophes for contractions.
    let mut heading = text.contains('\'') || text.contains('’');
    let qualified = any_word(lower, true, |word| {
        // Keep the first-person subject "I" before skipping coordinates.
        reports = reports || super::rewrites::report_word(word);
        if word.len() <= 2 {
            if word == "or" {
                heading = true;
                alternative = true;
            }
            return word == "if";
        }
        heading = heading || label_word(word);
        line |= matches!(
            word,
            "line" | "slope" | "gradient" | "intercept" | "answer" | "equation" | "graph"
        );
        disowned(lower, word)
    });
    if qualified || alternative && (line || coordinate_claim(text)) {
        return Err(ambiguous("earlier line work is qualified or withdrawn").at(pos(input, text)));
    }
    Ok(Inspection {
        heading,
        reports,
        candidate: heading || memchr::memchr2(b'=', b':', text.as_bytes()).is_some(),
    })
}

fn claim_text<'a>(input: &str, text: &'a str, pending: bool) -> Result<&'a str, Fault> {
    let text = if pending {
        text.trim()
    } else {
        statement(text)
    };
    if !text.contains('*') {
        return Ok(text);
    }
    // A bold instruction ("Calculate the slope") is distinct
    // from a bold subject ("The slope") followed by a value.
    Ok(
        if let Some((label, rest)) = text.split_once("**")
            && !rest.is_empty()
        {
            let title = label.trim();
            let subject = after_lead(title, &["the", "this", "its", "our"]).unwrap_or(title);
            if property(title).is_some()
                || line_heading(title).is_some()
                || after_lead(
                    subject,
                    &[
                        "slope",
                        "gradient",
                        "line",
                        "graph",
                        "equation",
                        "x-intercept",
                        "y-intercept",
                        "x intercept",
                        "y intercept",
                        "intercept",
                        "tangent",
                        "normal",
                    ],
                )
                .is_some()
            {
                return Err(
                    ambiguous("expected an unambiguous earlier line claim").at(pos(input, text))
                );
            }
            rest.strip_prefix(':')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(statement)
                .unwrap_or(text)
        } else {
            text
        },
    )
}

// Retain context across sentences, blank lines and complete math displays.
// A given heading applies to one display. A label without a value creates
// an obligation for the next record, even when it starts with a sign.
#[derive(Default)]
struct LineRecords<'a> {
    claims: Vec<(LineFact, &'a str)>,
    pending: Option<LineFact>,
    given: bool,
    previous_source: bool,
    named_slope: bool,
}

impl<'a> LineRecords<'a> {
    fn record(
        &mut self,
        input: &'a str,
        history: LineHistory<'_>,
        text: &'a str,
    ) -> Result<(), Fault> {
        let statements = matches!(history, LineHistory::Statements(_));
        let previous_given = std::mem::take(&mut self.given);
        let about_given = std::mem::take(&mut self.previous_source);
        // Fold once before inspecting qualifications. Every later
        // normalized statement remains a slice of these original bytes.
        let mut buf = [0; 160];
        let folded = crate::extraction::lowercase(text, &mut buf);
        let Inspection {
            candidate,
            reports,
            heading,
        } = inspect_statement(input, text, &folded)?;
        if !candidate && self.pending.is_none() && !statements {
            return Ok(());
        }
        let original = text;
        let text = claim_text(input, original, self.pending.is_some())?;
        let start = pos(original, text);
        let lower = &folded[start..start + text.len()];
        let construction = matches!(history, LineHistory::Construction { .. });
        let equations = matches!(
            history,
            LineHistory::Explicit(_) | LineHistory::BeforeDisplay(_)
        );
        let prior_slope = if heading && about_given {
            claim_lead(text, &["the slope of this line is"])
        } else {
            None
        };
        if prior_slope.is_some() && !construction {
            return Ok(());
        }
        if previous_given && coordinate_claim(text) && !text.contains(" is ") {
            self.previous_source = true;
        }
        if heading && !self.named_slope && text.contains('m') {
            self.named_slope = lower.match_indices("slope ").any(|(i, s)| {
                (i == 0 || !lower[..i].ends_with(char::is_alphabetic))
                    && slope_symbol(text[i + s.len()..].trim_start()).is_some()
            });
        }
        let (kind, claim) = if let Some(kind) = self.pending.take() {
            (kind, text)
        } else if !construction
            && text.contains('m')
            && let Some(value) = slope_assignment(body(text))
        {
            if !self.named_slope || statements || value.is_empty() {
                return Err(ambiguous("expected an explicitly named slope").at(pos(input, text)));
            }
            (LineFact::Slope, text)
        } else if heading
            && let LineHistory::Construction { perpendicular, .. } = history
            && let Some(value) = prior_slope.or_else(|| source_slope(text, lower))
        {
            (
                if perpendicular {
                    LineFact::PerpendicularSlope
                } else {
                    LineFact::Slope
                },
                value,
            )
        } else if heading && let Some(property) = property(text) {
            property
        } else if let LineHistory::Statements(answer) = history {
            // No unexplained mathematics, other conclusions, given
            // lines, or conditions can enter through this path.
            let lead = text.trim_end_matches(['.', ':']).trim_end();
            if ![
                "we simplify",
                "we expand",
                "we rearrange",
                "we conclude",
                "we are done",
                "simplifying",
                "substituting",
            ]
            .iter()
            .any(|s| lead.eq_ignore_ascii_case(s))
            {
                return Err(ambiguous("expected a standalone unconditional equation")
                    .at(pos(input, answer)));
            }
            return Ok(());
        } else if !equations {
            self.given = given_heading(lower);
            return Ok(());
        } else if heading && let Some(value) = line_heading(text) {
            (LineFact::Equation, value)
        } else if reports && let Some(claim) = reported_claim(text) {
            claim
        } else if let Some(value) = after_lead(text, &["we get", "we obtain", "we have"])
            && coordinate_claim(value)
        {
            (LineFact::Equation, value)
        } else if !previous_given && bare_equation(body(text)) {
            (LineFact::Equation, text)
        } else {
            self.given = given_heading(lower);
            return Ok(());
        };
        if kind == LineFact::UnspecifiedIntercept {
            return Err(ambiguous("specify the axis of an earlier intercept").at(pos(input, text)));
        }
        if claim.is_empty() {
            self.pending = Some(kind);
        } else {
            append(&mut self.claims, input, kind, claim, history)?;
        }
        Ok(())
    }
}

pub(crate) fn prior_line_claims<'a>(
    source: CartesianSource<'a>,
    history: LineHistory<'a>,
    budget: &mut Budget,
) -> Result<Vec<(LineFact, &'a str)>, Fault> {
    let input = source.input;
    let anchor = match history {
        LineHistory::Explicit(s)
        | LineHistory::BeforeDisplay(s)
        | LineHistory::Worked(s)
        | LineHistory::Construction { anchor: s, .. }
        | LineHistory::Statements(s) => s,
    };
    let statements = matches!(history, LineHistory::Statements(_));
    let at = pos(input, anchor);
    let review = || ambiguous("expected a standalone unconditional equation").at(at);
    let prior = if let LineHistory::Explicit(prior) = history {
        // Already bounded, charged and checked by check_cartesian_line.
        prior
    } else {
        let prefix = source.prefix(anchor).trim_end();
        let prior = if statements {
            let (prior, heading) = prefix.rsplit_once('\n').ok_or_else(review)?;
            if line_record(heading) != Some("")
                || prior.trim().is_empty()
                || !input[..at].trim_end().ends_with(r"\boxed{")
                || prior.contains(r"\boxed")
                || super::restricted(prior)
            {
                return Err(review());
            }
            prior
        } else {
            prefix
        };
        if prior.is_empty() {
            return Ok(Vec::new());
        }
        charge_history(prior, at, budget)?;
        prior
    };
    let mut records = LineRecords::default();
    let mut lines = prior.lines().map(str::trim).filter(|line| !line.is_empty());
    while let Some(line) = lines.next() {
        if matches!(line, r"\[" | "$$") {
            let close = if line == r"\[" { r"\]" } else { "$$" };
            let mut probe = lines.clone();
            if let Some(body) = probe.next()
                && probe
                    .next()
                    .is_some_and(|tail| tail == close || tail.strip_suffix('.') == Some(close))
            {
                lines = probe;
                records.record(input, history, body)?;
            } else if records.pending.is_some() || statements {
                return Err(
                    ambiguous("expected a complete earlier line claim").at(pos(input, line))
                );
            }
            continue;
        }
        let mut start = 0;
        for (before, tail) in sentence_starts(line) {
            records.record(input, history, &line[start..before.len()])?;
            start = pos(line, tail);
        }
        if start < line.len() {
            records.record(input, history, &line[start..])?;
        }
    }
    if records.pending.is_some()
        && !(matches!(history, LineHistory::BeforeDisplay(_))
            && records.pending == Some(LineFact::Equation))
    {
        return Err(ambiguous("expected an earlier line claim").at(at));
    }
    if statements && records.claims.is_empty() {
        return Err(review());
    }
    Ok(records.claims)
}
