use num_traits::{One, Signed};

use crate::algebra::{Poly, Q};
use crate::constant::Constant;
use crate::{Budget, Fault, Value};

pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
}

pub(crate) enum Term {
    Polynomial(Poly),
    Magnitude(Poly),
    Constant(Constant),
}

impl Term {
    pub fn polynomial(self) -> Result<Poly, Fault> {
        match self {
            Self::Polynomial(p) => Ok(p),
            Self::Magnitude(_) => Err(Fault::unsupported(
                "variable absolute value requires a whole relation operand",
            )),
            Self::Constant(_) => Err(Fault::unsupported("a rational polynomial is required here")),
        }
    }

    pub fn scalar(self) -> Result<Value, Fault> {
        match self {
            Self::Constant(r) => Ok(Value::Constant(r)),
            other => other.polynomial().map(Value::Scalar),
        }
    }

    pub fn constant(self) -> Result<Q, Fault> {
        let p = self.polynomial()?;
        if p.0.len() > 1 {
            return Err(Fault::unsupported("a rational constant is required here"));
        }
        Ok(p.0.into_iter().next().unwrap_or_default())
    }

    pub(crate) fn into_constant(self) -> Result<Constant, Fault> {
        match self {
            Self::Constant(r) => Ok(r),
            other => other.constant().map(Constant::rational),
        }
    }

    pub fn from_constant(r: Constant) -> Self {
        match r.into_rational() {
            Ok(q) => Self::Polynomial(Poly::constant(q)),
            Err(c) => Self::Constant(c),
        }
    }

    pub fn indexed_root(self, index: u32, b: &mut Budget) -> Result<Self, Fault> {
        match index {
            2 => self.square_root(b),
            3 => Constant::cube_root(self.constant()?, b).map(Self::from_constant),
            4 => self.square_root(b)?.square_root(b),
            _ => Err(Fault::unsupported(
                "supported real root indices are 2, 3 and 4",
            )),
        }
    }

    fn square_root(self, b: &mut Budget) -> Result<Self, Fault> {
        match self {
            Self::Constant(c) => c.nested_root(b),
            other => Constant::root(other.constant()?, b),
        }
        .map(Self::from_constant)
    }

    pub fn calculate(self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        use Arithmetic::*;
        match (self, rhs) {
            (Self::Polynomial(p), Self::Polynomial(q)) => Ok(Self::Polynomial(match op {
                Add | Subtract => p.add(&q, matches!(op, Subtract), b)?,
                Multiply => p.mul(&q, b)?,
                Divide => p.div(q, b)?,
            })),
            (left, right) => {
                let (p, q) = (left.into_constant()?, right.into_constant()?);
                Ok(Self::from_constant(match op {
                    Add | Subtract => p.add(q, matches!(op, Subtract), b)?,
                    Multiply => p.mul(&q, b)?,
                    Divide => p.mul(&q.inverse(b)?, b)?,
                }))
            }
        }
    }

    pub fn neg(self) -> Result<Self, Fault> {
        match self {
            Self::Constant(r) => Ok(Self::Constant(r.neg())),
            other => Ok(Self::Polynomial(other.polynomial()?.neg())),
        }
    }

    pub fn pow(self, n: u32, negative: bool, b: &mut Budget) -> Result<Self, Fault> {
        let base = if negative && n != 0 {
            Self::Polynomial(Poly::constant(Q::one())).calculate(Arithmetic::Divide, self, b)?
        } else {
            self
        };
        match base {
            Self::Constant(r) => Ok(Self::from_constant(r.pow(n, b)?)),
            other => Ok(Self::Polynomial(other.polynomial()?.pow(n, b)?)),
        }
    }

    pub fn absolute(self) -> Result<Self, Fault> {
        if matches!(self, Self::Magnitude(_)) {
            return Ok(self);
        }
        let p = self.polynomial()?;
        match p.0.as_slice() {
            [] => Ok(Self::Polynomial(p)),
            [constant] => Ok(Self::Polynomial(Poly::constant(constant.abs()))),
            [_, _] => Ok(Self::Magnitude(p)),
            _ => Err(Fault::unsupported("absolute-value argument must be affine")),
        }
    }
}
