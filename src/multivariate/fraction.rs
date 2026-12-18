//! Rational arithmetic in the declared polynomial ring. A separate product
//! records every nonzero condition, including those hidden by reciprocation,
//! zero factors and zero powers. Its factors need not be irreducible.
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
        // A quotient-rule derivative retains P != 0. Its written answer
        // often has P^2 in the denominator. Compare the full expansion.
        if self.len() > 1 && rhs.len() > 1 {
            let (a, c) = if leading(self) < leading(rhs) {
                (self, rhs)
            } else {
                (rhs, self)
            };
            if leading(a).map(|n| n.checked_mul(2)) == leading(c).map(Some) {
                return a.mul(a, b)?.proportional(c, b);
            }
        }
        self.proportional(rhs, b)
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

    pub(crate) fn neg(self) -> Self {
        Self {
            top: self.top.neg(),
            ..self
        }
    }

    pub(crate) fn derivative(self, axis: usize, b: &mut Budget) -> Result<Self, Fault> {
        let a = self.top.derivative(axis, b)?.mul(&self.bottom, b)?;
        let c = self.top.mul(&self.bottom.derivative(axis, b)?, b)?;
        Ok(Self {
            top: a.calculate(Arithmetic::Subtract, c, b)?,
            bottom: self.bottom.mul(&self.bottom, b)?,
            guard: self.guard,
        })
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

    pub(crate) fn compare(
        &self,
        other: &Self,
        declared: bool,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        b.charge(self.size().min(other.size()) as u64)?;
        // A failed sufficient test says nothing about domain inequality.
        if !self.guard.same_zeros(&other.guard, b)? {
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
