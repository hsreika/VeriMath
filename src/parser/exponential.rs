use super::{Kind, Parser, Token, lex_expression};
use crate::algebra::Poly;
use crate::term::Term;
use crate::{AnswerType, Budget, Domain, Fault, Value};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Notation {
    Exp,
    NamedBase,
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
    (rest
        .strip_prefix('e')
        .is_some_and(|tail| !tail.starts_with(|c: char| c.is_ascii_alphanumeric()))
        && text.contains(['^', '*', '/', '+', '-', '−', '{']))
    .then_some(Notation::NamedBase)
}

// Outer integer powers are checked before evaluating a subexpression. A
// plain e can be zero. Reserve the zeroth power here for the explicit constant.
fn supported_power(tokens: &[Token<'_>], i: usize, notation: Notation) -> bool {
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

pub(super) fn parse(
    input: &str,
    text: &str,
    offset: usize,
    notation: Notation,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let domain = match notation {
        Notation::Exp => Domain::RationalFunction('e'),
        Notation::NamedBase => Domain::Math('e', AnswerType::Auto),
    };
    let tokens = lex_expression(
        text,
        offset,
        Some('e'),
        AnswerType::Auto,
        &domain,
        true,
        budget,
    )?;
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Exp | Kind::Euler if notation == Notation::Exp => {}
            Kind::Variable('e') if notation == Notation::NamedBase => {}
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
                    "expected one exponential notation and rational arithmetic",
                )
                .at(token.offset));
            }
        }
    }
    let mut parser = Parser {
        input,
        domain: &domain,
        tokens,
        cursor: 0,
        variable_in_scope: true,
        budget,
    };
    let term = parser.sum(0)?;
    parser.end()?;
    parser.budget.charge(0)?;
    match notation {
        Notation::Exp => Ok(term.into_function()?.into_exponential()),
        Notation::NamedBase => Ok(Value::PowerBase(term.polynomial()?)),
    }
}

impl Parser<'_, '_, '_> {
    pub(super) fn exponential_base(&mut self) -> Result<Term, Fault> {
        Ok(Term::Function(
            Term::Polynomial(Poly::variable(self.budget)?).into_function()?,
        ))
    }

    pub(super) fn integer_exponential(&mut self, depth: usize) -> Result<Term, Fault> {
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
            return Err(Fault::unsupported("group the integer argument of exp").at(self.offset()));
        };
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
