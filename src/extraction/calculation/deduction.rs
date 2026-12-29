//! A boxed choice is a label, not a computed number. A deduction
//! introducing that number must at least be consistent with it.
//! This checks substitution, not whether every implication is a proof.
use super::{
    DISPLAY_BYTES, closed_step, left_field, linear_step, neighboring_field, possible_binding,
    right_field, same_subject,
};
use crate::Fault;
use crate::extraction::{ambiguous, computed_choice::Calculation, pos};

// Verify equations whose only unknown is the calculated symbol.
// Other symbolic working remains opaque and supplies no numeric proof.
pub(super) fn calculation_symbol(subject: &str) -> Option<char> {
    match subject.as_bytes() {
        [c] if c.is_ascii_alphabetic() => Some(*c as char),
        [b'\\', ..] => "αβγδλθμωφϕσ"
            .chars()
            .find(|&c| crate::variable::greek(c).is_some_and(|g| g.command == subject)),
        _ => None,
    }
}

fn equation_in(step: &str, subject: &str) -> bool {
    step.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
        if word.is_empty() {
            return true;
        }
        if step[..pos(step, word)].ends_with('\\') {
            subject.strip_prefix('\\') == Some(word)
                || matches!(
                    word,
                    "frac"
                        | "tfrac"
                        | "dfrac"
                        | "sqrt"
                        | "pi"
                        | "cdot"
                        | "times"
                        | "left"
                        | "right"
                        | "ln"
                        | "log"
                        | "cos"
                        | "sin"
                        | "tan"
                )
        } else {
            word == subject
        }
    })
}

pub(super) const ARROWS: [&str; 3] = [r"\implies", r"\Rightarrow", "⇒"];

// A function call x(2) is not by itself a coefficient. Look for
// independent scalar evidence before accepting such juxtaposition.
fn scalar_factor(work: &str, subject: &str, steps: &str, arrow: &str, value: &str) -> bool {
    if steps.split(arrow).any(|eq| {
        eq.split_once('=')
            .is_some_and(|(a, b)| linear_step(a.trim(), b.trim(), subject, value) == Some(true))
    }) {
        return true;
    }
    for (n, (at, _)) in work.match_indices(subject).enumerate() {
        if n >= 128 {
            break;
        }
        let lhs = &work[..at];
        let rhs = &work[at + subject.len()..];
        if lhs.ends_with(char::is_alphanumeric) {
            continue;
        }
        if let Some(left) = lhs.trim_end().strip_suffix(r"\(")
            && rhs.trim_start().starts_with(r"\)")
            && left
                .trim_end()
                .get(left.trim_end().len().saturating_sub("factoring out".len())..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case("factoring out"))
        {
            return true;
        }
        if let Some(rest) = rhs.trim_start().strip_prefix('=')
            && let Some(right) = rest.trim_start().strip_prefix(value)
            && (right.trim_start().starts_with(r"\]") || right.trim_start().starts_with(r"\)"))
        {
            return true;
        }
    }
    false
}

// Visit both the terminal display and corroborating earlier displays.
// An opaque symbolic prefix may precede an independently checked
// equation, but cannot itself confirm the last solved value.
pub(super) fn check(
    input: &str,
    evidence: &Calculation<'_>,
    value: &str,
    mut confirm: impl FnMut(&str, char) -> Result<(), Fault>,
) -> Result<(), Fault> {
    let work = evidence.work;
    if let Some(name) = calculation_symbol(evidence.subject) {
        let subject = evidence.subject;
        let mut deduction =
            |history: &str, prefix: &str, corroborated: bool| -> Result<(), Fault> {
                let prefix = prefix.trim_end();
                let Some(arrow) = ARROWS.into_iter().find(|a| prefix.ends_with(a)) else {
                    return Ok(());
                };
                let steps = &prefix[..prefix.len() - arrow.len()];
                let mut unconfirmed = false;
                for (i, equation) in steps.split(arrow).enumerate() {
                    let equation = equation.trim();
                    let missing = || {
                        ambiguous("unable to confirm deduction in choice calculation")
                            .at(pos(input, equation))
                    };
                    let Some((lhs, rhs)) = equation.split_once('=') else {
                        return Err(missing());
                    };
                    if i >= 15 {
                        return Err(missing());
                    }
                    match linear_step(lhs.trim(), rhs.trim(), subject, value) {
                        Some(true) => {
                            unconfirmed = false;
                            continue;
                        }
                        Some(false) => return Err(missing()),
                        None => {}
                    }
                    if !equation_in(equation, subject) {
                        if (calculation_symbol(lhs.trim()).is_some() && closed_step(rhs.trim()))
                            || (calculation_symbol(rhs.trim()).is_some()
                                && closed_step(lhs.trim())
                                && !same_subject(rhs, subject))
                        {
                            return Err(missing());
                        }
                        unconfirmed = true;
                        continue;
                    }
                    unconfirmed = false;
                    if equation.match_indices(subject).any(|(p, _)| {
                        let rest = equation[p + subject.len()..].trim_start();
                        rest.strip_prefix(r"\left")
                            .unwrap_or(rest)
                            .trim_start()
                            .starts_with('(')
                    }) && !scalar_factor(history, subject, steps, arrow, value)
                    {
                        return Err(missing());
                    }
                    confirm(equation, name)?;
                }
                if unconfirmed && !corroborated {
                    return Err(
                        ambiguous("unconfirmed symbolic deduction in choice calculation")
                            .at(pos(input, steps)),
                    );
                }
                Ok(())
            };
        deduction(work, evidence.prefix, false)?;
        // Repeating the same value in a fresh display must not erase
        // an inconsistent deduction in an earlier one.
        if ARROWS.iter().any(|a| work.contains(a)) {
            for at in memchr::memchr_iter(b'=', work.as_bytes()) {
                let raw = left_field(&work[..at])?;
                let before = work[..pos(work, raw)].trim_end();
                if !ARROWS.iter().any(|a| before.ends_with(a)) {
                    continue;
                }
                let left = neighboring_field(raw, true);
                let right = neighboring_field(right_field(&work[at + 1..])?, false);
                let following = work[pos(work, right) + right.len()..].trim_start();
                if ARROWS.iter().any(|a| following.starts_with(a)) {
                    continue;
                }
                let binding = possible_binding(left, subject) || possible_binding(right, subject);
                let corroborated =
                    !binding && linear_step(left, right, subject, value) == Some(true);
                if !binding && !corroborated {
                    continue;
                }
                let before = &before
                    [before.ceil_char_boundary(before.len().saturating_sub(DISPLAY_BYTES))..];
                let (_, prefix) = [r"\[", r"\(", "$"]
                    .into_iter()
                    .filter_map(|op| before.rsplit_once(op))
                    .max_by_key(|(lead, _)| lead.len())
                    .ok_or_else(|| {
                        ambiguous("incomplete choice calculation").at(pos(input, before))
                    })?;
                deduction(&work[..pos(work, prefix)], prefix, corroborated)?;
            }
        }
    }
    Ok(())
}
