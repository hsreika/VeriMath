use num_traits::Signed;

use crate::algebra::{Poly, Q};
use crate::radical::Radical;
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
    Radical(Radical),
}

impl Term {
    pub fn polynomial(self) -> Result<Poly, Fault> {
        match self {
            Self::Polynomial(p) => Ok(p),
            Self::Magnitude(_) => Err(Fault::unsupported(
                "variable absolute value requires a whole relation operand",
            )),
            Self::Radical(_) => Err(Fault::unsupported("a rational polynomial is required here")),
        }
    }

    pub fn scalar(self) -> Result<Value, Fault> {
        match self {
            Self::Radical(r) => Ok(Value::Radical(r)),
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

    pub(crate) fn into_radical(self) -> Result<Radical, Fault> {
        match self {
            Self::Radical(r) => Ok(r),
            other => other.constant().map(Radical::rational),
        }
    }

    pub fn from_radical(mut r: Radical) -> Self {
        if r.0.last_key_value().is_none_or(|(&key, _)| key == 1) {
            Self::Polynomial(Poly::constant(r.0.remove(&1).unwrap_or_default()))
        } else {
            Self::Radical(r)
        }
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
                let (p, q) = (left.into_radical()?, right.into_radical()?);
                Ok(Self::from_radical(match op {
                    Add | Subtract => p.add(q, matches!(op, Subtract), b)?,
                    Multiply => p.mul(&q, b)?,
                    Divide => p.mul(&q.inverse(b)?, b)?,
                }))
            }
        }
    }

    pub fn neg(self) -> Result<Self, Fault> {
        match self {
            Self::Radical(r) => Ok(Self::Radical(r.neg())),
            other => Ok(Self::Polynomial(other.polynomial()?.neg())),
        }
    }

    pub fn pow(self, n: u32, b: &mut Budget) -> Result<Self, Fault> {
        match self {
            Self::Radical(r) => Ok(Self::from_radical(r.pow(n, b)?)),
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
