//! Distinguish a multiple-choice label from an algebraic symbol. A quantity
//! heading alone is ambiguous. Require the submission to have already given
//! that very subject a closed numerical result in the preceding math span.
use super::{
    binding,
    calculation::{
        competing_assignment, computed_result, derived_equation, field, same_subject, terminal_math,
    },
    choice_subject, disclaims_answer, option_review,
};
use crate::Domain;

pub(super) struct Calculation<'a> {
    pub(super) work: &'a str,
    pub(super) subject: &'a str,
    pub(super) steps: &'a str,
    pub(super) prefix: &'a str,
    pub(super) reduction: super::calculation::Reduction,
    pub(super) measurement: Option<choice_subject::Measurement>,
}

pub(super) fn calculation<'a>(
    prior: &'a str,
    line: &'a str,
    answer: &str,
    domain: &Domain,
) -> Option<Calculation<'a>> {
    let Domain::Choices(labels) = domain else {
        return None;
    };
    let [b @ b'A'..=b'Z'] = *answer.trim().as_bytes() else {
        return None;
    };
    if labels & (1 << (b - b'A')) == 0 || line.len() > 256 || prior.len() > 16_384 {
        return None;
    }
    if !line.contains("term") && !line.contains(" of ") && !line.contains(['\\', '$']) {
        return None;
    }
    let (work, equation) = terminal_math(prior)?;
    let (subject, measurement) = choice_subject::calculated(line, work)
        .or_else(|| choice_subject::magnitude(line, equation))
        .or_else(|| choice_subject::indexed(line, equation, work))
        .map(|subject| (subject, None))
        .or_else(|| choice_subject::described(line, equation, work))?;
    let (lhs, rhs) = derived_equation(equation, subject)?;
    if !same_subject(lhs, subject)
        || !field(subject)
        || (lhs.trim() != subject && !field(lhs.trim()))
        || !subject.contains(|c: char| c.is_ascii_alphabetic())
    {
        return None;
    }
    let reduction = computed_result(subject, rhs)?;
    if subject.contains('|') && !choice_subject::consistent_magnitude(subject, rhs, work) {
        return None;
    }
    // The label must not have a competing use as a variable, a point, a
    // choice discussed in the work or a selection in an earlier answer.
    (!equation
        .bytes()
        .any(|c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
        && clear_work(
            work,
            *labels,
            subject,
            rhs.rsplit('=').next().unwrap_or("").trim(),
        ))
    .then_some(Calculation {
        work,
        subject,
        steps: rhs,
        prefix: &equation[..super::pos(equation, lhs)],
        reduction,
        measurement,
    })
}

// "Next, we calculate ..." can open a step in the derivation. Keep
// directives about the next line, answer or example out of this grammar.
fn calculation_step(lower: &str, next: &str) -> bool {
    let (before, rest) = lower.split_at(super::pos(lower, next));
    // In synthetic division "next" can refer to a coefficient. Require
    // the operation, the object, and the start of a calculation.
    if before
        .strip_suffix("add the ")
        .is_some_and(|s| !s.ends_with(char::is_alphabetic))
        && let Some(after) = rest.strip_prefix("next coefficient:")
    {
        let math = after.trim_start();
        return math.is_empty() || math.starts_with(r"\(") || math.starts_with(r"\[");
    }
    let before = before.trim_end_matches([' ', '\t']);
    if !before.is_empty() && !before.ends_with('\n') {
        return false;
    }
    let Some(step) = rest.strip_prefix("next, ") else {
        return false;
    };
    if let Some(noun) = step.strip_prefix("we need the ") {
        return [
            "equation ",
            "interval ",
            "dot product ",
            "value of ",
            "coefficient of ",
            "sum of ",
            "slope of ",
            "area of ",
            "derivative of ",
        ]
        .iter()
        .any(|word| noun.starts_with(word));
    }
    let step = step
        .strip_prefix("we need to ")
        .or_else(|| step.strip_prefix("we "))
        .unwrap_or(step);
    let Some((verb, object)) = step.split_once(' ') else {
        return false;
    };
    !object.is_empty()
        && !object.starts_with(char::is_whitespace)
        && [
            "calculate",
            "compute",
            "compare",
            "distribute",
            "cross-multiply",
            "find",
            "solve",
            "evaluate",
            "expand",
            "simplify",
            "determine",
            "use",
            "substitute",
            "multiply",
            "divide",
            "express",
            "apply",
            "consider",
            "check",
            "convert",
            "square",
            "differentiate",
            "integrate",
            "factor",
            "combine",
            "subtract",
            "add",
            "equate",
            "rewrite",
            "rearrange",
            "recall",
            "isolate",
            "take",
            "complete",
            "verify",
            "recognize",
            "observe",
            "note",
        ]
        .contains(&verb)
}

// A complete rule about two vectors is local to its own sentence. Match
// both clauses, without interpreting an open condition on the submission
// as a step in the work. This does not check the derivation of the result.
fn vector_rule(before: &str, after: &str) -> bool {
    let boundary = |s: &str| {
        let lead = s.trim_end_matches([' ', '\t']);
        lead.is_empty()
            || lead.ends_with(['.', '\n'])
            || lead.ends_with("the fact that")
            || lead.ends_with("the property that")
    };
    let Some((clause, rest)) =
        after[..after.floor_char_boundary(after.len().min(128))].split_once('.')
    else {
        return false;
    };
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return false;
    }
    let condition = |relation: &str| {
        if before.strip_suffix(relation).is_some_and(boundary) {
            return Some(clause);
        }
        if !boundary(before) {
            return None;
        }
        let consequence = clause
            .strip_prefix(relation.trim_end())?
            .strip_prefix(", ")?;
        Some(consequence.strip_prefix("then ").unwrap_or(consequence))
    };
    [
        (
            "two vectors are perpendicular ",
            "their dot product is zero",
        ),
        ("two vectors are orthogonal ", "their dot product is zero"),
        (
            "two vectors are parallel ",
            "one is a scalar multiple of the other",
        ),
        (
            "two vectors are parallel ",
            "one must be a scalar multiple of the other",
        ),
    ]
    .iter()
    .any(|(a, b)| condition(a) == Some(*b))
}

// A domain condition on f(x) can precede a separate request for f(n).
// Close the formula and the request before allowing more work. A condition
// on the requested result itself still prevents a decision.
fn local_definition(before: &str, after: &str, subject: &str) -> Option<bool> {
    if !before.ends_with(". ") && !before.ends_with(", and ") {
        return None;
    }
    let (name, arg) = subject.split_once('(')?;
    let n = arg.strip_suffix(')')?;
    let n = n.strip_prefix('-').unwrap_or(n);
    if !matches!(name.as_bytes(), [b'a'..=b'z'])
        || n.is_empty()
        || !n.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let tail = &after[..after.floor_char_boundary(after.len().min(512))];
    let (domain, tail) = tail.strip_prefix(r" \(")?.split_once(r"\), \(")?;
    let (formula, tail) = tail.split_once(r"\)")?;
    let (lhs, rhs) = formula.split_once('=')?;
    let variable = lhs
        .trim()
        .strip_prefix(name)?
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let sign = domain
        .trim()
        .strip_prefix(variable)?
        .trim()
        .strip_suffix('0')?
        .trim_end();
    if !matches!(variable.as_bytes(), [b'a'..=b'z'])
        || variable == name
        || !matches!(
            sign,
            ">" | "<" | "≥" | "≤" | r"\ge" | r"\le" | r"\geq" | r"\leq"
        )
        || !field(rhs.trim())
        || !rhs.contains(variable)
    {
        return None;
    }
    let request = tail
        .strip_prefix(". We need to find ")
        .or_else(|| tail.strip_prefix(", we need to find "))?;
    let (query, rest) = request
        .strip_prefix("the value of ")
        .unwrap_or(request)
        .strip_prefix(r"\(")?
        .split_once(r"\).")?;
    Some(same_subject(query, subject) && rest.starts_with(char::is_whitespace))
}

// A pair of equations in the givens is distinct from a pair of proposed
// answers. Both sides must be complete. Never admit a direct assignment
// to the submitted quantity here, even on the second row of a display.
fn equation_pair(first: &str, second: &str, subject: &str) -> bool {
    use super::calculation::possible_binding;
    fn left<'a>(equation: &'a str, subject: &str) -> Option<&'a str> {
        let (lhs, rhs) = equation.split_once('=')?;
        let (lhs, rhs) = (lhs.trim(), rhs.trim());
        (lhs.contains(|c: char| c.is_ascii_alphabetic())
            && field(lhs)
            && field(rhs)
            && !possible_binding(lhs, subject)
            && !possible_binding(rhs, subject))
        .then_some(lhs)
    }
    let subject = subject.to_ascii_lowercase();
    matches!((left(first, &subject), left(second, &subject)), (Some(a), Some(b)) if !possible_binding(a, b))
}

fn given_pair(after: &str, subject: &str) -> Option<bool> {
    let tail = after
        .strip_prefix(" conditions")
        .unwrap_or(after)
        .strip_prefix(':')?;
    let text = tail.trim_start();
    let pair = if text.starts_with(r"\(") {
        text.split_once(r"\).")?
            .0
            .strip_prefix(r"\(")?
            .split_once(r"\) and \(")?
    } else {
        let mut rows = text.lines();
        let (one, two) = (rows.next()?, rows.next()?.trim());
        if rows.next().is_some_and(|s| !s.trim().is_empty()) {
            return None;
        }
        let (a, b) = if one.starts_with("- ") {
            ("- ", "- ")
        } else {
            ("1. ", "2. ")
        };
        (
            super::approximation::inline_math(one.strip_prefix(a)?)?,
            super::approximation::inline_math(two.strip_prefix(b)?)?,
        )
    };
    Some(equation_pair(pair.0, pair.1, subject))
}

// "cases" is also a LaTeX environment. Only allow it as a complete
// two-equation system, with a matching opening and closing command.
fn simultaneous(before: &str, after: &str, subject: &str) -> Option<bool> {
    let after = after.strip_prefix('}')?;
    let (lead, equations, end) = if let Some(lead) = before.strip_suffix(r"\begin{") {
        let (body, end) = after.split_once(r"\end{cases}")?;
        (lead, body, end)
    } else {
        let (lead, body) = before
            .strip_suffix(r"\end{")?
            .rsplit_once(r"\begin{cases}")?;
        (lead, body, after)
    };
    let heading = lead
        .trim_end()
        .strip_suffix(r"\[")?
        .trim_end()
        .lines()
        .next_back()?;
    if !heading.ends_with(':')
        || !heading.contains("equations")
        || !end.trim_start().starts_with(r"\]")
        || equations.matches(r"\\").count() != 1
    {
        return None;
    }
    let (a, b) = equations.split_once(r"\\")?;
    Some(equation_pair(a, b, subject))
}

// A method or the name of a mathematical object can contain a word that
// otherwise marks a different answer or subproblem. Match both sides of the
// phrase. In particular, "part II" and "the following answer" stay ambiguous.
#[inline]
fn calculation_phrase(lower: &str, word: &str, subject: &str) -> bool {
    if !matches!(
        word,
        "part" | "parts" | "other" | "following" | "result" | "when" | "if" | "cases"
    ) {
        return false;
    }
    let (before, tail) = lower.split_at(super::pos(lower, word));
    let after = &tail[word.len()..];
    match word {
        "cases" => {
            let lead = &before[before.ceil_char_boundary(before.len().saturating_sub(768))..];
            let rest = &after[..after.floor_char_boundary(after.len().min(768))];
            simultaneous(lead, rest, subject) == Some(true)
        }
        "if" | "when" => after
            .strip_prefix(' ')
            .is_some_and(|tail| vector_rule(before, tail)),
        "part" | "parts" => {
            if word == "part"
                && (before.ends_with("we use the first ") || before.ends_with("we use the second "))
                && let Some(expression) = after
                    .strip_prefix(r" of the piecewise function: \(")
                    .or_else(|| after.strip_prefix(r" of the function: \("))
                && let Some((formula, _)) = expression
                    [..expression.floor_char_boundary(expression.len().min(256))]
                    .split_once(r"\).")
            {
                return match formula.split_once('=') {
                    Some((lhs, rhs)) => {
                        matches!(
                            lhs.trim().as_bytes(),
                            [b'a'..=b'z', b'(', b'a'..=b'z', b')']
                        ) && field(rhs.trim())
                    }
                    None => field(formula.trim()),
                };
            }
            binding::mathematical_part(lower, word)
                && (after.starts_with(['.', ',', ':'])
                    || after.starts_with("**:")
                    || [
                        " of ",
                        " and ",
                        " equal to ",
                        " is ",
                        " are ",
                        " equation:",
                        " on the left side ",
                        " on the right side ",
                        " must be ",
                        " equals ",
                        r" \(",
                        " $",
                    ]
                    .iter()
                    .any(|s| after.starts_with(s)))
        }
        "other" => {
            [
                "perpendicular to each ",
                "parallel to each ",
                "equal to each ",
                "multiples of each ",
                "multiple of the ",
            ]
            .iter()
            .any(|s| before.ends_with(s))
                && after.starts_with(['.', ',', ':', ';'])
        }
        "following" => {
            if before.ends_with("we know the ") {
                let rest = &after[..after.floor_char_boundary(after.len().min(512))];
                if given_pair(rest, subject) == Some(true) {
                    return true;
                }
            }
            before.ends_with("the ")
                && [
                    " equation:",
                    " equations:",
                    " system of equations:",
                    " properties:",
                    " sums:",
                    " formula:",
                    " relation:",
                    " identity:",
                ]
                .iter()
                .any(|s| after.starts_with(s))
        }
        "result" => {
            ((before.ends_with("substituting this ") || before.ends_with("substitute this "))
                && after.starts_with(" into "))
                || (before.ends_with("the ") && after.starts_with(" of the scalar multiplication"))
                || (before.ends_with("for the ")
                    && after.starts_with(" to be a real number, the imaginary part must be zero:"))
                || (matches!(before.strip_suffix("as a "),Some(s) if s.is_empty() || s.ends_with(['\n',' ']))
                    && after.starts_with(", "))
        }
        _ => false,
    }
}

fn calculation_word(before: &str, word: &str, after: &str) -> bool {
    if word != "By" {
        return super::choices::article(before.trim_end(), word, after);
    }
    let Some(tail) = after.strip_prefix(' ') else {
        return false;
    };
    tail.split_ascii_whitespace()
        .next()
        .is_some_and(|s| s.ends_with("ing"))
        || [
            "induction,",
            "definition,",
            "the definition of ",
            "the symmetry of ",
        ]
        .iter()
        .any(|phrase| tail.starts_with(phrase))
}

fn clear_work(work: &str, labels: u32, subject: &str, result: &str) -> bool {
    let end = work.trim_end();
    let intro = end.lines().next_back().unwrap_or("").trim();
    if (!intro.is_empty()
        && !end.ends_with([':', ',', '.', ']'])
        && !end.ends_with(":**")
        && ![", leading to", " leading to", ", so", ", and thus"]
            .iter()
            .any(|lead| {
                end.strip_suffix(lead)
                    .is_some_and(|s| s.ends_with(r"\)") || s.ends_with(r"\]") || s.ends_with('$'))
            })
        && intro != "-"
        && ![
            " find",
            " find that",
            " obtain",
            " get",
            " gives",
            " yields",
            " then",
            " have",
        ]
        .iter()
        .any(|s| end.ends_with(s)))
        || super::has_code_mark(work)
        || memchr::memchr2(b'?', b'"', work.as_bytes()).is_some()
        || (!work.is_ascii() && work.contains(['“', '”', '≈']))
        || work.lines().any(binding::part_heading)
    {
        return false;
    }
    let lower = work.to_ascii_lowercase();
    ![
        "the value is",
        "the final value is",
        "the earlier value ",
        "the previous value ",
        "the final result is",
        "the correct",
        "is correct",
        "is right",
        "the solution is",
        "given that:",
    ]
    .iter()
    .any(|s| lower.contains(s))
        && !super::any_word(&lower, true, |word| {
            let at = super::pos(&lower, word);
            let end = at + word.len();
            let source = &work.as_bytes()[at..end];
            let first = source[0];
            if source.len() == 1 && !first.is_ascii_uppercase() {
                return false;
            }
            if (word == "next" && calculation_step(&lower, word))
                || calculation_phrase(&lower, word, subject)
                || (word == "when"
                    && local_definition(&work[..at], &work[end..], subject) == Some(true))
            {
                return false;
            }
            let label = first.is_ascii_uppercase()
                && labels & (1 << (first - b'A')) != 0
                && (source.len() <= 2 || !source[1..].iter().all(u8::is_ascii_lowercase))
                && !calculation_word(&work[..at], &work[at..end], &work[end..]);
            label
                || source[1..]
                    .iter()
                    .any(|&c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
                || disclaims_answer(word)
                || option_review::qualified(word)
                || binding::uncertain_result(word)
                || binding::disowns_calculation(&lower, word)
                || matches!(
                    word,
                    "case"
                        | "try"
                        | "trying"
                        | "under"
                        | "hypothesis"
                        | "assumption"
                        | "question"
                        | "sample"
                        | "think"
                        | "error"
                        | "bad"
                        | "unrelated"
                        | "incorrectly"
                        | "denied"
                        | "dismiss"
                        | "alternatively"
                        | "neither"
                        | "no"
                        | "ans"
                        | "possibilities"
                        | "other"
                        | "reply"
                        | "test"
                        | "result"
                        | "demonstration"
                        | "cases"
                        | "part"
                        | "parts"
                        | "answer"
                        | "answers"
                        | "option"
                        | "options"
                        | "choice"
                        | "choices"
                        | "select"
                        | "selected"
                        | "pick"
                        | "picked"
                        | "submit"
                        | "omit"
                        | "avoid"
                        | "conditional"
                        | "otherwise"
                        | "provided"
                        | "retracted"
                        | "approximately"
                        | "rounded"
                        | "likely"
                        | "would"
                        | "next"
                        | "following"
                        | "possible"
                )
        })
        && !competing_assignment(work, &lower, subject, Some(result))
}
