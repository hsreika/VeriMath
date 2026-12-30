//! A closed real number with a known sign and an exact square.
//!
//! A square root need not reduce in the constant basis. Treating each
//! unreduced root as an independent formal variable would be unsound:
//! sqrt(2+2*sqrt(2)) and sqrt(2)*sqrt(1+sqrt(2)) are the same number.
//! Instead, validate the real branch once. Signs and squares are closed
//! under multiplication, but in general not under addition.

use super::Constant;
use crate::{Budget, Fault, Status};
use std::cmp::Ordering;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SignedRoot {
    square: Constant,
    negative: bool,
}

impl SignedRoot {
    pub(crate) fn principal(square: Constant, b: &mut Budget) -> Result<Self, Fault> {
        if square.sign(b)?.is_lt() {
            return Err(Fault::new(
                Status::Inconclusive,
                "negative square root in the real domain",
            ));
        }
        Ok(Self {
            square,
            negative: false,
        })
    }

    pub(crate) fn size(&self) -> usize {
        1 + self.square.0.len()
    }

    pub(crate) fn negate(&mut self) {
        if !self.square.0.is_empty() {
            self.negative = !self.negative;
        }
    }

    pub(crate) fn scale(
        mut self,
        c: Constant,
        divide: bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        // Invert before squaring: even a supported binomial can introduce
        // a third basis term in its square.
        let factor = if divide { c.inverse(b)? } else { c };
        let sign = factor.sign(b)?;
        self.negative =
            (self.negative ^ sign.is_lt()) && !sign.is_eq() && !self.square.0.is_empty();
        self.square = self.square.mul(&factor.mul(&factor, b)?, b)?;
        Ok(self)
    }

    pub(crate) fn reciprocate(&mut self, b: &mut Budget) -> Result<(), Fault> {
        self.square = std::mem::take(&mut self.square).inverse(b)?;
        Ok(())
    }

    pub(crate) fn product(self, other: Self, divide: bool, b: &mut Budget) -> Result<Self, Fault> {
        let factor = if divide {
            other.square.inverse(b)?
        } else {
            other.square
        };
        let square = self.square.mul(&factor, b)?;
        Ok(Self {
            negative: (self.negative ^ other.negative) && !square.0.is_empty(),
            square,
        })
    }

    pub(crate) fn pow(self, n: u32, b: &mut Budget) -> Result<Self, Fault> {
        if n == 0 && self.square.0.is_empty() {
            return Err(Fault::new(Status::Inconclusive, "zero to the zeroth power"));
        }
        Ok(Self {
            negative: self.negative && n % 2 == 1,
            square: self.square.pow(n, b)?,
        })
    }

    // Prepared operands may have been built under different limits.
    // Bound every coefficient before a proof, including a sign shortcut.
    fn check(c: &Constant, b: &mut Budget) -> Result<(), Fault> {
        b.charge(1 + c.0.len() as u64)?;
        for (basis, q) in &c.0 {
            if basis.power.unsigned_abs() as usize > b.limits.degree {
                return Err(Fault::limit("degree limit exceeded"));
            }
            if q.bits() > b.limits.bits {
                return Err(Fault::limit("coefficient bit limit exceeded"));
            }
        }
        Ok(())
    }

    pub(crate) fn same_root(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        Self::check(&self.square, b)?;
        Self::check(&other.square, b)?;
        Ok(self == other)
    }

    pub(crate) fn matches_constant(&self, c: &Constant, b: &mut Budget) -> Result<bool, Fault> {
        Self::check(&self.square, b)?;
        Self::check(c, b)?;
        match c.sign(b)? {
            Ordering::Equal => return Ok(self.square.0.is_empty()),
            sign if sign.is_lt() != self.negative => return Ok(false),
            _ => {}
        }
        Ok(c.mul(c, b)? == self.square)
    }
}
