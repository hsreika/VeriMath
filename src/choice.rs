use crate::{Budget, Fault, Value};

pub(super) fn parse(
    input: &str,
    answer: &str,
    labels: u32,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let mut label = answer.trim();
    let start = label.as_ptr() as usize - input.as_ptr() as usize;
    let mut depth = 0;
    let mut tokens = 1;
    if let Some(rest) = label.strip_suffix('.') {
        label = rest.trim_end();
        tokens += 1;
    }
    for command in [r"\text{", r"\mathrm{", r"\textbf{"] {
        if let Some(inner) = label.strip_prefix(command) {
            label = inner
                .strip_suffix('}')
                .ok_or_else(|| Fault::parse("unclosed choice label wrapper").at(start))?
                .trim();
            depth += 1;
            tokens += 3;
            break;
        }
    }
    if let Some(inner) = label.strip_prefix('(') {
        label = inner
            .strip_suffix(')')
            .ok_or_else(|| {
                Fault::parse("unclosed parenthesized choice label")
                    .at(label.as_ptr() as usize - input.as_ptr() as usize)
            })?
            .trim();
        depth += 1;
        tokens += 2;
    }
    if depth > budget.limits.depth || tokens > budget.limits.tokens {
        return Err(Fault::limit("choice label exceeds syntax limits"));
    }
    budget.charge(tokens as u64)?;
    let pos = label.as_ptr() as usize - input.as_ptr() as usize;
    let [letter] = *label.as_bytes() else {
        return Err(Fault::unsupported("expected one uppercase option label").at(pos));
    };
    if !letter.is_ascii_uppercase() || labels & (1 << (letter - b'A')) == 0 {
        return Err(Fault::unsupported("label is outside the declared choices").at(pos));
    }
    Ok(Value::Choice(letter))
}
