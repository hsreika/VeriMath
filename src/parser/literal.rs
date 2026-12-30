//! Bounded, standalone literals with the same grammar, charge order and
//! byte positions as the token parser. A miss always returns to the parser.
use crate::algebra::{Poly, decimal};
use crate::{Budget, Fault};

// Fractions of two unsigned integers with one optional leading ASCII sign.
// Fall back for mixed numbers, internal signs, whitespace, units, extra
// operators or missing braces. Never consume a prefix of a larger expression.
fn short_fraction(
    s: &str,
    unsigned: &str,
    offset: usize,
    b: &mut Budget,
) -> Result<Option<(Poly, usize)>, Fault> {
    if !(3..=48).contains(&s.len()) {
        return Ok(None);
    }
    let sign = s.len() - unsigned.len();
    let negative = s.starts_with('-');
    let (n, d, op, tex) = if unsigned.starts_with('\\') {
        let body = unsigned
            .strip_prefix(r"\frac{")
            .or_else(|| unsigned.strip_prefix(r"\dfrac{"))
            .or_else(|| unsigned.strip_prefix(r"\tfrac{"));
        let Some((n, d)) = body
            .and_then(|v| v.strip_suffix('}'))
            .and_then(|v| v.split_once("}{"))
        else {
            return Ok(None);
        };
        (n, d, offset + sign, true)
    } else if let Some((n, d)) = unsigned.split_once('/') {
        (n, d, offset + sign + n.len(), false)
    } else {
        return Ok(None);
    };
    let tokens = (if tex { 7 } else { 3 }) + sign;
    if b.limits.depth < sign + usize::from(tex)
        || tokens > b.limits.tokens
        || ![n, d]
            .iter()
            .all(|v| (1..=19).contains(&v.len()) && v.bytes().all(|c| c.is_ascii_digit()))
    {
        return Ok(None);
    }
    // The complete literal has already matched. Its lexer, optional
    // sign and TeX command cost at most ten units with no intervening
    // arithmetic or source offset. Keep both operand checks separate.
    b.charge((tokens + sign + usize::from(tex)) as u64)?;
    let mut operand = |digits: &str| {
        b.charge(1)?;
        decimal(digits, b)
            .map(Poly::constant)
            .map_err(|e| e.at(offset + crate::extraction::pos(s, digits)))
    };
    let numerator = operand(n)?;
    // A slash follows the signed numerator. An outer TeX sign instead
    // applies after the fraction has been divided and normalized.
    let numerator = if negative && !tex {
        numerator.neg()
    } else {
        numerator
    };
    let denominator = operand(d)?;
    let q = numerator.div(denominator, b).map_err(|e| e.at(op))?;
    Ok(Some((if negative && tex { q.neg() } else { q }, tokens)))
}

// Recognize just one short Number token and an optional ASCII sign. A
// trailing dot, an operator or a low syntax limit stays on the ordinary
// parser path so the lexer still determines which diagnostic wins.
pub(super) fn short_number(
    s: &str,
    offset: usize,
    b: &mut Budget,
) -> Result<Option<(Poly, usize)>, Fault> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if s.len() <= 48
        && (digits.starts_with('\\')
            || digits.as_bytes().first().is_some_and(u8::is_ascii_digit) && digits.contains('/'))
    {
        return short_fraction(s, digits, offset, b);
    }
    if !(1..=19).contains(&s.len()) {
        return Ok(None);
    }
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
    // One lexer visit and one operand visit per token. Both come
    // before the first arithmetic check, including on signed decimals.
    b.charge(2 * tokens as u64)?;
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
        let mut parser = Parser::new(text, domain, tokens, b);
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
            "+1/2",
            "-1/2",
            "-0/3",
            "-3/0",
            "-9223372036854775808/1",
            "-9223372036854775808/9223372036854775807",
            r"-\frac{1}{2}",
            r"+\frac{1}{2}",
            r"-\frac{9223372036854775808}{1}",
            r"-\dfrac{3}{0}",
            r"-\frac{1}{}",
            r"--\frac{1}{2}",
            "−1/2",
            "-1/2+3",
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
                (4, 0, 64),
                (4, 1, 64),
                (6, 1, 64),
                (7, 0, 64),
                (7, 1, 3),
                (8, 1, 64),
                (8, 2, 64),
                (8, 2, 63),
                (8, 2, 3),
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
                        candidate
                            .map(|parsed| parsed.value)
                            .map_err(|e| e.on("expected")),
                        original.map_err(|e| e.on("expected")),
                        "{s} {limits:?}"
                    );
                }
            }
        }
    }
}
