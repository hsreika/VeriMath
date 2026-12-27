//! Check the geometric claims in accepted Cartesian equation completions.
use super::{AnswerType, Budget, Domain, Fault, Kind, Parser, Q, Status, lex};
use crate::algebra::product;
use crate::extraction::{ConicFact, locus_heading, pos};
use crate::multivariate::{Conic, Equation, Locus};
use crate::relation::Point;
use num_traits::Zero;

pub(super) fn check(
    source: crate::extraction::CartesianSource<'_>,
    answer: &str,
    eq: &Equation,
    used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let input = source.input;
    let (prefix, named) = locus_heading(source, answer)?;
    let at = pos(input, answer);
    let review = || {
        Fault::new(
            Status::Inconclusive,
            "the equation does not confirm the named real locus",
        )
        .at(at)
    };
    if let Some(Locus::Line | Locus::Plane) = named {
        return if eq.nonconstant_affine() {
            Ok(())
        } else {
            Err(review())
        };
    }
    if named.is_none() && (eq.affine || prefix.is_empty()) {
        return Ok(());
    }
    let claims = crate::extraction::conic_claims(input, prefix, named, budget)?;
    if named.is_none() && claims.is_empty() {
        return Ok(());
    }
    let conic = eq.conic(budget).map_err(|e| e.at(at))?.ok_or_else(review)?;
    let kind = conic
        .shape(budget)
        .map_err(|e| e.at(at))?
        .ok_or_else(review)?;
    if named.is_some_and(|n| n != kind && !(n == Locus::Ellipse && kind == Locus::Circle)) {
        return Err(review());
    }
    properties(input, &conic, kind, claims, used, budget)
}

/// An explicit y=ax²+bx+c and its implicit residual describe the same
/// parabola. Apply the same checks and share the repeated display budget.
pub(super) fn graph(
    source: crate::extraction::CartesianSource<'_>,
    answer: &str,
    poly: &[Q; 3],
    used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let input = source.input;
    let (prior, heading) = locus_heading(source, answer)?;
    if heading.is_some_and(|heading| heading != Locus::Parabola) {
        return Err(Fault::new(
            Status::Inconclusive,
            "the quadratic graph does not confirm the named real locus",
        )
        .at(pos(input, answer)));
    }
    if prior.is_empty() {
        return Ok(());
    }
    let claims = crate::extraction::conic_claims(input, prior, Some(Locus::Parabola), budget)?;
    if claims.is_empty() {
        return Ok(());
    }
    properties(
        input,
        &Conic::from_quadratic(poly),
        Locus::Parabola,
        claims,
        used,
        budget,
    )
}

fn properties(
    input: &str,
    conic: &Conic,
    kind: Locus,
    claims: Vec<(ConicFact, &str)>,
    mut used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let domain = Domain::Math('x', AnswerType::Auto);
    for (role, claim) in claims {
        let at = pos(input, claim);
        let review = || {
            Fault::new(
                Status::Inconclusive,
                "an earlier geometric claim does not confirm the final equation",
            )
            .at(at)
        };
        if claim.is_empty() || claim.len() > 256 {
            return Err(review());
        }
        let result = (|| {
            // In r²=h²+k²=..., the center (h,k) is one radius from
            // the origin. Certify that geometric statement, count its
            // eight tokens, and still parse every following value.
            let mut claim = claim;
            if role == ConicFact::RadiusSquared
                && let Some((first, rest)) = claim.split_once('=')
                && matches!(
                    first.split_ascii_whitespace().collect::<String>().as_str(),
                    "h^2+k^2" | "k^2+h^2"
                )
            {
                used += 8;
                budget.charge(8)?;
                if kind != Locus::Circle || !conic.contains(&Q::zero(), &Q::zero(), budget)? {
                    return Ok(false);
                }
                claim = rest.trim();
            }
            let crossing = matches!(
                role,
                ConicFact::CenterOnLine | ConicFact::CenterOnX | ConicFact::CenterOnY
            );
            let domain = if crossing {
                super::coordinate_domain(false)
            } else {
                &domain
            };
            let tokens = lex(
                claim,
                pos(input, claim),
                None,
                AnswerType::Auto,
                domain,
                budget,
            )?;
            used += tokens.len() - 1;
            if used > budget.limits.tokens {
                return Err(Fault::limit(
                    "syntax token limit exceeded by earlier conic claims",
                ));
            }
            let mut p = Parser::new(input, domain, tokens, budget).without_variable();
            property(&mut p, conic, kind, role, claim)
        })();
        match result {
            Ok(true) => {}
            Err(e)
                if matches!(
                    e.status,
                    Status::ResourceLimitExceeded
                        | Status::Timeout
                        | Status::Cancelled
                        | Status::InternalExecutionFailure
                ) =>
            {
                return Err(e.at(at));
            }
            _ => return Err(review()),
        }
    }
    Ok(())
}

fn property(
    p: &mut Parser<'_, '_, '_>,
    conic: &Conic,
    kind: Locus,
    role: ConicFact,
    claim: &str,
) -> Result<bool, Fault> {
    match role {
        ConicFact::CenterOnLine | ConicFact::CenterOnX | ConicFact::CenterOnY => {
            let super::Value::MultivariateEquation(line, _) = p.coordinate_equation(claim)? else {
                return Ok(false);
            };
            Ok(kind != Locus::Parabola && center_on_line(conic, line, role, p.budget)?)
        }
        ConicFact::Center | ConicFact::Point | ConicFact::Vertex => {
            p.require(Kind::LParen, "expected a coordinate pair")?;
            if p.budget.limits.depth == 0 {
                return Err(Fault::limit("syntax depth exceeded by conic point"));
            }
            let x = p.sum(1)?.constant()?;
            p.require(Kind::Comma, "expected a pair of coordinates")?;
            let y = p.sum(1)?.constant()?;
            p.require(Kind::RParen, "expected a complete pair")?;
            p.end()?;
            if role == ConicFact::Point {
                conic.contains(&x, &y, p.budget)
            } else if role == ConicFact::Vertex {
                Ok(kind == Locus::Parabola && conic.has_vertex(&x, &y, p.budget)?)
            } else {
                Ok(kind != Locus::Parabola && conic.center(p.budget)? == (x, y))
            }
        }
        _ if kind != Locus::Circle => Ok(false),
        ConicFact::Diameter | ConicFact::Radius | ConicFact::RadiusSquared => {
            let mut square = conic.radius_squared(p.budget)?;
            if role == ConicFact::Diameter {
                square = product(&square, &Q::from_unsigned(4, 1), p.budget)?;
            }
            loop {
                let value = p.sum(0)?;
                if role == ConicFact::RadiusSquared {
                    if value.constant()? != square {
                        return Ok(false);
                    }
                } else {
                    let c = value.into_constant()?;
                    if Point::from_constant(&c, p.budget)? <= Point::Rational(Q::zero())
                        || c.mul(&c, p.budget)?.into_rational().ok().as_ref() != Some(&square)
                    {
                        return Ok(false);
                    }
                }
                if !p.take(Kind::Relation(super::Op::Eq)) {
                    break;
                }
            }
            p.end()?;
            Ok(true)
        }
    }
}

/// Only the response can supply the parameter, never the reference.
/// The axis comes first in (a,x,y) and (b,x,y) because fields are sorted.
pub(super) fn parameterized(
    input: &str,
    body: &str,
    binding: crate::extraction::AxisBinding<'_>,
    used: &mut usize,
    expected: &Equation,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let at = pos(input, body);
    let attempted = (|| {
        let domain = Domain::Multivariate(
            crate::multivariate::declarations(if binding.name == 'a' {
                "a,x,y"
            } else {
                "b,x,y"
            })
            .expect("static Cartesian fields")
            .into(),
        );
        // A standard-form calculation has a rational expression on
        // the left and the literal 1 on the right. Parse the expression
        // under its own grammar, then substitute before making an equation.
        let Some((lhs, "1")) = body.split_once('=').map(|(l, r)| (l.trim(), r.trim())) else {
            return Ok(false);
        };
        let tokens = lex(
            lhs,
            pos(input, lhs),
            None,
            AnswerType::Auto,
            &domain,
            budget,
        )?;
        // All visible parameter declarations and the final =1 count.
        *used += tokens.len() - 1 + 2 + binding.tokens;
        if binding.grouped && budget.limits.depth == 0 {
            return Err(Fault::limit("syntax depth exceeded by axis exponent"));
        }
        if *used > budget.limits.tokens {
            return Err(Fault::limit(
                "syntax token limit exceeded by a parameterized equation",
            ));
        }
        budget.charge((2 + binding.tokens) as u64)?;
        let square = crate::algebra::decimal(binding.squared, budget)?;
        let mut p = Parser::new(input, &domain, tokens, budget);
        let lhs = p.sum(0)?.into_fraction()?;
        let rhs = crate::multivariate::Polynomial::constant(Q::from_unsigned(1, 1));
        p.end()?;
        let lhs = lhs.bind_square(square, p.budget)?;
        Ok(&lhs.equation(rhs, p.budget)? == expected)
    })();
    match attempted {
        Ok(true) => Ok(()),
        Err(e)
            if matches!(
                e.status,
                Status::ResourceLimitExceeded
                    | Status::Timeout
                    | Status::Cancelled
                    | Status::InternalExecutionFailure
            ) =>
        {
            Err(e.at(at))
        }
        _ => Err(Fault::new(
            Status::Inconclusive,
            "the parameterized equation does not confirm the final equation",
        )
        .at(at)),
    }
}

/// Only a non-degenerate circle can have its center determined by
/// perpendicular bisectors. Check each claimed bisector independently.
pub(super) fn bisector(
    p: &mut Parser<'_, '_, '_>,
    eq: &Equation,
    source: &str,
    used: &mut usize,
) -> Result<(), Fault> {
    let at = pos(p.input, source);
    let review = || {
        Fault::new(
            Status::Inconclusive,
            "the claimed bisector does not contain the circle center",
        )
        .at(at)
    };
    let super::Value::MultivariateEquation(line, _) = p.earlier_equation(source, used)? else {
        return Err(review());
    };
    let Some(curve) = eq.conic(p.budget).map_err(|e| e.at(at))? else {
        return Err(review());
    };
    if curve.shape(p.budget).map_err(|e| e.at(at))? != Some(Locus::Circle)
        || !center_on_line(&curve, line, ConicFact::CenterOnLine, p.budget).map_err(|e| e.at(at))?
    {
        return Err(review());
    }
    Ok(())
}

fn center_on_line(
    curve: &Conic,
    line: Equation,
    role: ConicFact,
    budget: &mut Budget,
) -> Result<bool, Fault> {
    if !line.nonconstant_affine() {
        return Ok(false);
    }
    let row = line.residual.into_linear_row(2)?;
    let (x, y) = curve.center(budget)?;
    if (role == ConicFact::CenterOnX && (row[0].is_zero() || !y.is_zero()))
        || (role == ConicFact::CenterOnY && (row[1].is_zero() || !x.is_zero()))
    {
        return Ok(false);
    }
    let ax = product(&row[0], &x, budget)?;
    let by = product(&row[1], &y, budget)?;
    Ok(crate::algebra::checked(ax + by, budget)? == row[2])
}
