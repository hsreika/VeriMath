//! Entire real exponential and trigonometric expressions with rational
//! polynomial arguments. Each term is C*exp(H), where C and H are
//! Gaussian-rational polynomials in the same declared real variables.
//!
//! Euler's formulas introduce the imaginary unit only in this internal
//! representation. Multiplication adds phases, and differentiation maps
//! C to its derivative plus H' * C. The representation is canonical for
//! the admitted sums and products: distinct phases have distinct values
//! at some rational assignment where a nonzero coefficient also survives
//! (avoid the finitely many nonzero polynomial zero sets). Lindemann-
//! Weierstrass then certifies that the exponential sum cannot vanish
//! identically. No approximate transcendental evaluation is needed.
//!
//! Definite integration requires an exact polynomial antiderivative
//! coefficient for each exponential. Evaluating at rational endpoints
//! leaves an exponential sum in the remaining real variables.

mod primitive;
mod series;

use std::{cmp::Ordering, collections::BTreeMap};

use num_traits::{One, Zero};

use super::fraction::PolynomialMap;
use super::{Arithmetic, CONSTANT, Polynomial, Q, VARIABLES};
use crate::algebra::{checked, product, quotient};
use crate::{Budget, Fault, Status, Verdict};

const PHASE_LIMIT: usize = 128;
// Count the phase entry itself and all its phase/coefficient monomials.
// The component polynomials also have the ordinary polynomial term cap.
const WAVE_SIZE_LIMIT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaveKind {
    Exp,
    Sin,
    Cos,
}

#[derive(Debug, PartialEq, Eq)]
struct GaussianPolynomial {
    real: Polynomial,
    imaginary: Polynomial,
}

impl GaussianPolynomial {
    fn zero() -> Self {
        Self::real(Polynomial(BTreeMap::new()))
    }

    fn real(real: Polynomial) -> Self {
        Self {
            real,
            imaginary: Polynomial(BTreeMap::new()),
        }
    }

    fn imaginary(imaginary: Polynomial) -> Self {
        Self {
            real: Polynomial(BTreeMap::new()),
            imaginary,
        }
    }

    fn rational(q: Q) -> Self {
        Self::real(Polynomial::constant(q))
    }

    fn one(b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self::rational(checked(Q::one(), b)?))
    }

    fn is_zero(&self) -> bool {
        self.real.0.is_empty() && self.imaginary.0.is_empty()
    }

    fn real_constant(&self) -> Option<&Q> {
        if !self.imaginary.0.is_empty() || self.real.len() != 1 {
            return None;
        }
        self.real.0.get(&CONSTANT)
    }

    fn size(&self) -> usize {
        self.real.len() + self.imaginary.len()
    }

    fn cloned(&self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1 + self.size() as u64)?;
        Ok(Self {
            real: self.real.clone(),
            imaginary: self.imaginary.clone(),
        })
    }

    fn neg(self) -> Self {
        Self {
            real: self.real.neg(),
            imaginary: self.imaginary.neg(),
        }
    }

    fn add(self, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            real: self.real.calculate(Arithmetic::Add, rhs.real, b)?,
            imaginary: self
                .imaginary
                .calculate(Arithmetic::Add, rhs.imaginary, b)?,
        })
    }

    fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        // Most phases/components are purely real or imaginary. A zero
        // component product needs no iteration over the other polynomial.
        let multiply = |left: &Polynomial, right: &Polynomial, b: &mut Budget| {
            if left.0.is_empty() || right.0.is_empty() {
                Ok(Polynomial(BTreeMap::new()))
            } else {
                left.mul(right, b)
            }
        };
        let real = multiply(&self.real, &rhs.real, b)?.calculate(
            Arithmetic::Subtract,
            multiply(&self.imaginary, &rhs.imaginary, b)?,
            b,
        )?;
        let imaginary = multiply(&self.real, &rhs.imaginary, b)?.calculate(
            Arithmetic::Add,
            multiply(&self.imaginary, &rhs.real, b)?,
            b,
        )?;
        Ok(Self { real, imaginary })
    }

    fn substitute(self, map: &mut PolynomialMap, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            real: map.apply(self.real, b)?,
            imaginary: map.apply(self.imaginary, b)?,
        })
    }

    fn nth_derivative(&self, axis: usize, order: usize, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            real: self.real.nth_derivative(axis, order, b)?,
            imaginary: self.imaginary.nth_derivative(axis, order, b)?,
        })
    }

    /// Integrate a polynomial coefficient when the phase is independent
    /// of the selected variable. No phase denominator is introduced.
    fn definite_integral(
        self,
        axis: usize,
        lower: &Q,
        upper: &Q,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        Ok(Self {
            real: self.real.integral(axis, lower.clone(), upper.clone(), b)?,
            imaginary: self
                .imaginary
                .integral(axis, lower.clone(), upper.clone(), b)?,
        })
    }

    /// The reciprocal of a nonzero Gaussian rational scalar. A slope
    /// depending on another variable would introduce denominators which
    /// cannot be represented by this entire polynomial-coefficient sum.
    fn inverse_constant(&self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        let real = self.real.0.get(&CONSTANT);
        let imaginary = self.imaginary.0.get(&CONSTANT);
        if self.real.len() != usize::from(real.is_some())
            || self.imaginary.len() != usize::from(imaginary.is_some())
        {
            return Err(Fault::unsupported(
                "wave integration requires a constant phase slope in the selected variable",
            ));
        }
        match (real, imaginary) {
            (Some(u), None) => Ok(Self::rational(quotient(&Q::one(), u, b)?)),
            (None, Some(v)) => Ok(Self::imaginary(Polynomial::constant(-quotient(
                &Q::one(),
                v,
                b,
            )?))),
            (Some(u), Some(v)) => {
                // Use the larger-magnitude component as the divisor.
                // This is the norm formula divided through by u or v
                // before evaluation, avoiding unnecessary squared
                // coefficients under the ordinary bit limit.
                let (real, imaginary) = if u.abs() >= v.abs() {
                    let ratio = quotient(v, u, b)?;
                    let denominator = checked(u + product(v, &ratio, b)?, b)?;
                    (
                        quotient(&Q::one(), &denominator, b)?,
                        -quotient(&ratio, &denominator, b)?,
                    )
                } else {
                    let ratio = quotient(u, v, b)?;
                    let denominator = checked(v + product(u, &ratio, b)?, b)?;
                    (
                        quotient(&ratio, &denominator, b)?,
                        -quotient(&Q::one(), &denominator, b)?,
                    )
                };
                Ok(Self {
                    real: Polynomial::constant(real),
                    imaginary: Polynomial::constant(imaginary),
                })
            }
            (None, None) => Err(Fault::new(Status::Inconclusive, "zero phase slope")),
        }
    }

    /// Substitute one rational coordinate, retaining all other variables.
    /// Endpoint powers are shared by the two exact component polynomials.
    fn at_axis(&self, axis: usize, powers: &[Q], b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            real: polynomial_at_axis(&self.real, axis, powers, b)?,
            imaginary: polynomial_at_axis(&self.imaginary, axis, powers, b)?,
        })
    }

    fn axis_degree(&self, axis: usize, b: &mut Budget) -> Result<usize, Fault> {
        b.charge(1 + self.size() as u64)?;
        Ok(self
            .real
            .0
            .keys()
            .chain(self.imaginary.0.keys())
            .map(|powers| usize::from(powers[axis]))
            .max()
            .unwrap_or(0))
    }

    fn pow(&self, mut n: usize, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self::one(b)?;
        if n == 0 {
            return Ok(out);
        }
        let mut base = self.cloned(b)?;
        while n != 0 {
            b.charge(1)?;
            if n & 1 != 0 {
                out = out.mul(&base, b)?;
            }
            n >>= 1;
            if n != 0 {
                base = base.mul(&base, b)?;
            }
        }
        Ok(out)
    }

    /// Deterministic exact phase ordering. Charge for both bounded
    /// coefficient-map comparisons before searching the sparse sum.
    fn phase_cmp(&self, rhs: &Self, b: &mut Budget) -> Result<Ordering, Fault> {
        b.charge(1 + self.size().min(rhs.size()) as u64)?;
        Ok(self
            .real
            .0
            .cmp(&rhs.real.0)
            .then_with(|| self.imaginary.0.cmp(&rhs.imaginary.0)))
    }
}

#[derive(Debug, PartialEq, Eq)]
struct WaveTerm {
    phase: GaussianPolynomial,
    coefficient: GaussianPolynomial,
}

impl WaveTerm {
    fn size(&self) -> usize {
        1 + self.phase.size() + self.coefficient.size()
    }
}

/// Distinct phases in exact structural order, with no zero coefficients.
/// Each public operation preserves total real semantics.
#[derive(Debug, PartialEq, Eq, Default)]
pub(crate) struct Waves {
    terms: Vec<WaveTerm>,
    size: usize,
}

impl Waves {
    pub(crate) fn polynomial(p: Polynomial) -> Self {
        if p.0.is_empty() {
            return Self::default();
        }
        let term = WaveTerm {
            phase: GaussianPolynomial::zero(),
            coefficient: GaussianPolynomial::real(p),
        };
        let size = term.size();
        debug_assert!(size <= WAVE_SIZE_LIMIT);
        Self {
            terms: vec![term],
            size,
        }
    }

    fn one(b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self::polynomial(Polynomial::constant(checked(
            Q::one(),
            b,
        )?)))
    }

    pub(crate) fn apply(
        kind: WaveKind,
        argument: Polynomial,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        if argument.0.is_empty() {
            return match kind {
                WaveKind::Sin => Ok(Self::default()),
                WaveKind::Exp | WaveKind::Cos => Self::one(b),
            };
        }

        let mut out = Self::default();
        if kind == WaveKind::Exp {
            out.insert(
                WaveTerm {
                    phase: GaussianPolynomial::real(argument),
                    coefficient: GaussianPolynomial::one(b)?,
                },
                b,
            )?;
            return Ok(out);
        }

        let phase = GaussianPolynomial::imaginary(argument);
        let half = checked(Q::from_unsigned(1, 2), b)?;
        let (positive, negative) = match kind {
            WaveKind::Sin => (
                GaussianPolynomial::imaginary(Polynomial::constant(-&half)),
                GaussianPolynomial::imaginary(Polynomial::constant(half)),
            ),
            WaveKind::Cos => (
                GaussianPolynomial::rational(half.clone()),
                GaussianPolynomial::rational(half),
            ),
            WaveKind::Exp => unreachable!("handled above"),
        };
        b.charge(phase.size() as u64)?;
        out.insert(
            WaveTerm {
                phase: phase.cloned(b)?.neg(),
                coefficient: negative,
            },
            b,
        )?;
        out.insert(
            WaveTerm {
                phase,
                coefficient: positive,
            },
            b,
        )?;
        Ok(out)
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    pub(crate) fn neg(mut self) -> Self {
        for term in &mut self.terms {
            let coefficient = std::mem::replace(&mut term.coefficient, GaussianPolynomial::zero());
            term.coefficient = coefficient.neg();
        }
        self
    }

    /// Compose both the coefficient and the phase of each C exp(H)
    /// with the same polynomial map. Distinct phases can coincide or
    /// change order, so merge the transformed terms as they arrive.
    pub(crate) fn substitute(
        self,
        args: Vec<(usize, Polynomial)>,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut map = PolynomialMap::new(args);
        let mut out = Self::default();
        for term in self.terms {
            b.charge(1)?;
            out.insert(
                WaveTerm {
                    phase: term.phase.substitute(&mut map, b)?,
                    coefficient: term.coefficient.substitute(&mut map, b)?,
                },
                b,
            )?;
        }
        Ok(out)
    }

    /// A sorted vector keeps phase comparisons explicit and budgeted.
    fn locate(
        &self,
        phase: &GaussianPolynomial,
        b: &mut Budget,
    ) -> Result<Result<usize, usize>, Fault> {
        let (mut lo, mut hi) = (0, self.terms.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.terms[mid].phase.phase_cmp(phase, b)? {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => return Ok(Ok(mid)),
            }
        }
        Ok(Err(lo))
    }

    /// Callers own the result under construction and discard it on any fault.
    fn insert(&mut self, term: WaveTerm, b: &mut Budget) -> Result<(), Fault> {
        b.charge(1)?;
        if term.coefficient.is_zero() {
            return Ok(());
        }
        match self.locate(&term.phase, b)? {
            Ok(index) => {
                let existing = &mut self.terms[index];
                let old_size = existing.size();
                let old = std::mem::replace(&mut existing.coefficient, GaussianPolynomial::zero());
                let merged = old.add(term.coefficient, b)?;
                if merged.is_zero() {
                    b.charge((self.terms.len() - index) as u64)?;
                    self.terms.remove(index);
                    self.size -= old_size;
                } else {
                    let size = self.size - old_size + 1 + existing.phase.size() + merged.size();
                    if size > WAVE_SIZE_LIMIT {
                        return Err(Fault::limit("wave polynomial term limit exceeded"));
                    }
                    existing.coefficient = merged;
                    self.size = size;
                }
            }
            Err(index) => {
                let size = self.size + term.size();
                if self.terms.len() == PHASE_LIMIT || size > WAVE_SIZE_LIMIT {
                    return Err(Fault::limit("wave polynomial term or phase limit exceeded"));
                }
                b.charge(1 + (self.terms.len() - index) as u64)?;
                self.terms.insert(index, term);
                self.size = size;
            }
        }
        Ok(())
    }

    fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        let mut out = Self::default();
        // Do not materialize the Cartesian product. Each candidate product
        // uses bounded component polynomials and is merged immediately.
        for left in &self.terms {
            for right in &rhs.terms {
                b.charge(1)?;
                let phase = left.phase.cloned(b)?.add(right.phase.cloned(b)?, b)?;
                let coefficient = left.coefficient.mul(&right.coefficient, b)?;
                out.insert(WaveTerm { phase, coefficient }, b)?;
            }
        }
        Ok(out)
    }

    /// Only a nonzero real rational constant times one real exponential
    /// is admitted as a divisor. Both factors are nonzero everywhere.
    fn inverse(self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        let mut terms = self.terms.into_iter();
        let Some(term) = terms.next() else {
            return Err(Fault::new(Status::Inconclusive, "division by zero"));
        };
        let invalid = || {
            Fault::unsupported("wave division requires a nonzero constant times a real exponential")
        };
        if terms.next().is_some() || !term.phase.imaginary.0.is_empty() {
            return Err(invalid());
        }
        let q = term.coefficient.real_constant().ok_or_else(invalid)?;
        b.charge(term.phase.size() as u64)?;
        let mut out = Self::default();
        out.insert(
            WaveTerm {
                phase: term.phase.neg(),
                coefficient: GaussianPolynomial::rational(quotient(&Q::one(), q, b)?),
            },
            b,
        )?;
        Ok(out)
    }

    pub(crate) fn calculate(
        mut self,
        op: Arithmetic,
        rhs: Self,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        match op {
            Arithmetic::Add | Arithmetic::Subtract => {
                let rhs = if matches!(op, Arithmetic::Subtract) {
                    b.charge(rhs.size() as u64)?;
                    rhs.neg()
                } else {
                    rhs
                };
                for term in rhs.terms {
                    self.insert(term, b)?;
                }
                Ok(self)
            }
            Arithmetic::Multiply => self.mul(&rhs, b),
            Arithmetic::Divide => self.mul(&rhs.inverse(b)?, b),
        }
    }

    pub(crate) fn pow(mut self, mut n: u32, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self::one(b)?;
        while n != 0 {
            b.charge(1)?;
            if n & 1 != 0 {
                out = out.mul(&self, b)?;
            }
            n >>= 1;
            if n != 0 {
                self = self.mul(&self, b)?;
            }
        }
        Ok(out)
    }

    pub(crate) fn nth_derivative(
        self,
        axis: usize,
        order: usize,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        if axis >= VARIABLES {
            return Err(Fault::unsupported("unknown differentiation variable"));
        }
        if order == 0 {
            return Ok(self);
        }
        let mut out = Self::default();
        for WaveTerm { phase, coefficient } in self.terms {
            let coefficient = differentiated_coefficient(&phase, coefficient, axis, order, b)?;
            out.insert(WaveTerm { phase, coefficient }, b)?;
        }
        Ok(out)
    }

    /// Evaluate each certified antiderivative at both rational endpoints.
    pub(crate) fn integral(
        self,
        axis: usize,
        lower: Q,
        upper: Q,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        if axis >= VARIABLES {
            return Err(Fault::unsupported("unknown integration variable"));
        }
        let lower = checked(lower, b)?;
        let upper = checked(upper, b)?;
        // Every admitted wave is entire for real coordinates. Zero-width
        // intervals have exact integral zero even for nonlinear phases.
        if lower == upper {
            return Ok(Self::default());
        }

        let mut out = Self::default();
        let mut lower_powers = Vec::new();
        let mut upper_powers = Vec::new();
        for WaveTerm { phase, coefficient } in self.terms {
            let degree = phase.axis_degree(axis, b)?;
            if degree == 0 {
                let coefficient = coefficient.definite_integral(axis, &lower, &upper, b)?;
                out.insert(WaveTerm { phase, coefficient }, b)?;
                continue;
            }
            let slope = phase.nth_derivative(axis, 1, b)?;
            let primitive = coefficient.primitive(&slope, axis, b)?;
            let max_power = degree.max(primitive.axis_degree(axis, b)?);
            // Evaluate the antiderivative at each bound. Substitution may
            // make phases identical, so merge each endpoint term using
            // the usual canonical storage and phase limits.
            for (bound, cache, subtract) in [
                (&upper, &mut upper_powers, false),
                (&lower, &mut lower_powers, true),
            ] {
                let powers = endpoint_powers(cache, bound, max_power, b)?;
                let coefficient = primitive.at_axis(axis, powers, b)?;
                if coefficient.is_zero() {
                    continue;
                }
                let coefficient = if subtract {
                    b.charge(coefficient.size() as u64)?;
                    coefficient.neg()
                } else {
                    coefficient
                };
                out.insert(
                    WaveTerm {
                        phase: phase.at_axis(axis, powers, b)?,
                        coefficient,
                    },
                    b,
                )?;
            }
        }
        b.charge(0)?;
        Ok(out)
    }

    pub(crate) fn compare(&self, other: &Self, b: &mut Budget) -> Result<Verdict, Fault> {
        b.charge(1)?;
        // Equality of canonical sums is necessary as well as sufficient
        // by the distinct-phase exponential independence proof above.
        let mut equal = self.terms.len() == other.terms.len();
        if equal {
            for (left, right) in self.terms.iter().zip(&other.terms) {
                b.charge(1 + left.size().min(right.size()) as u64)?;
                if left != right {
                    equal = false;
                    break;
                }
            }
        }
        Ok(if equal {
            Verdict::new(Status::Equivalent, "identical exact exponential sums")
        } else {
            Verdict::new(Status::NotEquivalent, "distinct exact exponential sums")
        })
    }
}

/// Extend an endpoint power table only as far as the current term needs.
/// Its degree is bounded by the usual polynomial limit.
fn endpoint_powers<'a>(
    powers: &'a mut Vec<Q>,
    value: &Q,
    degree: usize,
    b: &mut Budget,
) -> Result<&'a [Q], Fault> {
    if degree > b.limits.degree {
        return Err(Fault::limit("wave evaluation degree limit exceeded"));
    }
    if powers.is_empty() {
        powers.push(checked(Q::one(), b)?);
    }
    while powers.len() <= degree {
        let next = product(powers.last().expect("nonempty power table"), value, b)?;
        powers.push(next);
    }
    Ok(powers)
}

fn polynomial_at_axis(
    polynomial: &Polynomial,
    axis: usize,
    powers: &[Q],
    b: &mut Budget,
) -> Result<Polynomial, Fault> {
    let mut out = Polynomial(BTreeMap::new());
    b.charge(polynomial.len() as u64)?;
    for (monomial, q) in &polynomial.0 {
        let mut remaining = *monomial;
        let exponent = usize::from(std::mem::take(&mut remaining[axis]));
        let value = product(q, &powers[exponent], b)?;
        if !value.is_zero() {
            out.accumulate(remaining, value, b)?;
        }
    }
    Ok(out)
}

/// For a nonzero constant a, solve Q' + a Q = C with a polynomial Q.
/// Iterating T_0 = C/a, T_{k+1} = -T_k'/a gives Q = sum(T_k);
/// differentiation lowers the axis degree and makes the sum terminate.
fn integrated_coefficient(
    coefficient: GaussianPolynomial,
    inverse: &GaussianPolynomial,
    axis: usize,
    b: &mut Budget,
) -> Result<GaussianPolynomial, Fault> {
    let mut term = coefficient.mul(inverse, b)?;
    let steps = term.axis_degree(axis, b)?;
    let mut out = GaussianPolynomial::zero();
    for _ in 0..steps {
        b.charge(1)?;
        out = out.add(term.cloned(b)?, b)?;
        let next = term.nth_derivative(axis, 1, b)?.mul(inverse, b)?;
        b.charge(next.size() as u64)?;
        term = next.neg();
    }
    out.add(term, b)
}

fn differentiated_coefficient(
    phase: &GaussianPolynomial,
    mut coefficient: GaussianPolynomial,
    axis: usize,
    order: usize,
    b: &mut Budget,
) -> Result<GaussianPolynomial, Fault> {
    let degree = phase.axis_degree(axis, b)?;
    if degree == 0 {
        return coefficient.nth_derivative(axis, order, b);
    }
    let prime = phase.nth_derivative(axis, 1, b)?;
    if degree == 1 {
        return affine_phase_derivative(&prime, &coefficient, axis, order, b);
    }

    // With a nonzero coefficient, each step has axis degree exactly
    // degree(C) + degree(H) - 1. The lower derivative term cannot cancel
    // that leading power. This bounds the recurrence before any work.
    let remaining = b
        .limits
        .degree
        .saturating_sub(coefficient.axis_degree(axis, b)?);
    if order > remaining / (degree - 1) {
        return Err(Fault::limit(
            "wave derivative polynomial degree limit exceeded",
        ));
    }
    for _ in 0..order {
        b.charge(1)?;
        let derivative = coefficient.nth_derivative(axis, 1, b)?;
        coefficient = derivative.add(prime.mul(&coefficient, b)?, b)?;
    }
    Ok(coefficient)
}

/// When H' is independent of the axis, the iterated product rule is a
/// finite binomial sum, with at most degree(C)+1 surviving terms. This
/// handles large orders of sin(x) and exp(x) without order-many steps.
fn affine_phase_derivative(
    prime: &GaussianPolynomial,
    coefficient: &GaussianPolynomial,
    axis: usize,
    order: usize,
    b: &mut Budget,
) -> Result<GaussianPolynomial, Fault> {
    let limit = order.min(coefficient.axis_degree(axis, b)?);
    let mut out = GaussianPolynomial::zero();
    let mut choose = checked(Q::one(), b)?;
    for k in 0..=limit {
        b.charge(1)?;
        let derivative = coefficient.nth_derivative(axis, k, b)?;
        if !derivative.is_zero() {
            let power = prime.pow(order - k, b)?;
            let term = derivative.mul(&power, b)?;
            let scaled = term.mul(&GaussianPolynomial::rational(choose.clone()), b)?;
            out = out.add(scaled, b)?;
        }
        if k < limit {
            let factor = Q::from_unsigned((order - k) as u64, 1);
            let divisor = Q::from_unsigned((k + 1) as u64, 1);
            choose = quotient(&product(&choose, &factor, b)?, &divisor, b)?;
        }
    }
    Ok(out)
}

impl Waves {
    pub(crate) fn compare_polynomial(
        &self,
        other: &Polynomial,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        b.charge(1 + other.len() as u64)?;
        self.compare(&Self::polynomial(other.clone()), b)
    }

    pub(crate) fn compare_dense(
        &self,
        other: &crate::algebra::Poly,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        self.compare(&Self::polynomial(Polynomial::from_dense(other, b)?), b)
    }

    // The constant-only parser also accepts rational functions evaluated
    // at explicit Euler's number. Their nonzero denominators cannot vanish
    // there. Cross multiply by that exact exponential polynomial.
    pub(crate) fn compare_at_e(
        &self,
        other: &crate::rational_function::RationalFunction,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        fn at_e(p: &crate::algebra::Poly, b: &mut Budget) -> Result<Waves, Fault> {
            use num_traits::Zero;
            b.charge(1 + p.0.len() as u64)?;
            let mut out = Waves::default();
            for (i, c) in p.0.iter().enumerate() {
                if c.is_zero() {
                    continue;
                }
                let exponent = checked(Q::from_unsigned(i as u64, 1), b)?;
                out.insert(
                    WaveTerm {
                        phase: GaussianPolynomial::rational(exponent),
                        coefficient: GaussianPolynomial::rational(c.clone()),
                    },
                    b,
                )?;
            }
            Ok(out)
        }
        // Automatic exp(n) represents a scalar value. As for comparing
        // it with a polynomial, don't infer a function comparison from
        // a remaining indeterminate. Explicit variable declarations use
        // the same function ring on both sides instead.
        b.charge(1 + self.terms.len() as u64)?;
        if self.terms.iter().any(|term| {
            [&term.phase, &term.coefficient]
                .iter()
                .any(|p| p.real.nonconstant() || p.imaginary.nonconstant())
        }) {
            return Ok(Verdict::new(
                Status::Inconclusive,
                "declare variables to compare an exponential value with a function",
            ));
        }
        let [numerator, denominator, _] = other.relation_factors();
        let top = at_e(numerator, b)?;
        if denominator.0.len() == 1 && denominator.0[0].is_one() {
            self.compare(&top, b)
        } else {
            self.mul(&at_e(denominator, b)?, b)?.compare(&top, b)
        }
    }
}

#[cfg(test)]
mod tests;
