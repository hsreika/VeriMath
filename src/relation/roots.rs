use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

use super::{Point, quadratic_roots};
use crate::algebra::{Poly, Q, checked};
use crate::{Budget, Fault, Status};

fn unsupported() -> Fault {
    Fault::unsupported("could not certify all real roots in supported exact endpoint forms")
}

/// A complete real polynomial equation whose roots could not all be
/// represented as ordered endpoints. Keep it separate from a sign chart:
/// it can be compared with another such equation, never swept as an interval.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ImplicitEquation {
    pub(crate) variable: char,
    residual: Poly,
    excluded: bool,
    at: usize,
}

impl ImplicitEquation {
    pub(crate) fn new(variable: char, residual: Poly, op: super::Op, at: usize) -> Self {
        debug_assert!(matches!(op, super::Op::Eq | super::Op::Ne));
        debug_assert!(residual.0.len() > 3);
        Self {
            variable,
            residual,
            excluded: op == super::Op::Ne,
            at,
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.residual.0.len()
    }

    pub(crate) fn unresolved(&self) -> Fault {
        unsupported().at(self.at)
    }

    pub(crate) fn same_solutions(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        debug_assert_eq!(self.variable, other.variable);
        // Independently prepared operands may have different limits. Apply
        // the current limits before copying or comparing either residual.
        b.charge((self.size() + other.size()) as u64)?;
        for p in [&self.residual, &other.residual] {
            if p.0.len() > b.limits.degree + 1 {
                return Err(Fault::limit("degree limit exceeded"));
            }
            if p.0.iter().any(|c| c.bits() > b.limits.bits) {
                return Err(Fault::limit("coefficient bit limit exceeded"));
            }
        }
        // Nonzero polynomials have finite real zero sets. One such set
        // cannot equal the complement of another in the real line.
        if self.excluded != other.excluded {
            return Ok(false);
        }
        if self.residual == other.residual {
            return Ok(true);
        }
        self.residual
            .clone()
            .same_real_zeros(other.residual.clone(), b)
    }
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

const MAX_TRIAL_DIVISIONS: u64 = 512;

/// Find the positive divisors encountered in a bounded deterministic
/// search. Include the complementary divisors of each hit. This is a
/// candidate generator, never evidence that a residual has no real roots.
fn divisors(n: u64, b: &mut Budget) -> Result<Vec<u64>, Fault> {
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
fn rational_root(
    p: &Poly,
    numerators: &[u64],
    denominators: &[u64],
    b: &mut Budget,
) -> Result<Option<Q>, Fault> {
    const MAX_CANDIDATES: u64 = 512;
    let mut tried = 0;
    for &numerator in numerators {
        for &denominator in denominators {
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

fn signed(divisors: &[u64]) -> Vec<i128> {
    divisors
        .iter()
        .copied()
        .map(i128::from)
        .flat_map(|d| [d, -d])
        .collect()
}

/// Seek two rational quadratic factors by matching quartic coefficients.
/// Integer content has already been removed. If such a split exists,
/// Gauss's lemma gives integer factors (ax²+bx+c)(dx²+ex+f). The outer
/// coefficients constrain a,d and c,f. The odd powers then give a
/// two-by-two linear system for b,e, usually with a unique solution.
///
/// Search is only a shortcut. An exact remainder test and the ordinary
/// quadratic root certificates are still required.
fn quartic_pair(
    p: &Poly,
    coefficients: &[BigInt],
    constants: &[u64],
    heads: &[u64],
    budget: &mut Budget,
) -> Result<Option<(Poly, Poly)>, Fault> {
    let [constant, linear, square, cubic, leading] = coefficients else {
        return Ok(None);
    };
    // Let M = 2^bits. Each outer coefficient has magnitude < M, the
    // middle product has magnitude < 3M², and the discriminant below
    // has magnitude < 13M⁴. This bounds the entire integer calculation
    // before it starts, including under a custom coefficient limit.
    let bits = coefficients.iter().map(BigInt::bits).max().unwrap_or(0);
    if bits > 30 || 4 * bits + 4 > budget.limits.bits {
        return Ok(None);
    }
    let [constant, linear, square, cubic, leading] =
        [constant, linear, square, cubic, leading].map(|q| q.to_i128().expect("at most 30 bits"));
    let mut attempts = 0;
    for a in heads.iter().copied().map(i128::from) {
        let d = leading / a;
        // Either factor may be first. Choose the one with smaller
        // absolute leading coefficient and set its leading sign positive.
        if a > d.abs() {
            break;
        }
        for c in constants
            .iter()
            .flat_map(|&v| [i128::from(v), -i128::from(v)])
        {
            if attempts == 128 {
                return Ok(None);
            }
            attempts += 1;
            budget.charge(8)?;
            let f = constant / c;
            let product = square - a * f - c * d;
            let determinant = d * c - a * f;
            let rhs = c * cubic - a * linear;
            let valid = |numerator: i128, denominator: i128| {
                if numerator % denominator != 0 {
                    return None;
                }
                let b = numerator / denominator;
                let e = if b == 0 {
                    if product != 0 || cubic % a != 0 {
                        return None;
                    }
                    cubic / a
                } else {
                    if product % b != 0 {
                        return None;
                    }
                    product / b
                };
                // |b|, |e| < 3M², so both sums fit the same bit bound.
                (b * d + a * e == cubic && b * f + c * e == linear).then_some(b)
            };
            let middle = if determinant != 0 {
                valid(rhs, determinant)
            } else {
                if rhs != 0 {
                    continue;
                }
                // Proportional rows. Eliminate e using b*e = product.
                // d*b² - cubic*b + a*product must be zero.
                let disc = cubic * cubic - 4 * a * d * product;
                if disc < 0 {
                    continue;
                }
                let root = disc.isqrt();
                if root * root != disc {
                    continue;
                }
                valid(cubic + root, 2 * d).or_else(|| valid(cubic - root, 2 * d))
            };
            if let Some(b) = middle {
                let factor = Poly::normalize([c, b, a].map(|q| Q::from_integer(q.into())).to_vec());
                let (rest, remainder) = p.clone().div_rem(&factor, budget)?;
                if remainder.0.is_empty() {
                    return Ok(Some((factor, rest)));
                }
            }
        }
    }
    Ok(None)
}

/// Given f(0) and f(1), enumerate f(-1) = 2a + bias for the sorted
/// possible leading coefficients a. Merge the negative and nonnegative
/// halves by magnitude, visiting the positive sign first on a tie. This
/// keeps the order of the original interpolation, without a sort per pair.
fn inferred_values(leading: &[i128], bias: i128) -> impl Iterator<Item = i128> + '_ {
    let value = move |a: &i128| 2 * a + bias;
    let split = leading.partition_point(|a| value(a) < 0);
    let mut negative = leading[..split].iter().rev().map(value).peekable();
    let mut positive = leading[split..].iter().map(value).peekable();
    std::iter::from_fn(move || match (negative.peek(), positive.peek()) {
        (Some(a), Some(b)) if -a < *b => negative.next(),
        (_, Some(_)) => positive.next(),
        _ => negative.next(),
    })
}

/// A quadratic integer divisor f of primitive p satisfies
/// f(k) | p(k) for k = 0, 1 and -1. The leading term of f must also
/// divide that of p. Use three of these constraints to reconstruct each
/// candidate, check the fourth when possible and verify exact division.
/// This bounded form of Kronecker's method does not require complete
/// integer factoring or assume that a failed search excludes any root.
fn quadratic_factor(
    p: &Poly,
    primitive: &[BigInt],
    constants: &[u64],
    heads: &[u64],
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
    let (Some(plus), Some(minus)) = (plus.magnitude().to_u64(), minus.magnitude().to_u64()) else {
        return Ok(None);
    };
    // The values are nonzero because the roots 0, 1 and -1 were already
    // tested. Choose the sign of f so its constant term is positive.
    let positives = signed(&divisors(plus, b)?);
    let negatives = signed(&divisors(minus, b)?);
    let head = primitive.last().and_then(|n| n.magnitude().to_u64());
    // When every divisor of the leading coefficient is known, choose
    // the smaller complete search with the same outer order f(0), f(1).
    let complete = head.is_some_and(|h| h.isqrt() <= MAX_TRIAL_DIVISIONS);
    let leading: Vec<_> = if complete && 2 * heads.len() < negatives.len() {
        heads
            .iter()
            .rev()
            .map(|&a| -i128::from(a))
            .chain(heads.iter().copied().map(i128::from))
            .collect()
    } else {
        Vec::new()
    };
    let mut remaining = 512;
    for constant in constants.iter().copied().map(i128::from) {
        for &positive in &positives {
            // A partial group at the limit must use the original prefix.
            let compact = !leading.is_empty() && leading.len() <= remaining;
            let mut inferred = inferred_values(&leading, 2 * constant - positive);
            let mut original = negatives.iter().copied();
            while let Some(negative) = if compact {
                inferred.next()
            } else {
                original.next()
            } {
                if remaining == 0 {
                    return Ok(None);
                }
                remaining -= 1;
                b.charge(1)?;
                if compact {
                    let d = negative.abs();
                    let n = i128::from(minus);
                    // Require a divisor that the bounded search at -1
                    // would have encountered, directly or as a complement.
                    if d == 0 || n % d != 0 || d.min(n / d) > i128::from(MAX_TRIAL_DIVISIONS) {
                        continue;
                    }
                }
                let sum = positive + negative;
                if sum % 2 != 0 {
                    continue;
                }
                let quadratic = sum / 2 - constant;
                let linear = (positive - negative) / 2;
                if quadratic == 0
                    || head.is_some_and(|h| i128::from(h) % quadratic != 0)
                    || quadratic.gcd(&linear).gcd(&constant) != 1
                {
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
    let Some(constant) = primitive[0].magnitude().to_u64() else {
        return Ok(None);
    };
    // Reuse the candidate sets across linear and quadratic tests.
    let numerators = divisors(constant, b)?;
    let mut denominators = Vec::new();
    if let Some(leading) = primitive.last().and_then(|c| c.magnitude().to_u64()) {
        denominators = divisors(leading, b)?;
        if let Some(root) = rational_root(p, &numerators, &denominators, b)? {
            return linear_factor(root, b);
        }
        if p.0.len() == 5
            && let Some(pair) = quartic_pair(p, &primitive, &numerators, &denominators, b)?
        {
            return Ok(Some(pair));
        }
    }
    // A cubic with no rational root cannot have a quadratic divisor.
    if p.0.len() == 4 {
        return Ok(None);
    }
    quadratic_factor(p, &primitive, &numerators, &denominators, b)
}
