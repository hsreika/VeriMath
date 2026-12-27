//! Earlier Cartesian assertions in work that immediately repeats a display.
use super::claims::{math_span, statement};
use super::{after_lead, record_prefix};
use crate::extraction::{ambiguous, lowercase, pos, sentence_starts};
use crate::{Budget, Fault};

pub(crate) enum PriorEquation<'a> {
    Rewrite(&'a str),
    Parameterized(&'a str, AxisBinding<'a>),
    Bisector(&'a str),
}

pub(crate) struct AxisBinding<'a> {
    pub name: char,
    pub squared: &'a str,
    pub tokens: usize,
    pub grouped: bool,
}

/// Accept only a positive integer supplied by its own complete math
/// record. A second binding must agree. Never solve for a missing axis
/// from the boxed answer, or use the box to choose between alternatives.
fn square_binding(prefix: &str, name: char) -> Option<AxisBinding<'_>> {
    let mut tokens = 0;
    let mut grouped = false;
    let mut literal = None;
    let mut length = None;
    for (at, _) in prefix.match_indices(name) {
        let before = &prefix[..at];
        if before.ends_with(char::is_alphabetic) {
            continue;
        }
        let rest = prefix[at + 1..].trim_start();
        let power = rest
            .strip_prefix("^2")
            .or_else(|| rest.strip_prefix("^{2}"));
        let Some(value) = power.unwrap_or(rest).trim_start().strip_prefix('=') else {
            continue;
        };
        let lead = before.trim_end();
        // A term of a calculation, such as (4/9)a², is not a binding.
        if before.ends_with(['}', ')', '*']) || before.ends_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let end = if lead.ends_with(r"\(") {
            r"\)"
        } else if lead.ends_with(r"\[") {
            r"\]"
        } else if lead.ends_with(r"\implies") || lead.ends_with(r"\Rightarrow") {
            if value
                .find(r"\)")
                .is_some_and(|p| p < value.find(r"\]").unwrap_or(usize::MAX))
            {
                r"\)"
            } else {
                r"\]"
            }
        } else {
            return None;
        };
        let braced = rest.starts_with("^{2}");
        tokens += if braced {
            7
        } else if power.is_some() {
            5
        } else {
            3
        };
        grouped |= braced;
        let (number, _) = value.split_once(end)?;
        let number = number.trim();
        if number.is_empty() || number.len() > 64 || !number.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if power.is_none() {
            let n = number.parse::<u64>().ok()?;
            if length.is_some_and(|v| v != n) {
                return None;
            }
            length = Some(n)
        } else {
            if literal.is_some_and(|n| n != number) {
                return None;
            }
            literal = Some(number)
        }
    }
    if let Some(length) = length
        && u128::from(length).pow(2) != literal?.parse::<u128>().ok()?
    {
        return None;
    }
    Some(AxisBinding {
        name,
        squared: literal?,
        tokens,
        grouped,
    })
}

/// An implication arrow is a separator only between complete
/// equations. Each residual must independently verify, in order.
pub(crate) fn append_steps<'a>(out: &mut Vec<&'a str>, mut math: &'a str) -> Option<()> {
    loop {
        let split = [r"\implies", r"\Rightarrow", r"\Longrightarrow"]
            .into_iter()
            .filter_map(|arrow| math.split_once(arrow))
            .min_by_key(|(left, _)| left.len());
        let step = split.map_or(math, |(head, _)| head).trim();
        if out.len() >= 8
            || step.len() > 256
            || step.matches('=').count() != 1
            || !step.contains('x')
            || !step.contains('y')
        {
            return None;
        }
        out.push(step);
        let Some((_, rest)) = split else {
            return Some(());
        };
        if rest.starts_with(char::is_alphabetic) {
            return None;
        }
        math = rest;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Statement {
    Result,
    Calculation,
}

fn equation_intro(text: &str) -> Option<(Statement, &str)> {
    let subject = after_lead(text, &["the", "our", "this", "its", "a"]).unwrap_or(text);
    let subject = after_lead(
        subject,
        &[
            "final",
            "correct",
            "desired",
            "required",
            "requested",
            "sought",
            "resulting",
            "previous",
            "provisional",
            "obtained",
            "standard",
        ],
    )
    .unwrap_or(subject);
    let subject = after_lead(
        subject,
        &["equation of the", "equation of", "equation for the"],
    )
    .unwrap_or(subject);
    if let Some(rest) = after_lead(
        subject,
        &[
            "equation",
            "solution",
            "result",
            "answer",
            "conclusion",
            "circle",
            "ellipse",
            "hyperbola",
            "parabola",
            "curve",
            "plane",
            "locus",
        ],
    ) {
        let rest = after_lead(rest, &["equation"]).unwrap_or(rest);
        if let Some(tail) = after_lead(
            rest,
            &[
                "has the equation",
                "has equation",
                "is given by",
                "is",
                "equals",
                "satisfies",
                "is**",
                "is:**",
                "**",
            ],
        ) {
            return Some((Statement::Result, tail));
        }
        if let Some(tail) = after_lead(rest, &["becomes"]) {
            return Some((Statement::Calculation, tail));
        }
        if subject[..pos(subject, rest)].contains(':') {
            return Some((Statement::Result, rest));
        }
    }
    let clause = text.rsplit_once(", ").map_or(text, |(_, s)| s);
    if let Some(value) = after_lead(
        clause,
        &[
            "we get",
            "we have",
            "we obtain",
            "we derive",
            "we find that",
            "we find",
            "we found",
            "we compute",
            "we arrive at",
            "this gives",
            "this yields",
            "this becomes",
            "this means",
            "i got",
        ],
    ) {
        return Some((Statement::Calculation, value));
    }
    None
}

// Keep an unfamiliar answer declaration in review. In particular
// "the equation of circle C" cannot evade checks by naming the circle.
// A formula in the middle of a derivation without such a declaration
// may describe an auxiliary object, e.g. a given line or a standard form.
fn other_equation(text: &str) -> bool {
    let Some((before, _)) = text.split_once('=') else {
        return false;
    };
    if !text.contains('x') || !text.contains('y') {
        return false;
    }
    let mut buf = [0; 192];
    let lead = lowercase(before, &mut buf);
    if lead.split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "answer"
                | "result"
                | "solution"
                | "final"
                | "required"
                | "correct"
                | "requested"
                | "conclude"
                | "conclusion"
                | "claim"
                | "proposed"
        )
    }) {
        return true;
    }
    let start = text.trim_start();
    if [r"\(", r"\[", "$"].iter().any(|d| start.starts_with(d)) {
        return true;
    }
    let subject = after_lead(&lead, &["the", "our", "this", "its"]).unwrap_or(&lead);
    after_lead(subject, &["equation of", "equation for"]).is_some()
        && lead.contains(" is ")
        && !lead.contains("given ")
}

fn prior_result<'a>(
    input: &str,
    prefix: &'a str,
    source: &'a str,
    kind: Statement,
    out: &mut Vec<PriorEquation<'a>>,
) -> Result<(), Fault> {
    let body = math_span(source.trim_end_matches(['.', ';', '。', '；']).trim_end());
    if !body.contains('=')
        || kind == Statement::Calculation && !(body.contains('x') && body.contains('y'))
    {
        return Ok(());
    }
    let review =
        || ambiguous("expected complete earlier coordinate equations").at(pos(input, body));
    let mut steps = Vec::new();
    append_steps(&mut steps, body).ok_or_else(review)?;
    if out.len() + steps.len() > 8 {
        return Err(review());
    }
    for source in steps {
        let mut square = None;
        if kind == Statement::Calculation {
            for axis in ['a', 'b'] {
                if source
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .any(|w| w.len() == 1 && w.starts_with(axis))
                {
                    if square.is_some() {
                        return Err(review());
                    }
                    let value = square_binding(prefix, axis).ok_or_else(review)?;
                    square = Some(value)
                }
            }
        }
        out.push(match square {
            Some(binding) => PriorEquation::Parameterized(source, binding),
            None => PriorEquation::Rewrite(source),
        })
    }
    Ok(())
}

// A construction step can give a perpendicular bisector its own
// "Equation:" bullet. Only that bullet can use the auxiliary role.
// Any other statement, including an answer label, ends this context.
fn bisector_equation<'a>(line: &'a str, active: &mut bool) -> Option<&'a str> {
    let heading = line
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .trim_start_matches(['.', ')'])
        .trim_start();
    if after_lead(
        statement(heading),
        &["perpendicular bisector of", "perpendicular bisector"],
    )
    .is_some()
    {
        *active = true;
        return None;
    }
    if std::mem::take(active)
        && let Some(member) = line.strip_prefix("- ")
    {
        let member = statement(member);
        if after_lead(member, &["midpoint of", "slope of", "perpendicular slope"]).is_some() {
            *active = true;
            return None;
        }
        return after_lead(member, &["equation:"]);
    }
    None
}

pub(crate) fn prior_results<'a>(
    input: &'a str,
    display: &str,
    budget: &mut Budget,
) -> Result<Vec<PriorEquation<'a>>, Fault> {
    let prefix = record_prefix(input, display)?.trim_end();
    let mut equations = Vec::new();
    if !prefix.contains('=') {
        return Ok(equations);
    }
    let at = pos(input, prefix);
    if prefix.len() > 8192 {
        return Err(ambiguous("earlier equation history exceeds the supported bound").at(at));
    }
    budget.charge(prefix.len() as u64).map_err(|e| e.at(at))?;
    let mut pending = None;
    let mut bisector = false;
    let mut lines = prefix.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if let Some(e) = bisector_equation(line, &mut bisector)
            && pending.is_none()
        {
            let source = math_span(e.trim_end_matches('.').trim());
            if source.is_empty() || source.len() > 256 || equations.len() >= 8 {
                return Err(
                    ambiguous("expected a single complete bisector equation").at(pos(input, line))
                );
            }
            equations.push(PriorEquation::Bisector(source));
            continue;
        }
        if line.is_empty() {
            continue;
        }
        if let Some(kind) = pending
            && matches!(line, r"\[" | "$$")
        {
            pending = None;
            let close = if line == r"\[" { r"\]" } else { "$$" };
            let end = lines
                .by_ref()
                .find(|s| s.trim_end_matches('.') == close)
                .ok_or_else(|| {
                    ambiguous("expected the end of an earlier display").at(pos(input, line))
                })?;
            let body = input[pos(input, line) + line.len()..pos(input, end)].trim();
            prior_result(input, prefix, body, kind, &mut equations)?;
            continue;
        }
        let mut rest = line;
        for (_, tail) in sentence_starts(line).chain(std::iter::once((line, &line[line.len()..]))) {
            let raw = rest[..pos(rest, tail)].trim();
            let text = statement(raw);
            rest = tail;
            if text.is_empty() {
                continue;
            }
            if let Some((kind, value)) = equation_intro(text) {
                pending = None;
                if value.is_empty() {
                    pending = Some(kind)
                } else {
                    prior_result(input, prefix, value, kind, &mut equations)?
                }
            } else if let Some(kind) = pending.take() {
                prior_result(input, prefix, text, kind, &mut equations)?;
            } else if other_equation(text)
                || (text != raw
                    && text.contains('x')
                    && text.contains('y')
                    && text.contains('^')
                    && text.starts_with(|c: char| !c.is_alphabetic() || matches!(c, 'x' | 'y')))
            {
                prior_result(input, prefix, text, Statement::Result, &mut equations)?;
            }
        }
    }
    Ok(equations)
}
