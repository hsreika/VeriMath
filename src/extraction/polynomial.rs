use super::affine::{affine_record, check_expression_history};
use super::{after_lead, ambiguous, declaration, pos, sentence_starts, without_connector};
use crate::parser::power::{Corroboration, check_display};
use crate::{Budget, Domain, Fault};

// A result must occupy its own display, possibly led by the name
// of an operation. Reject a possible operand or second sentence stop.
fn calculation_intro(prefix: &str, display: &str) -> bool {
    let text = prefix.trim();
    if text.is_empty()
        || (prefix
            .rsplit('\n')
            .next()
            .is_some_and(|line| line.trim().is_empty())
            && text.ends_with(['.', ':']))
    {
        return true;
    }
    if text.len() > 32 || !display.contains('=') {
        return false;
    }
    let intro = text.to_ascii_lowercase();
    let action = intro.strip_prefix("we ").unwrap_or(&intro);
    matches!(
        action,
        "expand"
            | "factor"
            | "factorize"
            | "factorise"
            | "simplify"
            | "multiply"
            | "calculate"
            | "compute"
    )
}

pub(super) fn previous_display(prior: &str) -> (&str, Option<&str>) {
    if let Some((work, display)) = super::calculation::terminal_math(prior)
        && calculation_intro(work, display)
        && !(prior.trim_end().ends_with('.')
            && prior[super::pos(prior, display) + display.len()..]
                .trim_start()
                .starts_with('.'))
    {
        return (work.trim_end(), Some(display));
    }
    (prior, None)
}

fn next_math<'a>(prior: &mut &'a str) -> Option<(&'a str, Option<&'a str>)> {
    let mark = prior.match_indices(['\\', '$']).find_map(|(i, _)| {
        [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]
            .into_iter()
            .find(|(open, _)| prior[i..].starts_with(open))
            .map(|(open, close)| (i, open, close))
    });
    Some(if let Some((i, open, close)) = mark {
        let (math, tail) = prior[i + open.len()..].split_once(close)?;
        let words = &prior[..i];
        *prior = tail;
        (words, Some(math))
    } else {
        let words = *prior;
        *prior = "";
        (words, None)
    })
}

// Earlier calculations cannot establish a result. They can still
// contradict it or specialize its parameters.
pub(super) enum Parameters<'a> {
    Polynomial(char),
    Affine(char),
    Inferred(&'a [char], &'a Domain),
}

impl Parameters<'_> {
    fn letters(&self) -> &[char] {
        match self {
            Self::Polynomial(c) | Self::Affine(c) => std::slice::from_ref(c),
            Self::Inferred(names, _) => names,
        }
    }
}

// A bare display, an exposed formula or a binding in the derivation can
// compete with the checked terminal result. A block of auxiliary work
// must have its own introduction and a separate confirmed calculation.
pub(super) fn check_work(
    input: &str,
    mut work: &str,
    confirmed: bool,
    parameters: Parameters<'_>,
    budget: &mut Budget,
) -> Result<(), Fault> {
    if work.is_empty() {
        return Ok(());
    }
    let at = pos(input, work);
    let review = || ambiguous("competing result or restricted symbolic parameter").at(at);
    budget.charge(work.len() as u64)?;
    let tail = work.trim_end().trim_end_matches('.').trim_end();
    let letters = parameters.letters();
    let lower = work.to_ascii_lowercase();
    if tail.ends_with('$')
        || tail.ends_with(r"\)")
        || tail.ends_with(r"\]")
        || qualified_prose(&lower)
        || work
            .match_indices('^')
            .any(|(i, _)| unsafe_power(&work[i + 1..]))
        || work
            .char_indices()
            .any(|(i, c)| letters.contains(&c) && binds_name(work, &lower, i, c))
    {
        return Err(review());
    }
    let mut block = false;
    let mut given = FactorialGiven::default();
    let mut previous = None;
    while !work.is_empty() {
        let full = work;
        let (prose, span) = next_math(&mut work).ok_or_else(review)?;
        if prose.contains(['=', '+', '^', '!', '×', '−', '≡', '≔', '≈'])
            || prose.lines().any(|line| {
                let s = line.trim().trim_end_matches(['.', ':']);
                !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
            })
            || letters.iter().any(|c| bare_parameter(prose, *c))
            || matches!(parameters, Parameters::Polynomial(_))
                && prose.split(|c: char| !c.is_alphabetic()).any(|w| {
                    [
                        "substitute",
                        "substituting",
                        "plug",
                        "plugging",
                        "specialize",
                        "fixed",
                        "assign",
                        "assigned",
                        "denotes",
                        "represents",
                        "restrict",
                    ]
                    .iter()
                    .any(|kw| w.eq_ignore_ascii_case(kw))
                })
        {
            return Err(review());
        }
        let Some(math) = span else { break };
        let opening = &full[prose.len()..];
        block = opening.starts_with(r"\[") || opening.starts_with("$$");
        let math = math.trim();
        if prose.trim().is_empty()
            || (block && !prose.trim_end().ends_with(':'))
            || unverified_domain(math, letters)
        {
            return Err(review());
        }
        let source = previous.replace(math);
        let Some((lhs, rhs)) = math.rsplit_once('=') else {
            continue;
        };
        if math
            .split('=')
            .map(str::trim)
            .all(super::calculation::closed_step)
        {
            let numbers = Domain::Math('x', crate::AnswerType::Auto);
            super::calculation::check_display(input, lhs, rhs, &numbers, budget)?;
            continue;
        }
        let single = match parameters {
            Parameters::Polynomial(name) => has_name(math, name).then_some(name),
            _ => letters
                .iter()
                .copied()
                .find(|c| has_name(math, *c) && single_parameter(math, *c)),
        };
        if let Some(name) = single {
            check_display(input, math, name, Corroboration::Auxiliary, budget)?;
        } else if let Parameters::Inferred(names, ring) = parameters
            && crate::parser::symbolic::check_auxiliary(input, math, names, ring, budget)?
        {
            continue;
        } else if letters.iter().any(|c| has_name(math, *c)) {
            // Work outside the proof grammar cannot certify an answer.
            // Keep a labelled intermediate transformation only if every
            // link contains parameters and a separate result is checked.
            let separate = if block {
                math.split('=').all(|step| {
                    step.split(|c: char| !c.is_ascii_alphabetic())
                        .any(|w| !w.is_empty() && w.chars().all(|c| letters.contains(&c)))
                })
            } else {
                given.check(prose, math, work, source, letters)
            };
            if !confirmed || !separate {
                return Err(review());
            }
        }
    }
    if (block && !confirmed) || (given.definition.is_some() && !given.applied) {
        return Err(review());
    }
    Ok(())
}

// Some derivations use a given abbreviation k! = a, then rewrite
// (k+1)! as (k+1) * k! = (k+1)a. Certify both links by the factorial
// recurrence without constructing the factorial or binding the answer
// parser's parameter to any particular number.
#[derive(Default)]
struct FactorialGiven<'a> {
    definition: Option<(&'a str, &'a str)>,
    applied: bool,
}

impl<'a> FactorialGiven<'a> {
    fn check(
        &mut self,
        before: &str,
        math: &'a str,
        after: &str,
        source: Option<&str>,
        letters: &[char],
    ) -> bool {
        fn integer(text: &str) -> Option<u32> {
            if text.len() > 9 || !text.as_bytes().iter().all(u8::is_ascii_digit) {
                return None;
            }
            text.parse().ok()
        }
        fn index(s: &str) -> Option<u32> {
            integer(s.strip_suffix('!')?)
        }
        fn factor(s: &str) -> Option<&str> {
            ["*", "×", r"\cdot", r"\times"]
                .into_iter()
                .find_map(|mark| s.trim_end().strip_suffix(mark))
                .map(str::trim)
        }
        let Some((lhs, rhs)) = math.split_once('=') else {
            return false;
        };
        let (lhs, rhs) = (lhs.trim(), rhs.trim());
        let lead = before.trim();
        if lead.eq_ignore_ascii_case("as") {
            let Some((value, name)) = self.definition else {
                return false;
            };
            let Some(k) = index(value) else { return false };
            let (Some(first), Some(second)) = (
                lhs.strip_suffix(value).and_then(factor),
                rhs.strip_suffix(name),
            ) else {
                return false;
            };
            let successor = Some(k + 1); // k has at most nine decimal digits.
            if source.and_then(index) != successor
                || integer(first) != successor
                || integer(factor(second).unwrap_or(second.trim())) != successor
            {
                return false;
            }
            self.applied = true;
            return true;
        }
        let mut words = lead.split_whitespace().rev();
        let mut last = words.next().unwrap_or("");
        if last.eq_ignore_ascii_case("that") {
            last = words.next().unwrap_or("");
        }
        last.eq_ignore_ascii_case("given")
            && after.trim_start().starts_with(',')
            && rhs.len() == 1
            && letters.contains(&(rhs.as_bytes()[0] as char))
            && index(lhs).is_some()
            && *self.definition.get_or_insert((lhs, rhs)) == (lhs, rhs)
    }
}

fn unverified_domain(math: &str, letters: &[char]) -> bool {
    math.contains(':')
        || letters.iter().any(|c| has_name(math, *c))
            && math
                .match_indices('!')
                .any(|(i, _)| !math[..i].ends_with(|c: char| c.is_ascii_digit()))
        || !math.is_ascii()
            && math
                .chars()
                .any(|c| !c.is_ascii() && !matches!(c, '−' | '×'))
        || math.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(
                w,
                "sqrt"
                    | "log"
                    | "ln"
                    | "sin"
                    | "cos"
                    | "tan"
                    | "asin"
                    | "acos"
                    | "sec"
                    | "cot"
                    | "abs"
            )
        })
        || math.split('\\').skip(1).any(|s| {
            let command = s
                .split(|c: char| !c.is_ascii_alphabetic())
                .next()
                .unwrap_or("");
            !matches!(
                command,
                "" | "frac"
                    | "tfrac"
                    | "dfrac"
                    | "left"
                    | "right"
                    | "cdot"
                    | "times"
                    | "quad"
                    | "qquad"
                    | "begin"
                    | "end"
                    | "ldots"
                    | "cdots"
                    | "vdots"
            ) && !s.starts_with("text{and}")
        })
        || math.contains('=')
            && letters.iter().any(|c| has_name(math, *c))
            && math.split('=').map(str::trim).any(|s| {
                super::calculation::closed_constant(s) || super::calculation::closed_step(s)
            })
}

// Explicit auxiliary work may use implicit products like n(n-1).
// Check these as a condition only, never to recover a submission.
fn single_parameter(math: &str, name: char) -> bool {
    !math.contains('!')
        && math.split(|c: char| !c.is_alphabetic()).all(|word| {
            matches!(word, "" | "cdot" | "times" | "left" | "right")
                || word.len() == name.len_utf8() && word.starts_with(name)
        })
}

// A lower-case "a" can also be the article in "a difference of squares".
fn bare_parameter(prose: &str, name: char) -> bool {
    prose.match_indices(name).any(|(i, word)| {
        let tail = &prose[i + word.len()..];
        if prose[..i].ends_with(char::is_alphabetic) || tail.starts_with(char::is_alphabetic) {
            return false;
        }
        name != 'a' || !tail.trim_start().starts_with(char::is_alphabetic)
    })
}

// Earlier prose can introduce a different value or withhold a result
// even when the last mathematical line is a valid identity.
fn qualified_prose(lower: &str) -> bool {
    lower.split(|c: char| !c.is_alphabetic()).any(|word| {
        if super::binding::uncertain_result(word)
            || super::binding::disowns_calculation(lower, word)
            || super::option_review::qualified(word)
        {
            return true;
        }
        match word {
            "conditional" | "define" | "defined" | "denied" | "retracting" | "withheld"
            | "tentatively" | "presumably" | "guessed" | "proposed" | "discarded" | "final"
            | "output" | "response" | "solution" | "earlier" | "submit" | "submitted"
            | "answer" | "select" | "set" | "claim" | "try" | "presume" | "hypothesis"
            | "conjecture" | "possibility" | "constraint" | "constraints" | "restriction"
            | "restrictions" | "let" | "integer" | "integers" | "under" | "flawed" | "subset"
            | "limited" | "proves" | "rejected" => true,
            "result" | "expression" | "value" | "variable" | "variables" | "parameters" | "we"
            | "i" => {
                let tail = lower[pos(lower, word) + word.len()..].trim_start();
                let verb = tail
                    .split(|c: char| !c.is_alphabetic())
                    .next()
                    .unwrap_or("");
                match word {
                    "we" | "i" => {
                        matches!(
                            verb,
                            "conclude"
                                | "concluded"
                                | "submit"
                                | "found"
                                | "got"
                                | "obtain"
                                | "obtained"
                        ) || tail.starts_with("would say ")
                            || verb == "get" && tail.starts_with("get ")
                    }
                    "result"
                        if tail.starts_with(':') || lower[..pos(lower, word)].ends_with("my ") =>
                    {
                        true
                    }
                    _ => matches!(verb, "is" | "was" | "equals" | "are" | "must" | "were"),
                }
            }
            _ => false,
        }
    })
}

pub(super) fn mentions_variable(text: &str, variable: char) -> bool {
    text.contains(variable)
        || (!variable.is_ascii()
            && crate::variable::greek(variable).is_some_and(|g| text.contains(g.command)))
}

pub(super) fn formula_lead(prior: &str) -> &str {
    let prior = without_connector(prior);
    let heads: &[&str] = match prior.as_bytes().first().map(u8::to_ascii_lowercase) {
        Some(b't') => &["the result is", "the final result is", "the expression is"],
        Some(b'w') => &["we obtain", "we get"],
        Some(b'i') => &["i get"],
        _ => return prior,
    };
    after_lead(prior, heads).unwrap_or(prior)
}

// Split a possible arithmetic preamble from following prose. The parser
// still has to certify all its tokens, grouping, values and exclusions.
fn formula_prefix(text: &str, variable: char) -> (&str, &str) {
    let mut rest = text;
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| {
            c == variable
                || c.is_ascii_digit()
                || c.is_whitespace()
                || "+-−×*=(){}.^/÷⁄∕".contains(c)
        });
        let Some(tail) = rest.strip_prefix('\\') else {
            break;
        };
        let next = tail.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        if !variable.is_ascii()
            && crate::variable::greek(variable)
                .is_some_and(|g| g.command == &rest[..rest.len() - next.len()])
        {
            rest = next;
            continue;
        }
        if !matches!(
            &tail[..tail.len() - next.len()],
            "frac" | "dfrac" | "tfrac" | "left" | "right" | "cdot" | "times" | "div" | "over"
        ) {
            break;
        }
        rest = next;
    }
    text.split_at(text.len() - rest.len())
}

pub(super) fn bare_formula(line: &str, variable: char) -> bool {
    !line.trim().is_empty() && formula_prefix(line, variable).1.is_empty()
}

// The entire visible preamble must be a separate formula. Do not
// reclassify intermediate steps in a derivation as repeated answers.
pub(super) fn repeated_calculation(
    prior: &str,
    variable: char,
    constant: bool,
    at: usize,
) -> Result<Option<&str>, Fault> {
    let prior = prior.trim();
    let prior = match prior.rsplit_once('\n') {
        Some((before, line)) if without_connector(line.trim()).is_empty() => before.trim_end(),
        _ => prior,
    };
    let prior = formula_lead(prior);
    if prior.is_empty() {
        return Ok(None);
    }
    let (body, tail) = formula_prefix(prior, variable);
    let math = if tail.is_empty() {
        prior.strip_suffix('.').unwrap_or(prior).trim_end()
    } else if let Some((before, display)) = super::calculation::terminal_math(prior) {
        if !before.trim().is_empty() {
            // A qualifier, earlier result, or another stand-alone
            // display can invalidate a cancellation. Leave multi-step
            // derivations with intermediate notation to their own checks.
            let subject = if !before.contains(['\\', '$']) {
                display
            } else if only_displays(before) {
                prior
            } else {
                return Ok(None);
            };
            if bare_formula(display, variable)
                && mentions_variable(subject, variable)
                && possible_exclusion(subject)
            {
                return Err(ambiguous("expected a single unconditional calculation").at(at));
            }
            return Ok(None);
        }
        display
    } else {
        let first = if body.is_empty() {
            if !prior.starts_with(['\\', '$']) {
                return Ok(None);
            }
            let mut rest = prior;
            let Some(("", Some(first))) = next_math(&mut rest) else {
                return Ok(None);
            };
            first
        } else {
            body
        };
        if bare_formula(first, variable)
            && mentions_variable(first, variable)
            && possible_exclusion(first)
            && (first.contains('=')
                || super::domain_intro::uses_conditional_language(tail, |word| {
                    word.len() == variable.len_utf8() && word.starts_with(variable)
                }))
        {
            return Err(ambiguous("expected a single unconditional calculation").at(at));
        }
        return Ok(None);
    };
    Ok(
        (!constant || mentions_variable(math, variable) && possible_exclusion(math))
            .then_some(math),
    )
}

fn only_displays(mut text: &str) -> bool {
    for _ in 0..8 {
        let Some(("", Some(_))) = next_math(&mut text) else {
            return false;
        };
        text = text.trim_start();
        if text.is_empty() {
            return true;
        }
    }
    // More displays than the proof can account for.
    true
}

fn possible_exclusion(work: &str) -> bool {
    !super::safe_divisors(work, "")
        || work
            .match_indices('^')
            .any(|(i, _)| unsafe_power(&work[i + 1..]))
}

fn auxiliary_quotient(before: &str, after: &str, variable: char) -> bool {
    let mut tail = after.trim_start().chars();
    let Some(c) = tail.next() else { return false };
    c.is_ascii_alphabetic()
        && c != variable
        && before.trim_end().ends_with(c)
        && (tail.as_str().is_empty() || tail.as_str().starts_with([',', '.', ')', ']', '}']))
        && before.match_indices(c).any(|(at, name)| {
            let suffix = before[at + name.len()..].trim_start();
            suffix
                .strip_prefix(r"\neq")
                .or_else(|| suffix.strip_prefix(r"\ne"))
                .or_else(|| suffix.strip_prefix('≠'))
                .and_then(|s| s.trim_start().strip_prefix('0'))
                .is_some_and(|rest| rest.starts_with([',', '.', ')', ']', '\\', '$']))
        })
}

// Declared functions allow explanatory prose and point checks. A
// separate expression is a possible rival answer. A quotient or an
// unchecked exponent anywhere in the work can conceal a restriction.
pub(super) fn unconfirmed_rational_work(work: &str, variable: char) -> bool {
    let possible = if let Some((before, after)) = work.split_once('/') {
        // A single auxiliary self-quotient can be used in prose when
        // the other variable is explicitly nonzero and unassigned.
        possible_exclusion(before)
            || possible_exclusion(after)
            || work.contains('=')
            || !auxiliary_quotient(before, after, variable)
    } else {
        possible_exclusion(work)
    };
    possible
        || work.contains(r"\[")
        || work.contains("$$")
        || work.lines().any(|s| {
            let line = s.trim().trim_end_matches('.').trim_end();
            !line.is_empty()
                && ((line.starts_with('$') && line.ends_with('$'))
                    || (line.starts_with(r"\(") && line.ends_with(r"\)"))
                    || bare_formula(line, variable))
        })
}

// A noninteger or negative exponent in unchecked work can hide an
// excluded base. Bound the scan of an exponent group independently.
fn unsafe_power(tail: &str) -> bool {
    let tail = tail.trim_start();
    if let Some((s, close)) = tail
        .strip_prefix('{')
        .map(|s| (s, '}'))
        .or_else(|| tail.strip_prefix('(').map(|s| (s, ')')))
    {
        let end = s.floor_char_boundary(s.len().min(64));
        return !s[..end].split_once(close).is_some_and(|(n, _)| {
            n.bytes().any(|d| matches!(d, b'1'..=b'9'))
                && n.split('+').all(|d| {
                    let d = d.trim();
                    !d.is_empty() && d.as_bytes().iter().all(u8::is_ascii_digit)
                })
        });
    }
    let rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.starts_with('.') || !tail[..tail.len() - rest.len()].bytes().any(|b| b != b'0')
}

// A product ending in a parameter can be the left side of an equality
// without assigning that parameter. A bare binding is a competing claim.
fn binds_name(prior: &str, lower: &str, i: usize, c: char) -> bool {
    let lhs = prior[..i].trim_end();
    let rest = &lower[i + c.len_utf8()..];
    if prior[..i].ends_with(char::is_alphanumeric) || rest.starts_with(char::is_alphanumeric) {
        return false;
    }
    let tail = rest.trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, '$' | '\\' | ')' | ']' | '}')
    });
    if tail.starts_with('=') {
        return !(lhs.ends_with(['+', '-', '*', '/', '^'])
            || lhs.ends_with(r"\cdot")
            || lhs.ends_with(r"\times"));
    }
    let verb = tail
        .split(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("");
    matches!(
        verb,
        "is" | "be"
            | "equal"
            | "equals"
            | "denotes"
            | "ranges"
            | "represents"
            | "must"
            | "was"
            | "should"
            | "in"
            | "will"
            | "fixed"
            | "belongs"
            | "denote"
            | "as"
            | "takes"
            | "positive"
            | "negative"
    ) || tail.starts_with("to be ")
        || tail.strip_prefix(':').is_some_and(|t| {
            t.trim_start()
                .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+'))
        })
}

fn has_name(text: &str, name: char) -> bool {
    text.match_indices(name).any(|(i, c)| {
        !text[..i].ends_with(char::is_alphabetic)
            && !text[i + c.len()..].starts_with(char::is_alphabetic)
    })
}

const SUBJECT_HEADERS: &[(&str, bool)] = &[
    ("the factorized form of", true),
    ("the factorization of", true),
    ("the factorised form of", true),
    ("the factorisation of", true),
    ("the value of", false),
    ("the result of", false),
];

pub(crate) struct PolynomialHistory<'a> {
    pub subject: Option<(&'a str, bool)>,
    pub display: Option<&'a str>,
}

/// Read the explicitly named operand of an algebraic calculation. Returning a
/// slice lets the parser certify the operand with its own byte offsets.
fn polynomial_subject(line: &str) -> Option<(&str, bool)> {
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let end = label.len().checked_sub(3)?;
    if !label.get(end..)?.eq_ignore_ascii_case(" is") {
        return None;
    }
    let head = &label[..end];
    let (field, factorized) = SUBJECT_HEADERS
        .iter()
        .copied()
        .find_map(|(start, factored)| Some((after_lead(head, &[start])?, factored)))?;
    let math = field
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| field.strip_prefix('$')?.strip_suffix('$'))?;
    Some((math.trim(), factorized))
}

pub(crate) fn check_polynomial_expression<'a>(
    source: super::AnswerSource<'a>,
    answer: &str,
    domain: &Domain,
    name: char,
    budget: &mut Budget,
) -> Result<PolynomialHistory<'a>, Fault> {
    let input = source.input;
    let lead = source.prefix(answer).trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let subject = polynomial_subject(line);
    let at = pos(input, answer);
    let marked = subject.is_some()
        || declaration(line, domain) == Some("")
        || affine_record(line) == Some("");
    let prior = if marked { prior } else { lead };
    let (work, display) = previous_display(prior);
    if !(lead.is_empty() || marked || (display.is_some() && work.is_empty())) {
        return Err(ambiguous("expected an unconditional polynomial answer").at(at));
    }
    check_expression_history(prior, work, domain, name, at)?;
    if prior.lines().any(|row| {
        let mentions = |sentence: &str| {
            let intro = without_connector(sentence.trim());
            SUBJECT_HEADERS
                .iter()
                .any(|(start, _)| after_lead(intro, &[*start]).is_some())
        };
        mentions(row) || sentence_starts(row).any(|(_, tail)| mentions(tail))
    }) {
        return Err(ambiguous("the derivation states another polynomial result").at(at));
    }
    check_work(
        input,
        work,
        display.is_some(),
        Parameters::Polynomial(name),
        budget,
    )?;
    Ok(PolynomialHistory { subject, display })
}
