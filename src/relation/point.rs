use std::{borrow::Cow, cmp::Ordering};

use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::algebra::{Q, checked};
use crate::constant::{Basis, Constant};
use crate::{Budget, Fault};

/// Irrational roots have a unique monic minimal polynomial
/// (x-center)^2-square and a specified side of its center.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    Rational(Q),
    Irrational(Box<Surd>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Surd {
    center: Q,
    square: Q,
    upper: bool,
}

impl Point {
    /// Callers establish that square is positive and is not a rational square.
    pub(super) fn irrational(center: Q, square: Q, upper: bool) -> Self {
        Self::Irrational(Box::new(Surd {
            center,
            square,
            upper,
        }))
    }

    pub(crate) fn from_constant(value: &Constant, b: &mut Budget) -> Result<Self, Fault> {
        let center = value.0.get(&Basis::ONE).cloned().unwrap_or_default();
        let mut others = value.0.iter().filter(|(key, _)| **key != Basis::ONE);
        let Some((basis, coefficient)) = others.next() else {
            return Ok(Self::Rational(center));
        };
        if others.next().is_some() || basis.power != 0 || basis.fourth != 1 || !basis.cube.is_one()
        {
            return Err(Fault::unsupported(
                "real boundary requires a rational value or one square-root term",
            ));
        }
        // Scalar normalization already extracted all square factors.
        let square = checked(coefficient * coefficient, b)?;
        let square = checked(square * Q::from_integer(basis.radicand.into()), b)?;
        Ok(Self::irrational(center, square, coefficient.is_positive()))
    }

    /// Solve offset + slope*x = self, with a nonzero rational slope.
    pub(super) fn affine_preimage(
        self,
        offset: &Q,
        slope: &Q,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        match self {
            Self::Rational(q) => Ok(Self::Rational(checked((q - offset) / slope, b)?)),
            Self::Irrational(s) => {
                let center = checked((s.center - offset) / slope, b)?;
                let square = checked(s.square / (slope * slope), b)?;
                Ok(Self::irrational(
                    center,
                    square,
                    s.upper == slope.is_positive(),
                ))
            }
        }
    }

    pub(super) fn negative(&self) -> Self {
        match self {
            Self::Rational(q) => Self::Rational(-q),
            Self::Irrational(s) => Self::irrational(-&s.center, s.square.clone(), !s.upper),
        }
    }

    /// Round the square-root offset outward on a dyadic grid for witness selection.
    pub(super) fn bound(
        &self,
        upper_bound: bool,
        precision: u64,
        b: &mut Budget,
    ) -> Result<Cow<'_, Q>, Fault> {
        let s = match self {
            Self::Rational(q) => return Ok(Cow::Borrowed(q)),
            Self::Irrational(s) => s,
        };
        let square = s.square.ratio();
        b.charge(square.numer().bits() + 2 * precision + 1)?;
        let scale = BigInt::one() << precision;
        let mut rounded = ((square.numer() << (2 * precision)) / square.denom()).sqrt();
        if upper_bound == s.upper {
            rounded += 1;
        }
        let offset = Q::new(rounded, scale);
        Ok(Cow::Owned(if s.upper {
            &s.center + offset
        } else {
            &s.center - offset
        }))
    }
}

/// Determine the sign of q + sign*sqrt(square) by squaring only
/// when the two summands have opposing signs.
fn sign_with_root(q: &Q, square: &Q, positive: bool) -> Ordering {
    if q.is_zero() || q.is_positive() == positive {
        return if positive {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    let cmp = (q * q).cmp(square);
    if positive { cmp.reverse() } else { cmp }
}

impl Surd {
    fn compare_rational(&self, q: &Q) -> Ordering {
        sign_with_root(&(&self.center - q), &self.square, self.upper)
    }

    fn compare_surd(&self, rhs: &Self) -> Ordering {
        let delta = &self.center - &rhs.center;
        if delta.is_zero() {
            return self.upper.cmp(&rhs.upper).then_with(|| {
                if self.upper {
                    self.square.cmp(&rhs.square)
                } else {
                    rhs.square.cmp(&self.square)
                }
            });
        }
        // Compare self-center_rhs to the signed root of square_rhs. On
        // the same side of zero their order follows their squared magnitudes.
        let side = sign_with_root(&delta, &self.square, self.upper);
        if rhs.upper && side != Ordering::Greater {
            return Ordering::Less;
        }
        if !rhs.upper && side != Ordering::Less {
            return Ordering::Greater;
        }
        let delta2 = &delta * &delta;
        let rational = &delta2 + &self.square - &rhs.square;
        let square = delta2 * &self.square * Q::from_integer(4.into());
        let cmp = sign_with_root(&rational, &square, self.upper == delta.is_positive());
        if rhs.upper { cmp } else { cmp.reverse() }
    }
}

impl Ord for Point {
    fn cmp(&self, rhs: &Self) -> Ordering {
        match (self, rhs) {
            (Self::Rational(a), Self::Rational(b)) => a.cmp(b),
            (Self::Irrational(a), Self::Rational(b)) => a.compare_rational(b),
            (Self::Rational(a), Self::Irrational(b)) => b.compare_rational(a).reverse(),
            (Self::Irrational(a), Self::Irrational(b)) => a.compare_surd(b),
        }
    }
}

impl PartialOrd for Point {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
