//! Verify each earlier submission against the final line, without using
//! the reference answer. A failed proof leaves the whole response in review.
use super::{
    AnswerType, Budget, Domain, Fault, Kind, Parser, Q, Status, Value, definition::Output, lex,
};
use crate::algebra::{checked, product};
use crate::extraction::{LineFact, LineHistory, pos, prior_line_claims};
use num_traits::{One, Zero};

pub(super) fn check(
    source: crate::extraction::CartesianSource<'_>,
    history: LineHistory<'_>,
    value: &Value,
    mut used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let input = source.input;
    let claims = prior_line_claims(source, history, budget)?;
    let real = Domain::Math('x', AnswerType::Auto);
    let mut coefficients: Option<[Q; 3]> = None;
    for (kind, claim) in claims {
        let at = pos(input, claim);
        if claim.len() > 256 {
            return Err(
                Fault::new(Status::Inconclusive, "an earlier line claim is too long").at(at),
            );
        }
        let attempted = (|| {
            let domain = if kind == LineFact::Equation {
                super::coordinate_domain(false)
            } else {
                &real
            };
            let tokens = lex(claim, at, None, AnswerType::Auto, domain, budget)?;
            let tokens = if kind == LineFact::Calculation && claim.contains('(') {
                point_products(tokens, budget)?
            } else {
                tokens
            };
            used += tokens.len() - 1;
            if used > budget.limits.tokens {
                return Err(
                    Fault::limit("syntax token limit exceeded by earlier line claims").at(at),
                );
            }
            let mut p = Parser::new(input, domain, tokens, budget).without_variable();
            if kind == LineFact::Equation {
                let prior = p.coordinate_equation(claim)?;
                return match (value, &prior) {
                    (
                        Value::Definition(Output::CartesianLine, graph),
                        Value::MultivariateEquation(equation, None),
                    ) => equation.matches_graph(graph, p.budget),
                    _ => Ok(value == &prior),
                };
            }
            // Both representations supply a*x + b*y = c in the x,y plane.
            let row = if let Some(row) = &coefficients {
                row
            } else {
                coefficients.insert(match value {
                    Value::Definition(Output::CartesianLine, polynomial) => [
                        -polynomial.0.get(1).cloned().unwrap_or_default(),
                        Q::one(),
                        polynomial.0.first().cloned().unwrap_or_default(),
                    ],
                    Value::MultivariateEquation(e, None) if e.affine => {
                        p.budget.charge(e.residual.len() as u64)?;
                        e.residual.plane_row()?
                    }
                    _ => return Ok(false),
                })
            };
            property(&mut p, kind, row)
        })();
        match attempted {
            Ok(true) => {}
            Err(fault)
                if matches!(
                    fault.status,
                    Status::ResourceLimitExceeded
                        | Status::Timeout
                        | Status::Cancelled
                        | Status::InternalExecutionFailure
                ) =>
            {
                return Err(fault);
            }
            _ => {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "an earlier line claim does not confirm the final equation",
                )
                .at(at));
            }
        }
    }
    budget.charge(0)
}

// In a point substitution only, an integer coefficient can precede a
// parenthesized coordinate, as in 2(-1)+3(2). Do not reinterpret decimal
// repetitions, a slash denominator or a power. Count every inserted operator.
fn point_products<'a>(
    tokens: Vec<super::Token<'a>>,
    budget: &mut Budget,
) -> Result<Vec<super::Token<'a>>, Fault> {
    // A sign can separate a coefficient from a slash or a power, as
    // in 3/-1(2) or 2^-1(2). Keep the ordinary grammar for such work.
    if tokens
        .iter()
        .any(|t| matches!(t.kind, Kind::Div | Kind::Pow))
    {
        return Ok(tokens);
    }
    let mut expanded = Vec::new();
    let mut start = 0;
    for (index, token) in tokens.iter().enumerate() {
        if token.kind == Kind::LParen
            && index > 0
            && let Kind::Number(n) = tokens[index - 1].kind
            && n.bytes().all(|c| c.is_ascii_digit())
            && (index == 1
                || matches!(
                    tokens[index - 2].kind,
                    Kind::Plus | Kind::Minus | Kind::Relation(super::Op::Eq) | Kind::LParen
                ))
        {
            budget.charge(1)?;
            if start == 0 {
                expanded.reserve_exact(tokens.len() + 1);
            }
            expanded.extend_from_slice(&tokens[start..index]);
            start = index;
            expanded.push(super::Token {
                kind: Kind::Mul,
                offset: token.offset,
            });
        }
    }
    if start == 0 {
        return Ok(tokens);
    }
    expanded.extend_from_slice(&tokens[start..]);
    Ok(expanded)
}

fn property(p: &mut Parser<'_, '_, '_>, kind: LineFact, [a, b, c]: &[Q; 3]) -> Result<bool, Fault> {
    let point = kind == LineFact::Point
        || (matches!(kind, LineFact::XIntercept | LineFact::YIntercept)
            && p.peek() == Kind::LParen
            && p.tokens.iter().any(|t| t.kind == Kind::Comma));
    if point {
        p.require(Kind::LParen, "expected a point on the line")?;
        if p.budget.limits.depth == 0 {
            return Err(Fault::limit("syntax depth exceeded by line point").at(p.offset()));
        }
        let x = p.sum(1)?.constant()?;
        p.require(Kind::Comma, "expected two point coordinates")?;
        let y = p.sum(1)?.constant()?;
        p.require(Kind::RParen, "expected a complete point")?;
        p.end()?;
        // An intercept needs the correct axis and a unique intersection.
        if kind == LineFact::XIntercept && (!y.is_zero() || a.is_zero())
            || kind == LineFact::YIntercept && (!x.is_zero() || b.is_zero())
        {
            return Ok(false);
        }
        return Ok(checked(
            product(a, &x, p.budget)? + product(b, &y, p.budget)?,
            p.budget,
        )? == *c);
    }

    // Check the entire chain in "the slope is -1/(1/2) = -2".
    let value = p.sum(0)?.constant()?;
    if kind == LineFact::Calculation && p.peek() != Kind::Relation(super::Op::Eq) {
        return Ok(false);
    }
    while p.take(Kind::Relation(super::Op::Eq)) {
        if p.sum(0)?.constant()? != value {
            return Ok(false);
        }
    }
    p.end()?;
    Ok(match kind {
        LineFact::Calculation => true,
        LineFact::Slope => !b.is_zero() && product(b, &value, p.budget)? == -a,
        LineFact::YIntercept => !b.is_zero() && product(b, &value, p.budget)? == *c,
        // A line perpendicular to a*x+b*y=c has slope b/a when a != 0.
        // The construction proof established perpendicularity separately.
        LineFact::PerpendicularSlope => !a.is_zero() && product(a, &value, p.budget)? == *b,
        LineFact::XIntercept => !a.is_zero() && product(a, &value, p.budget)? == *c,
        _ => false,
    })
}
