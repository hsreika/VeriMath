use super::{Parser, lex};
use crate::{AnswerType, Budget, Domain, Fault, Value};

/// Both operands must identify the same symbol themselves. A bare label,
/// product, unit or numeral cannot supply its meaning to the other operand.
pub(super) fn parameter(text: &str, fault_at: usize) -> Option<char> {
    let name = text.get(fault_at..)?.chars().next()?;
    // a + bi is the same ordered pair of coefficients whether i is an
    // indeterminate or the imaginary unit. Never apply i² = -1 here.
    if !name.is_ascii_lowercase() || matches!(name, 'e' | 'x') || text.contains(['\r', '\n']) {
        return None;
    }
    let unsigned = text
        .strip_prefix(['+', '-', '−'])
        .unwrap_or(text)
        .trim_start();
    let (left, right) = unsigned.split_once(['+', '-', '−'])?;
    let integer = |s: &str| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.bytes().any(|b| b != b'0')
    };
    let variable_term = |s: &str| {
        s.strip_suffix(name).is_some_and(|factor| {
            let factor = factor.trim_end();
            factor.is_empty()
                || integer(factor.strip_suffix(['*', '×']).unwrap_or(factor).trim_end())
        })
    };
    let (left, right) = (left.trim(), right.trim());
    ((variable_term(left) && integer(right)) || (integer(left) && variable_term(right)))
        .then_some(name)
}

pub(super) fn parse(
    input: &str,
    text: &str,
    offset: usize,
    name: char,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let domain = Domain::Math(name, AnswerType::Auto);
    let tokens = lex(text, offset, Some(name), AnswerType::Auto, &domain, budget)?;
    let mut parser = Parser {
        input,
        domain: &domain,
        tokens,
        cursor: 0,
        variable_in_scope: true,
        budget,
    };
    let coefficients = parser.sum(0)?.polynomial()?;
    parser.end()?;
    parser.budget.charge(0)?;
    Ok(Value::NamedPolynomial(name, coefficients))
}
