use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::{Budget, Fault, Status};

pub(crate) type Q = BigRational;

// The empty vector is zero. All other vectors end in a nonzero coefficient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Poly(pub Vec<Q>);

pub(crate) fn checked(value: Q, budget: &mut Budget) -> Result<Q, Fault> {
    budget.charge(1)?;
    if value.numer().bits().max(value.denom().bits()) > budget.limits.bits {
        return Err(Fault::limit("coefficient bit limit exceeded"));
    }
    Ok(value)
}

pub(crate) fn decimal(s: &str, budget: &mut Budget) -> Result<Q, Fault> {
    let (integer, fractional) = s.split_once('.').unwrap_or((s, ""));
    let fractional = fractional.trim_end_matches('0');
    let digits = format!("{integer}{fractional}");
    let significant = digits.trim_start_matches('0');
    // log2(10) > 3. This conservative preflight bounds conversion scratch
    // while permitting reduction of common factors of ten in the next step.
    // A reduced terminating rational with denominator <= 2^bits can have up
    // to bits fractional places (e.g. 1/2^bits).
    if fractional.len() as u64 > budget.limits.bits
        || significant.len() as u64 > budget.limits.bits * 2 + 1
    {
        return Err(Fault::limit("decimal exceeds coefficient capacity"));
    }
    let n = if significant.is_empty() {
        BigInt::zero()
    } else {
        BigInt::parse_bytes(significant.as_bytes(), 10).ok_or(Fault::parse("invalid decimal"))?
    };
    checked(
        Q::new(n, BigInt::from(10u8).pow(fractional.len() as u32)),
        budget,
    )
}

impl Poly {
    fn normalize(mut coefficients: Vec<Q>) -> Self {
        while coefficients.last().is_some_and(Zero::is_zero) {
            coefficients.pop();
        }
        Self(coefficients)
    }

    pub fn constant(q: Q) -> Self {
        Self::normalize(vec![q])
    }

    pub fn variable(b: &mut Budget) -> Result<Self, Fault> {
        if b.limits.degree == 0 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        Ok(Self(vec![Q::zero(), checked(Q::one(), b)?]))
    }

    pub fn neg(mut self) -> Self {
        for q in &mut self.0 {
            *q = -std::mem::take(q);
        }
        self
    }

    pub fn add(mut self, rhs: &Self, subtract: bool, b: &mut Budget) -> Result<Self, Fault> {
        self.0.resize_with(self.0.len().max(rhs.0.len()), Q::zero);
        for (slot, term) in self.0.iter_mut().zip(&rhs.0) {
            *slot = checked(
                if subtract {
                    &*slot - term
                } else {
                    &*slot + term
                },
                b,
            )?;
        }
        Ok(Self::normalize(self.0))
    }

    pub fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        if self.0.is_empty() || rhs.0.is_empty() {
            return Ok(Self(vec![]));
        }
        let len = self.0.len() + rhs.0.len() - 1;
        if len > b.limits.degree + 1 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        let mut out = vec![Q::zero(); len];
        for (i, a) in self.0.iter().enumerate() {
            for (j, c) in rhs.0.iter().enumerate() {
                let product = checked(a * c, b)?;
                out[i + j] = checked(&out[i + j] + product, b)?;
            }
        }
        Ok(Self::normalize(out))
    }

    pub fn div(mut self, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        match rhs.0.as_slice() {
            [] => Err(Fault::new(Status::Inconclusive, "division by zero")),
            [denom] => {
                for q in &mut self.0 {
                    *q = checked(&*q / denom, b)?;
                }
                Ok(self)
            }
            _ => Err(Fault::unsupported(
                "division by a nonconstant would require a domain analysis",
            )),
        }
    }

    pub fn pow(mut self, mut n: u32, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self::constant(checked(Q::one(), b)?);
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
}
