use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::{Budget, Fault, Status};

pub(crate) type Q = BigRational;

// A product of two signed 32-bit factors fits in a signed 64-bit word,
// including the sign change for a negative divisor. Reduce before widening.
// Larger coefficients take the usual arbitrary-precision path.
fn small_ratio(a: &Q, numerator: &BigInt, denominator: &BigInt) -> Option<Q> {
    let n = i64::from(a.numer().to_i32()?) * i64::from(numerator.to_i32()?);
    let d = i64::from(a.denom().to_i32()?) * i64::from(denominator.to_i32()?);
    let reduced = num_rational::Ratio::new(n, d);
    Some(Q::new_raw(
        (*reduced.numer()).into(),
        (*reduced.denom()).into(),
    ))
}

pub(crate) fn product(a: &Q, c: &Q, b: &mut Budget) -> Result<Q, Fault> {
    checked(
        small_ratio(a, c.numer(), c.denom()).unwrap_or_else(|| a * c),
        b,
    )
}

pub(crate) fn quotient(a: &Q, c: &Q, b: &mut Budget) -> Result<Q, Fault> {
    if c.is_zero() {
        return Err(Fault::new(Status::Inconclusive, "division by zero"));
    }
    checked(
        small_ratio(a, c.denom(), c.numer()).unwrap_or_else(|| a / c),
        b,
    )
}

pub(crate) fn factorial(n: Q, budget: &mut Budget) -> Result<Q, Fault> {
    if !n.is_integer() || n.is_negative() {
        return Err(Fault::unsupported(
            "factorial requires a nonnegative integer",
        ));
    }
    // For n >= 1, n! >= 2^(n-1). Bound the loop before converting n.
    let n = n
        .to_integer()
        .to_u64()
        .filter(|n| *n <= budget.limits.bits)
        .ok_or(Fault::limit("coefficient bit limit exceeded"))?;
    let mut value = BigInt::one();
    for i in 2..=n {
        budget.charge(1)?;
        value *= i;
        if value.bits() > budget.limits.bits {
            return Err(Fault::limit("coefficient bit limit exceeded"));
        }
    }
    checked(Q::from_integer(value), budget)
}

pub(crate) fn binomial(n: Q, k: Q, budget: &mut Budget) -> Result<Q, Fault> {
    if !n.is_integer() || !k.is_integer() || n.is_negative() || k.is_negative() {
        return Err(Fault::unsupported(
            "binomial arguments must be nonnegative integers",
        ));
    }
    let (n, k) = (n.to_integer(), k.to_integer());
    if k > n {
        return checked(Q::zero(), budget);
    }
    let k = (&n - &k).min(k);
    // For n >= 2k every factor (n-k+i)/i is >= 2. This bounds both
    // the result and the number of iterations before narrowing k.
    let steps = k
        .to_u64()
        .filter(|&steps| steps < budget.limits.bits)
        .ok_or(Fault::limit("coefficient bit limit exceeded"))?;
    let base = n - k;
    let mut value = BigInt::one();
    for i in 1..=steps {
        budget.charge(1)?;
        value = (value * (&base + i)) / i;
        if value.bits() > budget.limits.bits {
            return Err(Fault::limit("coefficient bit limit exceeded"));
        }
    }
    checked(Q::from_integer(value), budget)
}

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
    let digits = if fractional.is_empty() {
        std::borrow::Cow::Borrowed(integer)
    } else {
        std::borrow::Cow::Owned(format!("{integer}{fractional}"))
    };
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
    } else if significant.len() <= 19 {
        // Every unsigned 19-digit decimal fits in u64. Avoid allocating a
        // radix-conversion buffer for ordinary coefficients and set entries.
        BigInt::from(
            significant
                .parse::<u64>()
                .map_err(|_| Fault::parse("invalid decimal"))?,
        )
    } else {
        BigInt::parse_bytes(significant.as_bytes(), 10).ok_or(Fault::parse("invalid decimal"))?
    };
    if fractional.is_empty() {
        checked(Q::from_integer(n), budget)
    } else {
        checked(
            Q::new(n, BigInt::from(10u8).pow(fractional.len() as u32)),
            budget,
        )
    }
}

/// Exact integrals of 1, t, ..., t^(n-1) between two rational endpoints.
/// Each input degree has already passed the polynomial bound.
pub(crate) fn moments(n: usize, lower: Q, upper: Q, b: &mut Budget) -> Result<Vec<Q>, Fault> {
    let (mut lo, mut hi) = (Q::one(), Q::one());
    let mut out = Vec::with_capacity(n);
    for i in 1..=n {
        lo = product(&lo, &lower, b)?;
        hi = product(&hi, &upper, b)?;
        out.push(quotient(
            &checked(&hi - &lo, b)?,
            &Q::from_integer(i.into()),
            b,
        )?);
    }
    Ok(out)
}

impl Poly {
    pub(crate) fn integral(self, lower: Q, upper: Q, b: &mut Budget) -> Result<Self, Fault> {
        let factors = moments(self.0.len(), lower, upper, b)?;
        let mut sum = Q::zero();
        for (coefficient, factor) in self.0.iter().zip(factors) {
            sum = checked(sum + product(coefficient, &factor, b)?, b)?;
        }
        Ok(Self::constant(sum))
    }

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
            // Keep the work cost of one product and one sum per coefficient pair.
            if a.is_zero() {
                b.charge(2 * rhs.0.len() as u64)?;
                continue;
            }
            for (j, c) in rhs.0.iter().enumerate() {
                if c.is_zero() {
                    b.charge(2)?;
                    continue;
                }
                let product = product(a, c, b)?;
                let slot = &mut out[i + j];
                if slot.is_zero() {
                    b.charge(1)?;
                    *slot = product;
                } else {
                    *slot = checked(&*slot + product, b)?;
                }
            }
        }
        Ok(Self::normalize(out))
    }

    pub fn div(mut self, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        match rhs.0.as_slice() {
            [] => Err(Fault::new(Status::Inconclusive, "division by zero")),
            [denom] => {
                for q in &mut self.0 {
                    *q = quotient(q, denom, b)?;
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
