use super::{Kind, Parser, Token, lex_expression};
use crate::algebra::{Poly, Q, decimal};
use crate::term::{Arithmetic, Term};
use crate::{AnswerType, Budget, Domain, Fault, Value};
use num_traits::{One, Zero};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Notation {
    Exp,
    Named(char),
}

pub(super) fn notation(text: &str, at: usize) -> Option<Notation> {
    let rest = text.get(at..)?;
    if rest.starts_with('ⅇ') {
        return Some(Notation::Exp);
    }
    if rest
        .strip_prefix('\\')
        .unwrap_or(rest)
        .strip_prefix("exp")
        .is_some_and(|tail| !tail.starts_with(|c: char| c.is_ascii_alphanumeric()))
    {
        return Some(Notation::Exp);
    }
    let name = rest.chars().next()?;
    if !name.is_ascii_lowercase()
        || matches!(name, 'i' | 'j' | 'x')
        || rest[1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let algebra = if name == 'e' {
        text.contains(['^', '*', '/', '+', '-', '−', '{'])
    } else {
        // Single-letter units and labels retain their existing meanings.
        text.contains(['^', '*', '×', '(']) && crate::units::Unit::parse(&rest[..1]).is_none()
    };
    algebra.then_some(Notation::Named(name))
}

pub(super) fn indexed(text: &str) -> bool {
    let Some((base, exponent)) = text.split_once('^') else {
        return false;
    };
    let exponent = exponent.trim_start();
    !text.contains(['\r', '\n'])
        && base.trim().bytes().all(|b| b.is_ascii_digit())
        && exponent
            .strip_prefix(['{', '('])
            .unwrap_or(exponent)
            .trim_start()
            .starts_with('n')
}

// b^(n+k) = b^k * b^n for a positive integer b. Only evaluate the
// constant shift. An ungrouped sign belongs to the outer sum, as in 2^n-1.
pub(super) fn indexed_power(
    input: &str,
    text: &str,
    offset: usize,
    sequence: Option<(char, usize)>,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let domain = Domain::Math('n', AnswerType::Auto);
    let tokens = super::lex(text, offset, Some('n'), AnswerType::Auto, &domain, budget)?;
    if let Some((_, count)) = sequence {
        budget.charge(count as u64)?;
        if tokens.len() - 1 + count > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded by sequence").at(offset));
        }
    }
    let mut p = Parser::new(input, &domain, tokens, budget);
    let integer = |p: &mut Parser<'_, '_, '_>| {
        let at = p.offset();
        let Kind::Number(s) = p.peek() else {
            return Err(Fault::unsupported("expected an integer literal").at(at));
        };
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Fault::unsupported("expected an integer literal").at(at));
        }
        p.cursor += 1;
        decimal(s, p.budget).map_err(|e| e.at(at))
    };
    let first = integer(&mut p)?;
    let (factor, base) = if sequence.is_some() && p.take(Kind::Mul) {
        if first.is_zero() {
            return Err(Fault::unsupported("expected a nonzero scale").at(offset));
        }
        (Some(first), integer(&mut p)?)
    } else {
        (None, first)
    };
    if base <= Q::one() {
        return Err(Fault::unsupported("expected an integer base greater than one").at(offset));
    }
    p.require(Kind::Pow, "expected a power")?;
    let close = if p.take(Kind::LBrace) {
        Some(Kind::RBrace)
    } else if p.take(Kind::LParen) {
        Some(Kind::RParen)
    } else {
        None
    };
    if close.is_some() && p.budget.limits.depth < 1 {
        return Err(Fault::limit("syntax depth exceeded").at(p.offset()));
    }
    p.require(Kind::Variable('n'), "expected the index n")?;
    let mut scale = Term::Polynomial(Poly::constant(Q::one()));
    if let Some(close) = close {
        if matches!(p.peek(), Kind::Plus | Kind::Minus) {
            let negative = p.negative_sign();
            let at = p.offset();
            let shift = p.unsigned_exponent()?;
            scale = Term::Polynomial(Poly::constant(base.clone()))
                .pow(shift, negative, p.budget)
                .map_err(|e| e.at(at))?;
        }
        p.require(close, "expected the end of the index")?;
    }
    if let Some(factor) = factor {
        scale = scale
            .calculate(
                Arithmetic::Multiply,
                Term::Polynomial(Poly::constant(factor)),
                p.budget,
            )
            .map_err(|e| e.at(offset))?;
    }
    if matches!(p.peek(), Kind::Mul | Kind::Div) {
        let at = p.offset();
        let op = if p.take(Kind::Mul) {
            Arithmetic::Multiply
        } else {
            p.cursor += 1;
            Arithmetic::Divide
        };
        let factor = integer(&mut p)?;
        if factor.is_zero() {
            return Err(Fault::unsupported("expected a nonzero scale").at(at));
        }
        scale = scale
            .calculate(op, Term::Polynomial(Poly::constant(factor)), p.budget)
            .map_err(|e| e.at(at))?;
    }
    let addend = if matches!(p.peek(), Kind::Plus | Kind::Minus) {
        let negative = p.negative_sign();
        let value = integer(&mut p)?;
        if negative { -value } else { value }
    } else {
        Q::zero()
    };
    p.end()?;
    p.budget.charge(0)?;
    Ok(Value::IndexedPower(
        sequence.map(|(name, _)| name),
        Box::new((base, scale.constant()?, addend)),
    ))
}

// Outer integer powers are checked before evaluating a subexpression. A
// plain e can be zero. Reserve the zeroth power here for the explicit constant.
pub(super) fn supported_power(tokens: &[Token<'_>], i: usize, notation: Notation) -> bool {
    let mut tail = &tokens[i + 1..];
    let grouped = matches!(
        tail.first().map(|t| t.kind),
        Some(Kind::LBrace | Kind::LParen)
    );
    if grouped {
        tail = &tail[1..];
    }
    match tail.first().map(|t| t.kind) {
        Some(Kind::Plus) => tail = &tail[1..],
        Some(Kind::Minus) if notation == Notation::Exp => tail = &tail[1..],
        _ => {}
    }
    let Some(Kind::Number(digits)) = tail.first().map(|t| t.kind) else {
        return false;
    };
    (!grouped || !matches!(tail.get(1).map(|t| t.kind), Some(Kind::Div)))
        && digits.bytes().all(|c| c.is_ascii_digit())
        && (digits.bytes().any(|c| c != b'0') || i > 0 && tokens[i - 1].kind == Kind::Euler)
}

pub(super) fn arithmetic_parser<'a, 'b, 'c>(
    input: &'a str,
    text: &'a str,
    offset: usize,
    notation: Notation,
    domain: &'a Domain,
    budget: &'b mut Budget<'c>,
) -> Result<Parser<'a, 'b, 'c>, Fault> {
    let name = match notation {
        Notation::Exp => 'e',
        Notation::Named(name) => name,
    };
    let tokens = lex_expression(
        text,
        offset,
        Some(name),
        AnswerType::Auto,
        domain,
        notation == Notation::Exp,
        budget,
    )?;
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Exp | Kind::Euler if notation == Notation::Exp => {}
            Kind::Variable(ch) if notation == Notation::Named(ch) => {}
            Kind::Pow if supported_power(&tokens, i, notation) => {}
            Kind::Number(_)
            | Kind::Plus
            | Kind::Minus
            | Kind::Mul
            | Kind::Div
            | Kind::Frac
            | Kind::LParen
            | Kind::RParen
            | Kind::LBrace
            | Kind::RBrace
            | Kind::LeftSize
            | Kind::RightSize
            | Kind::End => {}
            _ => {
                return Err(Fault::unsupported(
                    "expected one scalar symbol and rational arithmetic",
                )
                .at(token.offset));
            }
        }
    }
    Ok(Parser::new(input, domain, tokens, budget))
}

pub(super) fn parse(
    input: &str,
    text: &str,
    offset: usize,
    notation: Notation,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let domain = match notation {
        Notation::Exp => Domain::RationalFunction('e'),
        Notation::Named(name) => Domain::Math(name, AnswerType::Auto),
    };
    let mut parser = arithmetic_parser(input, text, offset, notation, &domain, budget)?;
    let term = parser.sum(0)?;
    parser.end()?;
    parser.budget.charge(0)?;
    match notation {
        Notation::Exp => Ok(term.into_function()?.into_exponential()),
        Notation::Named('e') => Ok(Value::PowerBase(term.polynomial()?)),
        Notation::Named(name) => {
            let poly = term.polynomial()?;
            if poly.0.len() <= 2 {
                return Err(Fault::unsupported(
                    "expected a nonlinear polynomial in the named symbol",
                )
                .at(offset));
            }
            Ok(Value::NamedPolynomial(name, poly))
        }
    }
}

pub(crate) fn coefficients(
    input: &str,
    text: &str,
    name: char,
    budget: &mut Budget,
) -> Result<Poly, Fault> {
    coefficients_in(
        input,
        text,
        name,
        &Domain::Math(name, AnswerType::Auto),
        budget,
    )
}

pub(super) fn coefficients_in(
    input: &str,
    text: &str,
    name: char,
    domain: &Domain,
    budget: &mut Budget,
) -> Result<Poly, Fault> {
    if text.is_empty() {
        return Err(Fault::unsupported("expected a polynomial expression"));
    }
    let at = text.as_ptr() as usize - input.as_ptr() as usize;
    let mut p = arithmetic_parser(input, text, at, Notation::Named(name), domain, budget)?;
    let value = p.sum(0)?.polynomial()?;
    p.end()?;
    Ok(value)
}

impl Parser<'_, '_, '_> {
    pub(super) fn exponential_base(&mut self) -> Result<Term, Fault> {
        if matches!(self.domain, Domain::Math(..) | Domain::Multivariate(_)) {
            return Term::Polynomial(Poly::constant(Q::one()))
                .apply_wave(crate::multivariate::WaveKind::Exp, self.budget);
        }
        Ok(Term::Function(
            Term::Polynomial(Poly::variable(self.budget)?).into_function()?,
        ))
    }

    pub(super) fn exponential(&mut self, depth: usize) -> Result<Term, Fault> {
        let at = self.offset();
        if depth >= self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(at));
        }
        self.cursor += 1;
        if !self.follows_on_same_line() {
            return Err(
                Fault::unsupported("expected an exponential argument on the same line").at(at),
            );
        }
        let sized = self.take(Kind::LeftSize);
        let close = if self.take(Kind::LParen) {
            Kind::RParen
        } else if !sized && self.take(Kind::LBrace) {
            Kind::RBrace
        } else {
            return Err(Fault::unsupported("group the argument of exp").at(self.offset()));
        };
        if matches!(self.domain, Domain::Math(..) | Domain::Multivariate(_)) {
            let arg = self.sum(depth + 1)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            self.require(close, "expected the end of the exponential argument")?;
            return arg
                .apply_wave(crate::multivariate::WaveKind::Exp, self.budget)
                .map_err(|e| e.at(at));
        }
        let negative = self.negative_sign();
        let exponent = self.unsigned_exponent()?;
        if sized {
            self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
        }
        self.require(
            close,
            "expected the end of the integer exponential argument",
        )?;
        self.exponential_base()?
            .pow(exponent, negative, self.budget)
            .map_err(|e| e.at(at))
    }
}
