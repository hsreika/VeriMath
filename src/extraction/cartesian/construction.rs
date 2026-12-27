//! Separate a stated line from a line constructed through a point.
//! The introduction fixes both roles before any equations are compared.
use super::{WorkedEquations, plain_lower, qualified_work, standard_form};

pub(crate) struct GivenLine<'a> {
    pub source: &'a str,
    pub rewrites: Vec<&'a str>,
    pub point: [i32; 2],
    pub perpendicular: bool,
}

pub(super) fn introduced_by(text: &str) -> bool {
    (text.starts_with("To find the equation of the line ")
        || text.starts_with("To find the general equation of the line "))
        && (text.contains("parallel to the line ") || text.contains("perpendicular to the line "))
}

fn point(text: &str) -> Option<[i32; 2]> {
    let text = text
        .strip_prefix("the ")
        .unwrap_or(text)
        .strip_prefix("point ")?;
    let text = if let Some(math) = text.strip_prefix(r"\(") {
        math.strip_suffix(r"\)")?.trim()
    } else {
        text
    };
    point_coordinates(text)
}

pub(super) fn point_coordinates(text: &str) -> Option<[i32; 2]> {
    let text = text
        .strip_prefix(|c: char| c.is_ascii_uppercase())
        .unwrap_or(text)
        .trim_start();
    let (x, y) = text.strip_prefix('(')?.strip_suffix(')')?.split_once(',')?;
    Some([x.trim().parse().ok()?, y.trim().parse().ok()?])
}

fn line_title(title: &str, named: bool) -> bool {
    let Some(rest) = title
        .strip_prefix("the equation of ")
        .or_else(|| title.strip_prefix("the general equation of "))
    else {
        return false;
    };
    if named {
        let rest = rest.strip_prefix("the ").unwrap_or(rest);
        return rest
            .strip_prefix(r"line \(")
            .and_then(|s| s.strip_suffix(r"\) is"))
            .is_some_and(|name| name.trim() == "l");
    }
    matches!(
        rest,
        "the line is" | "the line in standard form is" | "the line in general form is"
    )
}

/// An explicit point-slope step separates rewrites of the given line from
/// work on the requested one. Do not pick a boundary by matching the key.
pub(super) fn through_point<'a>(prior: &'a str, title: &str) -> Option<WorkedEquations<'a>> {
    let start = prior
        .strip_prefix("To find the equation of the line ")
        .or_else(|| prior.strip_prefix("To find the general equation of the line "))?;
    let (start, named) = if let Some(s) = start.strip_prefix(r"\(") {
        let (name, rest) = s.split_once(r"\) ")?;
        if name.trim() != "l" {
            return None;
        }
        (rest, true)
    } else {
        (start, false)
    };
    if !line_title(title, named) {
        return None;
    }
    let start = start
        .strip_prefix("that passes through ")
        .or_else(|| start.strip_prefix("passing through "))?;
    let (location, rest) = start.split_once(" and ")?;
    let point = point(location)?;
    let (direction, rest) = rest.split_once(r" to the line \(")?;
    let perpendicular = match direction.strip_prefix("is ").unwrap_or(direction) {
        "perpendicular" => true,
        "parallel" => false,
        _ => return None,
    };
    let (source, work) = rest.split_once(r"\)")?;
    let source = source.trim();
    if !source.contains('x')
        || !source.contains('y')
        || source.matches('=').count() != 1
        || !(work.starts_with(":\n")
            || work.starts_with(":\r\n")
            || work.starts_with(", we start by "))
    {
        return None;
    }
    if !work.is_ascii() || work.contains("!=") {
        return None;
    }
    let lower = work.to_ascii_lowercase();
    let (setup, construction) = lower.split_once("point-slope form")?;
    if !(setup.ends_with("use the ") || setup.ends_with("using the "))
        || setup.contains("new line is:")
        || setup.contains("equation of the line is")
        || construction.contains("equation of the given line")
    {
        return None;
    }
    let (before, after) = work.split_at(setup.len());
    let mut remaining = 15; // Including the source there are at most 16 equations.
    let rewrites = displays(before, setup, None, &mut remaining)?;
    let displays = displays(after, &lower[setup.len()..], Some(point), &mut remaining)?;
    if displays.is_empty() || qualified_work(&lower, true) {
        return None;
    }
    Some(WorkedEquations {
        given: Some(GivenLine {
            source,
            rewrites,
            point,
            perpendicular,
        }),
        displays,
    })
}

fn formula(math: &str, lead: &str) -> bool {
    if !math.contains(['m', 'A']) {
        return false;
    }
    let compact: String = math.split_whitespace().collect();
    (compact == "y-y_1=m(x-x_1)" && lead.contains("point-slope"))
        || (standard_form(math, "line") && lead.contains("form"))
}

// Match the entire instruction, not a suffix such as "in slope-intercept
// form" which might just as easily describe the desired line.
pub(super) fn setup_cue(text: &str, rewritten: bool) -> bool {
    let line = text
        .trim_end_matches([':', '*', ' ', '\n', '\r'])
        .rsplit(['.', '\n'])
        .next()
        .unwrap_or("")
        .trim();
    let cue = line.trim_start_matches(['-', '*', ' ']);
    matches!(
        cue,
        "convert"
            | "rewrite"
            | "the given line"
            | "the given line is"
            | "convert the equation"
            | "rewrite the equation"
            | "convert the given line"
            | "rewrite the given line"
            | "convert the given line to slope-intercept form"
            | "converting the given line to slope-intercept form"
            | "rewriting the given line in slope-intercept form"
    ) || rewritten
        && matches!(
            cue,
            "to slope-intercept form"
                | "in slope-intercept form"
                | "convert it to slope-intercept form"
                | "can be rewritten in slope-intercept form"
        )
}

// A minus is a list marker only at the start of a new instruction.
fn attached(next: &str) -> bool {
    let tail = next.trim_start();
    if let Some(bullet) = tail.strip_prefix("- ")
        && next[..next.len() - tail.len()].contains('\n')
        && bullet.starts_with(|c: char| c.is_ascii_uppercase())
    {
        return false;
    }
    tail.starts_with(['+', '-', '*', '/', '^', '=', '×', '÷', '·', '−'])
}

fn displays<'a>(
    mut rest: &'a str,
    lower: &str,
    target: Option<[i32; 2]>,
    remaining: &mut usize,
) -> Option<Vec<&'a str>> {
    let mut displays = Vec::new();
    let mut template = false;
    let mut substituting = false;
    while let Some((text, tail)) = rest.split_once('\\') {
        // Preserve original math spans and their source offsets.
        let start = lower.len() - rest.len();
        let text = &lower[start..start + text.len()];
        if !plain_lower(text) {
            return None;
        }
        let (body, close) = match tail.as_bytes().first()? {
            b'(' => (&tail[1..], r"\)"),
            b'[' => (&tail[1..], r"\]"),
            _ => return None,
        };
        let (span, next) = body.split_once(close)?;
        rest = next;
        let span = span.trim();
        if span.is_empty()
            || span.starts_with('=')
            || span.ends_with('=')
            || span.split('\\').skip(1).any(|s| {
                let command = s
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .next()
                    .unwrap_or("");
                !matches!(
                    command,
                    "frac" | "dfrac" | "tfrac" | "left" | "right" | "cdot" | "times" | "implies"
                )
            })
        {
            return None;
        }
        let after_template = std::mem::take(&mut template);
        let after_x = std::mem::take(&mut substituting);
        if after_x {
            if attached(next)
                || !matches!(text.trim(), "and" | "gives")
                || span
                    .strip_prefix('y')?
                    .trim_start()
                    .strip_prefix('=')?
                    .trim()
                    .parse::<i32>()
                    .ok()?
                    != target?[1]
            {
                return None;
            }
            continue;
        }
        if !span.contains(['x', 'y', 'z', 'X', 'Y', 'Z']) {
            if span.contains('=')
                && span.split('\\').enumerate().any(|(i, s)| {
                    let s = if i == 0 {
                        s
                    } else {
                        s.trim_start_matches(|c: char| c.is_ascii_alphabetic())
                    };
                    s.split(|c: char| !c.is_alphabetic())
                        .any(|w| !w.is_empty() && w != "m")
                })
            {
                return None;
            }
            continue;
        }
        let operators = ['+', '-', '*', '/', '^', '=', '×', '÷', '·', '−'];
        if text.trim().is_empty() || text.trim_end().ends_with(operators) || attached(next) {
            return None;
        }
        if target.is_none()
            && !(setup_cue(text, !displays.is_empty()) || after_template && text.trim() == ":")
        {
            return None;
        }
        if formula(span, text) {
            template = true;
            continue;
        }
        // A verification may substitute the original point, never a new
        // restriction or a free assignment to just one coordinate.
        if !displays.is_empty()
            && let Some(rhs) = span
                .strip_prefix('x')
                .and_then(|s| s.trim_start().strip_prefix('='))
            && text.trim_end().ends_with("substituting")
            && rhs.trim().parse::<i32>().ok()? == target?[0]
        {
            substituting = true;
            continue;
        }
        for equation in span.split(r"\implies").map(str::trim) {
            if !equation.contains('x')
                || !equation.contains('y')
                || equation.matches('=').count() != 1
            {
                return None;
            }
            *remaining = remaining.checked_sub(1)?;
            displays.push(equation);
        }
    }
    (!substituting && plain_lower(&lower[lower.len() - rest.len()..])).then_some(displays)
}
