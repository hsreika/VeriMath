//! Signed, nonzero rational multiples of a real square root or absolute
//! value. Predicate operands and rational functions keep their own domains.

use crate::algebra::{Poly, Q, checked, product};
use crate::{Budget, Fault, Status};
use num_traits::Zero;

#[derive(Debug, PartialEq, Eq)]
enum Form {
    Principal,
    Absolute,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Root {
    form: Form,
    negative: bool,
    polynomial: Poly,
}

impl Root {
    pub(crate) fn principal(polynomial: Poly) -> Self {
        debug_assert!(polynomial.0.len() > 1);
        Self {
            form: Form::Principal,
            negative: false,
            polynomial,
        }
    }

    pub(crate) fn absolute(polynomial: Poly) -> Self {
        debug_assert!(polynomial.0.len() > 1);
        Self {
            form: Form::Absolute,
            negative: false,
            polynomial,
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.polynomial.0.len()
    }

    pub(crate) fn negate(&mut self) {
        self.negative = !self.negative;
    }

    pub(crate) fn scale(&mut self, q: Q, divide: bool, b: &mut Budget) -> Result<(), Fault> {
        if q.is_zero() {
            return Err(if divide {
                Fault::new(Status::Inconclusive, "division by zero")
            } else {
                Fault::unsupported("a zero factor cannot certify the domain of a root")
            });
        }
        if q.is_negative() {
            self.negate();
        }
        // Both transformations leave the natural real domain unchanged.
        let q = if divide { checked(q.recip(), b)? } else { q };
        let scale = match self.form {
            Form::Principal => product(&q, &q, b)?,
            Form::Absolute => q.abs(),
        };
        self.polynomial = self.polynomial.mul(&Poly::constant(scale), b)?;
        Ok(())
    }

    /// Odd positive powers preserve the domain, including where the
    /// radicand vanishes. Even powers would need a separate domain guard.
    pub(crate) fn odd_power(mut self, n: u32, b: &mut Budget) -> Result<Self, Fault> {
        debug_assert!(n % 2 == 1);
        self.polynomial = self.polynomial.pow(n, b)?;
        Ok(self)
    }

    /// A missing proof is never a proof of inequality. Even opposite
    /// signs can agree if both functions are defined only at zeros.
    pub(crate) fn same(&self, rhs: &Self, b: &mut Budget) -> Result<bool, Fault> {
        if self.negative != rhs.negative {
            return Ok(false);
        }
        let (p, q) = (&self.polynomial, &rhs.polynomial);
        b.charge((self.size() + rhs.size()) as u64)?;
        let matches_square = |radicand: &Poly, magnitude: &Poly, b: &mut Budget| {
            // Both polynomials are nonconstant. Different degrees cannot
            // yield an identity, so don't build an oversized square.
            Ok(radicand.0.len() - 1 == 2 * (magnitude.0.len() - 1)
                && *radicand == magnitude.mul(magnitude, b)?)
        };
        match (&self.form, &rhs.form) {
            (Form::Absolute, Form::Absolute) => {
                // Avoid doubling the degree just to test P = ±Q.
                if p == q {
                    return Ok(true);
                }
                if self.size() != rhs.size() {
                    return Ok(false);
                }
                b.charge(2 * rhs.size() as u64)?;
                Ok(p.0.iter().zip(q.0.iter()).all(|(a, c)| *a == -c))
            }
            (Form::Principal, Form::Absolute) => matches_square(p, q, b),
            (Form::Absolute, Form::Principal) => matches_square(q, p, b),
            (Form::Principal, Form::Principal) => {
                if p != q {
                    return Ok(false);
                }
                // The shared domain P >= 0 must be nonempty. Check zero
                // and the tails first. Otherwise P(0) < 0, so continuity
                // makes nonemptiness equivalent to a real zero, even an
                // isolated one. Use the square-free Sturm certificate.
                if !p.0[0].is_negative()
                    || p.0.len().is_multiple_of(2)
                    || p.0.last().is_some_and(Q::is_positive)
                {
                    return Ok(true);
                }
                b.charge(self.size() as u64)?;
                Ok(!p.clone().provably_nonzero(b)?)
            }
        }
    }
}
