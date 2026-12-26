use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use crate::algebra::{Q, checked};
use crate::constant::{Basis, Constant};
use crate::{Budget, Fault};

/// Rational quantities keep the direct comparison path used
/// by decimal rubrics. Nonrational constants have at least one nonrational term.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Magnitude {
    Rational(Q),
    Irrational(Constant),
}

impl Magnitude {
    pub fn convert_angle(self, to_radians: bool, b: &mut Budget) -> Result<Self, Fault> {
        let value = match self {
            Self::Rational(q) => Constant::rational(q),
            Self::Irrational(c) => c,
        };
        // One degree equals pi/180 radians. Multiplying by a single basis
        // term also cancels pi exactly when the result is a rational angle.
        let (power, factor) = if to_radians {
            (1, Q::new(1.into(), 180.into()))
        } else {
            (-1, Q::from_integer(180.into()))
        };
        let scale = Constant(
            [(
                Basis {
                    power,
                    ..Basis::ONE
                },
                factor,
            )]
            .into(),
        );
        Ok(match value.mul(&scale, b)?.into_rational() {
            Ok(q) => Self::Rational(q),
            Err(c) => Self::Irrational(c),
        })
    }

    pub fn scale(self, factor: Q, b: &mut Budget) -> Result<Self, Fault> {
        match self {
            Self::Rational(q) => Ok(Self::Rational(checked(q * factor, b)?)),
            Self::Irrational(mut c) => {
                for q in c.0.values_mut() {
                    *q = checked(std::mem::take(q) * &factor, b)?;
                }
                Ok(Self::Irrational(c))
            }
        }
    }

    pub fn size(&self) -> usize {
        match self {
            Self::Rational(_) => 1,
            Self::Irrational(c) => c.0.len(),
        }
    }

    fn as_constant(&self) -> Constant {
        match self {
            Self::Rational(q) => Constant::rational(q.clone()),
            Self::Irrational(c) => Constant(c.0.clone()),
        }
    }

    pub fn within(&self, rhs: &Self, tolerance: &Q, b: &mut Budget) -> Result<bool, Fault> {
        if let (Self::Rational(a), Self::Rational(c)) = (self, rhs) {
            return Ok((a - c).abs() <= *tolerance);
        }
        if self == rhs {
            return Ok(true);
        }
        if tolerance.is_zero() {
            return Ok(false);
        }

        // Subtract like terms before bounding them. In particular, two
        // irrational operands can lie exactly a rational tolerance apart.
        let mut difference = self.as_constant();
        for (key, coeff) in rhs.as_constant().0 {
            b.charge(1)?;
            let delta = difference.0.remove(&key).unwrap_or_default() - coeff;
            if !delta.is_zero() {
                difference.0.insert(key, delta);
            }
        }
        let rational = difference.0.remove(&Basis::ONE).unwrap_or_default();
        if difference.0.is_empty() {
            return Ok(rational.abs() <= *tolerance);
        }
        // Compare only the nonrational part to these exact rational endpoints.
        let lower = -tolerance - &rational;
        let upper = tolerance - rational;
        let (lower, upper) = (lower.ratio(), upper.ratio());
        let cap = b.limits.bits as usize;
        let mut precision = cap.min(32);
        loop {
            b.charge(1)?;
            let (lo, hi) = difference.enclosure(precision, b)?;
            let lower_n = lower.numer() << precision;
            let upper_n = upper.numer() << precision;
            if &lo * lower.denom() >= lower_n && &hi * upper.denom() <= upper_n {
                return Ok(true);
            }
            if &hi * lower.denom() < lower_n || &lo * upper.denom() > upper_n {
                return Ok(false);
            }
            if precision >= cap {
                return Err(Fault::limit(
                    "absolute tolerance unresolved at the precision limit",
                ));
            }
            precision = (2 * precision).min(cap);
        }
    }
}

impl Constant {
    pub(crate) fn sign(&self, b: &mut Budget) -> Result<std::cmp::Ordering, Fault> {
        use std::cmp::Ordering;
        b.charge(1 + self.0.len() as u64)?;
        if self.0.is_empty() {
            return Ok(Ordering::Equal);
        }
        // Every basis element is positive.
        if self.0.values().all(Q::is_positive) {
            return Ok(Ordering::Greater);
        }
        if self.0.values().all(Q::is_negative) {
            return Ok(Ordering::Less);
        }
        let cap = b.limits.bits as usize;
        let mut precision = cap.min(32);
        loop {
            let (lo, hi) = self.enclosure(precision, b)?;
            if lo.is_positive() {
                return Ok(Ordering::Greater);
            }
            if hi.is_negative() {
                return Ok(Ordering::Less);
            }
            if precision >= cap {
                return Err(Fault::limit(
                    "constant sign unresolved at the precision limit",
                ));
            }
            precision = (2 * precision).min(cap);
        }
    }

    // Outward bounds on the value after multiplication by 2^precision.
    fn enclosure(&self, precision: usize, b: &mut Budget) -> Result<(BigInt, BigInt), Fault> {
        let scale = BigInt::one() << precision;
        let pi = if self.has_pi() {
            Some(pi_bounds(precision, b)?)
        } else {
            None
        };
        let mut lo = BigInt::zero();
        let mut hi = BigInt::zero();
        for (basis, coeff) in &self.0 {
            b.charge(1)?;
            let mut bounds = if basis.power == 0 {
                PositiveBounds::one(&scale)
            } else {
                pi.as_ref()
                    .expect("pi term has pi bounds")
                    .pow(basis.power, &scale, b)?
            };
            if basis.radicand != 1 {
                let root = (BigInt::from(basis.radicand) << (2 * precision)).sqrt();
                bounds = bounds.mul(
                    &PositiveBounds {
                        hi: &root + 1,
                        lo: root,
                    },
                    &scale,
                );
            }
            if basis.fourth != 1 {
                b.charge(1)?;
                let root = (BigInt::from(basis.fourth) << (4 * precision)).nth_root(4);
                bounds = bounds.mul(
                    &PositiveBounds {
                        hi: &root + 1,
                        lo: root,
                    },
                    &scale,
                );
            }
            if !basis.cube.is_one() {
                b.charge(1)?;
                let scaled = (BigInt::from(basis.cube.top) << (3 * precision)) / basis.cube.bottom;
                let root = scaled.cbrt();
                bounds = bounds.mul(
                    &PositiveBounds {
                        hi: &root + 1,
                        lo: root,
                    },
                    &scale,
                );
            }
            let (low_factor, high_factor) = if coeff.is_negative() {
                (bounds.hi, bounds.lo)
            } else {
                (bounds.lo, bounds.hi)
            };
            let coeff = coeff.ratio();
            lo += (low_factor * coeff.numer()).div_floor(coeff.denom());
            hi += (high_factor * coeff.numer()).div_ceil(coeff.denom());
        }
        Ok((lo, hi))
    }
}

// Each bound is an integer numerator with common denominator 2^precision.
// Nonnegative endpoints make outward multiplication and reciprocals monotone.
#[derive(Clone)]
struct PositiveBounds {
    lo: BigInt,
    hi: BigInt,
}

impl PositiveBounds {
    fn one(scale: &BigInt) -> Self {
        Self {
            lo: scale.clone(),
            hi: scale.clone(),
        }
    }

    fn mul(&self, rhs: &Self, scale: &BigInt) -> Self {
        Self {
            lo: (&self.lo * &rhs.lo) / scale,
            hi: (&self.hi * &rhs.hi).div_ceil(scale),
        }
    }

    fn pow(&self, exponent: i32, scale: &BigInt, b: &mut Budget) -> Result<Self, Fault> {
        let mut base = if exponent < 0 {
            let square = scale * scale;
            Self {
                lo: &square / &self.hi,
                hi: square.div_ceil(&self.lo),
            }
        } else {
            self.clone()
        };
        let mut n = exponent.unsigned_abs();
        if n == 1 {
            return Ok(base);
        }
        let mut result = Self::one(scale);
        while n != 0 {
            b.charge(1)?;
            if n & 1 != 0 {
                result = result.mul(&base, scale);
            }
            n >>= 1;
            if n != 0 {
                base = base.mul(&base, scale);
            }
        }
        Ok(result)
    }
}

// Alternating arctangent series at 1/q. Once the next term is smaller
// than one grid unit, the entire tail lies between zero and that term.
fn atan_inverse(q: u32, scale: &BigInt, b: &mut Budget) -> Result<PositiveBounds, Fault> {
    let mut power = BigInt::from(q);
    let mut lo = BigInt::zero();
    let mut hi = BigInt::zero();
    let mut k = 0u32;
    loop {
        b.charge(1)?;
        let floor = scale / (&power * (2 * k + 1));
        if k.is_multiple_of(2) {
            lo += &floor;
            hi += &floor + 1;
        } else {
            lo -= &floor + 1;
            hi -= &floor;
        }
        if floor.is_zero() {
            return Ok(PositiveBounds { lo, hi });
        }
        power *= q * q;
        k += 1;
    }
}

fn pi_bounds(precision: usize, b: &mut Budget) -> Result<PositiveBounds, Fault> {
    if precision <= 256 {
        // floor(2^256 * pi), certified independently by the Machin series test.
        const PI_256: [u8; 33] = [
            0x03, 0x24, 0x3f, 0x6a, 0x88, 0x85, 0xa3, 0x08, 0xd3, 0x13, 0x19, 0x8a, 0x2e, 0x03,
            0x70, 0x73, 0x44, 0xa4, 0x09, 0x38, 0x22, 0x29, 0x9f, 0x31, 0xd0, 0x08, 0x2e, 0xfa,
            0x98, 0xec, 0x4e, 0x6c, 0x89,
        ];
        b.charge(1)?;
        let lo = BigInt::from_bytes_be(num_bigint::Sign::Plus, &PI_256) >> (256 - precision);
        return Ok(PositiveBounds { hi: &lo + 1, lo });
    }
    machin_pi(precision, b)
}

fn machin_pi(precision: usize, b: &mut Budget) -> Result<PositiveBounds, Fault> {
    // Machin's identity. Extra guard bits absorb the per-term grid rounding.
    let scale = BigInt::one() << (precision + 8);
    let a = atan_inverse(5, &scale, b)?;
    let c = atan_inverse(239, &scale, b)?;
    let lo: BigInt = a.lo * 16 - c.hi * 4;
    let hi: BigInt = a.hi * 16 - c.lo * 4;
    Ok(PositiveBounds {
        lo: lo >> 8,
        hi: hi.div_ceil(&BigInt::from(256u16)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_pi_digits_enclose_the_machin_series() {
        let limits = crate::Limits::default();
        let mut budget = Budget::new(&limits, None);
        let stored = pi_bounds(256, &mut budget).unwrap();
        let series = machin_pi(320, &mut budget).unwrap();
        assert!(stored.lo << 64 < series.lo && series.hi < stored.hi << 64);
    }
}
