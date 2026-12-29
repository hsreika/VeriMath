use super::power::{Notation, arithmetic_parser, coefficients, coefficients_in};
use super::{Kind, Parser};
use crate::algebra::Poly;
use crate::{AnswerType, Budget, Domain, Fault, Value};
use num_integer::Integer;
use num_traits::One;

pub(super) fn parse(
    source: crate::extraction::AnswerSource<'_>,
    answer: &str,
    name: char,
    domain: &Domain,
    mode: crate::Extraction,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let input = source.input;
    let at = answer.as_ptr() as usize - input.as_ptr() as usize;
    let polynomial = coefficients_in(input, answer, name, domain, budget)?;
    if polynomial.0.len() < 3 || !polynomial.0.iter().all(|q| q.is_integer()) {
        return Err(Fault::unsupported(
            "expected a nonlinear polynomial with integer coefficients",
        )
        .at(at));
    }
    let previous = if mode != crate::Extraction::Strict {
        let history =
            crate::extraction::check_polynomial_expression(source, answer, domain, name, budget)?;
        if let Some((subject, _)) = history.subject
            && coefficients_in(input, subject, name, domain, budget)? != polynomial
        {
            return Err(Fault::new(
                crate::Status::Inconclusive,
                "the stated polynomial disagrees with the result",
            )
            .at(crate::extraction::pos(input, subject)));
        }
        history.display
    } else {
        None
    };
    let mut parser = arithmetic_parser(input, answer, at, Notation::Named(name), domain, budget)?;
    if let Some(display) = previous {
        super::power::check_display(
            input,
            display,
            name,
            super::power::Corroboration::Factored(&polynomial, parser.tokens.len() - 1),
            parser.budget,
        )?;
    }
    let missing_form = match parser.linear_factors(name) {
        Ok(()) => None,
        Err(fault)
            if matches!(
                fault.status,
                crate::Status::Inconclusive
                    | crate::Status::UnsupportedExpression
                    | crate::Status::ParseFailure
            ) =>
        {
            Some(fault.offset.unwrap_or(at))
        }
        Err(fault) => return Err(fault),
    };
    budget.charge(0)?;
    Ok(Value::LinearFactorization(polynomial, missing_form))
}

pub(super) fn check_completion(
    source: crate::extraction::AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
    name: char,
    coefficients: &Poly,
    used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let input = source.input;
    let history =
        crate::extraction::check_polynomial_expression(source, answer, domain, name, budget)?;
    if let Some(display) = history.display {
        super::power::check_display(
            input,
            display,
            name,
            super::power::Corroboration::Inferred(coefficients, used),
            budget,
        )?;
    }
    if let Some((subject, factored)) = history.subject {
        check_subject(input, subject, answer, name, coefficients, factored, budget)?;
    }
    Ok(())
}

fn check_subject(
    input: &str,
    subject: &str,
    answer: &str,
    name: char,
    reference: &Poly,
    factored: bool,
    budget: &mut Budget,
) -> Result<(), Fault> {
    if coefficients(input, subject, name, budget)? != *reference {
        return Err(Fault::new(
            crate::Status::Inconclusive,
            "the stated polynomial disagrees with the result",
        )
        .at(subject.as_ptr() as usize - input.as_ptr() as usize));
    }
    if factored {
        let at = answer.as_ptr() as usize - input.as_ptr() as usize;
        let domain = Domain::Math(name, AnswerType::Auto);
        let mut p = arithmetic_parser(input, answer, at, Notation::Named(name), &domain, budget)?;
        p.linear_factors(name)?;
    }
    Ok(())
}

impl Parser<'_, '_, '_> {
    // A nonzero integer content times primitive integer linear factors is
    // completely split. The caller has already verified the expanded product.
    fn linear_factors(&mut self, name: char) -> Result<(), Fault> {
        let issue = |at| {
            Fault::new(
                crate::Status::Inconclusive,
                "expected a product of primitive linear factors",
            )
            .at(at)
        };
        self.negative_sign();
        if let Kind::Number(digits) = self.peek() {
            if !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(issue(self.offset()));
            }
            self.cursor += 1;
            self.take(Kind::Mul);
        }
        loop {
            let at = self.offset();
            if !self.take(Kind::Variable(name)) {
                let sized = self.take(Kind::LeftSize);
                if !self.take(Kind::LParen) {
                    return Err(issue(at));
                }
                let start = self.cursor;
                let poly = self.sum(1)?.polynomial()?;
                let [b, a] = poly.0.as_slice() else {
                    return Err(issue(at));
                };
                let (a, b) = (a.ratio(), b.ratio());
                self.budget
                    .charge(1 + a.numer().bits().max(b.numer().bits()) / 64)?;
                let mut variable_count = 0;
                let linear_syntax = self.tokens[start..self.cursor]
                    .iter()
                    .all(|t| match t.kind {
                        Kind::Number(text) => text.bytes().all(|b| b.is_ascii_digit()),
                        Kind::Variable(_) => {
                            variable_count += 1;
                            variable_count == 1
                        }
                        Kind::Plus | Kind::Minus | Kind::Mul => true,
                        _ => false,
                    });
                if !linear_syntax
                    || !a.is_integer()
                    || !b.is_integer()
                    || !a.numer().gcd(b.numer()).is_one()
                {
                    return Err(issue(at));
                }
                if sized {
                    self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
                }
                self.require(Kind::RParen, "expected the end of the linear factor")?;
            }
            if self.take(Kind::Pow) {
                let closer = if self.take(Kind::LBrace) {
                    Some(Kind::RBrace)
                } else if self.take(Kind::LParen) {
                    Some(Kind::RParen)
                } else {
                    None
                };
                self.take(Kind::Plus);
                if self.unsigned_exponent()? == 0 {
                    return Err(issue(at));
                }
                if let Some(end) = closer {
                    self.require(end, "expected the end of the multiplicity")?;
                }
            }
            if self.peek() == Kind::End {
                return Ok(());
            }
            self.take(Kind::Mul);
        }
    }
}
