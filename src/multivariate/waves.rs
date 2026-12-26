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
//! Definite integration with rational endpoints is available when each
//! phase is independent of the integration variable or affine with a
//! constant Gaussian-rational slope in that variable. The polynomial
//! antiderivative coefficient follows from the finite product-rule
//! recurrence. Evaluating its two endpoints preserves the entire
//! exponential-sum normal form in the remaining real variables.

use std::{cmp::Ordering, collections::BTreeMap};

use num_traits::{One, Zero};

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

    /// Exact definite integration on a rational interval. For a phase
    /// H = a*x + R independent of x in R, require a constant Gaussian
    /// rational a. The polynomial-amplitude antiderivative is obtained by
    /// the finite integration-by-parts recurrence below.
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
            if degree != 1 {
                return Err(Fault::unsupported(
                    "wave integration requires an affine phase in the selected variable",
                ));
            }

            let inverse = phase.nth_derivative(axis, 1, b)?.inverse_constant(b)?;
            let primitive = integrated_coefficient(coefficient, &inverse, axis, b)?;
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
        return Err(Fault::limit("wave integration degree limit exceeded"));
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

impl Polynomial {
    /// The automatic polynomial grammar has exactly one generator. Its
    /// index is zero in the sparse representation, regardless of spelling.
    pub(crate) fn from_dense(p: &crate::algebra::Poly, b: &mut Budget) -> Result<Self, Fault> {
        use num_traits::Zero;
        b.charge(1 + p.0.len() as u64)?;
        let mut terms = BTreeMap::new();
        for (i, c) in p.0.iter().enumerate() {
            if !c.is_zero() {
                let mut powers = CONSTANT;
                powers[0] = u8::try_from(i)
                    .map_err(|_| Fault::limit("polynomial degree limit exceeded"))?;
                terms.insert(powers, c.clone());
            }
        }
        Ok(Self(terms))
    }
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
mod tests {
    use super::*;
    use crate::Limits;

    fn constant(value: i64) -> Polynomial {
        Polynomial::constant(Q::from_integer(value.into()))
    }

    fn coefficient(n: i64, d: u64) -> Waves {
        Waves::polynomial(Polynomial::constant(Q::new(n.into(), d.into())))
    }

    fn wave(kind: WaveKind, p: &Polynomial, b: &mut Budget) -> Waves {
        Waves::apply(kind, p.clone(), b).unwrap()
    }

    fn apply(op: Arithmetic, left: Waves, right: Waves, b: &mut Budget) -> Waves {
        left.calculate(op, right, b).unwrap()
    }

    fn add(left: Waves, right: Waves, b: &mut Budget) -> Waves {
        apply(Arithmetic::Add, left, right, b)
    }

    fn mul(left: Waves, right: Waves, b: &mut Budget) -> Waves {
        apply(Arithmetic::Multiply, left, right, b)
    }

    fn cos(p: &Polynomial, b: &mut Budget) -> Waves {
        wave(WaveKind::Cos, p, b)
    }

    fn sin(p: &Polynomial, b: &mut Budget) -> Waves {
        wave(WaveKind::Sin, p, b)
    }

    fn exp(p: &Polynomial, b: &mut Budget) -> Waves {
        wave(WaveKind::Exp, p, b)
    }

    fn assert_invariants(value: &Waves) {
        assert_eq!(
            value.size(),
            value.terms.iter().map(WaveTerm::size).sum::<usize>()
        );
        assert!(value.terms.len() <= PHASE_LIMIT);
        assert!(value.size() <= WAVE_SIZE_LIMIT);
        for term in &value.terms {
            assert!(!term.coefficient.is_zero());
        }
    }

    fn assert_equal(left: Waves, right: Waves, b: &mut Budget) {
        assert_invariants(&left);
        assert_invariants(&right);
        let verdict = left.compare(&right, b).unwrap();
        assert_eq!(verdict.equivalent(), Some(true), "{left:?} != {right:?}");
    }

    #[test]
    fn trig_identities_and_distinct_arguments() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let x_plus_y = x
            .clone()
            .calculate(Arithmetic::Add, y.clone(), &mut b)
            .unwrap();

        let lhs = sin(&x_plus_y, &mut b);
        let rhs = add(
            mul(sin(&x, &mut b), cos(&y, &mut b), &mut b),
            mul(cos(&x, &mut b), sin(&y, &mut b), &mut b),
            &mut b,
        );
        assert_equal(lhs, rhs, &mut b);
        let lhs = cos(&x_plus_y, &mut b);
        let rhs = add(
            mul(cos(&x, &mut b), cos(&y, &mut b), &mut b),
            mul(sin(&x, &mut b), sin(&y, &mut b), &mut b).neg(),
            &mut b,
        );
        assert_equal(lhs, rhs, &mut b);

        let sum = add(
            sin(&x, &mut b).pow(2, &mut b).unwrap(),
            cos(&x, &mut b).pow(2, &mut b).unwrap(),
            &mut b,
        );
        assert_equal(sum, coefficient(1, 1), &mut b);
        let different = add(
            sin(&x, &mut b).pow(2, &mut b).unwrap(),
            cos(&y, &mut b).pow(2, &mut b).unwrap(),
            &mut b,
        );
        assert_eq!(
            different
                .compare(&coefficient(1, 1), &mut b)
                .unwrap()
                .equivalent(),
            Some(false)
        );
        assert_equal(sin(&x.clone().neg(), &mut b), sin(&x, &mut b).neg(), &mut b);
        assert_equal(cos(&x.clone().neg(), &mut b), cos(&x, &mut b), &mut b);
    }

    #[test]
    fn constant_phases_and_exponential_products() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let x_plus_one = x
            .clone()
            .calculate(Arithmetic::Add, constant(1), &mut b)
            .unwrap();
        let x_plus_two = x
            .clone()
            .calculate(Arithmetic::Add, constant(2), &mut b)
            .unwrap();
        let rhs = mul(exp(&x, &mut b), exp(&constant(1), &mut b), &mut b);
        assert_equal(exp(&x_plus_one, &mut b), rhs, &mut b);
        assert_eq!(
            exp(&x_plus_one, &mut b)
                .compare(&exp(&x_plus_two, &mut b), &mut b)
                .unwrap()
                .equivalent(),
            Some(false)
        );
        assert_eq!(
            sin(&constant(1), &mut b)
                .compare(&coefficient(0, 1), &mut b)
                .unwrap()
                .equivalent(),
            Some(false)
        );
        assert_equal(sin(&constant(0), &mut b), coefficient(0, 1), &mut b);
        assert_equal(cos(&constant(0), &mut b), coefficient(1, 1), &mut b);
        assert_equal(exp(&constant(0), &mut b), coefficient(1, 1), &mut b);
        let five_x = x.mul(&constant(5), &mut b).unwrap();
        assert_equal(
            exp(&x, &mut b).pow(5, &mut b).unwrap(),
            exp(&five_x, &mut b),
            &mut b,
        );
        assert_equal(
            exp(&x, &mut b).pow(0, &mut b).unwrap(),
            coefficient(1, 1),
            &mut b,
        );
        let canceled = add(exp(&x, &mut b), exp(&x, &mut b).neg(), &mut b);
        assert_eq!(canceled.size(), 0);
    }

    #[test]
    fn only_certified_total_divisors_are_admitted() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let x_minus_y = x
            .clone()
            .calculate(Arithmetic::Subtract, y.clone(), &mut b)
            .unwrap();
        let numerator = mul(coefficient(2, 1), exp(&x, &mut b), &mut b);
        let denominator = mul(coefficient(-3, 1), exp(&y, &mut b), &mut b);
        let lhs = apply(Arithmetic::Divide, numerator, denominator, &mut b);
        let rhs = mul(coefficient(-2, 3), exp(&x_minus_y, &mut b), &mut b);
        assert_equal(lhs, rhs, &mut b);
        let lhs = apply(
            Arithmetic::Divide,
            sin(&x, &mut b),
            coefficient(2, 1),
            &mut b,
        );
        assert_equal(lhs, mul(coefficient(1, 2), sin(&x, &mut b), &mut b), &mut b);
        for denominator in [
            sin(&constant(0), &mut b),
            sin(&x, &mut b),
            Waves::polynomial(x.clone()),
            add(exp(&x, &mut b), coefficient(1, 1), &mut b),
        ] {
            // Even a zero numerator cannot erase an unproved divisor.
            let fault = coefficient(0, 1)
                .calculate(Arithmetic::Divide, denominator, &mut b)
                .unwrap_err();
            assert!(matches!(
                fault.status,
                Status::Inconclusive | Status::UnsupportedExpression
            ));
        }
        assert_equal(
            apply(
                Arithmetic::Divide,
                coefficient(0, 1),
                exp(&x, &mut b),
                &mut b,
            ),
            coefficient(0, 1),
            &mut b,
        );
    }

    #[test]
    fn exact_higher_and_mixed_derivatives() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let x2 = x.mul(&x, &mut b).unwrap();
        let xy = x.mul(&y, &mut b).unwrap();

        let rhs = add(
            mul(coefficient(2, 1), cos(&x2, &mut b), &mut b),
            mul(
                mul(coefficient(-4, 1), Waves::polynomial(x2.clone()), &mut b),
                sin(&x2, &mut b),
                &mut b,
            ),
            &mut b,
        );
        assert_equal(
            sin(&x2, &mut b).nth_derivative(0, 2, &mut b).unwrap(),
            rhs,
            &mut b,
        );
        let rhs = mul(
            Waves::polynomial(
                xy.clone()
                    .calculate(Arithmetic::Add, constant(1), &mut b)
                    .unwrap(),
            ),
            exp(&xy, &mut b),
            &mut b,
        );
        assert_equal(
            exp(&xy, &mut b)
                .nth_derivative(0, 1, &mut b)
                .unwrap()
                .nth_derivative(1, 1, &mut b)
                .unwrap(),
            rhs,
            &mut b,
        );
        let y3 = y.clone().pow(3, &mut b).unwrap();
        assert_equal(
            exp(&xy, &mut b).nth_derivative(0, 3, &mut b).unwrap(),
            mul(Waves::polynomial(y3), exp(&xy, &mut b), &mut b),
            &mut b,
        );
        // A polynomial coefficient activates several binomial terms.
        let x2_times_exp = mul(Waves::polynomial(x2.clone()), exp(&x, &mut b), &mut b);
        let expected_coefficient = x2
            .calculate(
                Arithmetic::Add,
                x.mul(&constant(6), &mut b).unwrap(),
                &mut b,
            )
            .unwrap()
            .calculate(Arithmetic::Add, constant(6), &mut b)
            .unwrap();
        assert_equal(
            x2_times_exp.nth_derivative(0, 3, &mut b).unwrap(),
            mul(
                Waves::polynomial(expected_coefficient),
                exp(&x, &mut b),
                &mut b,
            ),
            &mut b,
        );
        assert_equal(
            sin(&x, &mut b).nth_derivative(1, 3, &mut b).unwrap(),
            coefficient(0, 1),
            &mut b,
        );
        assert_equal(
            exp(&x, &mut b).nth_derivative(0, 0, &mut b).unwrap(),
            exp(&x, &mut b),
            &mut b,
        );
        // Maximal order of sin(x) has residue 3 modulo 4. No order-many
        // traversal is needed for independent phase derivatives.
        assert_equal(
            sin(&x, &mut b)
                .nth_derivative(0, usize::MAX, &mut b)
                .unwrap(),
            cos(&x, &mut b).neg(),
            &mut b,
        );
        assert_equal(
            exp(&x, &mut b)
                .nth_derivative(0, usize::MAX, &mut b)
                .unwrap(),
            exp(&x, &mut b),
            &mut b,
        );
    }

    fn q(n: i64, d: u64) -> Q {
        Q::new(n.into(), d.into())
    }

    fn shifted(p: &Polynomial, n: i64, d: u64, b: &mut Budget) -> Polynomial {
        p.clone()
            .calculate(Arithmetic::Add, Polynomial::constant(q(n, d)), b)
            .unwrap()
    }

    fn integral(value: Waves, axis: usize, lower: i64, upper: i64, b: &mut Budget) -> Waves {
        value.integral(axis, q(lower, 1), q(upper, 1), b).unwrap()
    }

    #[test]
    fn exact_affine_wave_integrals() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let two_x = x.mul(&constant(2), &mut b).unwrap();
        let three_x = x.mul(&constant(3), &mut b).unwrap();

        // Integral_0^1 exp(2*x) = (exp(2)-1)/2.
        let expected = mul(
            coefficient(1, 2),
            add(exp(&constant(2), &mut b), coefficient(-1, 1), &mut b),
            &mut b,
        );
        assert_equal(
            integral(exp(&two_x, &mut b), 0, 0, 1, &mut b),
            expected,
            &mut b,
        );

        // Integral_0^2 sin(3*x) = (1-cos(6))/3.
        let expected = mul(
            coefficient(1, 3),
            add(coefficient(1, 1), cos(&constant(6), &mut b).neg(), &mut b),
            &mut b,
        );
        assert_equal(
            integral(sin(&three_x, &mut b), 0, 0, 2, &mut b),
            expected,
            &mut b,
        );

        // Integral_1^3 cos(2*x+1) = (sin(7)-sin(3))/2.
        let two_x_plus_one = shifted(&two_x, 1, 1, &mut b);
        let expected = mul(
            coefficient(1, 2),
            add(
                sin(&constant(7), &mut b),
                sin(&constant(3), &mut b).neg(),
                &mut b,
            ),
            &mut b,
        );
        assert_equal(
            integral(cos(&two_x_plus_one, &mut b), 0, 1, 3, &mut b),
            expected,
            &mut b,
        );

        let x_exp = mul(Waves::polynomial(x.clone()), exp(&x, &mut b), &mut b);
        assert_equal(integral(x_exp, 0, 0, 1, &mut b), coefficient(1, 1), &mut b);

        let x2 = x.mul(&x, &mut b).unwrap();
        let x2_exp = mul(Waves::polynomial(x2.clone()), exp(&x, &mut b), &mut b);
        // The coefficient of the exponential primitive is x²-2x+2.
        let expected = add(exp(&constant(1), &mut b), coefficient(-2, 1), &mut b);
        let evaluated = integral(x2_exp, 0, 0, 1, &mut b);
        let wrong = add(exp(&constant(1), &mut b), coefficient(-1, 1), &mut b);
        assert_eq!(
            evaluated.compare(&wrong, &mut b).unwrap().equivalent(),
            Some(false)
        );
        assert_equal(evaluated, expected, &mut b);

        let x_sin = mul(Waves::polynomial(x.clone()), sin(&x, &mut b), &mut b);
        let expected = add(
            sin(&constant(1), &mut b),
            cos(&constant(1), &mut b).neg(),
            &mut b,
        );
        assert_equal(integral(x_sin, 0, 0, 1, &mut b), expected, &mut b);

        let x2_cos = mul(Waves::polynomial(x2), cos(&x, &mut b), &mut b);
        let expected = add(
            mul(coefficient(2, 1), cos(&constant(1), &mut b), &mut b),
            sin(&constant(1), &mut b).neg(),
            &mut b,
        );
        assert_equal(integral(x2_cos, 0, 0, 1, &mut b), expected, &mut b);

        let rational_bounds = exp(&two_x, &mut b)
            .integral(0, q(-1, 2), q(1, 3), &mut b)
            .unwrap();
        let expected = mul(
            coefficient(1, 2),
            add(
                exp(&Polynomial::constant(q(2, 3)), &mut b),
                exp(&constant(-1), &mut b).neg(),
                &mut b,
            ),
            &mut b,
        );
        assert_equal(rational_bounds, expected, &mut b);
    }

    #[test]
    fn complex_phase_slope_and_rational_endpoints() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let z = Polynomial::variable(2, &mut b).unwrap();

        // e^(2x+y) cos(3x+z): the two conjugate slopes are 2±3i.
        let real_phase = x
            .mul(&constant(2), &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, y.clone(), &mut b)
            .unwrap();
        let angle = x
            .mul(&constant(3), &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, z.clone(), &mut b)
            .unwrap();
        let integrand = mul(exp(&real_phase, &mut b), cos(&angle, &mut b), &mut b);

        // Independent real primitive:
        // e^(2x+y) (2 cos(3x+z) + 3 sin(3x+z)) / 13.
        let endpoint = |phase: Polynomial, angle: Polynomial, b: &mut Budget| {
            let combined = add(
                mul(coefficient(2, 1), cos(&angle, b), b),
                mul(coefficient(3, 1), sin(&angle, b), b),
                b,
            );
            mul(coefficient(1, 13), mul(exp(&phase, b), combined, b), b)
        };
        let upper = endpoint(shifted(&y, 2, 3, &mut b), shifted(&z, 1, 1, &mut b), &mut b);
        let lower = endpoint(
            shifted(&y, -1, 1, &mut b),
            shifted(&z, -3, 2, &mut b),
            &mut b,
        );
        let expected = add(upper, lower.neg(), &mut b);
        let result = integrand.integral(0, q(-1, 2), q(1, 3), &mut b).unwrap();
        assert_equal(result, expected, &mut b);
    }

    #[test]
    fn partial_integrals_preserve_independent_variables() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let z = Polynomial::variable(2, &mut b).unwrap();
        let x2 = x.mul(&x, &mut b).unwrap();
        let z2 = z.mul(&z, &mut b).unwrap();

        // Integrate x*y*e^(2y+x²) over y, retaining the nonlinear x phase.
        let xy = x.mul(&y, &mut b).unwrap();
        let real_phase = y
            .mul(&constant(2), &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, x2.clone(), &mut b)
            .unwrap();
        let integrand = mul(Waves::polynomial(xy), exp(&real_phase, &mut b), &mut b);
        let expected = mul(
            mul(coefficient(1, 4), Waves::polynomial(x.clone()), &mut b),
            add(
                exp(&shifted(&x2, 2, 1, &mut b), &mut b),
                exp(&x2, &mut b),
                &mut b,
            ),
            &mut b,
        );
        assert_equal(integral(integrand, 1, 0, 1, &mut b), expected, &mut b);

        // When H is independent of y, only the polynomial moments enter.
        // Integral_-1^2 x²*y³*cos(z²+x) dy = (15/4)x²*cos(z²+x).
        let phase = z2.calculate(Arithmetic::Add, x.clone(), &mut b).unwrap();
        let amplitude = x2.mul(&y.clone().pow(3, &mut b).unwrap(), &mut b).unwrap();
        let integrand = mul(Waves::polynomial(amplitude), cos(&phase, &mut b), &mut b);
        let expected = mul(
            mul(coefficient(15, 4), Waves::polynomial(x2), &mut b),
            cos(&phase, &mut b),
            &mut b,
        );
        assert_equal(integral(integrand, 1, -1, 2, &mut b), expected, &mut b);

        // A mixed phase is fine in a different axis if it has no dependence
        // on that axis.
        let xy = x.mul(&y, &mut b).unwrap();
        let expected = mul(coefficient(5, 1), exp(&xy, &mut b), &mut b);
        assert_equal(
            integral(exp(&xy, &mut b), 2, -2, 3, &mut b),
            expected,
            &mut b,
        );
    }

    #[test]
    fn integration_of_an_explicit_wave_derivative_recovers_its_endpoints() {
        let limits = Limits::default();
        for degree in 0..=5 {
            let mut b = Budget::new(&limits, None);
            let x = Polynomial::variable(0, &mut b).unwrap();
            let y = Polynomial::variable(1, &mut b).unwrap();
            let z = Polynomial::variable(2, &mut b).unwrap();
            let amplitude = x
                .clone()
                .pow(degree, &mut b)
                .unwrap()
                .mul(&y, &mut b)
                .unwrap();
            let phase = x
                .mul(&constant(2), &mut b)
                .unwrap()
                .calculate(Arithmetic::Add, z.clone(), &mut b)
                .unwrap();
            let angle = x
                .mul(&constant(3), &mut b)
                .unwrap()
                .calculate(Arithmetic::Add, y.clone(), &mut b)
                .unwrap();
            let f = mul(
                Waves::polynomial(amplitude),
                mul(exp(&phase, &mut b), sin(&angle, &mut b), &mut b),
                &mut b,
            );
            let derivative = f.nth_derivative(0, 1, &mut b).unwrap();

            // Evaluate x^degree*y*exp(2x+z)*sin(3x+y) independently at -1 and 2.
            let upper = mul(
                mul(
                    coefficient(2_i64.pow(degree), 1),
                    Waves::polynomial(y.clone()),
                    &mut b,
                ),
                mul(
                    exp(&shifted(&z, 4, 1, &mut b), &mut b),
                    sin(&shifted(&y, 6, 1, &mut b), &mut b),
                    &mut b,
                ),
                &mut b,
            );
            let lower = mul(
                mul(
                    coefficient((-1_i64).pow(degree), 1),
                    Waves::polynomial(y.clone()),
                    &mut b,
                ),
                mul(
                    exp(&shifted(&z, -2, 1, &mut b), &mut b),
                    sin(&shifted(&y, -3, 1, &mut b), &mut b),
                    &mut b,
                ),
                &mut b,
            );
            let expected = add(upper, lower.neg(), &mut b);
            assert_equal(integral(derivative, 0, -1, 2, &mut b), expected, &mut b);
        }
    }

    #[test]
    fn explicit_antiderivative_checks_and_unsupported_slopes() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let x2 = x.mul(&x, &mut b).unwrap();
        let two_x = x.mul(&constant(2), &mut b).unwrap();

        // The explicit derivative verifies an antiderivative even with a
        // term independent of the integration variable. Automatic synthesis
        // of this nonlinear-phase integral is outside the admitted scope.
        let proposed = add(exp(&x2, &mut b), cos(&y, &mut b), &mut b);
        let expected = mul(Waves::polynomial(two_x.clone()), exp(&x2, &mut b), &mut b);
        assert_equal(
            proposed.nth_derivative(0, 1, &mut b).unwrap(),
            expected,
            &mut b,
        );
        let unsupported = mul(Waves::polynomial(two_x), exp(&x2, &mut b), &mut b);
        assert_eq!(
            unsupported
                .integral(0, q(0, 1), q(1, 1), &mut b)
                .unwrap_err()
                .status,
            Status::UnsupportedExpression
        );
        assert_equal(
            integral(exp(&x2, &mut b), 0, 1, 1, &mut b),
            coefficient(0, 1),
            &mut b,
        );

        // The slope y can be zero. A general division by y would change
        // the entire domain. A specific candidate is still checked by diff.
        let xy = x.mul(&y, &mut b).unwrap();
        let proposed = exp(&xy, &mut b);
        let expected = mul(Waves::polynomial(y.clone()), exp(&xy, &mut b), &mut b);
        assert_equal(
            proposed.nth_derivative(0, 1, &mut b).unwrap(),
            expected,
            &mut b,
        );
        let unsupported = mul(Waves::polynomial(y), exp(&xy, &mut b), &mut b);
        assert_eq!(
            unsupported
                .integral(0, q(0, 1), q(1, 1), &mut b)
                .unwrap_err()
                .status,
            Status::UnsupportedExpression
        );

        // Reversing an interval reverses its integral, and an unknown
        // variable is still invalid even for equal bounds.
        let direct = integral(exp(&x, &mut b), 0, 0, 1, &mut b);
        let reverse = integral(exp(&x, &mut b), 0, 1, 0, &mut b);
        assert_equal(direct, reverse.neg(), &mut b);
        assert_eq!(
            exp(&x, &mut b)
                .integral(VARIABLES, q(1, 1), q(1, 1), &mut b)
                .unwrap_err()
                .status,
            Status::UnsupportedExpression
        );
    }

    #[test]
    fn integration_obeys_work_bit_and_phase_limits() {
        let limits = Limits {
            bits: 8,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let large_slope = x.mul(&constant(255), &mut b).unwrap();
        // A purely real inverse slope needs no unnecessary squaring.
        let expected = mul(
            coefficient(1, 255),
            add(exp(&constant(255), &mut b), coefficient(-1, 1), &mut b),
            &mut b,
        );
        assert_equal(
            integral(exp(&large_slope, &mut b), 0, 0, 1, &mut b),
            expected,
            &mut b,
        );
        // A complex slope 32±32i has an exact reciprocal with small
        // coefficients. Squaring the slope would exceed eight bits.
        let phase = x.mul(&constant(32), &mut b).unwrap();
        let value = mul(exp(&phase, &mut b), cos(&phase, &mut b), &mut b);
        let mixed_endpoint = mul(
            exp(&constant(32), &mut b),
            add(
                cos(&constant(32), &mut b),
                sin(&constant(32), &mut b),
                &mut b,
            ),
            &mut b,
        );
        let expected = mul(
            coefficient(1, 64),
            add(mixed_endpoint, coefficient(-1, 1), &mut b),
            &mut b,
        );
        assert_equal(integral(value, 0, 0, 1, &mut b), expected, &mut b);

        // Integration by parts itself can exceed the coefficient cap.
        let x6 = x.clone().pow(6, &mut b).unwrap();
        let value = mul(Waves::polynomial(x6), exp(&x, &mut b), &mut b);
        assert_eq!(
            value
                .integral(0, q(0, 1), q(1, 1), &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );

        let too_large = exp(&x, &mut b)
            .integral(0, q(256, 1), q(256, 1), &mut b)
            .unwrap_err();
        assert_eq!(too_large.status, Status::ResourceLimitExceeded);

        let normal = Limits::default();
        let mut b = Budget::new(&normal, None);
        let value = exp(&x, &mut b);
        let tiny = Limits {
            work: 1,
            ..Limits::default()
        };
        let mut tiny_budget = Budget::new(&tiny, None);
        assert_eq!(
            value
                .integral(0, q(0, 1), q(1, 1), &mut tiny_budget)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        let value = exp(&x, &mut b);
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let mut cancelled = Budget::new(&normal, Some(&cancel));
        assert_eq!(
            value
                .integral(0, q(0, 1), q(1, 1), &mut cancelled)
                .unwrap_err()
                .status,
            Status::Cancelled
        );
        let value = exp(&x, &mut b);
        let zero_timeout = Limits {
            timeout: std::time::Duration::ZERO,
            ..Limits::default()
        };
        let mut expired = Budget::new(&zero_timeout, None);
        assert_eq!(
            value
                .integral(0, q(0, 1), q(1, 1), &mut expired)
                .unwrap_err()
                .status,
            Status::Timeout
        );

        // Distinct phases x+2k give two distinct endpoint phases per term.
        let mut waves = Waves::default();
        for k in 0..=PHASE_LIMIT / 2 {
            let phase = shifted(&x, 2 * k as i64, 1, &mut b);
            waves = add(waves, exp(&phase, &mut b), &mut b);
        }
        assert_invariants(&waves);
        let fault = waves.integral(0, q(0, 1), q(1, 1), &mut b).unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
    }

    #[test]
    fn integration_obeys_aggregate_storage_after_endpoint_expansion() {
        let limits = Limits {
            work: 500_000,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let large = Polynomial(
            (0..1024usize)
                .map(|mut index| {
                    let mut powers = CONSTANT;
                    for power in &mut powers[1..6] {
                        *power = (index % 4) as u8;
                        index /= 4;
                    }
                    (powers, Q::one())
                })
                .collect(),
        );
        let shifted_phase = shifted(&x, 2, 1, &mut b);
        let value = add(
            mul(Waves::polynomial(large.clone()), exp(&x, &mut b), &mut b),
            mul(
                Waves::polynomial(large),
                exp(&shifted_phase, &mut b),
                &mut b,
            ),
            &mut b,
        );
        assert_invariants(&value);
        // The four endpoint phases are distinct and each has 1024
        // monomials, exceeding the aggregate 4096 storage cap.
        let fault = value.integral(0, q(0, 1), q(1, 1), &mut b).unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
    }

    #[test]
    fn limits_apply_to_proof_arithmetic() {
        let limits = Limits {
            degree: 4,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let x2 = x.mul(&x, &mut b).unwrap();
        assert_eq!(
            exp(&x2, &mut b)
                .nth_derivative(0, 5, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        assert_eq!(
            exp(&x, &mut b)
                .nth_derivative(VARIABLES, 1, &mut b)
                .unwrap_err()
                .status,
            Status::UnsupportedExpression
        );

        let limits = Limits {
            bits: 8,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let two_x = x.mul(&constant(2), &mut b).unwrap();
        assert_eq!(
            exp(&two_x, &mut b)
                .nth_derivative(0, 8, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );

        let value = sin(&x, &mut b);
        let same = sin(&x, &mut b);
        let small = Limits {
            work: 1,
            ..Limits::default()
        };
        let mut b = Budget::new(&small, None);
        assert_eq!(
            value.compare(&same, &mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let mut b = Budget::new(&limits, Some(&cancel));
        assert_eq!(
            value.compare(&same, &mut b).unwrap_err().status,
            Status::Cancelled
        );
    }

    #[test]
    fn distinct_phase_limit_is_hard() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let mut sum = Waves::default();
        for k in 1..=PHASE_LIMIT {
            let phase = x.mul(&constant(k as i64), &mut b).unwrap();
            sum = add(sum, exp(&phase, &mut b), &mut b);
        }
        assert_invariants(&sum);
        assert_eq!(sum.terms.len(), PHASE_LIMIT);
        let phase = x.mul(&constant(PHASE_LIMIT as i64 + 1), &mut b).unwrap();
        let fault = sum
            .calculate(Arithmetic::Add, exp(&phase, &mut b), &mut b)
            .unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
    }

    #[test]
    fn aggregate_phase_and_coefficient_storage_is_bounded() {
        let limits = Limits {
            work: 500_000,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        // 1024 distinct ordinary polynomial monomials, each degree <=15.
        let large = Polynomial(
            (0..1024usize)
                .map(|mut index| {
                    let mut powers = [0; VARIABLES];
                    for power in &mut powers[..5] {
                        *power = (index % 4) as u8;
                        index /= 4;
                    }
                    (powers, Q::one())
                })
                .collect(),
        );
        let mut sum = Waves::default();
        for k in 1..=3 {
            let phase = x.mul(&constant(k), &mut b).unwrap();
            let term = mul(
                Waves::polynomial(large.clone()),
                exp(&phase, &mut b),
                &mut b,
            );
            sum = add(sum, term, &mut b);
        }
        assert_invariants(&sum);
        assert_eq!(sum.size(), 3 * 1026);
        let phase = x.mul(&constant(4), &mut b).unwrap();
        let extra = mul(Waves::polynomial(large), exp(&phase, &mut b), &mut b);
        let fault = sum.calculate(Arithmetic::Add, extra, &mut b).unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
    }

    #[test]
    fn merging_one_phase_cannot_exceed_aggregate_storage() {
        let limits = Limits {
            work: 500_000,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let dense = |from: usize, to: usize| {
            Polynomial(
                (from..to)
                    .map(|mut index| {
                        let mut powers = [0; VARIABLES];
                        for power in &mut powers[..5] {
                            *power = (index % 4) as u8;
                            index /= 4;
                        }
                        (powers, Q::one())
                    })
                    .collect(),
            )
        };
        let mut sum = Waves::default();
        for k in 1..=3 {
            let phase = x.mul(&constant(k), &mut b).unwrap();
            let term = mul(
                Waves::polynomial(dense(0, 1024)),
                exp(&phase, &mut b),
                &mut b,
            );
            sum = add(sum, term, &mut b);
        }
        let phase = x.mul(&constant(4), &mut b).unwrap();
        let part = mul(
            Waves::polynomial(dense(0, 1010)),
            exp(&phase, &mut b),
            &mut b,
        );
        sum = add(sum, part, &mut b);
        assert_invariants(&sum);
        assert_eq!(sum.size(), 4090);

        // The shared phase's coefficient remains below the ordinary
        // polynomial term limit, but total storage would exceed 4096.
        let extra = mul(
            Waves::polynomial(dense(1010, 1020)),
            exp(&phase, &mut b),
            &mut b,
        );
        let fault = sum.calculate(Arithmetic::Add, extra, &mut b).unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "wave polynomial term limit exceeded");
    }
}
