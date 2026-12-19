//! Distinguish a multiple-choice label from an algebraic symbol. A quantity
//! heading alone is ambiguous. Require the submission to have already given
//! that very subject a closed numerical result in the preceding math span.
use super::{binding, choices, disclaims_answer, option_review, without_connector};
use crate::Domain;

pub(super) fn confirms(prior: &str, line: &str, answer: &str, domain: &Domain) -> bool {
    let Domain::Choices(labels) = domain else {
        return false;
    };
    let [b @ b'A'..=b'Z'] = *answer.trim().as_bytes() else {
        return false;
    };
    if labels & (1 << (b - b'A')) == 0 || line.len() > 256 || prior.len() > 16_384 {
        return false;
    }
    let named = quantity(line);
    if named.is_none() && !line.contains("term") && !line.contains(" of the ") {
        return false;
    }
    let Some((work, equation)) = terminal_math(prior) else {
        return false;
    };
    let Some(subject) = named
        .or_else(|| indexed_subject(line, equation, work))
        .or_else(|| described_subject(line, equation, work))
    else {
        return false;
    };
    let Some((lhs, rhs)) = derived_equation(equation, subject) else {
        return false;
    };
    if !same_subject(lhs, subject)
        || !field(subject)
        || (lhs.trim() != subject && !field(lhs.trim()))
        || !subject.contains(|c: char| c.is_ascii_alphabetic())
        || !numeric_result(rhs)
    {
        return false;
    }
    // The label must not have a competing use as a variable, a point, a
    // choice discussed in the work or a selection in an earlier answer.
    !equation
        .bytes()
        .any(|c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
        && clear_work(
            work,
            *labels,
            subject,
            rhs.rsplit('=').next().unwrap_or("").trim(),
        )
}

// A prose description needs two independent links in the work. The writer
// must explicitly name the quantity's symbol and identify the same object.
// Neither a conventional variable name nor the boxed letter supplies a link.
fn described_subject<'a>(line: &str, equation: &'a str, work: &str) -> Option<&'a str> {
    let line = without_connector(line.trim()).strip_suffix(" is")?;
    let (name, object) = super::after_lead(line, &["the"])?.split_once(" of the ")?;
    if !matches!(
        (name, object),
        ("eccentricity", "hyperbola" | "ellipse")
            | (
                "surface area" | "volume",
                "sphere" | "cylinder" | "cone" | "pyramid" | "prism"
            )
            | (
                "height",
                "cylinder" | "cone" | "pyramid" | "prism" | "triangle"
            )
            | ("radius" | "diameter", "circle" | "sphere")
            | ("perimeter", "triangle" | "square")
            | ("slope", "line")
            | ("common ratio" | "common difference", "sequence")
    ) {
        return None;
    }
    let symbol = equation.split_once('=')?.0.trim();
    if !matches!(symbol.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z']) {
        return None;
    }
    let lower = work.to_ascii_lowercase();
    if name == "eccentricity" && lower.contains("ellipse") && lower.contains("hyperbola") {
        return None;
    }
    let mut defined = false;
    let mut identified = false;
    for (n, (pos, _)) in lower.match_indices(name).enumerate() {
        if n >= 32 {
            return None;
        }
        if lower[..pos].ends_with(char::is_alphabetic) {
            continue;
        }
        let Some(tail) = work[pos + name.len()..].strip_prefix(' ') else {
            continue;
        };
        let rest = if let Some(math) = tail.strip_prefix(r"\(") {
            let (variable, rest) = math.split_once(r"\)")?;
            if variable.trim() != symbol {
                return None;
            }
            defined = true;
            rest.trim_start()
        } else {
            tail
        };
        let end = if let Some(rest) = rest.strip_prefix("of ") {
            let noun = ["the ", "a ", "an "]
                .iter()
                .find_map(|article| rest.strip_prefix(article))?;
            let end = noun.strip_prefix(object)?;
            if end.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '\'')) {
                return None;
            }
            identified = true;
            end.trim_start()
        } else {
            rest
        };
        if end.starts_with(['=', '≈'])
            || end.starts_with("equals ")
            || (end.starts_with("is ") && !end.starts_with("is given by"))
        {
            return None;
        }
    }
    (defined && identified).then_some(symbol)
}

// The index is evidence supplied by the writer, independently of the label.
// S_n denotes a partial sum, while a_n denotes a single term. A different
// letter for a term must be repeated explicitly in the conclusion.
fn indexed_subject<'a>(line: &str, equation: &'a str, work: &str) -> Option<&'a str> {
    let symbol = equation.split_once('=')?.0.trim();
    let (name, subscript) = symbol.split_once('_')?;
    let digits = match subscript.as_bytes() {
        [b'1'..=b'9'] => subscript,
        _ => subscript.strip_prefix('{')?.strip_suffix('}')?,
    };
    if digits.len() > 4 || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = digits.parse::<usize>().ok()?;
    let line = without_connector(line.trim()).strip_suffix(" is")?;
    let stem = super::after_lead(line, &["the"])?;
    let (count, tail) = if name == "S" {
        let (count, words) = stem.strip_prefix("sum of the first ")?.split_once(' ')?;
        (count, words.strip_prefix("terms")?)
    } else if matches!(name, "a" | "b" | "u" | "t") {
        let (count, words) = stem.split_once(' ')?;
        (count, words.strip_prefix("term")?)
    } else {
        return None;
    };
    if !index_agrees(count, digits, n, name == "S") {
        return None;
    }
    if matches!(tail, "" | " of the sequence") {
        if !matches!(name, "a" | "S") {
            return None;
        }
    } else {
        let field = tail
            .strip_prefix(", ")
            .and_then(|s| s.strip_suffix(','))
            .or_else(|| tail.strip_prefix(' '))?;
        if !same_subject(super::approximation::inline_math(field)?, symbol) {
            return None;
        }
    }
    // The same position can be named earlier in words or in digits.
    // Do not merge different sequences or override an earlier prose value.
    let lower = work.to_ascii_lowercase();
    let noun = if name == "S" { " terms" } else { " term" };
    for (i, (at, _)) in lower.match_indices(noun).enumerate() {
        if i >= 64 {
            return None;
        }
        let rest = &work[at + noun.len()..];
        let ordinal = lower[..at]
            .split_ascii_whitespace()
            .next_back()
            .unwrap_or("");
        if rest.starts_with(char::is_alphabetic) || !index_agrees(ordinal, digits, n, name == "S") {
            continue;
        }
        let rest = rest.trim_start_matches([' ', '\t', ',']);
        let rest = if let Some((math, close)) = rest
            .strip_prefix(r"\(")
            .map(|s| (s, r"\)"))
            .or_else(|| rest.strip_prefix('$').map(|s| (s, "$")))
        {
            let (label, tail) = math.split_once(close)?;
            if !(same_subject(label, symbol) || name == "S" && partial_sum(label, n)) {
                return None;
            }
            tail.trim_start_matches([' ', '\t', ','])
        } else {
            rest
        };
        let rest = rest.strip_prefix("of the sequence ").unwrap_or(rest);
        if rest.starts_with('=')
            || rest.starts_with("equals ")
            || rest.strip_prefix("is ").is_some_and(|r| {
                r.starts_with(|c: char| {
                    c.is_ascii_digit() || matches!(c, '\\' | '$' | '+' | '-' | '−')
                })
            })
        {
            return None;
        }
    }
    // A one-digit TeX subscript can also be written with braces.
    if n < 10 && work.contains('_') {
        let other = if subscript == digits {
            format!("{name}_{{{digits}}}")
        } else {
            format!("{name}_{digits}")
        };
        if earlier_value(work, &lower, &other) {
            return None;
        }
    }
    Some(symbol)
}

// A description of S_n can spell out its summands in place of the name.
// Require the same index range, including the last term after an ellipsis.
fn partial_sum(label: &str, n: usize) -> bool {
    if label.len() > 256 {
        return false;
    }
    let compact = label.split_whitespace().collect::<String>();
    if let Some(tail) = compact.strip_prefix(r"\sum_{") {
        let Some((index, _)) = tail.split_once('=') else {
            return false;
        };
        return matches!(index.as_bytes(), [b'a'..=b'z'])
            && tail == format!("{index}=1}}^{{{n}}}a_{index}");
    }
    let mut next = 1;
    for term in compact.split('+') {
        if matches!(term, r"\cdots" | r"\ldots") && next >= 3 && next < n {
            next = n;
        } else if same_term(term, next) {
            next += 1;
        } else {
            return false;
        }
    }
    next == n + 1
}

fn same_term(term: &str, n: usize) -> bool {
    let Some(index) = term.strip_prefix("a_") else {
        return false;
    };
    let digits = match index.as_bytes() {
        [b'1'..=b'9'] => index,
        _ => index
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(""),
    };
    !digits.starts_with(['0', '+']) && digits.parse::<usize>() == Ok(n)
}

fn index_agrees(word: &str, digits: &str, n: usize, sum: bool) -> bool {
    let small = [
        ("one", "first"),
        ("two", "second"),
        ("three", "third"),
        ("four", "fourth"),
        ("five", "fifth"),
        ("six", "sixth"),
        ("seven", "seventh"),
        ("eight", "eighth"),
        ("nine", "ninth"),
        ("ten", "tenth"),
        ("eleven", "eleventh"),
        ("twelve", "twelfth"),
    ];
    if let Some(&(cardinal, ordinal)) = small.get(n - 1)
        && word == if sum { cardinal } else { ordinal }
    {
        return true;
    }
    let suffix = match (sum, n % 100, n % 10) {
        (true, _, _) => "",
        (_, 11..=13, _) => "th",
        (_, _, 1) => "st",
        (_, _, 2) => "nd",
        (_, _, 3) => "rd",
        _ => "th",
    };
    word.strip_prefix(digits) == Some(suffix)
}

pub(super) fn quantity(line: &str) -> Option<&str> {
    let line = without_connector(line.trim())
        .strip_suffix(" is")?
        .trim_end();
    let at = line.find(['\\', '$'])?;
    let (name, body) = line.split_at(at);
    if ![
        "the value of ",
        "the real number ",
        "the parameter ",
        "the coefficient ",
        "the common difference ",
        "the common ratio ",
        "the constant ",
        "the value of the expression ",
    ]
    .iter()
    .any(|heading| name.eq_ignore_ascii_case(heading))
    {
        return None;
    }
    body.strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| body.strip_prefix('$')?.strip_suffix('$'))
        .map(str::trim)
}

// An implication can finish a calculation in the same display. Consume
// every link. An arrow starting a new branch or replacing another solved
// value for the requested subject is not a single deduction.
fn derived_equation<'a>(text: &'a str, subject: &str) -> Option<(&'a str, &'a str)> {
    for arrow in [r"\implies", r"\Rightarrow", "⇒"] {
        if !text.contains(arrow) {
            continue;
        }
        let mut steps = text.split(arrow).peekable();
        for _ in 0..16 {
            let step = steps.next()?.trim();
            let (lhs, rhs) = step.split_once('=')?;
            let Some(next) = steps.peek() else {
                return Some((lhs, rhs));
            };
            if (arrow.starts_with('\\') && next.starts_with(|c: char| c.is_ascii_alphabetic()))
                || !field(lhs.trim())
                || !field(rhs.trim())
                || same_subject(lhs, subject)
            {
                return None;
            }
        }
        return None;
    }
    text.split_once('=')
}

fn terminal_math(prior: &str) -> Option<(&str, &str)> {
    let end = prior.trim_end();
    let end = end.strip_suffix('.').unwrap_or(end).trim_end();
    for (open, close) in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")] {
        if let Some(body) = end.strip_suffix(close) {
            let (work, math) = body.rsplit_once(open)?;
            if math.len() > 512 || work.ends_with('$') || math.contains(close) {
                return None;
            }
            let math = math.trim();
            return Some((work, math.strip_suffix('.').unwrap_or(math).trim_end()));
        }
    }
    None
}

fn same_subject(left: &str, right: &str) -> bool {
    let unspaced = |c: &char| !c.is_whitespace();
    left.chars()
        .filter(unspaced)
        .eq(right.chars().filter(unspaced))
}

// A suffix of the left side is not itself the quantity being assigned.
// Require both a closed math span and a complete operand before the
// operator. A list bullet or an isolated sign cannot hide an assignment.
fn compound_left(before: &str, after: &str) -> bool {
    let before = &before[before.ceil_char_boundary(before.len().saturating_sub(512))..];
    let after = &after[..after.floor_char_boundary(after.len().min(512))];
    let Some(prefix) = before
        .trim_end()
        .strip_suffix(['+', '-', '*', '/', '^', '_'])
    else {
        return false;
    };
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$", "$")]
        .into_iter()
        .any(|(open, close)| {
            let Some((_, lhs)) = prefix.rsplit_once(open) else {
                return false;
            };
            let Some((rhs, _)) = after.split_once(close) else {
                return false;
            };
            !lhs.contains(close) && !rhs.contains(open) && field(lhs.trim()) && literal(rhs.trim())
        })
}

// An earlier closed assignment to the same quantity can be a competing
// result. Do not choose between them, even if the last result looks simpler.
pub(super) fn earlier_value(work: &str, lower: &str, subject: &str) -> bool {
    competing_value(work, lower, subject, None)
}

fn competing_value(work: &str, lower: &str, subject: &str, result: Option<&str>) -> bool {
    for (at, _) in lower.match_indices("value of ") {
        let start = at + "value of ".len();
        let tail = &lower[start..];
        let Some(end) = tail[..tail.floor_char_boundary(tail.len().min(256))].find(" is ") else {
            continue;
        };
        let name = work[start..start + end].trim();
        let math = name
            .strip_prefix(r"\(")
            .and_then(|s| s.strip_suffix(r"\)"))
            .or_else(|| name.strip_prefix('$')?.strip_suffix('$'))
            .unwrap_or(name);
        if same_subject(math, subject) {
            return true;
        }
    }
    for (count, (at, _)) in work.match_indices('=').enumerate() {
        if count >= 128 {
            return true;
        }
        let mut left = work[..at].chars().rev().filter(|c| !c.is_whitespace());
        if !subject
            .chars()
            .rev()
            .filter(|c| !c.is_whitespace())
            .all(|c| left.next() == Some(c))
        {
            continue;
        }
        // A coefficient next to a variable is part of the left hand
        // side. For example 3x = 12 does not assign the value 12 to x.
        let rhs = work[at + 1..].trim_start();
        if let Some(prefix) = work[..at].trim_end().strip_suffix(subject)
            && ((!subject.starts_with(|ch: char| ch.is_ascii_digit())
                && prefix.ends_with(|ch: char| ch.is_ascii_digit()))
                || compound_left(prefix, rhs))
        {
            continue;
        }
        // A previously solved quantity can be used in a later calculation.
        // Only a complete math span can corroborate it. A numeric prefix,
        // another equality or a different value remains a competing claim.
        if let Some(value) = result
            && let Some(before) = work[..at].trim_end().strip_suffix(subject)
            && let Some(delimiter) = [(r"\(", r"\)"), (r"\[", r"\]"), ("$", "$")]
                .into_iter()
                .find_map(|(open, close)| before.trim_end().ends_with(open).then_some(close))
            && let Some((written, _)) =
                rhs[..rhs.floor_char_boundary(rhs.len().min(512))].split_once(delimiter)
        {
            let written = written.trim();
            if (literal(written) || monomial(written).is_some()) && same_literal(written, value) {
                continue;
            }
        }
        let rhs = rhs.split(['=', ',', ';', '\n', '$']).next().unwrap_or("");
        let end = rhs.split_once(r"\)").map_or(rhs, |(n, _)| n);
        let end = end.split_once(r"\]").map_or(end, |(n, _)| n).trim();
        let end = end.strip_suffix('.').unwrap_or(end).trim();
        if closed_constant(end) {
            return true;
        }
    }
    false
}

// Keep prime marks attached to a one-letter function call. A quotation,
// a bare apostrophe and an unfinished call cannot introduce a choice.
fn function_prime(text: &str, at: usize) -> bool {
    let Some((i, name)) = text[..at].char_indices().next_back() else {
        return false;
    };
    name.is_ascii_lowercase()
        && !text[..i].ends_with(|c: char| c.is_alphabetic() || c == '\\')
        && text[at + 1..]
            .strip_prefix('(')
            .is_some_and(|inner| !inner.trim_start().starts_with(')'))
}

// A short juxtaposition of variables in a conventional family is common
// in a calculation. Arbitrary pairs of letters would include "or" and "if".
fn variables(word: &str) -> bool {
    word.len() == 1
        || (matches!(word.len(), 2 | 3)
            && [b"abc", b"xyz", b"uvw"]
                .iter()
                .any(|group| word.bytes().all(|b| group.contains(&b))))
}

// Recognize the boundary of a calculation, without evaluating the derivation
// or mapping its numeric result to any option. No TeX prose or relation.
pub(super) fn field(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with(['*', '/', '^', '_'])
        && !text.contains("/0")
        && !text.contains("}{0}")
        && !text.ends_with('\\')
        && choices::complete_boundaries(text)
        && text.bytes().enumerate().all(|(i, c)| {
            c.is_ascii_alphanumeric()
                || c.is_ascii_whitespace()
                || br"+-*/^_(){}\|.".contains(&c)
                || c == b'\'' && function_prime(text, i)
        })
        && text.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
            if word.is_empty() {
                return true;
            }
            let at = super::pos(text, word);
            if !text[..at].ends_with('\\') {
                return variables(word);
            }
            match word {
                "lg" | "ln" | "log" | "arcsin" | "arccos" | "arctan" | "sin" | "cos" | "tan" => {
                    !text[at + word.len()..].trim().is_empty()
                }
                "frac" | "dfrac" | "tfrac" | "sqrt" | "pi" | "cdot" | "times" | "left"
                | "right" | "alpha" | "beta" | "gamma" | "delta" | "theta" | "lambda" | "mu"
                | "omega" | "phi" | "varphi" | "sigma" => true,
                _ => false,
            }
        })
}

fn fraction(value: &str) -> Option<(&str, &str)> {
    [r"\frac{", r"\dfrac{", r"\tfrac{"]
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.split_once("}{"))
}

pub(super) fn literal(value: &str) -> bool {
    let value = value.strip_prefix(['-', '+']).unwrap_or(value);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((n, d)) = fraction(value) {
        return digits(n.strip_prefix('-').unwrap_or(n))
            && digits(d)
            && d.bytes().any(|b| b != b'0');
    }
    value.split_once('.').map_or_else(
        || digits(value),
        |(whole, tail)| digits(whole) && digits(tail),
    )
}

// A calculation may repeat its value while reducing a fraction. Compare
// each literal to the final one. The fixed digit cap bounds each factor
// by 10^18 and each cross product by 10^36, inside signed 128-bit range.
fn small_ratio(literal: &str) -> Option<(i128, i128)> {
    let sign = if literal.starts_with('-') { -1 } else { 1 };
    let body = literal.strip_prefix(['-', '+']).unwrap_or(literal);
    if let Some((n, d)) = fraction(body) {
        if n.trim_start_matches('-').len() > 18 || d.len() > 18 {
            return None;
        }
        return Some((sign * n.parse::<i128>().ok()?, d.parse().ok()?));
    }
    let (whole, decimal) = body.split_once('.').unwrap_or((body, ""));
    if whole.len() + decimal.len() > 18 {
        return None;
    }
    let scale = 10_i128.pow(decimal.len() as u32);
    let tail = if decimal.is_empty() {
        0
    } else {
        decimal.parse::<i128>().ok()?
    };
    let n = whole.parse::<i128>().ok()? * scale + tail;
    Some((sign * n, scale))
}

// An explicit coefficient times one positive square root or pi can also
// be a closed result. There are no variables or arbitrary TeX macros here.
// Store a signed numerator, positive denominator, radicand and pi flag.
fn monomial(value: &str) -> Option<(i128, i128, i128, bool)> {
    let unsigned = |s: &str| {
        if s.is_empty() || s.len() > 9 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<i128>().ok().filter(|&n| n > 0)
    };
    let sign = if value.starts_with('-') { -1 } else { 1 };
    let body = value.strip_prefix(['-', '+']).unwrap_or(value);
    let (body, denominator) = fraction(body).unwrap_or((body, "1"));
    let (coefficient, atom) = body.split_at(body.find('\\')?);
    let negative = coefficient.starts_with('-');
    if negative && !value.starts_with('\\') {
        return None;
    }
    let digits = coefficient.strip_prefix('-').unwrap_or(coefficient);
    let coefficient = if digits.is_empty() {
        1
    } else {
        unsigned(digits)?
    };
    let pi = atom == r"\pi";
    let radicand = if pi {
        1
    } else {
        unsigned(atom.strip_prefix(r"\sqrt{")?.strip_suffix('}')?)?
    };
    Some((
        if negative { -sign } else { sign } * coefficient,
        unsigned(denominator)?,
        radicand,
        pi,
    ))
}

fn same_literal(first: &str, last: &str) -> bool {
    let parts = |s| {
        if literal(s) {
            small_ratio(s).map(|(n, d)| (n, d, 1, false))
        } else {
            monomial(s)
        }
    };
    let (Some((a, b, r, p)), Some((c, d, s, q))) = (parts(first), parts(last)) else {
        return false;
    };
    if p != q || a.signum() != c.signum() {
        return false;
    }
    if r == s {
        return a * d == b * c;
    }
    // Compare squared magnitudes only after checking the signs. An
    // overflow cannot confirm that two displayed values agree.
    let square = |x: i128, y| x.checked_mul(x)?.checked_mul(y);
    matches!((square(a*d,r),square(b*c,s)),(Some(x),Some(y)) if x==y)
}

pub(super) fn closed_constant(value: &str) -> bool {
    literal(value) || monomial(value).is_some()
}

fn numeric_result(rhs: &str) -> bool {
    let mut parts = rhs.rsplit('=');
    let value = parts.next().unwrap_or("").trim();
    closed_constant(value)
        && parts.all(|step| {
            let step = step.trim();
            if closed_constant(step) {
                same_literal(step, value)
            } else {
                field(step) && step.contains(|c: char| c.is_ascii_digit())
            }
        })
}

// "Next, we calculate ..." can open a step in the derivation. Keep
// directives about the next line, answer or example out of this grammar.
fn calculation_step(lower: &str, next: &str) -> bool {
    let (before, rest) = lower.split_at(super::pos(lower, next));
    let before = before.trim_end_matches([' ', '\t']);
    if !before.is_empty() && !before.ends_with('\n') {
        return false;
    }
    let Some(step) = rest.strip_prefix("next, ") else {
        return false;
    };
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
        ]
        .contains(&verb)
}

// A method or the name of a mathematical object can contain a word that
// otherwise marks a different answer or subproblem. Match both sides of the
// phrase. In particular, "part II" and "the following answer" stay ambiguous.
fn calculation_phrase(lower: &str, word: &str) -> bool {
    if !matches!(word, "part" | "parts" | "other" | "following" | "result") {
        return false;
    }
    let (before, tail) = lower.split_at(super::pos(lower, word));
    let after = &tail[word.len()..];
    match word {
        "part" | "parts" => {
            binding::mathematical_part(lower, word)
                && (after.starts_with(['.', ','])
                    || [
                        " of ",
                        " and ",
                        " is ",
                        " are ",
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
            before.ends_with("the ")
                && [
                    " equation:",
                    " equations:",
                    " system of equations:",
                    " properties:",
                    " formula:",
                    " relation:",
                    " identity:",
                ]
                .iter()
                .any(|s| after.starts_with(s))
        }
        "result" => {
            (before.ends_with("substituting this ") && after.starts_with(" into "))
                || (matches!(before.strip_suffix("as a "),Some(s) if s.is_empty() || s.ends_with(['\n',' ']))
                    && after.starts_with(", "))
        }
        _ => false,
    }
}

fn clear_work(work: &str, labels: u32, subject: &str, result: &str) -> bool {
    let end = work.trim_end();
    let intro = end.lines().next_back().unwrap_or("").trim();
    if (!intro.is_empty()
        && !end.ends_with([':', ',', '.', ']'])
        && !end.ends_with(":**")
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
        || work.contains(['~', '?', '"', '“', '”', '≈', '\u{60}'])
        || work.lines().any(binding::part_heading)
    {
        return false;
    }
    let lower = work.to_ascii_lowercase();
    !competing_value(work, &lower, subject, Some(result))
        && ![
            "the value is",
            "the correct",
            "is correct",
            "is right",
            "the solution is",
            "given that:",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !lower
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|word| {
                if word.is_empty()
                    || (word == "next" && calculation_step(&lower, word))
                    || calculation_phrase(&lower, word)
                {
                    return false;
                }
                let source = &work.as_bytes()[super::pos(&lower, word)..][..word.len()];
                let first = source[0];
                let label = first.is_ascii_uppercase()
                    && labels & (1 << (first - b'A')) != 0
                    && (source.len() <= 2 || !source[1..].iter().all(u8::is_ascii_lowercase))
                    && !(source == b"By"
                        && lower[super::pos(&lower, word) + 2..]
                            .strip_prefix(' ')
                            .and_then(|tail| tail.split_ascii_whitespace().next())
                            .is_some_and(|s| s.ends_with("ing")));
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
}
