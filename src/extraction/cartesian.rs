use super::{
    after_lead, ambiguous, check_answer_history, declaration, may_introduce_record, pos,
    without_connector,
};
use crate::{Domain, Fault};

pub(super) mod claims;
pub(super) mod conic;
mod construction;
pub(super) mod rewrites;

/// Both slices belong to one validated response. Earlier claims live
/// in the visible portion. Diagnostic offsets always use the full input.
#[derive(Clone, Copy)]
pub(crate) struct CartesianSource<'a> {
    pub input: &'a str,
    pub visible: &'a str,
}

impl<'a> CartesianSource<'a> {
    fn prefix(self, answer: &str) -> &'a str {
        debug_assert!(pos(self.input, self.visible) + self.visible.len() <= self.input.len());
        debug_assert!(pos(self.visible, answer) + answer.len() <= self.visible.len());
        super::visible_prefix(self.visible, answer)
    }
}

pub(crate) struct WorkedEquations<'a> {
    pub given: Option<construction::GivenLine<'a>>,
    pub displays: Vec<&'a str>,
}

fn line_record(line: &str) -> Option<&str> {
    let line = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    if !line.starts_with(['T', 't']) {
        return None;
    }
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
    restricted_with(prior, |_, _| false)
}

fn restricted_with(prior: &str, extra: impl FnMut(&str, &str) -> bool) -> bool {
    let mut buf = [0; 192];
    let lower = super::lowercase(prior, &mut buf);
    restricted_words(prior, &lower, extra)
}

// Keep the original for case-sensitive coordinates. For work already
// folded by the equation grammar the two inputs are the same slice.
fn restricted_words(prior: &str, lower: &str, mut extra: impl FnMut(&str, &str) -> bool) -> bool {
    if super::domain_intro::has_domain_relation(prior) {
        return true;
    }
    let mut after_for = false;
    super::any_word(lower, false, |word| {
        let bound = after_for
            && (super::domain_intro::quantifier(word)
                || matches!(word, "x" | "y" | "z")
                    && prior.as_bytes()[pos(lower, word)].is_ascii_lowercase());
        after_for = word == "for";
        // Only a bound coordinate can be a single-letter restriction.
        if word.len() == 1 {
            return bound;
        }
        bound
            || super::domain_intro::conditional_marker(word)
            || restriction_word(word)
            || extra(lower, word)
    })
}

#[inline]
fn disputed(text: &str, word: &str) -> bool {
    if word.len() < 4 {
        return false;
    }
    super::binding::uncertain_result(word)
        || super::binding::disowns_calculation(text, word)
        || matches!(
            word,
            "think"
                | "thought"
                | "suspect"
                | "suspected"
                | "believe"
                | "believed"
                | "guessed"
                | "invalidated"
                | "withdrew"
                | "approximately"
                | "approx"
        )
        || word == "approximation" && {
            // A tangent line can be exact and still be used for
            // linear approximation. Reject qualifications of the result.
            let prefix = text[..pos(text, word)].trim_end();
            prefix.is_empty()
                || prefix.ends_with(['.', ':', ';'])
                || matches!(
                    prefix.split_whitespace().next_back(),
                    Some("an" | "my" | "our")
                )
        }
}

fn negated_work(lower: &str) -> bool {
    lower.contains('\'') && lower.contains("n't") || !lower.is_ascii() && lower.contains("n’t")
}

fn restriction_word(word: &str) -> bool {
    matches!(
        word,
        "segment"
            | "segments"
            | "ray"
            | "rays"
            | "branch"
            | "branches"
            | "arc"
            | "interval"
            | "between"
            | "endpoints"
            | "within"
            | "restrict"
            | "restriction"
            | "quadrant"
            | "bounded"
            | "positive"
            | "negative"
            | "nonpositive"
            | "nonnegative"
            | "only"
            | "case"
            | "cases"
            | "suppose"
            | "quote"
            | "quoted"
            | "pretend"
            | "example"
            | "alternative"
            | "alternatives"
            | "both"
            | "either"
            | "part"
            | "parts"
            | "discard"
            | "ignore"
    )
}

/// A display before a boxed conclusion must be verified under the same
/// polynomial grammar and budget. Return its original slice for diagnostics.
pub(crate) fn check_equation<'a>(
    source: CartesianSource<'a>,
    answer: &str,
    domain: &Domain,
) -> Result<Option<&'a str>, Fault> {
    let input = source.input;
    let prefix = source.prefix(answer);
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
    let spatial = matches!(domain, Domain::Multivariate(fields) if fields.len() == 3
        && ["x", "y", "z"].iter().all(|name| fields.contains_word(name)));
    // Keep the common article separate so scanning the earlier work
    // only needs to visit possible heading starts.
    let headings: &[&str] = if spatial {
        &[
            "equation of the plane is",
            "plane equation is",
            "equation is",
        ]
    } else {
        &[
            "equation of the line is",
            "equation of the circle is",
            "equation of the parabola is",
            "equation of the ellipse is",
            "equation of the hyperbola is",
            "standard equation of the circle is",
            "standard equation of the parabola is",
            "standard equation of the ellipse is",
            "standard equation of the hyperbola is",
            "equation of the line in implicit form is",
            "equation of the line in standard form is",
            "equation of the line in general form is",
            "equation of the tangent line is",
            "equation of the normal line is",
            "equation of the straight line is",
            "equation of the directrix is",
            "tangent line is",
            "standard equation is",
            "equation is",
        ]
    };
    let heading = label
        .split_at_checked(4)
        .filter(|(article, _)| article.eq_ignore_ascii_case("the "))
        .and_then(|(_, title)| {
            headings
                .iter()
                .copied()
                .find(|s| title.eq_ignore_ascii_case(s))
        });
    let review = || ambiguous("expected a standalone unconditional equation").at(at);
    if !(plane || spatial)
        || !(unlabelled || heading.is_some() || declaration(line, domain) == Some(""))
    {
        return Err(review());
    }
    if prior.is_empty() {
        return Ok(None);
    }
    // An immediately repeated result cannot supersede a stated construction.
    // Route the whole task through the point and direction checks below.
    if plane && construction::introduced_by(lead) {
        return Err(review());
    }
    check_answer_history(prior, domain, at)?;
    let preceding = prior.trim_end();
    let Some((work, display)) = [(r"\[", r"\]"), ("$$", "$$")]
        .into_iter()
        .find_map(|(open, close)| preceding.strip_suffix(close)?.rsplit_once(open))
    else {
        // Arithmetic for coefficients or a radius can precede a separately
        // labelled equation. Never discard a conflicting coordinate equation.
        if !unlabelled
            && heading.is_some()
            && input[..at].trim_end().ends_with(r"\boxed{")
            && preceding.ends_with('.')
            && !prior.lines().any(|row| {
                let mut buf = [0; 192];
                let row = super::lowercase(row, &mut buf);
                (row.contains('=') && memchr::memchr3(b'x', b'y', b'z', row.as_bytes()).is_some())
                    || row.contains("equation is")
                    || row.contains("equation of")
                    || row.contains("solution is")
            })
            && !prior.contains(['$', '≈', '≠'])
            && prior.matches(r"\[").count() == prior.matches(r"\]").count()
            && prior.matches(r"\(").count() == prior.matches(r"\)").count()
            && !restricted(prior)
        {
            super::binding::check_structured_history(prior, domain, at)?;
            return Ok(None);
        }
        return Err(review());
    };
    let mut buf = [0; 512];
    let work = super::lowercase(work.trim_end(), &mut buf);
    if !input[..at].trim_end().ends_with(r"\boxed{")
        || (!work.is_empty() && !work.ends_with(':'))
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
                            | "z"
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
        || negated_work(&work)
        || restricted_words(&work, &work, |text, word| {
            super::disclaims_answer(word)
                || disputed(text, word)
                || matches!(word, "answer" | "example" | "illustration" | "hypothetical")
        })
        || work.match_indices("the ").any(|(at, prefix)| {
            let following = &work[at + prefix.len()..];
            headings.iter().any(|s| {
                following
                    .strip_prefix(s)
                    .is_some_and(|tail| heading != Some(*s) || tail.trim() != ":")
            })
        })
    {
        return Err(review());
    }
    Ok(Some(display.trim()))
}

/// A symbolic template in an explanation of a standard form is not a
/// numeric equation for the locus. Keep this vocabulary closed. No general
/// unknown coefficient, free parameter or alternate curve is discarded.
fn standard_form(math: &str, subject: &str) -> bool {
    // Match short templates lazily instead of allocating a compact copy
    // of every coordinate equation in the derivation.
    let compact = math.split_whitespace().flat_map(str::bytes);
    let is = |form: &str| compact.clone().eq(form.bytes());
    match subject {
        "circle" => is("(x-h)^2+(y-k)^2=r^2") || is("(x-a)^2+(y-b)^2=r^2"),
        "ellipse" => {
            is(r"\frac{x^2}{a^2}+\frac{y^2}{b^2}=1")
                || is(r"\frac{y^2}{a^2}+\frac{x^2}{b^2}=1")
                || is(r"\frac{x^2}{b^2}+\frac{y^2}{a^2}=1")
        }
        "hyperbola" => {
            is(r"\frac{x^2}{a^2}-\frac{y^2}{b^2}=1") || is(r"\frac{y^2}{a^2}-\frac{x^2}{b^2}=1")
        }
        "parabola" => is("x^2=4py") || is("y^2=4px") || is("x^2=2py") || is("y^2=2px"),
        "line" => is("y=mx+b") || is("Ax+By+C=0"),
        _ => false,
    }
}

/// For an explicitly labelled final box, gather every earlier coordinate
/// equation for exact comparison. No answer key is consulted here.
#[cold]
pub(crate) fn worked_equations<'a>(
    source: CartesianSource<'a>,
    answer: &str,
    equation: &crate::multivariate::Equation,
    budget: &mut crate::Budget,
) -> Result<Option<WorkedEquations<'a>>, Fault> {
    let input = source.input;
    let at = pos(input, answer);
    if !input[..at].trim_end().ends_with(r"\boxed{") {
        return Ok(None);
    }
    let prefix = source.prefix(answer).trim_end();
    let Some(subject) = equation.coordinate_heading() else {
        return Ok(None);
    };
    let (_, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let heading = super::sentence_starts(line)
        .next_back()
        .map_or(line, |(_, tail)| tail);
    let title = without_connector(heading.trim())
        .trim_end_matches(':')
        .trim_end();
    let mut buf = [0; 128];
    let title = super::lowercase(title, &mut buf);
    let prior = prefix[..pos(prefix, heading)].trim_end();
    if subject == "line" && construction::introduced_by(prior.trim_start()) {
        budget.charge(prior.len() as u64).map_err(|e| e.at(at))?;
        if heading.contains(r"\(")
            && !heading
                .split_once(r"\(")
                .and_then(|(_, rest)| rest.split_once(r"\)"))
                .is_some_and(|(name, _)| name.trim() == "l")
        {
            return Ok(None);
        }
        return Ok(construction::through_point(prior.trim_start(), &title));
    }
    let named = title
        .strip_prefix("the equation of the ")
        .or_else(|| title.strip_prefix("the standard equation of the "))
        .or_else(|| title.strip_prefix("the standard form of the "))
        .and_then(|s| s.strip_suffix(" is"));
    if named != Some(subject) && !matches!(title.as_ref(), "the final answer is" | "final answer") {
        return Ok(None);
    }
    budget.charge(prior.len() as u64).map_err(|e| e.at(at))?;
    Ok(derivation(prior, subject).map(|displays| WorkedEquations {
        given: None,
        displays,
    }))
}

// Parameter definitions can contain "where" without restricting the
// coordinates. Only exempt whole definitions ending at a sentence boundary.
fn restricted_work(work: &str) -> bool {
    let conditional = |s: &str| {
        super::domain_intro::uses_conditional_language(s, |w| matches!(w, "x" | "y" | "z"))
    };
    if super::domain_intro::has_domain_relation(work) {
        return true;
    }
    let mut start = 0;
    for (at, _) in work.match_indices("where ") {
        if at < start || work[..at].ends_with(char::is_alphabetic) {
            continue;
        }
        let tail = &work[at + "where ".len()..];
        let Some((definition, _)) =
            tail[..tail.floor_char_boundary(tail.len().min(128))].split_once('.')
        else {
            return true;
        };
        let compact: String = definition.split_whitespace().collect();
        if !matches!(
            compact.as_str(),
            r"\((h,k)\)isthecenterand\(r\)istheradius"
                | r"\(c^2=a^2-b^2\)"
                | r"\(c^2=a^2+b^2\)"
                | r"\(a\)isthesemi-majoraxisand\(b\)isthesemi-minoraxis"
        ) || conditional(&work[start..at])
        {
            return true;
        }
        start = at + "where ".len() + definition.len() + 1;
    }
    conditional(&work[start..])
}

fn calculation_step(line: &str, construction: bool) -> bool {
    let start = line.trim_start();
    let end = start.trim_start_matches(|c: char| c.is_ascii_digit());
    if end.len() == start.len()
        || !end.starts_with(['.', ')'])
        || !end[1..].starts_with(char::is_whitespace)
    {
        return true;
    }
    // Do not gather numbered answers as if they were intermediate work.
    let step = end[1..].trim_start();
    if !step.starts_with("**") {
        return step.starts_with("substituting ");
    }
    let step = step.trim_start_matches('*');
    if construction && (step.starts_with("convert ") || step.starts_with("verification**")) {
        return true;
    }
    [
        "substitut",
        "simplif",
        "expand",
        "calculat",
        "determin",
        "identify ",
        "use ",
        "find ",
        "write ",
        "verify ",
    ]
    .iter()
    .any(|verb| step.starts_with(verb))
}

fn qualified_work(lower: &str, construction: bool) -> bool {
    if lower
        .bytes()
        .any(|b| matches!(b, b'$' | b'~' | b'`' | b'?' | b'<' | b'>'))
        || !lower.is_ascii() && lower.contains(['≈', '≡', '≠', '≤', '≥'])
    {
        return true;
    }
    negated_work(lower)
        || (!construction && restricted_work(lower))
        || lower
            .lines()
            .any(|s| super::binding::part_heading(s) || !calculation_step(s, construction))
        || super::any_word(lower, false, |w| {
            if w.len() == 1 {
                return false;
            }
            if construction {
                // Line constructions only admit a closed list of TeX
                // commands. Test conditionals during this same word pass.
                if super::domain_intro::conditional_marker(w) {
                    return true;
                }
                let at = pos(lower, w);
                match w {
                    "negative" if lower[at + w.len()..].starts_with(" reciprocal") => {
                        return false;
                    }
                    "another" if lower[..at].ends_with("perpendicular to ") => return false,
                    "solution"
                        if lower[..at].ends_with("**verify the ")
                            && lower[at + w.len()..].starts_with("**") =>
                    {
                        return false;
                    }
                    "both"
                        if lower[..at].ends_with("multiply ")
                            && lower[at + w.len()..].starts_with(" sides") =>
                    {
                        return false;
                    }
                    "final" | "conclusion" | "conclude" | "requested" | "additional"
                    | "separately" | "claim" | "claims" | "proposed" | "second" | "curve"
                    | "locus" => return true,
                    "for" => {
                        return !lower[at + 3..].starts_with(" the ")
                            && !lower[at + 3..].starts_with(" slope");
                    }
                    _ => {}
                }
            }
            restriction_word(w)
                || super::disclaims_answer(w)
                || disputed(lower, w)
                || matches!(
                    w,
                    "answer"
                        | "answers"
                        | "another"
                        | "instead"
                        | "alternatively"
                        | "possible"
                        | "illustration"
                        | "hypothetical"
                        | "approximately"
                        | "previous"
                        | "earlier"
                        | "other"
                        | "constraint"
                        | "constraints"
                        | "excludes"
                        | "excluded"
                        | "excluding"
                        | "integer"
                        | "integers"
                        | "odd"
                        | "even"
                        | "assumption"
                        | "skip"
                        | "disregard"
                        | "equals"
                        | "equal"
                        | "natural"
                        | "whole"
                        | "fixed"
                        | "limit"
                        | "no"
                        | "result"
                        | "results"
                        | "solution"
                        | "solutions"
                        | "boxed"
                        | "range"
                        | "conditions"
                        | "condition"
                        | "piecewise"
                        | "semicircle"
                        | "limited"
                        | "invalid"
                        | "mistake"
                        | "tentative"
                        | "but"
                        | "respectively"
                )
        })
        || [
            "final:",
            "i got ",
            "set to",
            "must satisfy",
            "subject to",
            "must be",
            "such that",
            "as long as",
            "first,",
            "second,",
            "valid for",
            "holds for",
        ]
        .iter()
        .any(|cue| lower.contains(cue))
}

// An unwrapped coordinate can attach a restriction, an operand or a
// competing claim to a display. Axis names in prose are not variables.
fn plain_lower(lower: &str) -> bool {
    if lower.contains('=') {
        return false;
    }
    let bytes = lower.as_bytes();
    let boundary = |c: u8| !c.is_ascii_alphabetic() && c != b'-';
    !(lower.contains("equation")
        && lower.contains(" is ")
        && lower.split(['.', '\n', ';']).any(|s| {
            s.split_once("equation is ")
                .is_some_and(|(_, tail)| !tail.trim().is_empty())
                || s.split_once(" is ").is_some_and(|(head, tail)| {
                    head.contains("equation of")
                        && tail.trim_start().starts_with(|c: char| c.is_ascii_digit())
                })
        }))
        && !memchr::memchr3_iter(b'x', b'y', b'z', bytes).any(|i| {
            (i == 0 || boundary(bytes[i - 1])) && (i + 1 == bytes.len() || boundary(bytes[i + 1]))
        })
}

fn derivation<'a>(prior: &'a str, subject: &str) -> Option<Vec<&'a str>> {
    let mut displays = Vec::new();
    let mut rest = prior;
    while let Some((text, tail)) = rest.split_once('\\') {
        let (body, close) = match tail.as_bytes().first()? {
            b'(' => (&tail[1..], r"\)"),
            b'[' => (&tail[1..], r"\]"),
            _ => return None,
        };
        let (span, next) = body.split_once(close)?;
        rest = next;
        if text.contains('=')
            || span.split('\\').skip(1).any(|cmd| {
                cmd.starts_with(['(', ')', '[', ']'])
                    || cmd.starts_with("mathbb")
                    || cmd.starts_with("mid")
            })
        {
            return None;
        }
        if span.trim_start().starts_with('=') || span.trim_end().ends_with('=') {
            return None;
        }
        if !span.contains(['x', 'y', 'z', 'X', 'Y', 'Z']) {
            continue;
        }
        // Both generators must survive in the final residual. No earlier
        // equation missing either variable can possibly confirm it.
        if !span.contains('=') || !span.contains('x') || !span.contains('y') {
            return None;
        }
        if standard_form(span, subject) {
            let before = &prior[..pos(prior, span) - 2];
            let intro = before[before.ceil_char_boundary(before.len().saturating_sub(180))..]
                .rsplit(['.', ';'])
                .next()?;
            let mut buf = [0; 180];
            let intro = super::lowercase(intro, &mut buf);
            if [
                "standard form",
                "standard equation",
                "general equation",
                "general form",
                "slope-intercept form",
            ]
            .iter()
            .any(|phrase| intro.contains(phrase))
            {
                continue;
            }
            return None;
        }
        let operators = ['+', '-', '*', '/', '^', '=', '×', '÷', '·', '−'];
        if displays.len() == 8
            || text.trim().is_empty()
            || text.trim_end().ends_with(operators)
            || next.trim_start().starts_with(operators)
        {
            return None;
        }
        if span.matches('=').count() == 1 {
            displays.push(span.trim());
        } else {
            rewrites::append_steps(&mut displays, span)?;
        }
    }
    if displays.is_empty() {
        return None;
    }
    let mut buf = [0; 512];
    let lower = super::lowercase(prior, &mut buf);
    let calculation = [
        "substitut",
        "simplif",
        "expanding",
        "rearrang",
        "multiplying",
        "eliminating",
        "calculating",
        "factoring",
        "collecting",
    ]
    .iter()
    .any(|action| lower.contains(action));
    // A separate, explicit result heading can also corroborate a
    // previous display. Every equation has to compare successfully.
    let repeated = displays.len() >= 2
        && lower.lines().any(|s| {
            matches!(
                s.trim(),
                "we obtain:" | "we get:" | "this gives:" | "this yields:"
            )
        });
    if !(calculation || repeated)
        || qualified_work(&lower, false)
        || !plain_lower(&lower[lower.len() - rest.len()..])
    {
        return None;
    }
    // Examine prose only after the cheap structural checks. Every delimiter
    // in this pass has been paired by the scan above.
    let mut rest: &str = &lower;
    while let Some((text, tail)) = rest.split_once('\\') {
        if !plain_lower(text) {
            return None;
        }
        let close = if tail.starts_with('(') { r"\)" } else { r"\]" };
        rest = tail.split_once(close)?.1;
    }
    Some(displays)
}

/// An explicit polynomial output says nothing about a restricted arc or
/// a locus. Do not transfer line headings to a nonlinear graph.
pub(crate) fn check_graph<'a>(
    source: CartesianSource<'a>,
    answer: &str,
    domain: &Domain,
    degree: usize,
) -> Result<Option<&'a str>, Fault> {
    let input = source.input;
    let raw = source.prefix(answer);
    let prefix = raw.trim_end();
    let (prior, line) = if raw[prefix.len()..].contains('\n')
        && (prefix.ends_with(r"\]") || prefix.ends_with(r"\)."))
    {
        (prefix, "")
    } else {
        prefix.rsplit_once('\n').unwrap_or(("", prefix))
    };
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    if prior.trim().is_empty() && (line.trim().is_empty() || declaration(line, domain) == Some(""))
    {
        return Ok(None);
    }
    let quadratic = |label: &str| {
        degree == 2
            && [
                "the equation of the parabola is",
                "the resulting equation of the parabola is",
                "the expression of the resulting parabola is",
                "the quadratic function is",
                "the analytical expression of the resulting parabola is",
                "the analytical expression of the quadratic function is",
                "the quadratic function in vertex form is",
            ]
            .iter()
            .any(|s| label.eq_ignore_ascii_case(s))
    };
    // Only a full display or an explicitly labelled equation may serve
    // as corroboration. The parser compares both bodies under one budget.
    let prior = prior.trim_end();
    let display = prior
        .strip_suffix(r"\]")
        .and_then(|s| s.rsplit_once(r"\["))
        .filter(|(work, body)| {
            (work.is_empty() || work.ends_with('\n')) && body.trim_start().starts_with('y')
        });
    let sentence = prior
        .strip_suffix(r"\).")
        .and_then(|s| s.rsplit_once(r"\("))
        .and_then(|(intro, body)| {
            let (work, name) = intro.rsplit_once('\n').unwrap_or(("", intro));
            quadratic(without_connector(name.trim())).then_some((work, body))
        });
    let (work, earlier) = display
        .or(sentence)
        .map_or((prior, None), |(work, body)| (work, Some(body.trim())));
    if !(quadratic(label)
        || ((line.is_empty() || declaration(line, domain) == Some("")) && earlier.is_some())
        || label.eq_ignore_ascii_case("the polynomial function is")
        || label.eq_ignore_ascii_case("the equation is"))
    {
        return Err(ambiguous("expected one unrestricted polynomial graph").at(pos(input, answer)));
    }
    let mut buf = [0; 192];
    let lower = super::lowercase(prior, &mut buf);
    // Work is the prefix before the optional confirming display. It
    // can also be empty when the display begins the explanation.
    let lower_work = &lower[..work.len()];
    if restricted_words(prior, &lower, |_, _| false)
        || work.contains(r"\boxed")
        || work.lines().any(super::binding::part_heading)
        || super::any_word(lower_work, false, |word| {
            super::disclaims_answer(word)
                || matches!(
                    word,
                    "answer" | "answers" | "domain" | "locus" | "approximately"
                )
        })
        || work
            .lines()
            .any(|s| s.contains('=') && s.split(|c: char| !c.is_alphabetic()).any(|w| w == "y"))
        || !may_introduce_record(work, domain, true)
    {
        return Err(ambiguous("expected one unrestricted polynomial graph").at(pos(input, answer)));
    }
    check_answer_history(work, domain, pos(input, answer))?;
    Ok(earlier)
}

pub(crate) fn check_cartesian_line<'a>(
    source: CartesianSource<'a>,
    answer: &str,
    domain: &Domain,
    budget: &mut crate::Budget,
) -> Result<Option<&'a str>, Fault> {
    let input = source.input;
    let lead = source.prefix(answer).trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let at = pos(input, answer);
    if prior.trim().is_empty() && (line.trim().is_empty() || declaration(line, domain) == Some(""))
    {
        return Ok(None);
    }
    check_answer_history(prior, domain, at)?;
    let review = || ambiguous("expected a complete unrestricted Cartesian line equation").at(at);
    if line_record(line) != Some("") {
        return Err(review());
    }
    if prior.is_empty() {
        return Ok(None);
    }
    claims::charge_history(prior, at, budget)?;
    let (restricted, needs) = claims::needs_history(prior);
    if restricted || prior.contains(r"\boxed") || !may_introduce_record(prior, domain, true) {
        return Err(review());
    }
    if !needs {
        return Ok(None);
    }
    // A second declaration is ambiguous. A mathematical display beginning
    // with y= can instead be checked term by term against the final line.
    if prior.lines().any(|row| line_record(row).is_some()) {
        return Err(review());
    }
    Ok(Some(prior))
}
