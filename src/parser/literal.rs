//! Bounded, standalone literals with the same grammar, charge order and
//! byte positions as the token parser. A miss always returns to the parser.
use crate::algebra::{Poly, decimal};
use crate::{Budget, Fault};

// Fractions of two unsigned integers. Fall back for mixed numbers, internal
// signs, whitespace, units, extra operators or missing braces. In particular
// never consume a prefix of a larger expression.
fn short_fraction(s: &str, offset: usize, b: &mut Budget) -> Result<Option<(Poly, usize)>, Fault> {
    if !(3..=48).contains(&s.len()) {
        return Ok(None);
    }
    let (n, d, op, tex) = if s.starts_with('\\') {
        let body = s
            .strip_prefix(r"\frac{")
            .or_else(|| s.strip_prefix(r"\dfrac{"))
            .or_else(|| s.strip_prefix(r"\tfrac{"));
        let Some((n, d)) = body
            .and_then(|v| v.strip_suffix('}'))
            .and_then(|v| v.split_once("}{"))
        else {
            return Ok(None);
        };
        if b.limits.depth == 0 {
            return Ok(None);
        }
        (n, d, offset, true)
    } else if let Some((n, d)) = s.split_once('/') {
        (n, d, offset + n.len(), false)
    } else {
        return Ok(None);
    };
    let tokens = if tex { 7 } else { 3 };
    if tokens > b.limits.tokens
        || ![n, d]
            .iter()
            .all(|v| (1..=19).contains(&v.len()) && v.bytes().all(|c| c.is_ascii_digit()))
    {
        return Ok(None);
    }
    // Visit each token, the optional TeX command and both operands in the
    // usual order. Poly::div retains the zero dividend and divisor rules.
    for _ in 0..tokens + usize::from(tex) {
        b.charge(1)?;
    }
    let mut operand = |digits: &str| {
        b.charge(1)?;
        decimal(digits, b)
            .map(Poly::constant)
            .map_err(|e| e.at(offset + crate::extraction::pos(s, digits)))
    };
    let numerator = operand(n)?;
    let denominator = operand(d)?;
    let q = numerator.div(denominator, b).map_err(|e| e.at(op))?;
    Ok(Some((q, tokens)))
}

// Recognize just one short Number token and an optional ASCII sign. A
// trailing dot, an operator or a low syntax limit stays on the ordinary
// parser path so the lexer still determines which diagnostic wins.
pub(super) fn short_number(
    s: &str,
    offset: usize,
    b: &mut Budget,
) -> Result<Option<(Poly, usize)>, Fault> {
    if s.len() <= 48
        && (s.starts_with('\\')
            || s.as_bytes().first().is_some_and(u8::is_ascii_digit) && s.contains('/'))
    {
        return short_fraction(s, offset, b);
    }
    if !(1..=19).contains(&s.len()) {
        return Ok(None);
    }
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    let sign = s.len() - digits.len();
    let tokens = 1 + sign;
    if digits.is_empty() || b.limits.tokens < tokens || b.limits.depth < sign {
        return Ok(None);
    }
    let whole = digits.bytes().take_while(u8::is_ascii_digit).count();
    if whole < digits.len() {
        let fractional = &digits.as_bytes()[whole..];
        if fractional[0] != b'.'
            || fractional.len() == 1
            || !fractional[1..].iter().all(u8::is_ascii_digit)
        {
            return Ok(None);
        }
    }
    // One lexer visit and one signed operand per token. Retain the
    // combined charge for the original single integer fast path.
    if sign == 0 && whole == digits.len() {
        b.charge(2)?;
    } else {
        for _ in 0..2 * tokens {
            b.charge(1)?;
        }
    }
    let q = decimal(digits, b).map_err(|e| e.at(offset + sign))?;
    Ok(Some((
        Poly::constant(if s.starts_with('-') { -q } else { q }),
        tokens,
    )))
}

#[cfg(test)]
mod tests {
    use super::super::{Operand, Parser, lex, parse};
    use crate::{AnswerType, Budget, Domain, Extraction, Fault, Limits, Value};

    fn general(text: &str, domain: &Domain, b: &mut Budget<'_>) -> Result<Value, Fault> {
        b.charge(1 + text.len() as u64)?;
        let tokens = lex(text, 0, Some('x'), AnswerType::Auto, domain, b)?;
        let mut parser = Parser {
            input: text,
            domain,
            tokens,
            cursor: 0,
            variable_in_scope: true,
            budget: b,
        };
        let value = parser.answer(AnswerType::Auto)?;
        parser.budget.charge(0)?;
        Ok(value)
    }

    #[test]
    fn fast_literals_match_the_general_parser_at_every_work_boundary() {
        let domain = Domain::Math('x', AnswerType::Auto);
        for s in [
            "0",
            "9",
            ".05",
            "+.5",
            "-0",
            "-0.625",
            "-92233720368547758",
            "1/2",
            "0/3",
            "3/0",
            r"\frac{1}{2}",
            r"\dfrac{0}{0}",
            r"\tfrac{123}{45}",
            r"\frac{9999999999999999999}{1000000000000000000}",
            "1.",
            ".",
            "1/-2",
            "1/2+3",
            r"\frac{1}{}",
            r"\frac{1}{2}x",
            "−2",
        ] {
            for (tokens, depth, bits) in [
                (0, 1, 64),
                (1, 1, 64),
                (2, 0, 64),
                (3, 1, 64),
                (6, 1, 64),
                (7, 0, 64),
                (7, 1, 3),
                (8, 1, 64),
            ] {
                for work in s.len() as u64..=s.len() as u64 + 18 {
                    let limits = Limits {
                        tokens,
                        depth,
                        bits,
                        work,
                        ..Limits::default()
                    };
                    let candidate = parse(
                        s,
                        Operand::Reference(Extraction::Strict),
                        &domain,
                        &mut Budget::new(&limits, None),
                    );
                    let original = general(s, &domain, &mut Budget::new(&limits, None));
                    assert_eq!(
                        candidate.map_err(|e| e.on("expected")),
                        original.map_err(|e| e.on("expected")),
                        "{s} {limits:?}"
                    );
                }
            }
        }
    }
}
