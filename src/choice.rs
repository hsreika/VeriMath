use crate::{Budget, Fault, Value};

const CHOICE_LEADS: &[&str] = &[
    "final answer:",
    "answer:",
    "final:",
    "the final answer is",
    "the correct answer is",
    "the answer is",
];

pub(super) fn declaration(line: &str) -> Option<&str> {
    let line = line.trim();
    let line = match line.split_once(',') {
        Some((word, rest))
            if ["therefore", "thus", "hence", "so"]
                .iter()
                .any(|prefix| word.eq_ignore_ascii_case(prefix)) =>
        {
            rest.trim_start()
        }
        _ => line,
    };
    CHOICE_LEADS.iter().find_map(|lead| {
        let (head, rest) = line.split_at_checked(lead.len())?;
        if !head.eq_ignore_ascii_case(lead) {
            return None;
        }
        if lead.ends_with(':') {
            return Some(rest.trim());
        }
        if rest.is_empty() || rest.starts_with(':') || rest.starts_with(char::is_whitespace) {
            let rest = rest.trim_start();
            return Some(rest.strip_prefix(':').unwrap_or(rest).trim());
        }
        None
    })
}

pub(super) fn earlier_declaration(context: &str) -> bool {
    context
        .lines()
        .any(|line| declaration(line).is_some_and(|tail| !tail.is_empty()))
}

pub(super) fn parse(
    input: &str,
    answer: &str,
    labels: u32,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let mut label = answer.trim();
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
                .ok_or_else(|| Fault::parse("unclosed choice label wrapper"))?
                .trim();
            depth += 1;
            tokens += 3;
            break;
        }
    }
    if let Some(inner) = label.strip_prefix('(') {
        label = inner
            .strip_suffix(')')
            .ok_or_else(|| Fault::parse("unclosed parenthesized choice label"))?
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
