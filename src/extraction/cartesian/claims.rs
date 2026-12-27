//! Recognize explicit properties and competing equations in the visible
//! history of a Cartesian line. A claim is always a slice of the original.
use super::{after_lead, line_record, record_prefix, without_connector};
use crate::extraction::{ambiguous, pos, sentence_starts};
use crate::{Budget, Fault};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineFact {
    Equation,
    Calculation,
    Slope,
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
            (tail.is_empty() || tail.starts_with(char::is_whitespace) || tail.starts_with(':'))
                .then(|| tail.trim_start())
        })
}

fn slope_assignment(text: &str) -> Option<&str> {
    text.strip_prefix('m')?
        .trim_start()
        .strip_prefix('=')
        .map(str::trim_start)
}

// The subject is either the requested line or one of its properties.
// Keep "the slope of the given line" in its own role.
fn property(text: &str) -> Option<(LineFact, &str)> {
    let text = after_lead(text, &["we have", "we get", "we obtain"]).unwrap_or(text);
    let phrase = after_lead(text, &["the", "this", "its", "our", "a", "an"]).unwrap_or(text);
    let subject = after_lead(phrase, &["line", "tangent line", "normal line", "it"]);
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
            after_lead(predicate, &["has a", "has an", "has"])?
        }
        None => phrase,
    };
    for (fact, names) in [
        (LineFact::Slope, &["slope"][..]),
        (LineFact::YIntercept, &["y-intercept", "y intercept"][..]),
        (LineFact::XIntercept, &["x-intercept", "x intercept"][..]),
        (LineFact::UnspecifiedIntercept, &["intercept"][..]),
    ] {
        let Some(rest) = after_lead(property, names).or_else(|| {
            let (label, _) = property.split_once('=')?;
            names
                .iter()
                .any(|name| label.eq_ignore_ascii_case(name))
                .then(|| &property[label.len()..])
        }) else {
            continue;
        };
        let rest = if fact == LineFact::Slope {
            slope_symbol(rest).unwrap_or(rest)
        } else {
            rest
        };
        let rest = after_lead(
            rest,
            &[
                "of the line",
                "of this line",
                "of our line",
                "of the tangent line",
                "of the normal line",
            ],
        )
        .unwrap_or(rest);
        let value = if let Some(value) = after_lead(rest, &["is equal to", "is", "equals"]) {
            value
        } else if let Some(value) = rest.strip_prefix('=') {
            value.trim_start()
        } else if subject.is_some() {
            after_lead(rest, &["of"]).unwrap_or(rest)
        } else if property[..pos(property, rest)].trim_end().ends_with(':')
            || rest.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '−' | '.'))
        {
            rest
        } else {
            continue;
        };
        return Some((
            fact,
            if fact == LineFact::Slope {
                value
            } else {
                point_body(value)
            },
        ));
    }
    None
}

fn point_body(value: &str) -> &str {
    after_lead(value, &["the point", "point"])
        .filter(|point| point.is_empty() || point.contains(','))
        .unwrap_or(value)
}

// A label ending with a colon can introduce the *next* mathematical display.
// A completed sentence about the given line cannot excuse a later conclusion.
fn given_heading(text: &str) -> bool {
    if !text.ends_with(':') || text.contains('=') {
        return false;
    }
    let mut buf = [0; 128];
    let lower = crate::extraction::lowercase(text, &mut buf);
    lower.contains("given line") && super::construction::setup_cue(&lower, false)
        || after_lead(
            text,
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

fn line_heading(text: &str) -> Option<&str> {
    line_record(text).or_else(|| {
        if !text.starts_with(['T', 't', 'O', 'o']) {
            return None;
        }
        after_lead(
            text,
            &[
                "the equation is",
                "the final equation is",
                "the required equation is",
                "the correct equation is",
                "our equation is",
                "this equation is",
                "our line is",
                "this line is",
                "the graph of the line is",
                "the equation of line",
                "the equation of the line",
                "the line equation is",
                "the line has equation",
                "the correct line is",
                "the final line is",
                "the sought line is",
                "the desired line is",
                "the required line is",
                "the line is",
                "the tangent is",
                "the normal is",
                "the graph is",
                "the function graph is",
                "the equation of the parabola is",
            ],
        )
    })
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

fn bare_equation(text: &str) -> bool {
    // Validate the entire statement if it starts with a coordinate
    // equation. Prose after '=' cannot erase the preceding claim.
    coordinate_claim(text)
        && text.split_once('=').is_some_and(|(lhs, _)| {
            lhs.split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .all(|w| {
                    matches!(
                        w,
                        "x" | "y"
                            | "a"
                            | "b"
                            | "m"
                            | "c"
                            | "k"
                            | "xy"
                            | "yx"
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
                })
        })
}

/// The implicit grammar has already checked a worked derivation or an
/// immediately preceding display. Do not consume its tokens a second time.
#[derive(Clone, Copy)]
pub(crate) enum LineHistory<'a> {
    Explicit(&'a str),
    BeforeDisplay(&'a str),
    Worked(&'a str),
    Construction(&'a str),
    Statements(&'a str),
}

// Keep signs intact. A bullet can introduce prose but can never strip a
// minus from a numeric property or the first term of a coordinate equation.
pub(super) fn statement(text: &str) -> &str {
    let text = text.trim().trim_start_matches('#').trim_start();
    let text = ["- ", "* ", "+ ", "• "]
        .into_iter()
        .find_map(|prefix| text.strip_prefix(prefix))
        .filter(|rest| {
            rest.starts_with("**")
                || rest
                    .split(|c: char| !c.is_alphabetic())
                    .next()
                    .is_some_and(|w| w.len() > 1)
        })
        .unwrap_or(text)
        .trim_start();
    let text = text
        .strip_prefix("**")
        .map_or(text, |t| t.strip_suffix("**").unwrap_or(t))
        .trim();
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
    construction: bool,
) -> Result<(), Fault> {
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
    let mut needs = prior.contains(['=', '\'', '’']);
    let restricted = super::restricted_with(prior, |text, word| {
        needs = needs || label_word(word);
        !needs && disowned(text, word)
    });
    (restricted, needs)
}

fn disowned(text: &str, word: &str) -> bool {
    use crate::extraction::{binding, disclaims_answer, option_review};
    disclaims_answer(word)
        || binding::uncertain_result(word)
        || binding::disowns_calculation(text, word)
        || option_review::qualified(word)
        || matches!(word, "approximately" | "approx" | "unclear")
}

// Earlier retractions and tentative submissions still matter when a
// calculation separates them from the final heading. "Or" in a derivation
// only signals a competing line if the sentence itself names that subject.
fn inspect_statement(input: &str, text: &str) -> Result<bool, Fault> {
    use crate::extraction::{any_word, lowercase};
    let mut buf = [0; 160];
    let lower = lowercase(text, &mut buf);
    let mut alternative = false;
    let mut line = false;
    // Every possible declaration has a label, an equation, or a colon
    // (including a given heading). Keep apostrophes for contractions.
    let mut candidate = text.contains(['=', ':', '\'', '’']);
    let qualified = any_word(&lower, true, |word| {
        candidate = candidate || label_word(word);
        line |= matches!(
            word,
            "line" | "slope" | "intercept" | "answer" | "equation" | "graph"
        );
        if word == "or" {
            alternative = true;
            return false;
        }
        disowned(&lower, word)
    });
    if qualified || alternative && (line || coordinate_claim(text)) {
        return Err(ambiguous("earlier line work is qualified or withdrawn").at(pos(input, text)));
    }
    Ok(candidate)
}

fn claim_text<'a>(input: &str, text: &'a str, pending: bool) -> Result<&'a str, Fault> {
    let text = if pending {
        text.trim()
    } else {
        statement(text)
    };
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
                        "line",
                        "graph",
                        "equation",
                        "x-intercept",
                        "y-intercept",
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
        if !inspect_statement(input, text)? && self.pending.is_none() && !statements {
            return Ok(());
        }
        let text = claim_text(input, text, self.pending.is_some())?;
        let construction = matches!(history, LineHistory::Construction(_));
        let equations = matches!(
            history,
            LineHistory::Explicit(_) | LineHistory::BeforeDisplay(_)
        );
        if about_given && after_lead(text, &["the slope of this line is"]).is_some() {
            return Ok(());
        }
        if previous_given && coordinate_claim(text) && !text.contains(" is ") {
            self.previous_source = true;
        }
        if !self.named_slope && text.contains('m') {
            let mut buf = [0; 160];
            let lower = crate::extraction::lowercase(text, &mut buf);
            self.named_slope = lower.match_indices("slope ").any(|(i, s)| {
                (i == 0 || !lower[..i].ends_with(char::is_alphabetic))
                    && slope_symbol(text[i + s.len()..].trim_start()).is_some()
            });
        }
        let (kind, claim) = if let Some(kind) = self.pending.take() {
            (kind, text)
        } else if !construction && let Some(value) = slope_assignment(body(text)) {
            if !self.named_slope || statements || value.is_empty() {
                return Err(ambiguous("expected an explicitly named slope").at(pos(input, text)));
            }
            (LineFact::Slope, text)
        } else if let Some(property) = property(text) {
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
            self.given = given_heading(text);
            return Ok(());
        } else if let Some(value) = line_heading(text) {
            (LineFact::Equation, value)
        } else if let Some(value) = after_lead(text, &["we get", "we obtain", "we have"])
            && coordinate_claim(value)
        {
            (LineFact::Equation, value)
        } else if !previous_given && bare_equation(body(text)) {
            (LineFact::Equation, text)
        } else {
            self.given = given_heading(text);
            return Ok(());
        };
        if kind == LineFact::UnspecifiedIntercept {
            return Err(ambiguous("specify the axis of an earlier intercept").at(pos(input, text)));
        }
        if claim.is_empty() {
            self.pending = Some(kind);
        } else {
            append(&mut self.claims, input, kind, claim, construction)?;
        }
        Ok(())
    }
}

pub(crate) fn prior_line_claims<'a>(
    input: &'a str,
    history: LineHistory<'a>,
    budget: &mut Budget,
) -> Result<Vec<(LineFact, &'a str)>, Fault> {
    let anchor = match history {
        LineHistory::Explicit(s)
        | LineHistory::BeforeDisplay(s)
        | LineHistory::Worked(s)
        | LineHistory::Construction(s)
        | LineHistory::Statements(s) => s,
    };
    let statements = matches!(history, LineHistory::Statements(_));
    let at = pos(input, anchor);
    let review = || ambiguous("expected a standalone unconditional equation").at(at);
    let prior = if let LineHistory::Explicit(prior) = history {
        // Already bounded, charged and checked by check_cartesian_line.
        prior
    } else {
        let prefix = record_prefix(input, anchor)?.trim_end();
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
