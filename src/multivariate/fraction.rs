//! Rational arithmetic in the declared polynomial ring. A separate product
//! records every nonzero condition, including those hidden by reciprocation,
//! zero factors and zero powers. Its factors need not be irreducible.
mod substitution;
pub(super) use substitution::PolynomialMap;

use super::{Arithmetic, Budget, CONSTANT, Fault, Polynomial, Q, Status, product};
use crate::Verdict;
use num_traits::One;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Fraction {
    top: Polynomial,
    bottom: Polynomial,
    guard: Polynomial,
}

fn one() -> Polynomial {
    Polynomial::constant(Q::one())
}

impl Polynomial {
    pub(crate) fn nonconstant(&self) -> bool {
        self.0.last_key_value().is_some_and(|(p, _)| *p != CONSTANT)
    }

    // Both guards are nonzero polynomials. Proportional coefficients suffice
    // for identical zero sets. In the monomial case only the support matters.
    fn same_zeros(&self, rhs: &Self, b: &mut Budget) -> Result<bool, Fault> {
        let leading = |p: &Self| *p.0.last_key_value().expect("nonzero guard").0;
        // Repeated quotient rules preserve P != 0 but may write P^k.
        // The leading monomial only suggests k. Require proportionality
        // of the entire power before concluding the real zero sets agree.
        if self.len() > 1 && rhs.len() > 1 {
            let (a, c) = if leading(self) < leading(rhs) {
                (self, rhs)
            } else {
                (rhs, self)
            };
            let base = leading(a);
            let target = leading(c);
            let i = base
                .iter()
                .position(|&v| v != 0)
                .expect("nonconstant guard");
            let n = target[i] / base[i];
            if n >= 2 && base.map(|v| v.checked_mul(n)) == target.map(Some) {
                if n == 2 {
                    return a.mul(a, b)?.proportional(c, b);
                }
                return a.clone().pow(n.into(), b)?.proportional(c, b);
            }
        }
        self.proportional(rhs, b)
    }

    // At comparison time we can also discard a factor proved nonzero
    // everywhere. Keep this extra division out of the arithmetic hot path.
    fn same_real_zeros(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        if self.same_zeros(other, b)? {
            return Ok(true);
        }
        // Check the origin before trying more expensive proofs.
        if self.0.contains_key(&CONSTANT) != other.0.contains_key(&CONSTANT) {
            return Ok(false);
        }
        if self.provably_nonzero(b)? && other.provably_nonzero(b)? {
            return Ok(true);
        }
        if !self.nonconstant() || !other.nonconstant() {
            return Ok(false);
        }
        let leading = |p: &Self| *p.0.last_key_value().expect("nonzero guard").0;
        let pair = match leading(self).cmp(&leading(other)) {
            std::cmp::Ordering::Greater => Some((self, other)),
            std::cmp::Ordering::Less => Some((other, self)),
            std::cmp::Ordering::Equal => None,
        };
        if let Some((large, small)) = pair
            && let Some(extra) = large.exact_quotient(small, b)?
            && extra.provably_nonzero(b)?
        {
            return Ok(true);
        }
        // If the cheap certificates fail, guards in one common real
        // variable admit an exact gcd/Sturm comparison. This covers
        // unequal multiplicities and independent nonvanishing factors.
        let Some(axis) = self.common_axis(other, b)? else {
            return Ok(false);
        };
        self.univariate_on_axis(axis, b)?
            .same_real_zeros(other.univariate_on_axis(axis, b)?, b)
    }

    fn common_axis(&self, rhs: &Self, b: &mut Budget) -> Result<Option<usize>, Fault> {
        let mut axis = None;
        for powers in self.0.keys().chain(rhs.0.keys()) {
            b.charge(1)?;
            for (i, &power) in powers.iter().enumerate() {
                if power != 0 {
                    if axis.is_some_and(|a| a != i) {
                        return Ok(None);
                    }
                    axis = Some(i);
                }
            }
        }
        Ok(axis)
    }

    fn proportional(&self, rhs: &Self, b: &mut Budget) -> Result<bool, Fault> {
        let (left, a) = self.0.first_key_value().expect("nonzero guard");
        let (right, c) = rhs.0.first_key_value().expect("nonzero guard");
        if self.len() == 1 && rhs.len() == 1 {
            return Ok(left.map(|p| p != 0) == right.map(|p| p != 0));
        }
        if self.len() != rhs.len() || left != right {
            return Ok(false);
        }
        for ((p, u), (q, v)) in self.0.iter().zip(&rhs.0) {
            if p != q || product(u, c, b)? != product(v, a, b)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl Fraction {
    pub(crate) fn polynomial(top: Polynomial) -> Self {
        Self {
            top,
            bottom: one(),
            guard: one(),
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.top.len() + self.bottom.len() + self.guard.len()
    }

    /// Convert to a polynomial on the whole declared real space. Even a
    /// zero or exactly divisible numerator cannot erase a real exclusion.
    pub(crate) fn into_full_polynomial(self, b: &mut Budget) -> Result<Polynomial, Fault> {
        // The guard retains every original divisor's zeros, hence also
        // those of the current denominator. Algebraic division is safe
        // as unrestricted polynomial conversion only after proving this.
        if !self.guard.provably_nonzero(b)? {
            return Err(Fault::unsupported(
                "polynomial conversion requires no excluded real inputs",
            ));
        }
        self.top
            .into_exact_quotient(&self.bottom, b)?
            .ok_or_else(|| Fault::unsupported("rational expression is not a polynomial"))
    }

    pub(crate) fn neg(self) -> Self {
        Self {
            top: self.top.neg(),
            ..self
        }
    }

    pub(crate) fn nth_derivative(
        mut self,
        axis: usize,
        order: usize,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        if order == 0 {
            return Ok(self);
        }
        let dq = self.bottom.nth_derivative(axis, 1, b)?;
        if dq.0.is_empty() {
            self.top = self.top.nth_derivative(axis, order, b)?;
            return Ok(self);
        }

        // Differentiate T_k / Q^(k+1) without repeatedly squaring the
        // denominator. Domain guards remain mandatory even for T_k = 0.
        let q = self.bottom;
        let mut bottom = None;
        for k in 1..=order {
            let a = self.top.nth_derivative(axis, 1, b)?.mul(&q, b)?;
            let mut c = self.top.mul(&dq, b)?;
            if k > 1 {
                c = c.mul(&Polynomial::constant(Q::from_unsigned(k as u64, 1)), b)?;
            }
            self.top = a.calculate(Arithmetic::Subtract, c, b)?;
            if self.top.0.is_empty() {
                self.bottom = one();
                return Ok(self);
            }
            // Initially Q^2 borrows Q twice; subsequent powers borrow
            // the original Q and the most recent power. No clone needed.
            bottom = Some(bottom.as_ref().unwrap_or(&q).mul(&q, b)?);
        }
        self.bottom = bottom.unwrap_or(q);
        Ok(self)
    }

    pub(crate) fn pow(self, n: u32, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            top: self.top.pow(n, b)?,
            bottom: self.bottom.pow(n, b)?,
            ..self
        })
    }

    fn union(a: Polynomial, c: Polynomial, b: &mut Budget) -> Result<Polynomial, Fault> {
        if !a.nonconstant() {
            return Ok(c);
        }
        if !c.nonconstant() || a.same_zeros(&c, b)? {
            return Ok(a);
        }
        a.mul(&c, b)
    }

    pub(crate) fn calculate(
        self,
        op: Arithmetic,
        rhs: Self,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        use Arithmetic::*;
        let mut guard = Self::union(self.guard, rhs.guard, b)?;
        let (top, bottom) = match op {
            Add | Subtract if self.bottom == rhs.bottom => {
                (self.top.calculate(op, rhs.top, b)?, self.bottom)
            }
            Add | Subtract => (
                self.top
                    .mul(&rhs.bottom, b)?
                    .calculate(op, rhs.top.mul(&self.bottom, b)?, b)?,
                self.bottom.mul(&rhs.bottom, b)?,
            ),
            Multiply => (self.top.mul(&rhs.top, b)?, self.bottom.mul(&rhs.bottom, b)?),
            Divide => {
                if rhs.top.0.is_empty() {
                    return Err(Fault::new(
                        Status::Inconclusive,
                        "division by the zero polynomial",
                    ));
                }
                let bottom = self.bottom.mul(&rhs.top, b)?;
                guard = Self::union(guard, rhs.top, b)?;
                (self.top.mul(&rhs.bottom, b)?, bottom)
            }
        };
        Ok(Self { top, bottom, guard })
    }

    pub(crate) fn compare_polynomial(
        &self,
        rhs: &Polynomial,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        if !self.guard.provably_nonzero(b)? {
            return Ok(Verdict::new(
                Status::Inconclusive,
                "could not certify a full real domain for the symbolic fraction",
            ));
        }
        Ok(if self.top == self.bottom.mul(rhs, b)? {
            Verdict::new(
                Status::Equivalent,
                "identical expressions on the full real domain",
            )
        } else {
            Verdict::new(
                Status::NotEquivalent,
                "expressions differ on the declared real domain",
            )
        })
    }

    pub(crate) fn compare(
        &self,
        other: &Self,
        declared: bool,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        b.charge(self.size().min(other.size()) as u64)?;
        // A failed sufficient test says nothing about domain inequality.
        if !self.guard.same_real_zeros(&other.guard, b)? {
            return Ok(Verdict::new(
                Status::Inconclusive,
                "could not prove identical symbolic domains",
            ));
        }
        let same = if self.bottom == other.bottom {
            self.top == other.top
        } else {
            self.top.mul(&other.bottom, b)? == other.top.mul(&self.bottom, b)?
        };
        Ok(if same {
            Verdict::new(
                Status::Equivalent,
                "identical symbolic expressions with matching domains",
            )
        } else if declared {
            // A nonzero polynomial cannot vanish on the nonempty open
            // complement of the zeros of a nonzero polynomial over R.
            Verdict::new(
                Status::NotEquivalent,
                "rational expressions differ on the declared real domain",
            )
        } else {
            Verdict::new(
                Status::Inconclusive,
                "the inferred parameters may have additional constraints",
            )
        })
    }
}
