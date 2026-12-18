//! A failed automatic lookup can still be an identity in scalar parameters.
//! Build the ring independently on each side, never from the answer key.
use super::{Kind, Parser, Term, factorization, lex, power};
use crate::{AnswerType, Budget, Domain, Extraction, Fault, Value, multivariate, units::Unit};

pub(super) fn names(s: &str) -> Option<u32> {
    if s.len() > 1024 || s.len() < 3 {
        return None;
    }
    let mut mask = 0_u32;
    let mut fraction = false;
    let mut operation = false;
    let mut rest = s;
    while let Some(&ch) = rest.as_bytes().first() {
        match ch {
            b'\\' => {
                let len = 1 + rest.as_bytes()[1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .count();
                match &rest[..len] {
                    r"\frac" | r"\dfrac" | r"\tfrac" => fraction = true,
                    r"\left" | r"\right" => {}
                    r"\times" | r"\cdot" => operation = true,
                    _ => return None,
                }
                rest = &rest[len..];
                continue;
            }
            b'e' | b'i' | b'j' => return None,
            b'a'..=b'z' => {
                let following = rest[1..].trim_start();
                if following.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '(')
                    || (mask & (1 << (ch - b'a')) == 0 && Unit::parse(&rest[..1]).is_some())
                {
                    return None;
                }
                mask |= 1 << (ch - b'a');
            }
            b'/' => fraction = true,
            b'^' => {
                let exp = rest[1..].trim_start();
                if !exp
                    .strip_prefix(['{', '('])
                    .unwrap_or(exp)
                    .trim_start()
                    .trim_start_matches('+')
                    .trim_start()
                    .starts_with(|c: char| c.is_ascii_digit())
                {
                    return None;
                }
                operation = true;
            }
            b'*' => operation = true,
            b')' if rest[1..].trim_start().starts_with('(') => operation = true,
            b'+' | b'-' | b'0'..=b'9' | b'(' | b')' | b'{' | b'}' | b'.' | b' ' | b'\t' => {}
            _ if rest.starts_with('×') => operation = true,
            _ if rest.starts_with('−') => {}
            _ => return None,
        }
        rest = &rest[rest.chars().next()?.len_utf8()..];
    }
    match mask.count_ones() {
        1 if fraction && !super::power::indexed(s) => Some(mask),
        2..=8 if operation || fraction => Some(mask),
        _ => None,
    }
}

pub(super) fn parse(
    input: &str,
    s: &str,
    names: u32,
    mode: Extraction,
    outer: &Domain,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let letters: Vec<_> = ('a'..='z')
        .filter(|c| names & (1 << (*c as u8 - b'a')) != 0)
        .collect();
    let list = letters
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let domain = Domain::Multivariate(std::sync::Arc::new(
        multivariate::declarations(&list).map_err(Fault::unsupported)?,
    ));
    let (term, used) = expression(input, s, &domain, letters[0], budget)?;
    let result = match (letters.as_slice(), term) {
        ([name], Term::Multivariate(p)) if p.nonconstant() => {
            Value::NamedPolynomial(*name, p.univariate(budget)?)
        }
        (_, term) => Value::Symbolic(names, Box::new(term.into_fraction()?)),
    };
    if mode == Extraction::Completion {
        if let Value::NamedPolynomial(name, poly) = &result
            && poly.0.len() > 2
        {
            if let Some((subject, factored)) =
                crate::extraction::check_polynomial_expression(input, s, outer, *name, budget)?
            {
                factorization::check_subject(input, subject, s, *name, poly, factored, budget)?;
            }
        } else if let Some(display) = crate::extraction::check_symbolic(input, s, outer, &letters)?
        {
            let at = crate::extraction::pos(input, display);
            let conflict = || {
                Fault::new(
                    crate::Status::Inconclusive,
                    "the preceding symbolic result is unconfirmed",
                )
                .at(at)
            };
            if self::names(display) != Some(names) {
                return Err(conflict());
            }
            let (previous, count) = expression(input, display, &domain, letters[0], budget)?;
            if used + count > budget.limits.tokens {
                return Err(
                    Fault::limit("syntax token limit exceeded by repeated expression").at(at),
                );
            }
            let agrees = match (&result, previous) {
                (Value::NamedPolynomial(_, p), Term::Multivariate(q)) => {
                    *p == q.univariate(budget)?
                }
                (Value::Symbolic(_, p), q) => {
                    p.compare(&q.into_fraction()?, false, budget)?.equivalent() == Some(true)
                }
                _ => false,
            };
            if !agrees {
                return Err(conflict());
            }
        }
    }
    budget.charge(0)?;
    Ok(result)
}

fn expression(
    input: &str,
    s: &str,
    domain: &Domain,
    name: char,
    budget: &mut Budget,
) -> Result<(Term, usize), Fault> {
    let offset = crate::extraction::pos(input, s);
    let tokens = lex(s, offset, None, AnswerType::Auto, domain, budget)?;
    // An unknown function call, separated list or a symbol used as a
    // label cannot establish a product in an undeclared ring.
    for (i, pair) in tokens.windows(2).enumerate() {
        if pair[0].kind == Kind::Pow
            && !power::supported_power(&tokens, i, power::Notation::Named(name))
        {
            return Err(
                Fault::unsupported("inferred parameters require positive integer powers")
                    .at(pair[0].offset),
            );
        }
        if matches!(pair[0].kind, Kind::Indeterminate(_))
            && matches!(
                pair[1].kind,
                Kind::Indeterminate(_) | Kind::LParen | Kind::LeftSize
            )
        {
            return Err(Fault::unsupported(
                "use explicit multiplication between inferred parameters",
            )
            .at(pair[1].offset));
        }
    }
    let mut parser = Parser {
        input,
        domain,
        tokens,
        cursor: 0,
        variable_in_scope: true,
        budget,
    };
    let term = parser.sum(0)?;
    parser.end()?;
    Ok((term, parser.tokens.len() - 1))
}
