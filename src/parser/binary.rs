use crate::{Budget, Fault, Value};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Family {
    YesNo,
    TrueFalse,
}

/// Only English answer words can introduce these families. An upright chemical
/// symbol, a numerical Boolean encoding or a free-form explanation is ambiguous.
pub(super) fn literal(
    text: &str,
    offset: usize,
    budget: &mut Budget,
) -> Result<Option<Value>, Fault> {
    if !matches!(
        text.as_bytes().first(),
        Some(b'y' | b'Y' | b'n' | b'N' | b't' | b'T' | b'f' | b'F' | b'\\')
    ) {
        return Ok(None);
    }
    let body = text.strip_suffix('.').unwrap_or(text).trim_end();
    let wrapped = body
        .strip_prefix(r"\text{")
        .and_then(|s| s.strip_suffix('}'));
    let word = wrapped.unwrap_or(body).trim();
    let (family, value) = match word {
        "yes" | "Yes" => (Family::YesNo, true),
        "no" | "No" => (Family::YesNo, false),
        "true" | "True" => (Family::TrueFalse, true),
        "false" | "False" => (Family::TrueFalse, false),
        _ => return Ok(None),
    };
    let depth = usize::from(wrapped.is_some());
    let tokens = 1 + 3 * depth + usize::from(body.len() != text.len());
    if depth > budget.limits.depth || tokens > budget.limits.tokens {
        return Err(Fault::limit("binary answer exceeds syntax limits").at(offset));
    }
    budget.charge(tokens as u64)?;
    Ok(Some(Value::Binary(family, value)))
}
