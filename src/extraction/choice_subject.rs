//! Match the subject in a choice conclusion to a quantity named in the work.
use super::{
    calculation::{earlier_value, same_subject},
    without_connector,
};

// The bars belong to the computed quantity. A value of z alone cannot
// establish a modulus. Preserve the contents of the bars, including vector
// accents, and check earlier assignments in both delimiter styles.
fn magnitude_inner(lhs: &str) -> Option<&str> {
    let inner = lhs
        .strip_prefix('|')
        .and_then(|s| s.strip_suffix('|'))
        .or_else(|| lhs.strip_prefix(r"\left|")?.strip_suffix(r"\right|"))?
        .trim();
    (!inner.is_empty() && !inner.contains('|') && !inner.ends_with(r"\right")).then_some(inner)
}

pub(super) fn magnitude<'a>(line: &str, equation: &'a str) -> Option<&'a str> {
    let lhs = equation.split_once('=')?.0.trim();
    let inner = magnitude_inner(lhs)?;
    let phrase = without_connector(line.trim()).strip_suffix(" is")?;
    let name = super::after_lead(
        phrase,
        &[
            "the magnitude of",
            "the modulus of",
            "the absolute value of",
        ],
    )?;
    let name = name
        .strip_prefix("the complex number ")
        .or_else(|| name.strip_prefix("the vector "))
        .or_else(|| name.strip_prefix("vector "))
        .unwrap_or(name);
    same_subject(inline_subject(name)?, inner).then_some(lhs)
}

// Use the same checks for "the value of |z|" and "the modulus of z".
pub(super) fn consistent_magnitude(lhs: &str, rhs: &str, work: &str) -> bool {
    let Some(inner) = magnitude_inner(lhs) else {
        return false;
    };
    if rhs.rsplit('=').next().is_none_or(|n| n.contains('-')) {
        return false;
    }
    let lower = work.to_ascii_lowercase();
    // An explanation of the formula and separate magnitudes of the
    // operands can occur before computing a magnitude of their sum.
    if ["modulus", "magnitude", "absolute value"]
        .iter()
        .any(|word| {
            lower.match_indices(word).any(|(i, _)| {
                let start = i + word.len();
                let tail = &lower[start..];
                if super::calculation::numeric_predicate(tail, true) {
                    return true;
                }
                let Some(object) = tail.strip_prefix(" of ") else {
                    return false;
                };
                let object = &object[..object.floor_char_boundary(object.len().min(512))];
                let object = object.split(['.', '\n']).next().unwrap_or("");
                [" is ", " equals "].iter().any(|verb| {
                    let Some((name, _)) = object.split_once(verb) else {
                        return false;
                    };
                    if !super::calculation::numeric_predicate(&object[name.len()..], true) {
                        return false;
                    }
                    let raw = &work[start + 4..start + 4 + name.len()];
                    inline_subject(raw).is_none_or(|s| same_subject(s, inner))
                })
            })
        })
    {
        return false;
    }
    if work.contains('|') {
        let other = if lhs.starts_with('|') {
            format!(r"\left|{inner}\right|")
        } else {
            format!("|{inner}|")
        };
        if earlier_value(work, &lower, &other) {
            return false;
        }
    }
    true
}

// A computed quantity helps distinguish a label from a variable only
// if the stated number is possible for the named object.
#[derive(Clone, Copy)]
pub(super) enum Measurement {
    Nonnegative,
    EllipseEccentricity,
    HyperbolaEccentricity,
}

// Distinguish a name, a formula such as e=c/a and a second value.
// A label for the object can intervene before the predicate. A colon
// may put the earlier value on its own line.
fn stated_value(text: &str, lower: &str, symbol: &str) -> bool {
    let lead = lower.trim_start_matches([' ', '\t', '*']);
    let formula = super::after_lead(lead, &["is given by"]);
    if lead.starts_with(['=', '≈']) {
        return true;
    }
    let value = if let Some(value) = formula {
        super::after_lead(value, &["the formula"]).unwrap_or(value)
    } else if let Some(rest) = super::calculation::value_verb(lead)
        && rest.starts_with(char::is_whitespace)
    {
        return true;
    } else {
        let label = super::calculation::value_verb(lead).unwrap_or(lead);
        label.strip_prefix(':').unwrap_or(lead).trim_start()
    };
    let value = &text[super::pos(lower, value)..];
    if let Some((math, _)) = math_start(value) {
        if let Some((head, _)) = math.split_once('=') {
            // A prior assignment to this symbol is checked independently.
            return head.trim() != symbol;
        }
        // A coefficient in a symbolic definition is not a second
        // answer. Keep only formulas with an explicit variable or a
        // named factor, such as (1/3) * base area * height.
        return formula.is_none()
            || !math
                .split(|c: char| !c.is_ascii_alphabetic())
                .any(|word| word.len() == 1 || matches!(word, "dy" | "dx" | "height" | "area"));
    }
    let first = value.trim_start_matches(['(', '[', '-', '+', '−', ' ', '*']);
    first.starts_with(|c: char| c.is_ascii_digit()) || first.starts_with(['\\', '$'])
}

fn math_start(text: &str) -> Option<(&str, &str)> {
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]
        .into_iter()
        .find_map(|(open, close)| text.strip_prefix(open)?.split_once(close))
}

// A prose description needs two independent links in the work. The writer
// must explicitly name the quantity's symbol and identify the same object.
// Neither a conventional variable name nor the boxed letter supplies a link.
pub(super) fn described<'a>(
    line: &str,
    equation: &'a str,
    work: &str,
) -> Option<(&'a str, Option<Measurement>)> {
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
        let tail = &work[pos + name.len()..];
        if tail.starts_with(char::is_alphabetic) {
            continue;
        }
        let tail = tail.trim_start_matches([' ', '\t']);
        let rest = if tail.starts_with(r"\(") || tail.starts_with('$') {
            let (variable, rest) = math_start(tail)?;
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
            let end = end.trim_start_matches([' ', '\t']);
            // A single capital or a coordinate equation can identify
            // the object before its measure is stated. Keep checking
            // the following predicate, regardless of that annotation.
            if let Some((label, rest)) = math_start(end)
                && (matches!(label.trim().as_bytes(), [b'A'..=b'Z'])
                    || name == "eccentricity"
                        && label.split_once('=').is_some_and(|(lhs, rhs)| {
                            !rhs.trim().is_empty()
                                && !rhs.contains('=')
                                && lhs.contains("x^2")
                                && lhs.contains("y^2")
                        }))
            {
                rest
            } else if let [b'A'..=b'Z', b' ', ..] = end.as_bytes() {
                &end[1..]
            } else {
                end
            }
        } else {
            rest
        };
        let lower_end = &lower[super::pos(work, end)..];
        if stated_value(end, lower_end, symbol) {
            return None;
        }
    }
    let measurement = match (name, object) {
        ("eccentricity", "ellipse") => Some(Measurement::EllipseEccentricity),
        ("eccentricity", "hyperbola") => Some(Measurement::HyperbolaEccentricity),
        ("slope" | "common ratio" | "common difference", _) => None,
        _ => Some(Measurement::Nonnegative),
    };
    (defined && identified).then_some((symbol, measurement))
}

// The index is evidence supplied by the writer, independently of the label.
// S_n denotes a partial sum, while a_n denotes a single term. A different
// letter for a term must be repeated explicitly in the conclusion.
pub(super) fn indexed<'a>(line: &str, equation: &'a str, work: &str) -> Option<&'a str> {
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

pub(super) fn named(line: &str) -> Option<&str> {
    named_quantity(line).map(|(subject, _)| subject)
}

fn named_quantity(line: &str) -> Option<(&str, &'static str)> {
    let line = without_connector(line.trim())
        .strip_suffix(" is")?
        .trim_end();
    let (name, body) = line.split_at(line.find(['\\', '$'])?);
    if !name.ends_with(' ') || name.contains(':') {
        return None;
    }
    let subject = inline_subject(body)?;
    let name = super::after_lead(name, &["the"])?;
    if name.eq_ignore_ascii_case("value of") {
        return Some((subject, ""));
    }
    let property = super::after_lead(name, &["value of the"]).unwrap_or(name);
    let noun = match name {
        "sum of" if subject.contains('+') => "sum",
        "result of" => "result",
        _ => [
            "real number",
            "parameter",
            "coefficient",
            "common difference",
            "common ratio",
            "constant",
            "expression",
            "algebraic expression",
            "sum",
            "product",
            "index",
        ]
        .into_iter()
        .find(|item| property.eq_ignore_ascii_case(item))?,
    };
    Some((subject, noun))
}

// For "the product \(ab\)" require the entire expression on the left,
// and check for earlier values even if they give only the noun.
pub(super) fn calculated<'a>(line: &'a str, work: &str) -> Option<&'a str> {
    let (subject, noun) = named_quantity(line)?;
    if noun.is_empty() {
        return Some(subject);
    }
    let lower = work.to_ascii_lowercase();
    let noun = noun.strip_prefix("algebraic ").unwrap_or(noun);
    for (n, (at, _)) in lower.match_indices(noun).enumerate() {
        let tail = &lower[at + noun.len()..];
        let context = &tail[..tail.floor_char_boundary(tail.len().min(256))];
        let phrase = context.split(['.', '\n']).next().unwrap_or("");
        if n >= 32
            || super::calculation::numeric_predicate(context, true)
            || (phrase.starts_with(" of ")
                && [
                    " is ",
                    " was ",
                    " equals ",
                    " has value ",
                    " has the value ",
                ]
                .iter()
                .any(|verb| phrase.contains(verb)))
        {
            return None;
        }
    }
    Some(subject)
}

// Callers check the entire matching calculation with calculation::field.
fn inline_subject(body: &str) -> Option<&str> {
    body.strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| body.strip_prefix('$')?.strip_suffix('$'))
        .map(str::trim)
}
