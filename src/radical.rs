use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status};

// A key d represents sqrt(d); d is positive and square-free. Zero terms are
// absent. The rational part, if present, has key 1.
#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Radical(pub BTreeMap<u64, Q>);

fn square_parts(mut n: u32, b: &mut Budget) -> Result<(u64, u64), Fault> {
    let (mut outside, mut inside) = (1, 1);
    let mut divisor = 2;
    while divisor <= n / divisor {
        b.charge(1)?;
        let mut odd = false;
        while n.is_multiple_of(divisor) {
            b.charge(1)?;
            n /= divisor;
            if odd {
                outside *= u64::from(divisor);
            }
            odd = !odd;
        }
        if odd {
            inside *= u64::from(divisor);
        }
        divisor = if divisor == 2 { 3 } else { divisor + 2 };
    }
    Ok((outside, inside * u64::from(n)))
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Radical {
    pub fn rational(q: Q) -> Self {
        if q.is_zero() {
            Self::default()
        } else {
            Self(BTreeMap::from([(1, q)]))
        }
    }

    pub fn root(q: Q, b: &mut Budget) -> Result<Self, Fault> {
        if q.is_negative() {
            return Err(Fault::new(
                Status::Inconclusive,
                "negative square root in the real domain",
            ));
        }
        if q.is_zero() {
            return Ok(Self::default());
        }
        let bound = || Fault::limit("radicand numerator or denominator exceeds 32 bits");
        let (a, m) = square_parts(q.numer().to_u32().ok_or_else(bound)?, b)?;
        let (c, n) = square_parts(q.denom().to_u32().ok_or_else(bound)?, b)?;
        // m and n are coprime because the input fraction was reduced.
        let coeff = checked(Q::new(a.into(), (c * n).into()), b)?;
        Ok(Self(BTreeMap::from([(m * n, coeff)])))
    }

    pub fn neg(mut self) -> Self {
        for q in self.0.values_mut() {
            *q = -std::mem::take(q);
        }
        self
    }

    fn accumulate(&mut self, key: u64, q: Q, b: &mut Budget) -> Result<(), Fault> {
        let q = checked(q + self.0.remove(&key).unwrap_or_default(), b)?;
        if !q.is_zero() {
            if self.0.len() == 32 {
                return Err(Fault::limit("radical exceeds 32 basis terms"));
            }
            self.0.insert(key, q);
        }
        Ok(())
    }

    pub fn add(mut self, other: Self, subtract: bool, b: &mut Budget) -> Result<Self, Fault> {
        for (key, q) in other.0 {
            self.accumulate(key, if subtract { -q } else { q }, b)?;
        }
        Ok(self)
    }

    pub fn mul(&self, other: &Self, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self::default();
        for (&i, a) in &self.0 {
            for (&j, c) in &other.0 {
                let common = gcd(i, j);
                let key = (i / common)
                    .checked_mul(j / common)
                    .ok_or_else(|| Fault::limit("radical basis key exceeds 64 bits"))?;
                let q = checked(a * c * BigInt::from(common), b)?;
                out.accumulate(key, q, b)?;
            }
        }
        Ok(out)
    }

    pub fn inverse(mut self, b: &mut Budget) -> Result<Self, Fault> {
        let mut terms = self.0.iter_mut();
        let Some((&d, a)) = terms.next() else {
            return Err(Fault::new(Status::Inconclusive, "division by zero"));
        };
        let mut norm = checked(&*a * &*a * BigInt::from(d), b)?;
        if let Some((&e, c)) = terms.next() {
            if terms.next().is_some() {
                return Err(Fault::unsupported(
                    "radical denominator has more than two basis terms",
                ));
            }
            norm = checked(norm - checked(&*c * &*c * BigInt::from(e), b)?, b)?;
            *c = -std::mem::take(c);
        }
        // Distinct square-free keys cannot have a rational square ratio.
        for coeff in self.0.values_mut() {
            *coeff = checked(&*coeff / &norm, b)?;
        }
        Ok(self)
    }

    pub fn pow(mut self, mut exponent: u32, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self::rational(checked(Q::one(), b)?);
        while exponent != 0 {
            b.charge(1)?;
            if exponent & 1 != 0 {
                out = out.mul(&self, b)?;
            }
            exponent >>= 1;
            if exponent != 0 {
                self = self.mul(&self, b)?;
            }
        }
        Ok(out)
    }
}
