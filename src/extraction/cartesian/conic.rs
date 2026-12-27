//! Attested geometric properties in a Cartesian equation submission.
//! All extracted claims remain slices of the visible source.
use super::claims::{math_span, statement};
use super::{CartesianSource, after_lead, without_connector};
use crate::extraction::{ambiguous, lowercase, pos, sentence_starts};
use crate::multivariate::Locus;
use crate::{Budget, Fault};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConicFact {
    Center,
    Vertex,
    CenterOnLine,
    CenterOnX,
    CenterOnY,
    Point,
    Radius,
    RadiusSquared,
    Diameter,
}

// The caller has already accepted an equation heading. Identify its
// subject here without generalizing the set of permitted introductions.
fn subject(heading: &str) -> Option<Locus> {
    let label = without_connector(heading.trim())
        .trim_end_matches(':')
        .trim_end();
    let mut buf = [0; 96];
    let lower = lowercase(label, &mut buf);
    let lead = lower.strip_suffix(" is")?;
    let lead = after_lead(
        lead,
        &[
            "the equation of the",
            "the standard equation of the",
            "the standard form of the",
            "the resulting equation of the",
            "the",
        ],
    )?;
    // "The locus of the center of the circle" need not be a circle.
    // Take the subject itself, never a noun in a subordinate clause.
    let role = lead.split_once(" with ").map_or(lead, |(s, _)| s);
    Some(match role {
        "circle" | "circumscribed circle" | "circumcircle" => Locus::Circle,
        "ellipse" => Locus::Ellipse,
        "parabola" => Locus::Parabola,
        "hyperbola" => Locus::Hyperbola,
        "line"
        | "straight line"
        | "directrix"
        | "tangent line"
        | "normal line"
        | "line in standard form"
        | "line in implicit form"
        | "line in general form" => Locus::Line,
        "plane" | "plane equation" => Locus::Plane,
        _ => return None,
    })
}

pub(crate) fn locus_heading<'a>(
    source: CartesianSource<'a>,
    answer: &str,
) -> Result<(&'a str, Option<Locus>), Fault> {
    let input = source.input;
    let prefix = source.prefix(answer).trim_end();
    let line = prefix.rsplit_once('\n').map_or(prefix, |(_, line)| line);
    let heading = sentence_starts(line).next_back().map_or(line, |(_, s)| s);
    if heading.trim().eq_ignore_ascii_case("the equation is")
        || heading.trim().eq_ignore_ascii_case("final answer:")
    {
        let prior = prefix[..pos(prefix, heading)].trim_end();
        if prior.is_empty() {
            return Ok((prior, None));
        }
    }
    let named = subject(heading);
    let prior = if named.is_some() {
        prefix[..pos(prefix, heading)].trim_end()
    } else {
        prefix
    };
    // An immediately repeated display also certifies the same equation.
    // Its own caption cannot give it a different geometric role.
    let caption = [(r"\[", r"\]"), ("$$", "$$")]
        .into_iter()
        .find_map(|(open, close)| {
            let (work, _) = prior.strip_suffix(close)?.rsplit_once(open)?;
            let heading = work.trim_end().lines().next_back()?.trim_end();
            heading.ends_with(':').then(|| subject(heading))?
        });
    let kind = match (named, caption) {
        (Some(a), Some(b)) if a != b => {
            if matches!(
                (a, b),
                (Locus::Circle, Locus::Ellipse) | (Locus::Ellipse, Locus::Circle)
            ) {
                Some(Locus::Circle)
            } else {
                return Err(
                    ambiguous("conflicting geometric roles for the same equation")
                        .at(pos(input, answer)),
                );
            }
        }
        _ => named.or(caption),
    };
    Ok((prior, kind))
}

fn assignment(text: &str) -> Option<(ConicFact, &str)> {
    let rest = math_span(text).strip_prefix(['r', 'R'])?.trim_start();
    let (kind, rest) = if let Some(rest) = rest
        .strip_prefix("^2")
        .or_else(|| rest.strip_prefix("^{2}"))
    {
        (ConicFact::RadiusSquared, rest.trim_start())
    } else {
        (ConicFact::Radius, rest)
    };
    let value = rest.strip_prefix('=')?.trim();
    Some((kind, value))
}

fn property(text: &str) -> Option<(ConicFact, &str)> {
    let text = text
        .trim()
        .trim_end_matches(['.', ':', ';', '。', '；'])
        .trim_end();
    let text = statement(text);
    let text = after_lead(
        text,
        &[
            "we obtain",
            "we get",
            "we have",
            "we find",
            "we found",
            "from this,",
        ],
    )
    .unwrap_or(text);
    if let Some(claim) = assignment(text) {
        return Some(claim);
    }
    let subject = after_lead(text, &["the", "its", "this", "our", "a"]).unwrap_or(text);
    let subject = after_lead(
        subject,
        &[
            "required",
            "correct",
            "final",
            "resulting",
            "computed",
            "calculated",
        ],
    )
    .unwrap_or(subject);
    if let Some(point) = after_lead(subject, &["point"])
        && let Some(point) = point
            .strip_suffix(" is on the circle")
            .or_else(|| point.strip_suffix(" lies on the circle"))
    {
        return Some((ConicFact::Point, math_span(point)));
    }
    let curve = after_lead(
        subject,
        &[
            "circle",
            "circumcircle",
            "ellipse",
            "parabola",
            "hyperbola",
            "it",
        ],
    );
    if let Some(point) =
        curve.and_then(|s| after_lead(s, &["passes through", "goes through", "contains the point"]))
    {
        return Some((
            ConicFact::Point,
            math_span(after_lead(point, &["the point", "point"]).unwrap_or(point)),
        ));
    }
    let phrase = curve
        .and_then(|s| after_lead(s, &["has a", "has", "is", "with"]))
        .or(curve)
        .unwrap_or(subject);
    let (kind, rest) = if let Some(rest) = after_lead(phrase, &["centered at", "centred at"]) {
        return Some((ConicFact::Center, math_span(rest)));
    } else if let Some(rest) = after_lead(
        phrase,
        &["center", "centre", "circumcenter", "circumcentre"],
    ) {
        (ConicFact::Center, rest)
    } else if let Some(rest) = after_lead(phrase, &["vertex"]) {
        (ConicFact::Vertex, rest)
    } else if let Some(rest) = after_lead(
        phrase,
        &["radius squared", "squared radius", "square of the radius"],
    ) {
        (ConicFact::RadiusSquared, rest)
    } else if let Some(rest) = after_lead(phrase, &["radius"]) {
        (ConicFact::Radius, rest)
    } else {
        (ConicFact::Diameter, after_lead(phrase, &["diameter"])?)
    };
    let rest = after_lead(
        rest,
        &[
            "of the circle",
            "of the given circle",
            "of the ellipse",
            "of the hyperbola",
            "of the parabola",
            "of the circumcircle",
        ],
    )
    .or_else(|| {
        let tail = after_lead(rest, &["of circle"])?;
        let (id, remaining) = tail.split_once(char::is_whitespace)?;
        (id.len() == 1 && id.as_bytes()[0].is_ascii_uppercase()).then_some(remaining.trim_start())
    })
    .unwrap_or(rest);
    let rest = match kind {
        ConicFact::Radius => after_lead(rest, &[r"\(r\)", r"\( r \)", "r"]).unwrap_or(rest),
        ConicFact::Center => after_lead(rest, &[r"\(C\)", r"\( C \)"]).unwrap_or(rest),
        _ => rest,
    };
    if kind == ConicFact::Center
        && let Some((pair, line)) = rest.split_once(" lies on the line ")
        && matches!(math_span(pair), "(h, k)" | "(h,k)")
    {
        let line = line.strip_suffix(", so").unwrap_or(line);
        return Some((ConicFact::CenterOnLine, math_span(line.trim())));
    }
    let value = after_lead(
        rest,
        &[
            "is", "is**", "is:**", "**", "was", "equals", "at", "of", "measures", "must be",
        ],
    )
    .or_else(|| rest.strip_prefix('=').map(str::trim))
    .or_else(|| {
        (phrase.contains(':')
            || curve.is_some()
            || rest.starts_with(|c: char| {
                c.is_ascii_digit() || matches!(c, '+' | '-' | '(' | '\\' | '$')
            }))
        .then_some(rest)
    })?;
    let value = after_lead(value, &["at", "equal to"]).unwrap_or(value);
    // A center construction determines a point only when the line has
    // a unique intersection with the specified axis.
    if kind == ConicFact::Center {
        if let Some(line) = after_lead(
            value,
            &["the intersection of the line", "the intersection of line"],
        ) {
            if let Some(e) = line.strip_suffix(" with the x-axis") {
                return Some((ConicFact::CenterOnX, math_span(e.trim())));
            }
            if let Some(e) = line.strip_suffix(" with the y-axis") {
                return Some((ConicFact::CenterOnY, math_span(e.trim())));
            }
        }
        if value.starts_with("one of the foci of ") && !value.contains(['(', '=']) {
            return None;
        }
    }
    if kind == ConicFact::Radius
        && let Some(center) = value
            .strip_prefix("the distance from the center ")
            .and_then(|v| v.strip_suffix(" to the given line"))
    {
        return (center != "of the circle").then(|| (ConicFact::Center, math_span(center)));
    }
    if value.starts_with("the distance from ") && !value.contains(['(', '=']) {
        return None;
    }
    let value = math_span(value);
    let value = match kind {
        ConicFact::Center => value
            .strip_prefix("(h, k) =")
            .or_else(|| value.strip_prefix("(h,k)="))
            .unwrap_or(value),
        ConicFact::Radius => value
            .strip_prefix('r')
            .and_then(|s| s.trim_start().strip_prefix('='))
            .unwrap_or(value),
        _ => value,
    };
    Some((kind, value.trim()))
}

// Bind a list of measurements before considering an unrelated clause.
// Preserve opaque tails in the claim for the parser to reject.
fn properties<'a>(
    mut text: &'a str,
    claims: &mut Vec<(ConicFact, &'a str)>,
    at: usize,
) -> Result<(), Fault> {
    loop {
        let parts = [" and ", ", so ", ", and ", " is squared to get "]
            .into_iter()
            .filter_map(|join| text.split_once(join))
            .min_by_key(|(left, _)| left.len());
        let (claim, tail) = if let Some((left, right)) = parts
            && let Some(first) = property(left)
            && property(right).is_some()
        {
            (first, Some(right))
        } else {
            let text = text.trim_end();
            let text = text
                .strip_suffix(", so the equation of the circle becomes:")
                .unwrap_or(text);
            let Some(last) = property(text) else {
                return Ok(());
            };
            (last, None)
        };
        if claims.len() >= 8 {
            return Err(ambiguous("too many earlier conic claims").at(at));
        }
        claims.push(claim);
        let Some(next) = tail else { return Ok(()) };
        text = next;
    }
}

// These are necessary words, not evidence of a claim. A bare r or R
// can introduce a radius assignment. Only property() can bind a value.
// Keep the dispute checks separate from this fast path.
fn possible_measurement(lower: &str) -> bool {
    crate::extraction::any_word(lower, false, |word| {
        matches!(
            word,
            "r" | "point"
                | "through"
                | "centered"
                | "centred"
                | "center"
                | "centre"
                | "circumcenter"
                | "circumcentre"
                | "vertex"
                | "radius"
                | "diameter"
        )
    })
}

pub(crate) fn conic_claims<'a>(
    input: &str,
    prefix: &'a str,
    locus: Option<Locus>,
    budget: &mut Budget,
) -> Result<Vec<(ConicFact, &'a str)>, Fault> {
    let at = pos(input, prefix);
    if prefix.len() > 8192 {
        return Err(ambiguous("earlier conic history exceeds the supported bound").at(at));
    }
    budget.charge(prefix.len() as u64).map_err(|e| e.at(at))?;
    if prefix.is_empty() {
        return Ok(Vec::new());
    }
    // ASCII case folding preserves byte offsets. Check negative statements
    // over the whole prefix once, then locate the exact sentence only if
    // one occurs. Avoid a separate lowercase copy for each sentence.
    let mut buf = [0; 512];
    let history = lowercase(prefix, &mut buf);
    let circumcircle = locus == Some(Locus::Circle)
        && (history.contains("circumscribed circle") || history.contains("circumcircle"));
    const DISPUTES: [&str; 14] = [
        "no such circle",
        "no such ellipse",
        "no such hyperbola",
        "no such parabola",
        "does not exist",
        "has no real points",
        "has no solutions",
        "is imaginary",
        "not a circle",
        "not an ellipse",
        "not a hyperbola",
        "not a parabola",
        "the solution is a line",
        "the answer is a line",
    ];
    let disputed = |s: &str| DISPUTES.iter().any(|cue| s.contains(cue));
    let check_disputes = disputed(&history);
    let check_input = history.contains("given circle");
    let mut seen_given_circle = false;
    let mut claims = Vec::new();
    for line in prefix.lines() {
        if line.is_empty() {
            continue;
        }
        let start = pos(prefix, line);
        let row = &history[start..start + line.len()];
        if !(check_disputes
            || (check_input && row.contains("given circle"))
            || possible_measurement(row))
        {
            continue;
        }
        let mut rest = line;
        for (_, tail) in sentence_starts(line).chain(std::iter::once((line, &line[line.len()..]))) {
            let sentence = rest[..pos(rest, tail)].trim();
            rest = tail;
            if sentence.is_empty() {
                continue;
            }
            let start = pos(prefix, sentence);
            let lower = &history[start..start + sentence.len()];
            if check_disputes && disputed(lower) {
                return Err(ambiguous(
                    "the submission disputes the existence or type of the curve",
                )
                .at(pos(input, sentence)));
            }
            // The measurements of a separately introduced given circle
            // need not hold for the requested ellipse. Do not extend the
            // exemption to another named object in the same sentence.
            if seen_given_circle
                && matches!(
                    locus,
                    Some(Locus::Ellipse | Locus::Hyperbola | Locus::Parabola)
                )
                && (lower.starts_with("the center of the circle is ")
                    || lower.starts_with("the radius of the circle is "))
                && ![
                    "ellipse",
                    "hyperbola",
                    "parabola",
                    "required",
                    "resulting",
                    "final",
                ]
                .iter()
                .any(|s| lower.contains(s))
            {
                continue;
            }
            seen_given_circle |= lower
                .split_once("given circle")
                .is_some_and(|(before, after)| {
                    (before.is_empty() || before.ends_with("the "))
                        && (after.is_empty() || after.starts_with([' ', '.', ':', ',']))
                });
            if (check_disputes || check_input || line.len() != sentence.len())
                && !possible_measurement(lower)
            {
                continue;
            }
            let source = if lower.starts_with("given a circle with ") {
                &sentence["given a circle with ".len()..]
            } else if let Some((start, _)) = lower.split_once("circle with ")
                && start.ends_with("equation of the ")
                && lower.ends_with(" is:")
            {
                &sentence[start.len() + "circle with ".len()..sentence.len() - " is:".len()]
            } else {
                sentence
            };
            let before = claims.len();
            properties(source, &mut claims, pos(input, sentence))?;
            // In a circumcircle construction a listed polygon vertex is
            // a point of the circle, not a vertex of the conic itself.
            if circumcircle
                && lower.starts_with("vertex:")
                && let Some((kind @ ConicFact::Vertex, _)) = claims.get_mut(before)
            {
                *kind = ConicFact::Point;
            }
        }
    }
    Ok(claims)
}
