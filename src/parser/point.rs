use super::{Constant, Kind, Op, Parser, lex};
use crate::{AnswerType, Budget, Domain, Extraction, Fault, Status, Value};

pub(super) fn point(
    input: &str,
    answer: &str,
    domain: &Domain,
    mode: Extraction,
    budget: &mut Budget,
) -> Result<Option<Value>, Fault> {
    let attached = answer.chars().next().filter(char::is_ascii_uppercase);
    let evidence = if mode == Extraction::Strict {
        attached.map(|name| (name, ""))
    } else {
        crate::extraction::point_label(input, answer, attached, domain)?
    };
    let Some((label, history)) = evidence else {
        return Ok(None);
    };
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
    let mut used = header_tokens + tokens.len() - 1;
    let mut parser = Parser::new(input, domain, tokens, budget).without_variable();
    let coordinates = parser.tuple_values()?;
    if !matches!(coordinates.len(), 2 | 3) {
        return Err(Fault::unsupported("expected two or three point coordinates").at(offset));
    }
    if !history.is_empty() {
        check_calculation(&mut parser, history, label, &coordinates, &mut used, offset)?;
    }
    budget.charge(0)?;
    Ok(Some(Value::NamedPoint(label, coordinates)))
}

fn check_calculation(
    parser: &mut Parser<'_, '_, '_>,
    history: &str,
    label: char,
    coordinates: &[Constant],
    used: &mut usize,
    offset: usize,
) -> Result<(), Fault> {
    let (input, domain) = (parser.input, parser.domain);
    parser.budget.charge(history.len() as u64)?;
    let claims = crate::extraction::point_claims(history, label, &[]).map_err(|e| e.at(offset))?;
    let first = claims.first().ok_or_else(|| {
        Fault::new(
            Status::Inconclusive,
            "expected a labelled coordinate calculation",
        )
        .at(offset)
    })?;
    let first_at = first.as_ptr() as usize;
    let mut bindings = Vec::new();
    let mut calculated = false;
    for claim in &claims {
        let mut step = point_parser(input, claim, domain, used, parser.budget)?;
        for token in &step.tokens {
            let Kind::PointName(name) = token.kind else {
                continue;
            };
            if name == label {
                return Err(Fault::unsupported("self-referential point").at(token.offset));
            }
            if bindings.iter().any(|(n, _)| *n == name) {
                continue;
            }
            step.budget.charge(history.len() as u64)?;
            let definitions = crate::extraction::point_claims(history, name, &claims)
                .map_err(|e| e.at(token.offset))?;
            let mut bound = None;
            for definition in definitions {
                if definition.as_ptr() as usize >= first_at {
                    return Err(Fault::unsupported("late point definition").at(token.offset));
                }
                let value =
                    point_parser(input, definition, domain, used, step.budget)?.tuple_values()?;
                if bound.as_ref().is_some_and(|prior| prior != &value) {
                    return Err(
                        Fault::new(Status::Inconclusive, "conflicting point definitions")
                            .at(token.offset),
                    );
                }
                bound = Some(value);
            }
            bindings.push((
                name,
                bound.ok_or_else(|| {
                    Fault::unsupported("unbound point in vector calculation").at(token.offset)
                })?,
            ));
        }
        loop {
            let at = step.offset();
            let (value, operation) = step.vector_sum(&bindings, coordinates.len())?;
            calculated |= operation;
            if value != coordinates {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "coordinate calculation disagrees with the conclusion",
                )
                .at(at));
            }
            if !step.take(Kind::Relation(Op::Eq)) {
                break;
            }
        }
        step.end()?;
    }
    if !calculated {
        return Err(Fault::new(
            Status::Inconclusive,
            "expected vector arithmetic before the coordinate conclusion",
        )
        .at(offset));
    }
    Ok(())
}

fn point_parser<'a, 'b, 'c>(
    input: &'a str,
    text: &'a str,
    domain: &'a Domain,
    used: &mut usize,
    budget: &'b mut Budget<'c>,
) -> Result<Parser<'a, 'b, 'c>, Fault> {
    let at = text.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(text, at, None, AnswerType::Tuple, domain, budget)?;
    // Count the point and its binding, discounting the end sentinel.
    *used += tokens.len() + 1;
    if *used > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded by coordinate calculations").at(at));
    }
    budget.charge(text.len() as u64 + 2)?;
    Ok(Parser::new(input, domain, tokens, budget).without_variable())
}

impl Parser<'_, '_, '_> {
    fn grouped_factor(&self) -> bool {
        let start = self.cursor + usize::from(self.peek() == Kind::LeftSize);
        if self.tokens[start].kind != Kind::LParen {
            return false;
        }
        let mut depth = 0;
        for token in &self.tokens[start + 1..] {
            match token.kind {
                Kind::LParen => depth += 1,
                Kind::Comma if depth == 0 => return false,
                Kind::RParen if depth == 0 => return true,
                Kind::RParen => depth -= 1,
                _ => {}
            }
        }
        false
    }

    fn coefficient_join(&mut self) -> Result<(), Fault> {
        if !self.take(Kind::Mul) && !self.continues_line() {
            return Err(
                Fault::unsupported("implicit factors must be on the same line").at(self.offset()),
            );
        }
        Ok(())
    }

    fn vector_sum(
        &mut self,
        bindings: &[(char, Vec<Constant>)],
        dimension: usize,
    ) -> Result<(Vec<Constant>, bool), Fault> {
        let mut sum: Vec<Constant> = Vec::new();
        let mut arithmetic = false;
        let mut remaining = 64;
        loop {
            let at = self.offset();
            let subtract = self.negative_sign();
            arithmetic |= subtract;
            let mut scale = if matches!(self.peek(), Kind::Number(_) | Kind::Frac) {
                let factor = self.signed(0)?.into_constant().map_err(|e| e.at(at))?;
                self.coefficient_join()?;
                arithmetic = true;
                Some(factor)
            } else {
                None
            };
            // A grouped scalar has no comma at its outer depth. Parse the
            // entire group as a constant before consuming its vector operand.
            if self.grouped_factor() {
                let factor = self.signed(0)?.into_constant().map_err(|e| e.at(at))?;
                scale = Some(if let Some(old) = scale {
                    old.mul(&factor, self.budget).map_err(|e| e.at(at))?
                } else {
                    factor
                });
                self.coefficient_join()?;
                arithmetic = true;
            }
            let values = if let Kind::PointName(name) = self.peek() {
                self.cursor += 1;
                bindings
                    .iter()
                    .find(|(n, _)| *n == name)
                    .ok_or_else(|| Fault::unsupported("unbound point").at(at))?
                    .1
                    .clone()
            } else {
                self.tuple(0, &mut remaining)?
            };
            if values.len() != dimension {
                return Err(Fault::new(Status::Inconclusive, "vector dimensions differ").at(at));
            }
            if sum.is_empty() {
                sum.resize_with(dimension, Constant::default);
            }
            for (total, mut value) in sum.iter_mut().zip(values) {
                if let Some(factor) = &scale {
                    value = factor.mul(&value, self.budget).map_err(|e| e.at(at))?;
                }
                *total = std::mem::take(total)
                    .add(value, subtract, self.budget)
                    .map_err(|e| e.at(at))?;
            }
            if !matches!(self.peek(), Kind::Plus | Kind::Minus) {
                break;
            }
            arithmetic = true;
        }
        Ok((sum, arithmetic))
    }
}
