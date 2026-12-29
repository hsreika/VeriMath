//! Bind a measurement in a choice conclusion to one quantity and
//! one object before using the calculation as evidence of a label.
use crate::extraction::{after_lead, calculation, without_connector};

// A computed quantity helps distinguish a label from a variable only
// if the stated number is possible for the named object.
#[derive(Clone, Copy)]
pub(in crate::extraction) enum Measurement {
    Nonnegative,
    EllipseEccentricity,
    HyperbolaEccentricity,
}

// Distinguish a name, a formula such as e=c/a and a second value.
// A label for the object can intervene before the predicate. A colon
// may put the earlier value on its own line.
fn stated_value(text: &str, lower: &str, symbol: &str) -> bool {
    let lead = lower.trim_start_matches([' ', '\t', '*']);
    let formula = after_lead(lead, &["is given by"]);
    if lead.starts_with(['=', '≈']) {
        return true;
    }
    let value = if let Some(value) = formula {
        after_lead(value, &["the formula"]).unwrap_or(value)
    } else if let Some(rest) = calculation::value_verb(lead)
        && rest.starts_with(char::is_whitespace)
    {
        return true;
    } else {
        let label = calculation::value_verb(lead).unwrap_or(lead);
        label.strip_prefix(':').unwrap_or(lead).trim_start()
    };
    let value = &text[crate::extraction::pos(lower, value)..];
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

// An adjacent math label cannot be erased. Recognize a single capital
// or a complete axis-aligned conic in standard form. The equation is
// only a name for matching repeated mentions, never a source of values.
fn conic_label(label: &str, object: &str) -> bool {
    fn term(text: &str) -> Option<&str> {
        let base = if let Some(f) = text
            .strip_prefix(r"\frac")
            .or_else(|| text.strip_prefix(r"\dfrac"))
        {
            let (base, d) = f.strip_prefix('{')?.split_once("}{")?;
            let d = d.strip_suffix('}')?;
            if !(matches!(d, "a" | "b" | "a^2" | "b^2" | "a^{2}" | "b^{2}")
                || d.parse::<u32>().is_ok_and(|n| n != 0))
            {
                return None;
            }
            base
        } else {
            text
        };
        match base {
            "x^2" | "x^{2}" => Some("x"),
            "y^2" | "y^{2}" => Some("y"),
            _ => None,
        }
    }
    let Some(expr) = label.strip_suffix("=1") else {
        return false;
    };
    // An unsquared parameter may itself be negative. Do not infer
    // its sign from typography or from the name of the conic.
    let unknown = expr.contains("}{a}") || expr.contains("}{b}");
    if !unknown && expr.contains('-') != (object == "hyperbola") {
        return false;
    }
    expr.split_once(['+', '-'])
        .is_some_and(|(a, b)| matches!((term(a),term(b)),(Some(x),Some(y)) if x!=y))
}

fn object_identity<'a>(text: &'a str, object: &str) -> Option<(Option<&'a str>, &'a str)> {
    let text = text.trim_start_matches([' ', '\t']);
    if let Some((label, rest)) = math_start(text) {
        let label = label.trim();
        if matches!(label.as_bytes(), [b'A'..=b'Z'])
            || matches!(object, "ellipse" | "hyperbola")
                && label.len() <= 256
                && conic_label(&label.split_whitespace().collect::<String>(), object)
        {
            return Some((Some(label), rest));
        }
        return None;
    }
    if let Some(aside) = text.strip_prefix('(')
        && let Some((word, rest)) = aside.split_once(')')
        && word.len() >= 4
        && word.bytes().all(|b| b.is_ascii_lowercase())
    {
        return Some((Some(word), rest));
    }
    if text.starts_with(['\\', '$', '#', '_', '-', '('])
        || text.starts_with(|c: char| c.is_numeric())
    {
        return None;
    }
    if let [b'A'..=b'Z', ..] = text.as_bytes() {
        let (label, tail) = text.split_at(1);
        if tail.is_empty() || tail.starts_with([' ', '\t', ',', '.', ':', '\n', '\r']) {
            return Some((Some(label), tail));
        }
        if !tail.starts_with(|c: char| c.is_ascii_lowercase()) {
            return None;
        }
    }
    if text.starts_with(char::is_alphanumeric) {
        let word = text.split(|c: char| !c.is_alphanumeric()).next()?;
        if !matches!(
            word.to_ascii_lowercase().as_str(),
            "is" | "are"
                | "has"
                | "at"
                | "with"
                | "of"
                | "on"
                | "by"
                | "as"
                | "that"
                | "such"
                | "whose"
                | "which"
                | "using"
                | "given"
                | "in"
                | "for"
                | "from"
                | "equation"
                | "properties"
                | "through"
                | "circumscribing"
                | "centered"
                | "satisfies"
                | "and"
        ) {
            return None;
        }
    }
    Some((None, text))
}

// An unqualified measurement cannot choose between two objects. Keep
// mathematical labels case sensitive even when the prose uses capitals.
fn single_object(work: &str, lower: &str, object: &str, shorthand: bool) -> Option<()> {
    let mut identity = None;
    let mut found = false;
    let mut introduced = false;
    for (n, (at, _)) in lower.match_indices(object).enumerate() {
        if n >= 32 {
            return None;
        }
        let before = &lower[..at];
        if before.ends_with(char::is_alphabetic) {
            continue;
        }
        let end = &work[at + object.len()..];
        if end.starts_with(char::is_alphabetic) {
            if let Some(rest) = lower[at + object.len()..].strip_prefix('s') {
                // A generic rule can introduce a class of objects,
                // but cannot name or select a member of that class.
                if !(before.ends_with("for ")
                    && (rest.starts_with(',') || rest.starts_with(" to "))
                    || before.ends_with("of ") && rest.starts_with(" to "))
                {
                    return None;
                }
            }
            continue;
        }
        if before.split_whitespace().next_back().is_some_and(|w| {
            matches!(
                w,
                "second"
                    | "other"
                    | "another"
                    | "each"
                    | "different"
                    | "first"
                    | "two"
                    | "either"
                    | "both"
                    | "new"
                    | "larger"
                    | "smaller"
            )
        }) {
            return None;
        }
        if shorthand
            && !before.ends_with("for a ")
            && !before.ends_with("for an ")
            && (before.ends_with(" a ")
                || before.ends_with(" an ")
                || matches!(before, "a " | "an "))
        {
            if introduced {
                return None;
            }
            introduced = true;
        }
        let (label, tail) = object_identity(end, object)?;
        if let Some(id) = label {
            if identity.replace(id).is_some_and(|old| old != id) {
                return None;
            }
            let after = &lower[crate::extraction::pos(work, tail)..];
            if after_lead(after.trim_start_matches([' ', '\t', ',']), &["and", "or"]).is_some()
                || tail
                    .trim_start()
                    .strip_prefix([',', ';'])
                    .and_then(|s| math_start(s.trim_start()))
                    .is_some_and(|(next, _)| {
                        !next.split_once('=').is_some_and(|(left, right)| {
                            matches!(
                                left.trim().as_bytes(),
                                [b'a'..=b'z'] | [b'a'..=b'z', b'^', b'2']
                            ) && calculation::literal(right.trim())
                        })
                    })
            {
                return None;
            }
        }
        found = true;
    }
    found.then_some(())
}

// "The eccentricity (e) is given by (e=c/a)" may follow the
// introduction of a single conic. A heading without a symbol or a
// conventional variable name alone is never such a definition.
fn eccentricity_formula(text: &str, lower: &str, symbol: &str, object: &str) -> bool {
    let Some(body) = after_lead(lower.trim_start_matches([' ', '\t', '*']), &["is given by"])
    else {
        return false;
    };
    let body = after_lead(body, &["the formula"]).unwrap_or(body);
    let Some((math, tail)) = math_start(&text[crate::extraction::pos(lower, body)..]) else {
        return false;
    };
    let Some((lhs, rhs)) = math.split_once('=') else {
        return false;
    };
    if lhs.trim() != symbol
        || rhs.len() > 128
        || !(tail.is_empty()
            || tail
                .trim_start_matches([' ', '\t'])
                .starts_with(['.', ',', ':', '\n', '\r']))
    {
        return false;
    }
    let rhs = rhs.split_whitespace().collect::<String>();
    match rhs.as_str() {
        "c/a" | r"\frac{c}{a}" | r"\dfrac{c}{a}" => true,
        r"\sqrt{1+\frac{b^2}{a^2}}" | r"\sqrt{1+\dfrac{b^2}{a^2}}" => object == "hyperbola",
        r"\sqrt{1-\frac{b^2}{a^2}}" | r"\sqrt{1-\dfrac{b^2}{a^2}}" => object == "ellipse",
        _ => false,
    }
}

// Find the exact symbol first. Only a complete delimited name
// immediately after another measurement can give it a second role.
fn conflicting_role(work: &str, lower: &str, name: &str, symbol: &str) -> bool {
    const ROLES: &[&str] = &[
        "radius",
        "diameter",
        "volume",
        "surface area",
        "height",
        "perimeter",
        "slope",
        "common ratio",
        "common difference",
        "eccentricity",
        "distance",
        "length",
        "width",
    ];
    for at in memchr::memchr3_iter(b'(', b'[', b'$', work.as_bytes()) {
        let (pos, open, close) = match work.as_bytes()[at] {
            b'(' if work[..at].ends_with('\\') => (at - 1, 1, r"\)"),
            b'[' if work[..at].ends_with('\\') => (at - 1, 1, r"\]"),
            b'$' if work[at + 1..].starts_with('$') => (at, 2, "$$"),
            b'$' => (at, 1, "$"),
            _ => continue,
        };
        if !work[at + open..]
            .trim_start()
            .strip_prefix(symbol)
            .is_some_and(|after| after.trim_start().starts_with(close))
        {
            continue;
        }
        let text = lower[..pos].trim_end_matches([' ', '\t']);
        if ROLES.iter().any(|&role| {
            role != name
                && text
                    .strip_suffix(role)
                    .is_some_and(|lead| !lead.ends_with(char::is_alphabetic))
        }) {
            return true;
        }
    }
    false
}

// Require the same measurement description to name the symbol and
// identify its object, unless a conic has an explicit defining formula.
pub(in crate::extraction) fn described<'a>(
    line: &str,
    equation: &'a str,
    work: &str,
) -> Option<(&'a str, Option<Measurement>)> {
    let line = without_connector(line.trim()).strip_suffix(" is")?;
    let (name, object) = after_lead(line, &["the"])?.split_once(" of the ")?;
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
    let conic = name == "eccentricity";
    if conic && (lower.contains("ellipse") && lower.contains("hyperbola"))
        || conflicting_role(work, &lower, name, symbol)
    {
        return None;
    }
    let mut linked = false;
    let mut target = false;
    let mut formula = false;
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
        let named = tail.starts_with(r"\(") || tail.starts_with('$');
        let rest = if named {
            let (variable, rest) = math_start(tail)?;
            if variable.trim() != symbol {
                return None;
            }
            rest.trim_start_matches([' ', '\t'])
        } else {
            tail
        };
        let explicit = rest.starts_with("of ");
        let end = if let Some(rest) = rest.strip_prefix("of ") {
            let noun = ["the ", "a ", "an "]
                .iter()
                .find_map(|article| rest.strip_prefix(article))?;
            let end = noun.strip_prefix(object)?;
            if end.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '\'')) {
                return None;
            }
            linked |= named;
            target = true;
            object_identity(end, object)?.1
        } else {
            rest
        };
        let lower_end = &lower[crate::extraction::pos(work, end)..];
        if stated_value(end, lower_end, symbol) {
            return None;
        }
        if conic && eccentricity_formula(end, lower_end, symbol, object) {
            if explicit {
                linked = true;
            } else {
                // A detached formula must itself name the quantity in
                // an independent sentence after the conic was introduced.
                let lead = lower[..pos].trim_end().strip_suffix("the")?.trim_end();
                if !named
                    || !(lead.ends_with(['.', ':', '-', '*', '!', '?']) || lead.ends_with(r"\]"))
                    || !lead.contains(object)
                {
                    return None;
                }
                formula = true;
            }
        }
    }
    if !linked && (!formula || !target && lower.contains("parabola")) {
        return None;
    }
    single_object(work, &lower, object, !linked)?;
    let measurement = match (name, object) {
        ("eccentricity", "ellipse") => Some(Measurement::EllipseEccentricity),
        ("eccentricity", "hyperbola") => Some(Measurement::HyperbolaEccentricity),
        ("slope" | "common ratio" | "common difference", _) => None,
        _ => Some(Measurement::Nonnegative),
    };
    Some((symbol, measurement))
}
