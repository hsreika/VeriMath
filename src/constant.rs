use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status};

// pi^power * sqrt(radicand) * fourth_root(fourth). Both radicands are
// square-free. Together they store each prime's exponent modulo four.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Basis {
    pub(crate) power: i32,
    pub(crate) radicand: u64,
    pub(crate) fourth: u64,
}

impl Basis {
    pub const ONE: Self = Self {
        power: 0,
        radicand: 1,
        fourth: 1,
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

// Multiplying two square-free factors produces a square and a square-free part.
fn combine(a: u64, b: u64) -> Result<(u64, u64), Fault> {
    let common = gcd(a, b);
    let rest = (a / common)
        .checked_mul(b / common)
        .ok_or_else(|| Fault::limit("radical basis key exceeds 64 bits"))?;
    Ok((common, rest))
}

impl Constant {
    pub fn pi(b: &mut Budget) -> Result<Self, Fault> {
        if b.limits.degree == 0 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        let basis = Basis {
            power: 1,
            ..Basis::ONE
        };
        Ok(Self(BTreeMap::from([(basis, checked(Q::one(), b)?)])))
    }

    pub fn has_pi(&self) -> bool {
        self.0.keys().any(|basis| basis.power != 0)
    }

    pub fn has_fourth_root(&self) -> bool {
        self.0.keys().any(|basis| basis.fourth != 1)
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
        Self::root_with_fourth(q, 1, b)
    }

    pub fn nested_root(mut self, b: &mut Budget) -> Result<Self, Fault> {
        let Some((basis, coefficient)) = self.0.pop_first() else {
            return Ok(Self::default());
        };
        if !self.0.is_empty() || basis.power != 0 || basis.fourth != 1 {
            return Err(Fault::unsupported(
                "nested square root requires a rational multiple of one square root",
            ));
        }
        // sqrt(c * sqrt(d)) = sqrt(c) * fourth_root(d), for real c >= 0.
        Self::root_with_fourth(coefficient, basis.radicand, b)
    }

    fn root_with_fourth(q: Q, fourth: u64, b: &mut Budget) -> Result<Self, Fault> {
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
            fourth,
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
                let (common, square) = combine(i.radicand, j.radicand)?;
                let mut coeff = a * c * BigInt::from(common);
                let (radicand, fourth) = if i.fourth == 1 || j.fourth == 1 {
                    (square, i.fourth.max(j.fourth))
                } else {
                    let (carry, fourth) = combine(i.fourth, j.fourth)?;
                    let (integer, radicand) = combine(square, carry)?;
                    coeff *= BigInt::from(integer);
                    (radicand, fourth)
                };
                out.accumulate(
                    Basis {
                        power,
                        radicand,
                        fourth,
                    },
                    checked(coeff, b)?,
                    b,
                )?;
            }
        }
        Ok(out)
    }

    pub fn inverse(self, b: &mut Budget) -> Result<Self, Fault> {
        if self.has_fourth_root() {
            if self.0.len() > 2 {
                return Err(Fault::unsupported(
                    "radical denominator has more than two basis terms",
                ));
            }
            // For A+B, (A-B)/(A²-B²) eliminates all fourth roots from
            // the denominator. For one term this computes A/A².
            let mut conjugate = Self(self.0.clone());
            if let Some(coeff) = conjugate.0.values_mut().nth(1) {
                *coeff = -std::mem::take(coeff);
            }
            let norm = self.mul(&conjugate, b)?;
            return conjugate.mul(&norm.inverse_quadratic(b)?, b);
        }
        self.inverse_quadratic(b)
    }

    fn inverse_quadratic(mut self, b: &mut Budget) -> Result<Self, Fault> {
        debug_assert!(!self.has_fourth_root());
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
