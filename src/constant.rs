use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status};

// A monomial denotes pi^power * sqrt(radicand). The radicand is positive
// and square-free. Zero coefficients are always absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Basis {
    pub(crate) power: i32,
    pub(crate) radicand: u64,
}

impl Basis {
    pub const ONE: Self = Self {
        power: 0,
        radicand: 1,
    };
}

#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Constant(pub BTreeMap<Basis, Q>);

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

impl Constant {
    pub fn pi(b: &mut Budget) -> Result<Self, Fault> {
        if b.limits.degree == 0 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        let basis = Basis {
            power: 1,
            radicand: 1,
        };
        Ok(Self(BTreeMap::from([(basis, checked(Q::one(), b)?)])))
    }

    pub fn has_pi(&self) -> bool {
        self.0.keys().any(|basis| basis.power != 0)
    }

    pub fn rational(q: Q) -> Self {
        if q.is_zero() {
            Self::default()
        } else {
            Self(BTreeMap::from([(Basis::ONE, q)]))
        }
    }

    pub fn into_rational(mut self) -> Result<Q, Self> {
        if self.0.keys().all(|key| *key == Basis::ONE) {
            Ok(self.0.remove(&Basis::ONE).unwrap_or_default())
        } else {
            Err(self)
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
        let basis = Basis {
            power: 0,
            radicand: m * n,
        };
        Ok(Self(BTreeMap::from([(basis, coeff)])))
    }

    pub fn neg(mut self) -> Self {
        for q in self.0.values_mut() {
            *q = -std::mem::take(q);
        }
        self
    }

    fn accumulate(&mut self, key: Basis, q: Q, b: &mut Budget) -> Result<(), Fault> {
        let q = checked(q + self.0.remove(&key).unwrap_or_default(), b)?;
        if !q.is_zero() {
            if self.0.len() == 32 {
                return Err(Fault::limit("exact constant exceeds 32 basis terms"));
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
                let power = i.power + j.power;
                if power.unsigned_abs() as usize > b.limits.degree {
                    return Err(Fault::limit("degree limit exceeded"));
                }
                let common = gcd(i.radicand, j.radicand);
                let radicand = (i.radicand / common)
                    .checked_mul(j.radicand / common)
                    .ok_or_else(|| Fault::limit("radical basis key exceeds 64 bits"))?;
                let q = checked(a * c * BigInt::from(common), b)?;
                out.accumulate(Basis { power, radicand }, q, b)?;
            }
        }
        Ok(out)
    }

    pub fn inverse(mut self, b: &mut Budget) -> Result<Self, Fault> {
        let mut terms = self.0.iter_mut();
        let Some((&d, a)) = terms.next() else {
            return Err(Fault::new(Status::Inconclusive, "division by zero"));
        };
        let mut norm = checked(&*a * &*a * BigInt::from(d.radicand), b)?;
        if let Some((&e, c)) = terms.next() {
            if terms.next().is_some() {
                return Err(Fault::unsupported(
                    "radical denominator has more than two basis terms",
                ));
            }
            if d.power != e.power {
                return Err(Fault::unsupported(
                    "denominator contains unlike powers of pi",
                ));
            }
            norm = checked(norm - checked(&*c * &*c * BigInt::from(e.radicand), b)?, b)?;
            *c = -std::mem::take(c);
        }
        // Distinct square-free keys cannot have a rational square ratio.
        let mut inverse = BTreeMap::new();
        for (basis, coeff) in self.0 {
            let key = Basis {
                power: -basis.power,
                ..basis
            };
            inverse.insert(key, checked(coeff / &norm, b)?);
        }
        Ok(Self(inverse))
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
