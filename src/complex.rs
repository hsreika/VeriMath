use num_traits::{One, Signed};

use crate::algebra::{Q, checked};
use crate::constant::Constant;
use crate::term::{Arithmetic, Term};
use crate::{Budget, Fault, Status};

/// Cartesian value with two independently canonical real components.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Complex {
    pub re: Constant,
    pub im: Constant,
}

impl Complex {
    pub fn real(re: Constant) -> Self {
        Self {
            re,
            ..Self::default()
        }
    }

    pub fn imaginary(im: Constant) -> Self {
        Self {
            im,
            ..Self::default()
        }
    }

    pub fn conjugate(self) -> Self {
        Self {
            re: self.re,
            im: self.im.neg(),
        }
    }

    pub fn neg(self) -> Self {
        Self {
            re: self.re.neg(),
            im: self.im.neg(),
        }
    }

    fn norm_squared(&self, b: &mut Budget) -> Result<Constant, Fault> {
        self.re
            .mul(&self.re, b)?
            .add(self.im.mul(&self.im, b)?, false, b)
    }

    pub fn modulus(&self, b: &mut Budget) -> Result<Constant, Fault> {
        let axis = if self.re.0.is_empty() {
            Some(&self.im)
        } else if self.im.0.is_empty() {
            Some(&self.re)
        } else {
            None
        };
        if let Some(c) = axis {
            if c.0.values().all(Signed::is_positive) {
                return Ok(c.clone());
            }
            if c.0.values().all(Signed::is_negative) {
                return Ok(c.clone().neg());
            }
        }
        self.norm_squared(b)?.nested_root(b)
    }

    fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        let re = self
            .re
            .mul(&rhs.re, b)?
            .add(self.im.mul(&rhs.im, b)?, true, b)?;
        let im = self
            .re
            .mul(&rhs.im, b)?
            .add(self.im.mul(&rhs.re, b)?, false, b)?;
        Ok(Self { re, im })
    }

    pub fn calculate(self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        match op {
            Arithmetic::Add | Arithmetic::Subtract => {
                let subtract = matches!(op, Arithmetic::Subtract);
                Ok(Self {
                    re: self.re.add(rhs.re, subtract, b)?,
                    im: self.im.add(rhs.im, subtract, b)?,
                })
            }
            Arithmetic::Multiply => self.mul(&rhs, b),
            Arithmetic::Divide => {
                let scale = rhs.norm_squared(b)?.inverse(b)?;
                let numerator = self.mul(&rhs.conjugate(), b)?;
                Ok(Self {
                    re: numerator.re.mul(&scale, b)?,
                    im: numerator.im.mul(&scale, b)?,
                })
            }
        }
    }

    pub fn pow(mut self, mut n: u32, b: &mut Budget) -> Result<Self, Fault> {
        let mut value = Self::real(Constant::rational(checked(Q::one(), b)?));
        while n != 0 {
            b.charge(1)?;
            if n & 1 != 0 {
                value = value.mul(&self, b)?;
            }
            n >>= 1;
            if n != 0 {
                self = self.mul(&self, b)?;
            }
        }
        Ok(value)
    }

    /// Principal square root. On the negative real axis the imaginary part is positive.
    fn principal_sqrt(self, b: &mut Budget) -> Result<Self, Fault> {
        if self.im.0.is_empty() {
            if self.re.0.len() == 1 && self.re.0.values().any(Signed::is_negative) {
                return Ok(Self::imaginary(self.re.neg().nested_root(b)?));
            }
            return Ok(Self::real(self.re.nested_root(b)?));
        }
        // For z = a+bi, u^2 = (|z|+a)/2, v^2 = (|z|-a)/2.
        // Use the sign of b to pick v. A mixed-sign sum needs a separate sign proof.
        let negative = self.im.0.values().all(Signed::is_negative);
        if !negative && !self.im.0.values().all(Signed::is_positive) {
            return Err(Fault::unsupported(
                "cannot determine the sign of the imaginary component",
            ));
        }
        let radius = self.modulus(b)?;
        let half = Constant::rational(checked(Q::new(1.into(), 2.into()), b)?);
        let re = self.re.mul(&half, b)?;
        let r = radius.mul(&half, b)?;
        let u = r.clone().add(re.clone(), false, b)?.nested_root(b)?;
        let v = r.add(re, true, b)?.nested_root(b)?;
        Ok(Self {
            re: u,
            im: if negative { v.neg() } else { v },
        })
    }

    pub fn root(self, index: u32, b: &mut Budget) -> Result<Term, Fault> {
        if index == 2 {
            return Ok(Term::from_complex(self.principal_sqrt(b)?));
        }
        if self.im.0.is_empty() && self.re.0.values().all(Signed::is_positive) {
            return Term::from_constant(self.re).indexed_root(index, b);
        }
        Err(Fault::unsupported(
            "this principal complex root is outside the supported fragment",
        ))
    }

    pub fn power_zero(self, b: &mut Budget) -> Result<Term, Fault> {
        if self.re.0.is_empty() && self.im.0.is_empty() {
            return Err(Fault::new(Status::Inconclusive, "zero to the zero power"));
        }
        Ok(Term::from_constant(Constant::rational(checked(
            Q::one(),
            b,
        )?)))
    }
}
