use super::{Parser, lex};
use crate::{AnswerType, Budget, Domain, Extraction, Fault, Status, Value};
use num_traits::Signed;

pub(super) fn point(
    input: &str,
    answer: &str,
    domain: &Domain,
    mode: Extraction,
    budget: &mut Budget,
) -> Result<Option<Value>, Fault> {
    let attached = answer.chars().next().filter(char::is_ascii_uppercase);
    let label = if mode == Extraction::Strict {
        attached
    } else {
        crate::extraction::point_label(input, answer, attached, domain)?
    };
    let Some(label) = label else { return Ok(None) };
    let mut rhs = answer;
    let mut header_tokens = 1;
    if attached.is_some() {
        rhs = answer[1..].trim_start();
        if let Some(tail) = rhs.strip_prefix('=') {
            header_tokens += 1;
            rhs = tail.trim_start();
        }
    }
    let offset = rhs.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(rhs, offset, None, AnswerType::Tuple, domain, budget)?;
    if header_tokens + tokens.len() - 1 > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded by point label").at(offset));
    }
    budget.charge(header_tokens as u64)?;
    let mut parser = Parser {
        input,
        domain,
        tokens,
        cursor: 0,
        variable_in_scope: false,
        budget,
    };
    let coordinates = parser.tuple_values()?;
    if !matches!(coordinates.len(), 2 | 3) {
        return Err(Fault::unsupported("expected two or three point coordinates").at(offset));
    }
    budget.charge(0)?;
    Ok(Some(Value::NamedPoint(label, coordinates)))
}

pub(super) struct Binding<'a> {
    names: &'a str,
    rhs: &'a str,
    sized_names: bool,
    prose_heading: bool,
}

impl<'a> Binding<'a> {
    pub(super) fn in_heading(names: &'a str, rhs: &'a str) -> Self {
        Self {
            names,
            rhs,
            sized_names: false,
            prose_heading: true,
        }
    }
}

/// Keep slices of the original input for diagnostics.
pub(super) fn header(text: &str) -> Option<Binding<'_>> {
    let (inner, close, sized) = if let Some(inner) = text.strip_prefix('(') {
        (inner, ")", false)
    } else {
        (
            text.strip_prefix(r"\left")?
                .trim_start()
                .strip_prefix('(')?,
            r"\right",
            true,
        )
    };
    if !inner.starts_with(|c: char| c.is_alphabetic() || c == '\\' || c.is_whitespace()) {
        return None;
    }
    let (names, tail) = inner.split_once(close)?;
    if names.len() > 256 || !names.contains(',') {
        return None;
    }
    let tail = if sized {
        tail.trim_start().strip_prefix(')')?
    } else {
        tail
    };
    Some(Binding {
        names,
        rhs: tail.trim_start().strip_prefix('=')?.trim_start(),
        sized_names: sized,
        prose_heading: false,
    })
}

pub(super) fn parse(
    input: &str,
    answer: &str,
    header: Binding<'_>,
    domain: &Domain,
    mode: Extraction,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let Binding {
        names,
        rhs,
        sized_names,
        prose_heading,
    } = header;
    let pos = |s: &str| s.as_ptr() as usize - input.as_ptr() as usize;
    if mode == Extraction::Completion
        && !prose_heading
        && crate::extraction::tuple_heading_names(input, answer).is_some()
    {
        return Err(Fault::new(
            Status::Inconclusive,
            "a named tuple heading requires a tuple of values",
        )
        .at(pos(answer)));
    }
    let declared = if let Domain::Assignments(fields) = domain {
        Some(fields)
    } else {
        None
    };
    let mut labels = Vec::new();
    let mut order = Vec::new();
    for name in names.split(',').map(str::trim) {
        if order.len() >= 16 {
            return Err(Fault::limit("assignment exceeds 16 fields").at(pos(name)));
        }
        let index = if let Some(fields) = declared {
            fields
                .lookup(name)
                .ok_or_else(|| Fault::unsupported("expected a declared field").at(pos(name)))?
        } else {
            let symbol = name
                .parse::<char>()
                .ok()
                .filter(|c| c.is_ascii_lowercase() && !matches!(c, 'e' | 'i' | 'j'))
                .ok_or_else(|| {
                    Fault::unsupported("expected a single unambiguous parameter name").at(pos(name))
                })?;
            labels.push(symbol);
            symbol as usize
        };
        if order.contains(&index) {
            return Err(
                Fault::new(Status::Inconclusive, "duplicate field in tuple assignment")
                    .at(pos(name)),
            );
        }
        order.push(index);
    }
    if declared.is_some_and(|fields| fields.len() != order.len()) {
        return Err(
            Fault::new(Status::Inconclusive, "missing declared assignment fields").at(pos(names)),
        );
    }

    let tuple_domain = Domain::Math('x', AnswerType::Tuple);
    let tokens = lex(
        rhs,
        pos(rhs),
        None,
        AnswerType::Tuple,
        &tuple_domain,
        budget,
    )?;
    let header_tokens = 2 * order.len() + 2 + 2 * usize::from(sized_names);
    if header_tokens + tokens.len() - 1 > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded").at(pos(rhs)));
    }
    budget.charge(header_tokens as u64)?;
    let mut parser = Parser {
        input,
        domain: &tuple_domain,
        tokens,
        cursor: 0,
        variable_in_scope: false,
        budget,
    };
    let values = parser.tuple_values()?;
    if values.len() != order.len() {
        return Err(Fault::new(Status::Inconclusive, "field and value counts differ").at(pos(rhs)));
    }
    if mode != Extraction::Strict
        && crate::extraction::check_named_tuple(input, answer, domain)?
        && !values.iter().all(|c| {
            c.clone()
                .into_rational()
                .is_ok_and(|q| q.is_integer() && q.is_positive())
        })
    {
        return Err(Fault::new(
            Status::Inconclusive,
            "the stated positive integer domain disagrees with the entries",
        )
        .at(pos(rhs)));
    }
    budget.charge(0)?;
    if declared.is_some() {
        let mut pairs: Vec<_> = order.into_iter().zip(values).collect();
        pairs.sort_unstable_by_key(|(i, _)| *i);
        Ok(Value::Assignments(
            pairs.into_iter().map(|(_, value)| value).collect(),
        ))
    } else {
        Ok(Value::NamedTuple(labels.into_iter().zip(values).collect()))
    }
}
