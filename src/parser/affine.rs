use super::{Kind, Parser, Token, lex};
use crate::{AnswerType, Budget, Domain, Fault, Value};

// Fold a flat line directly from the normal lexer. Each of x, y and the
// constant may contribute just one nonzero term. More involved expressions
// (including repeated coefficients) go to the ordinary polynomial parser.
pub(super) fn flat_line(tokens: &[Token<'_>]) -> Option<[num_rational::Ratio<i64>; 3]> {
    use Kind::*;
    use num_rational::Ratio;
    let number = |t: &Token<'_>| match t.kind {
        Number(s) if s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit()) => s.parse::<i64>().ok(),
        _ => None,
    };
    let mut terms = [Ratio::from_integer(0); 3];
    let mut it = tokens.iter().peekable();
    for sign in [1, -1] {
        let mut first = true;
        loop {
            let factor = match it.peek()?.kind {
                Minus => {
                    it.next();
                    -sign
                }
                Plus if !first => {
                    it.next();
                    sign
                }
                _ if first => sign,
                _ => break,
            };
            first = false;
            let coefficient = match it.peek()?.kind {
                Number(_) => Ratio::from_integer(number(it.next()?)?),
                Frac => {
                    it.next();
                    let mut group = || {
                        if it.next()?.kind != LBrace {
                            return None;
                        }
                        let value = number(it.next()?)?;
                        (it.next()?.kind == RBrace).then_some(value)
                    };
                    let n = group()?;
                    let d = group()?;
                    if d == 0 {
                        return None;
                    }
                    Ratio::new(n, d)
                }
                Indeterminate(_) => Ratio::from_integer(1),
                _ => return None,
            };
            let axis = match it.peek()?.kind {
                Indeterminate(i @ 0..=1) => {
                    it.next();
                    i
                }
                _ => 2,
            };
            if *terms[axis].numer() != 0 && *coefficient.numer() != 0 {
                return None;
            }
            if *coefficient.numer() != 0 {
                terms[axis] = if factor < 0 {
                    -coefficient
                } else {
                    coefficient
                };
            }
        }
        let delimiter = if sign == 1 {
            Relation(crate::relation::Op::Eq)
        } else {
            End
        };
        if it.next()?.kind != delimiter {
            return None;
        }
    }
    (it.next().is_none() && *terms[0].numer() != 0 && *terms[1].numer() != 0).then_some(terms)
}

fn nonzero_integer(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.bytes().any(|b| b != b'0')
}

// Recognize only a complete TeX fraction with a positive integer denominator.
// Keep evaluation, including all arithmetic limits, in the ordinary parser.
fn numerator(s: &str) -> Option<&str> {
    let body = [r"\frac{", r"\dfrac{", r"\tfrac{"]
        .into_iter()
        .find_map(|prefix| s.strip_prefix(prefix))?
        .strip_suffix('}')?;
    let (top, bottom) = body.split_once("}{")?;
    (!top.contains(['{', '}']) && nonzero_integer(bottom.trim())).then(|| top.trim())
}

fn unsigned(s: &str) -> &str {
    s.strip_prefix(['+', '-', '−']).unwrap_or(s).trim_start()
}

/// Both operands must identify the same symbol themselves. A bare label,
/// unit or numeral cannot supply its meaning to the other operand.
pub(super) fn parameter(text: &str, fault_at: usize) -> Option<char> {
    let name = text.get(fault_at..)?.chars().next()?;
    // a + bi is the same ordered pair of coefficients whether i is an
    // indeterminate or the imaginary unit. Never apply i² = -1 here.
    if !name.is_ascii_lowercase() || matches!(name, 'e' | 'x') || text.contains(['\r', '\n']) {
        return None;
    }
    let body = unsigned(text);
    let shared = if name == 'i' { numerator(body) } else { None };
    let body = shared.map_or(body, unsigned);
    let scalar =
        |s: &str| nonzero_integer(s) || (name == 'i' && numerator(s).is_some_and(nonzero_integer));
    let variable_term = |s: &str| {
        let s = if name == 'i' {
            numerator(s).unwrap_or(s)
        } else {
            s
        };
        s.strip_suffix(name).is_some_and(|factor| {
            let factor = factor.trim_end();
            factor.is_empty()
                || scalar(factor.strip_suffix(['*', '×']).unwrap_or(factor).trim_end())
        })
    };
    let Some((left, right)) = body.split_once(['+', '-', '−']) else {
        // A lone i could just be a label. Require an explicit scale.
        return (name == 'i' && (shared.is_some() || body != "i") && variable_term(body))
            .then_some(name);
    };
    let (left, right) = (left.trim(), right.trim());
    ((variable_term(left) && scalar(right)) || (scalar(left) && variable_term(right)))
        .then_some(name)
}

pub(crate) fn cartesian_literal(text: &str) -> bool {
    unsigned(text) == "i" || text.find('i').and_then(|at| parameter(text, at)) == Some('i')
}

pub(super) fn parse(
    input: &str,
    text: &str,
    offset: usize,
    name: char,
    display: Option<&str>,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let domain = Domain::Math(name, AnswerType::Auto);
    let mut tokens = lex(text, offset, Some(name), AnswerType::Auto, &domain, budget)?;
    // Only this restricted grammar licenses \frac{a}{b}i. Keep source offsets
    // and charge the implicit multiplication like an explicit one.
    if name == 'i'
        && let Some(index) = tokens
            .windows(2)
            .position(|pair| pair[0].kind == Kind::RBrace && pair[1].kind == Kind::Variable('i'))
    {
        let offset = tokens[index + 1].offset;
        // The end sentinel does not count toward the token limit.
        if tokens.len() > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded").at(offset));
        }
        budget.charge(1)?;
        tokens.insert(
            index + 1,
            Token {
                kind: Kind::Mul,
                offset,
            },
        );
    }
    let mut parser = Parser::new(input, &domain, tokens, budget);
    let coefficients = parser.sum(0)?.polynomial()?;
    parser.end()?;
    if let Some(earlier) = display {
        super::power::check_display(
            input,
            earlier,
            name,
            super::power::Corroboration::Inferred(&coefficients, parser.tokens.len() - 1),
            parser.budget,
        )?;
    }
    parser.budget.charge(0)?;
    Ok(Value::NamedPolynomial(name, coefficients))
}
