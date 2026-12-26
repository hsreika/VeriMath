use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::{Point, quadratic_roots};
use crate::algebra::{Poly, Q, checked};
use crate::{Budget, Fault, Status};

fn unsupported() -> Fault {
    Fault::unsupported("could not certify all real roots in supported exact endpoint forms")
}

/// A complete list of real roots, recording each occurrence. Every branch
/// either accounts for all the roots or returns an inconclusive fault.
pub(super) fn higher_degree_roots(polynomial: &Poly, b: &mut Budget) -> Result<Vec<Point>, Fault> {
    let mut roots = Vec::with_capacity(polynomial.0.len() - 1);
    append_roots(polynomial.clone(), false, &mut roots, b)?;
    Ok(roots)
}

fn append_roots(
    polynomial: Poly,
    square_free: bool,
    roots: &mut Vec<Point>,
    b: &mut Budget,
) -> Result<(), Fault> {
    b.charge(1)?;
    match polynomial.0.as_slice() {
        [] | [_] => return Ok(()),
        [constant, slope] => {
            roots.push(Point::Rational(checked(-constant / slope, b)?));
            return Ok(());
        }
        [constant, linear, leading] => {
            if let Some(pair) = quadratic_roots(leading, linear, constant, b)? {
                roots.extend(pair);
            }
            return Ok(());
        }
        _ => {}
    }

    // Remove powers of x exactly. This also avoids a zero constant term
    // in the rational-root theorem.
    let zeros = polynomial.0.iter().take_while(|c| c.is_zero()).count();
    if zeros != 0 {
        b.charge(zeros as u64)?;
        roots.extend((0..zeros).map(|_| Point::Rational(Q::zero())));
        return append_roots(
            Poly::normalize(polynomial.0[zeros..].to_vec()),
            square_free,
            roots,
            b,
        );
    }

    // The nonzero constant and all other even-power terms can have the
    // same sign. Then the polynomial cannot vanish over the reals, even
    // if it has repeated nonreal factors. No factor search is needed.
    b.charge(polynomial.0.len() as u64)?;
    let positive = polynomial.0[0].is_positive();
    if polynomial.0.iter().enumerate().all(|(power, coefficient)| {
        coefficient.is_zero() || power.is_multiple_of(2) && coefficient.is_positive() == positive
    }) {
        return Ok(());
    }

    // Decompose the characteristic-zero polynomial into square-free
    // layers. The quotient by gcd(f, f') contains one of each distinct
    // factor. Strip that layer from the gcd, emitting only factors whose
    // multiplicity is now known. No recursion per repeated occurrence.
    if !square_free {
        let mut repeated = polynomial.clone().gcd(polynomial.derivative(b)?, b)?;
        if repeated.0.len() > 1 {
            let degree = polynomial.0.len() - 1;
            let mut layer = polynomial.quotient(&repeated, b)?;
            if let [offset, slope] = layer.0.as_slice() {
                let value = checked(-offset / slope, b)?;
                b.charge(degree as u64)?;
                roots.extend(std::iter::repeat_n(Point::Rational(value), degree));
                return Ok(());
            }
            let mut multiplicity = 1usize;
            while layer.0.len() > 1 {
                b.charge(1)?;
                let shared = layer.clone().gcd(repeated.clone(), b)?;
                let exact = layer.quotient(&shared, b)?;
                let start = roots.len();
                append_roots(exact, true, roots, b)?;
                let end = roots.len();
                b.charge(((end - start) * (multiplicity - 1)) as u64)?;
                for _ in 1..multiplicity {
                    roots.extend_from_within(start..end);
                }
                repeated = repeated.quotient(&shared, b)?;
                layer = shared;
                multiplicity += 1;
            }
            return Ok(());
        }
    }

    // This residual is square-free. Sturm's theorem is enough to certify
    // the absence of real roots without factoring over Q or C.
    if !polynomial.clone().has_real_root(b)? {
        return Ok(());
    }

    // An even polynomial is a polynomial in x². Lift each positive
    // rational root through a quadratic; negative ones have no preimages.
    // A positive irrational root of the substituted polynomial may require
    // a higher algebraic degree, which Point cannot represent.
    if polynomial.0.iter().skip(1).step_by(2).all(Zero::is_zero) {
        let reduced = Poly::normalize(polynomial.0.iter().step_by(2).cloned().collect());
        let mut reduced_roots = Vec::new();
        match append_roots(reduced, true, &mut reduced_roots, b) {
            Ok(()) => {
                let mut lifted = Vec::new();
                let mut complete = true;
                for root in reduced_roots {
                    b.charge(8)?;
                    if root < Point::Rational(Q::zero()) {
                        continue;
                    }
                    let Point::Rational(value) = root else {
                        // Some positive irrational y can still come from
                        // two quadratic factors in x. Use exact factoring.
                        complete = false;
                        break;
                    };
                    if let Some(pair) = quadratic_roots(&Q::one(), &Q::zero(), &-value, b)? {
                        lifted.extend(pair);
                    }
                }
                if complete {
                    roots.extend(lifted);
                    return Ok(());
                }
            }
            Err(fault) if fault.status == Status::UnsupportedExpression => {}
            Err(fault) => return Err(fault),
        }
    }

    // A candidate factor is useful only when its division is exact.
    // The remainder still needs a complete real-root proof of its own.
    let Some((factor, rest)) = find_factor(&polynomial, b)? else {
        return Err(unsupported());
    };
    append_roots(factor, true, roots, b)?;
    append_roots(rest, true, roots, b)
}

/// Test a candidate by Horner evaluation over Q.
fn is_root(p: &Poly, candidate: &Q, b: &mut Budget) -> Result<bool, Fault> {
    let mut value = p.0.last().expect("nonconstant polynomial").clone();
    for coefficient in p.0.iter().rev().skip(1) {
        let product = checked(value * candidate, b)?;
        value = checked(product + coefficient, b)?;
    }
    Ok(value.is_zero())
}

/// Find the positive divisors encountered in a bounded deterministic
/// search. Include the complementary divisors of each hit. This is a
/// candidate generator, never evidence that a residual has no real roots.
fn divisors(n: u64, b: &mut Budget) -> Result<Vec<u64>, Fault> {
    const MAX_TRIAL_DIVISIONS: u64 = 512;
    let mut found = Vec::new();
    for d in 1..=n.isqrt().min(MAX_TRIAL_DIVISIONS) {
        b.charge(1)?;
        if n.is_multiple_of(d) {
            found.extend([d, n / d]);
        }
    }
    if !found.is_empty() {
        b.charge(found.len() as u64 * u64::from(found.len().ilog2() + 1))?;
    }
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// Clear denominators and remove integer content. Factoring the resulting
/// primitive integer polynomial is equivalent to factoring over Q.
fn primitive_coefficients(p: &Poly, b: &mut Budget) -> Result<Option<Vec<BigInt>>, Fault> {
    let mut common_denominator = BigInt::one();
    for coefficient in p.0.iter() {
        b.charge(1)?;
        common_denominator = common_denominator.lcm(coefficient.ratio().denom());
        if common_denominator.bits() > b.limits.bits {
            return Ok(None);
        }
    }
    let mut content = BigInt::zero();
    let mut coefficients = Vec::with_capacity(p.0.len());
    for c in p.0.iter() {
        b.charge(1)?;
        let ratio = c.ratio();
        let integer = ratio.numer() * (&common_denominator / ratio.denom());
        if integer.bits() > b.limits.bits {
            return Ok(None);
        }
        content = content.gcd(&integer);
        coefficients.push(integer);
    }
    if !content.is_one() {
        for coefficient in &mut coefficients {
            b.charge(1)?;
            *coefficient /= &content;
        }
    }
    Ok(Some(coefficients))
}

/// The positive reduced numerator of a rational root divides the primitive
/// constant coefficient, and its denominator divides the primitive leading
/// coefficient. No failed or truncated search is a proof of root absence.
fn rational_root(p: &Poly, primitive: &[BigInt], b: &mut Budget) -> Result<Option<Q>, Fault> {
    let (Some(constant), Some(leading)) = (
        primitive[0].abs().to_u64(),
        primitive
            .last()
            .expect("leading coefficient")
            .abs()
            .to_u64(),
    ) else {
        return Ok(None);
    };

    let numerators = divisors(constant, b)?;
    let denominators = divisors(leading, b)?;
    const MAX_CANDIDATES: u64 = 512;
    let mut tried = 0;
    for numerator in numerators {
        for &denominator in &denominators {
            b.charge(1)?;
            if numerator.gcd(&denominator) != 1 || numerator == 1 && denominator == 1 {
                continue;
            }
            let positive = Q::from_unsigned(numerator, denominator);
            for candidate in [-&positive, positive] {
                if tried >= MAX_CANDIDATES {
                    return Ok(None);
                }
                tried += 1;
                if is_root(p, &candidate, b)? {
                    return Ok(Some(candidate));
                }
            }
        }
    }
    Ok(None)
}

fn signed_divisors(n: u64, b: &mut Budget) -> Result<Vec<i128>, Fault> {
    Ok(divisors(n, b)?
        .into_iter()
        .flat_map(|d| [i128::from(d), -i128::from(d)])
        .collect())
}

/// A quadratic integer divisor f of primitive p satisfies
/// f(k) | p(k) for k = 0, 1 and -1. Interpolate candidate integer
/// quadratics from those three divisor values and verify exact division.
/// This bounded form of Kronecker's method does not require complete
/// integer factoring or assume that a failed search excludes any root.
fn quadratic_factor(
    p: &Poly,
    primitive: &[BigInt],
    b: &mut Budget,
) -> Result<Option<(Poly, Poly)>, Fault> {
    let mut plus = BigInt::zero();
    let mut minus = BigInt::zero();
    for (power, coefficient) in primitive.iter().enumerate() {
        b.charge(2)?;
        plus += coefficient;
        if power.is_multiple_of(2) {
            minus += coefficient;
        } else {
            minus -= coefficient;
        }
        if plus.bits().max(minus.bits()) > b.limits.bits {
            return Ok(None);
        }
    }
    let (Some(constant), Some(plus), Some(minus)) = (
        primitive[0].abs().to_u64(),
        plus.abs().to_u64(),
        minus.abs().to_u64(),
    ) else {
        return Ok(None);
    };
    // The values are nonzero because the roots 0, 1 and -1 were already
    // tested. Choose the sign of f so its constant term is positive.
    let constants = divisors(constant, b)?;
    let positives = signed_divisors(plus, b)?;
    let negatives = signed_divisors(minus, b)?;
    const MAX_QUADRATICS: u64 = 512;
    let mut tried = 0;
    for constant in constants.into_iter().map(i128::from) {
        for &positive in &positives {
            for &negative in &negatives {
                if tried >= MAX_QUADRATICS {
                    return Ok(None);
                }
                tried += 1;
                b.charge(1)?;
                let sum = positive + negative;
                if sum % 2 != 0 {
                    continue;
                }
                let quadratic = sum / 2 - constant;
                let linear = (positive - negative) / 2;
                if quadratic == 0 || quadratic.gcd(&linear).gcd(&constant) != 1 {
                    continue;
                }
                let coefficients = [constant, linear, quadratic]
                    .map(|coefficient| Q::from_integer(coefficient.into()));
                if coefficients.iter().any(|c| c.bits() > b.limits.bits) {
                    continue;
                }
                let factor = Poly::normalize(coefficients.to_vec());
                let (rest, remainder) = p.clone().div_rem(&factor, b)?;
                if remainder.0.is_empty() {
                    return Ok(Some((factor, rest)));
                }
            }
        }
    }
    Ok(None)
}

fn find_factor(p: &Poly, b: &mut Budget) -> Result<Option<(Poly, Poly)>, Fault> {
    let linear_factor = |root: Q, b: &mut Budget| {
        let factor = Poly::normalize(vec![-root, Q::one()]);
        let rest = p.clone().quotient(&factor, b)?;
        Ok(Some((factor, rest)))
    };
    for unit in [Q::one(), -Q::one()] {
        if is_root(p, &unit, b)? {
            return linear_factor(unit, b);
        }
    }
    let Some(primitive) = primitive_coefficients(p, b)? else {
        return Ok(None);
    };
    if let Some(root) = rational_root(p, &primitive, b)? {
        return linear_factor(root, b);
    }
    // A cubic with no rational root cannot have a quadratic divisor.
    if p.0.len() == 4 {
        return Ok(None);
    }
    quadratic_factor(p, &primitive, b)
}
