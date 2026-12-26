mod local_series;
mod log_derivative;

use num_traits::{One, Zero};

use crate::algebra::{Poly, Q, checked};
use crate::term::Arithmetic;
use crate::{Budget, Fault, Status, Verdict};

fn one() -> Poly {
    Poly::constant(Q::one())
}

impl Poly {
    fn scaled_to_monic(self, b: &mut Budget) -> Result<Self, Fault> {
        match self.0.last().cloned() {
            Some(leading) if !leading.is_one() => self.div(Poly::constant(leading), b),
            _ => Ok(self),
        }
    }

    pub(crate) fn derivative(&self, b: &mut Budget) -> Result<Self, Fault> {
        self.nth_derivative(1, b)
    }

    pub(crate) fn nth_derivative(&self, order: usize, b: &mut Budget) -> Result<Self, Fault> {
        let terms = self
            .0
            .iter()
            .enumerate()
            .skip(order)
            .map(|(i, c)| crate::algebra::differentiated(c, i, order, b))
            .collect::<Result<_, _>>()?;
        Ok(Poly::normalize(terms))
    }

    /// Euclidean division over Q. Inputs have already passed the degree bound.
    pub(crate) fn div_rem(self, divisor: &Self, b: &mut Budget) -> Result<(Self, Self), Fault> {
        let Some(leading) = divisor.0.last() else {
            return Err(Fault::new(
                Status::Inconclusive,
                "division by the zero polynomial",
            ));
        };
        if self.0.len() < divisor.0.len() {
            return Ok((Poly::constant(Q::zero()), self));
        }
        if divisor.0.len() == 1 {
            let quotient = if leading.is_one() {
                self
            } else {
                self.div(divisor.clone(), b)?
            };
            return Ok((quotient, Poly::constant(Q::zero())));
        }
        let mut quotient = vec![Q::zero(); self.0.len() - divisor.0.len() + 1];
        let crate::algebra::Coefficients::Dense(mut remainder) = self.0 else {
            unreachable!("dividend has at least the positive degree of the divisor");
        };
        while remainder.len() >= divisor.0.len() {
            let shift = remainder.len() - divisor.0.len();
            let factor = checked(remainder.pop().expect("nonzero dividend") / leading, b)?;
            for (c, target) in divisor.0[..divisor.0.len() - 1]
                .iter()
                .zip(&mut remainder[shift..])
            {
                let product = checked(c * &factor, b)?;
                *target = checked(&*target - product, b)?;
            }
            quotient[shift] = factor;
            while remainder.last().is_some_and(Zero::is_zero) {
                remainder.pop();
            }
        }
        Ok((Poly::normalize(quotient), Poly::normalize(remainder)))
    }

    pub(crate) fn quotient(self, divisor: &Self, b: &mut Budget) -> Result<Self, Fault> {
        let (quotient, remainder) = self.div_rem(divisor, b)?;
        if !remainder.0.is_empty() {
            return Err(Fault::new(
                Status::InternalExecutionFailure,
                "inexact polynomial quotient during normalization",
            ));
        }
        Ok(quotient)
    }

    pub(crate) fn gcd(mut self, mut other: Self, b: &mut Budget) -> Result<Self, Fault> {
        while !other.0.is_empty() {
            if other.0.len() == 1 {
                return Ok(one());
            }
            let (_, remainder) = self.div_rem(&other, b)?;
            self = other;
            other = remainder.scaled_to_monic(b)?;
        }
        self.scaled_to_monic(b)
    }

    fn square_free(self, b: &mut Budget) -> Result<Self, Fault> {
        let monic = self.scaled_to_monic(b)?;
        if monic.0.len() <= 2 {
            return Ok(monic);
        }
        let repeated = monic.clone().gcd(monic.derivative(b)?, b)?;
        monic.quotient(&repeated, b)
    }

    /// Nonzero guards in a common coordinate. All multiplicities are
    /// irrelevant to the excluded points of the original expressions.
    pub(crate) fn same_real_zeros(self, other: Self, b: &mut Budget) -> Result<bool, Fault> {
        self.square_free(b)?
            .same_square_free_zeros(other.square_free(b)?, b)
    }

    /// For square-free guards the gcd removes all shared roots. The
    /// two coprime quotients can now only contribute unshared real roots.
    fn same_square_free_zeros(self, other: Self, b: &mut Budget) -> Result<bool, Fault> {
        if self == other {
            return Ok(true);
        }
        let common = self.clone().gcd(other.clone(), b)?;
        Ok(!self.quotient(&common, b)?.has_real_root(b)?
            && !other.quotient(&common, b)?.has_real_root(b)?)
    }

    /// Nonzero square-free polynomial. Sturm's theorem counts distinct real
    /// roots by the loss of sign variations from minus to plus infinity.
    pub(crate) fn has_real_root(mut self, b: &mut Budget) -> Result<bool, Fault> {
        if self.0.len() <= 1 {
            return Ok(false);
        }
        if self.0.len().is_multiple_of(2) {
            return Ok(true);
        }
        let mut next = self.derivative(b)?;
        let mut variations = [0usize; 2];
        while !next.0.is_empty() {
            b.charge(1)?;
            let signs = |p: &Poly| {
                let positive = p.0.last().expect("nonzero Sturm term").is_positive();
                [positive ^ p.0.len().is_multiple_of(2), positive]
            };
            for ((count, prev), following) in
                variations.iter_mut().zip(signs(&self)).zip(signs(&next))
            {
                *count += usize::from(prev != following);
            }
            let (_, rem) = self.div_rem(&next, b)?;
            self = next;
            next = rem.neg();
        }
        Ok(variations[0] > variations[1])
    }

    /// An arbitrary univariate polynomial is everywhere nonzero exactly
    /// when it is nonzero and its square-free part has no real roots.
    pub(crate) fn provably_nonzero(self, b: &mut Budget) -> Result<bool, Fault> {
        b.charge(1)?;
        if self.0.is_empty() {
            return Ok(false);
        }
        if self.0.len() == 1 {
            return Ok(true);
        }
        if self.0.len().is_multiple_of(2) || self.0[0].is_zero() {
            return Ok(false);
        }
        Ok(!self.square_free(b)?.has_real_root(b)?)
    }
}

/// A reduced formula and a monic, square-free polynomial whose real zeros
/// are precisely the inputs excluded by the original expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RationalFunction {
    numerator: Poly,
    denominator: Poly,
    excluded: Poly,
}

impl RationalFunction {
    /// Euler's number is transcendental. Every nonzero rational polynomial
    /// in the denominator or the retained exclusions is nonzero at e.
    pub(crate) fn into_exponential(self: Box<Self>) -> crate::Value {
        if self.numerator.0.len() <= 1 && self.denominator.0.len() == 1 {
            crate::Value::Scalar(self.numerator)
        } else {
            crate::Value::Exponential(self)
        }
    }

    pub(crate) fn same_at_e(&self, other: &Self) -> bool {
        self.numerator == other.numerator && self.denominator == other.denominator
    }

    pub fn polynomial(numerator: Poly) -> Self {
        Self {
            numerator,
            denominator: one(),
            excluded: one(),
        }
    }

    pub(crate) fn relation_factors(&self) -> [&Poly; 3] {
        [&self.numerator, &self.denominator, &self.excluded]
    }

    pub fn size(&self) -> usize {
        self.numerator.0.len() + self.denominator.0.len() + self.excluded.0.len()
    }

    pub(crate) fn into_full_polynomial(self, b: &mut Budget) -> Result<Poly, Fault> {
        // Cancellation alone is insufficient. Prove that no real input
        // was removed, even outside the integration interval.
        if self.denominator.0.len() == 1 && !self.excluded.has_real_root(b)? {
            Ok(self.numerator)
        } else {
            Err(Fault::unsupported(
                "this operation requires a polynomial without real exclusions",
            ))
        }
    }

    pub(crate) fn nth_derivative(mut self, order: usize, b: &mut Budget) -> Result<Self, Fault> {
        if order == 0 {
            return Ok(self);
        }
        if self.denominator.0.len() == 1 {
            self.numerator = self.numerator.nth_derivative(order, b)?;
            return Ok(self);
        }

        // With a reduced P/Q and D = gcd(Q,Q'), set W = Q/D. A pole
        // of multiplicity m gains exactly one order on differentiation
        // in characteristic zero. Hence Q W^k is already reduced after k
        // steps, and the original exclusions (including holes) stay put.
        // Differentiating P_k/(Q W^k) gives
        // P_{k+1} = W P_k' - (Q'/D + k W') P_k.
        let dq = self.denominator.derivative(b)?;
        let d = self.denominator.clone().gcd(dq.clone(), b)?;
        let w = self.denominator.clone().quotient(&d, b)?;
        let mut factor = dq.quotient(&d, b)?;
        let dw = if order > 1 {
            Some(w.derivative(b)?)
        } else {
            None
        };
        for step in 0..order {
            self.denominator = self.denominator.mul(&w, b)?;
            let a = self.numerator.derivative(b)?.mul(&w, b)?;
            let c = self.numerator.mul(&factor, b)?;
            self.numerator = a.add(&c, true, b)?;
            if step + 1 < order
                && let Some(slope) = &dw
            {
                factor = factor.add(slope, false, b)?;
            }
        }
        Ok(self)
    }

    pub fn neg(mut self) -> Self {
        self.numerator = self.numerator.neg();
        self
    }

    pub fn pow(self, n: u32, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            numerator: self.numerator.pow(n, b)?,
            denominator: self.denominator.pow(n, b)?,
            excluded: self.excluded,
        })
    }

    /// Union of the zero sets of two square-free monic polynomials.
    fn union(p: Poly, q: Poly, b: &mut Budget) -> Result<Poly, Fault> {
        if p.0.len() == 1 || p == q {
            return Ok(q);
        }
        if q.0.len() == 1 {
            return Ok(p);
        }
        let common = p.clone().gcd(q.clone(), b)?;
        p.quotient(&common, b)?.mul(&q, b)
    }

    fn exclude_zeros(
        excluded: Poly,
        numerator: &Poly,
        empty: &'static str,
        b: &mut Budget,
    ) -> Result<Poly, Fault> {
        match numerator.0.len() {
            0 => Err(Fault::new(Status::Inconclusive, empty)),
            1 => Ok(excluded),
            _ => Self::union(excluded, numerator.clone().square_free(b)?, b),
        }
    }

    /// The difference must be defined and nonzero at every admitted input.
    pub fn restrict_nonzero(mut self, difference: Self, b: &mut Budget) -> Result<Self, Fault> {
        let excluded = Self::union(self.excluded, difference.excluded, b)?;
        self.excluded = Self::exclude_zeros(
            excluded,
            &difference.numerator,
            "domain restriction excludes every real input",
            b,
        )?;
        Ok(self)
    }

    pub fn calculate(self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        let mut excluded = Self::union(self.excluded, rhs.excluded, b)?;
        let (num, den) = match op {
            Arithmetic::Add | Arithmetic::Subtract if self.denominator == rhs.denominator => (
                self.numerator
                    .add(&rhs.numerator, matches!(op, Arithmetic::Subtract), b)?,
                self.denominator,
            ),
            Arithmetic::Add | Arithmetic::Subtract => {
                let left = self.numerator.mul(&rhs.denominator, b)?;
                let right = rhs.numerator.mul(&self.denominator, b)?;
                (
                    left.add(&right, matches!(op, Arithmetic::Subtract), b)?,
                    self.denominator.mul(&rhs.denominator, b)?,
                )
            }
            Arithmetic::Multiply => (
                self.numerator.mul(&rhs.numerator, b)?,
                self.denominator.mul(&rhs.denominator, b)?,
            ),
            Arithmetic::Divide => {
                excluded = Self::exclude_zeros(
                    excluded,
                    &rhs.numerator,
                    "division by the zero rational function",
                    b,
                )?;
                (
                    self.numerator.mul(&rhs.denominator, b)?,
                    self.denominator.mul(&rhs.numerator, b)?,
                )
            }
        };
        if num.0.is_empty() {
            return Ok(Self {
                numerator: num,
                denominator: one(),
                excluded,
            });
        }
        if den.0.len() == 1 {
            let numerator = if den.0[0].is_one() {
                num
            } else {
                num.div(den, b)?
            };
            return Ok(Self {
                numerator,
                denominator: one(),
                excluded,
            });
        }
        let common = num.clone().gcd(den.clone(), b)?;
        let numerator = num.quotient(&common, b)?;
        let denominator = den.quotient(&common, b)?;
        let leading = denominator.0.last().expect("nonzero denominator").clone();
        let numerator = if leading.is_one() {
            numerator
        } else {
            numerator.div(Poly::constant(leading), b)?
        };
        Ok(Self {
            numerator,
            denominator: denominator.scaled_to_monic(b)?,
            excluded,
        })
    }

    pub fn compare(&self, other: &Self, variable: char, b: &mut Budget) -> Result<Verdict, Fault> {
        b.charge(self.size().min(other.size()) as u64)?;
        if self.numerator != other.numerator || self.denominator != other.denominator {
            // Both domains omit only finitely many points. Different reduced
            // formulas therefore disagree somewhere on their common domain.
            return Ok(Verdict::new(
                Status::NotEquivalent,
                "rational-function values differ",
            ));
        }
        if self.excluded != other.excluded {
            if self.excluded.0[0].is_zero() != other.excluded.0[0].is_zero() {
                let mut verdict = Verdict::new(
                    Status::NotEquivalent,
                    "rational-function real domains differ",
                );
                verdict.witness = crate::variable::at_zero(variable);
                return Ok(verdict);
            }
            if !self
                .excluded
                .clone()
                .same_square_free_zeros(other.excluded.clone(), b)?
            {
                return Ok(Verdict::new(
                    Status::NotEquivalent,
                    "rational-function real domains differ",
                ));
            }
        }
        Ok(Verdict::new(
            Status::Equivalent,
            "equal rational functions on identical real domains",
        ))
    }
}

impl Poly {
    /// Homogenize to the requested degree before composition. For p/q this
    /// gives q^degree f(p/q), including lower-degree or constant inputs.
    fn homogeneous(
        &self,
        p: &Poly,
        q: &Poly,
        degree: usize,
        b: &mut Budget,
    ) -> Result<Poly, Fault> {
        let Some((lead, rest)) = self.0.split_last() else {
            return Ok(Poly::constant(Q::zero()));
        };
        b.charge(degree as u64 + 1)?;
        let unit = q.0.len() == 1 && q.0[0].is_one();
        let mut power = one();
        let mut out = Poly::constant(lead.clone());
        for coefficient in rest.iter().rev() {
            out = out.mul(p, b)?;
            if !unit {
                power = power.mul(q, b)?;
            }
            if !coefficient.is_zero() {
                let mut term = Poly::constant(coefficient.clone());
                if !unit {
                    term = term.mul(&power, b)?;
                }
                out = out.add(&term, false, b)?;
            }
        }
        if !unit && degree > rest.len() {
            out = out.mul(&q.clone().pow((degree - rest.len()) as u32, b)?, b)?;
        }
        Ok(out)
    }

    pub(crate) fn substitute(&self, p: &Poly, b: &mut Budget) -> Result<Poly, Fault> {
        self.homogeneous(p, &one(), self.0.len().saturating_sub(1), b)
    }
}

impl RationalFunction {
    pub(crate) fn substitute(&self, arg: Self, b: &mut Budget) -> Result<Self, Fault> {
        let Self {
            numerator: p,
            denominator: q,
            excluded,
        } = arg;
        // Map even cancelled factors, and keep the argument's own holes
        // even when the body is constant. A zero guard has empty domain.
        let mapped = self
            .excluded
            .homogeneous(&p, &q, self.excluded.0.len() - 1, b)?;
        let excluded = Self::exclude_zeros(
            excluded,
            &mapped,
            "substitution leaves no admissible real input",
            b,
        )?;
        let degree = self.numerator.0.len().max(self.denominator.0.len()) - 1;
        let numerator = self.numerator.homogeneous(&p, &q, degree, b)?;
        let denominator = self.denominator.homogeneous(&p, &q, degree, b)?;
        Self {
            numerator,
            denominator: one(),
            excluded,
        }
        .calculate(Arithmetic::Divide, Self::polynomial(denominator), b)
    }
}
