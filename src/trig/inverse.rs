use std::cmp::Ordering;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

use super::Function;
use crate::algebra::{Q, checked};
use crate::constant::{Basis, Constant};
use crate::term::{Arithmetic, Term};
use crate::{Budget, Fault, Status};

/// q*pi/2 + t, where 0 < t < pi/2. Squared sine is injective on this
/// interval. Keeping the whole quadrant index distinguishes extra revolutions.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Angle {
    quadrant: BigInt,
    sine_squared: Constant,
}

fn complement(value: Constant, b: &mut Budget) -> Result<Constant, Fault> {
    Constant::rational(Q::one()).add(value, true, b)
}

fn pi_multiple(q: Q, b: &mut Budget) -> Result<Term, Fault> {
    if q.is_zero() {
        return Ok(Term::from_constant(Constant::default()));
    }
    Ok(Term::from_constant(
        Constant::pi(b)?.mul(&Constant::rational(q), b)?,
    ))
}

fn pi_steps(value: &Constant, scale: i32) -> Option<BigInt> {
    if value.0.is_empty() {
        return Some(BigInt::zero());
    }
    if value.0.len() != 1 {
        return None;
    }
    let q = value.0.get(&Basis::PI)? * Q::from_integer(scale.into());
    q.is_integer().then(|| q.to_integer())
}

pub(crate) fn on_angle_grid(value: &Constant) -> bool {
    pi_steps(value, 12).is_some()
}

// Four times sin²(t) at 0°, 15°, …, 90° is 0, 2−√3, 1, 2, 3, 2+√3, 4.
fn acute_grid(value: &Constant, b: &mut Budget) -> Result<Option<u8>, Fault> {
    if value.0.is_empty() {
        return Ok(Some(0));
    }
    let four = Constant::rational(Q::from_integer(4.into()));
    let scaled = value.mul(&four, b)?;
    if let Ok(q) = scaled.clone().into_rational() {
        return Ok(if q.is_integer() {
            match q.to_integer().to_u8() {
                Some(1) => Some(2),
                Some(2) => Some(3),
                Some(3) => Some(4),
                Some(4) => Some(6),
                _ => None,
            }
        } else {
            None
        });
    }
    if scaled.0.len() == 2 && scaled.0.get(&Basis::ONE) == Some(&Q::from_integer(2.into())) {
        let root = Basis {
            radicand: 3,
            ..Basis::ONE
        };
        if let Some(q) = scaled.0.get(&root) {
            if q.is_one() {
                return Ok(Some(5));
            }
            if (-q).is_one() {
                return Ok(Some(1));
            }
        }
    }
    Ok(None)
}

impl Function {
    pub(crate) fn inverse(self, arg: Constant, b: &mut Budget) -> Result<Term, Fault> {
        let sign = arg.sign(b)?;
        let square = arg.mul(&arg, b)?;
        let (quadrant, sine_squared) = match self {
            Self::Tan => {
                let denominator = Constant::rational(Q::one()).add(square, false, b)?;
                let cosine_squared = denominator.inverse(b)?;
                if sign.is_lt() {
                    (-1, cosine_squared)
                } else {
                    (0, complement(cosine_squared, b)?)
                }
            }
            Self::Sin | Self::Cos => {
                let rest = complement(square.clone(), b)?;
                if rest.sign(b)? == Ordering::Less {
                    return Err(Fault::new(
                        Status::Inconclusive,
                        "real arcsine and arccosine require an argument in [-1, 1]",
                    ));
                }
                match (self, sign.is_lt()) {
                    (Self::Sin, false) => (0, square),
                    (Self::Sin, true) => (-1, rest),
                    (Self::Cos, false) => (0, rest),
                    (Self::Cos, true) => (1, square),
                    _ => unreachable!(),
                }
            }
        };
        if let Some(step) = acute_grid(&sine_squared, b)? {
            return pi_multiple(
                Q::new((6 * quadrant + i32::from(step)).into(), 12.into()),
                b,
            );
        }
        Ok(Term::Angle(Box::new(Angle {
            quadrant: quadrant.into(),
            sine_squared,
        })))
    }
}

impl Angle {
    pub(crate) fn size(&self) -> usize {
        1 + self.sine_squared.0.len()
    }

    pub(crate) fn neg(self, b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self {
            quadrant: checked(Q::from_integer(-self.quadrant - 1), b)?.to_integer(),
            sine_squared: complement(self.sine_squared, b)?,
        })
    }

    pub(crate) fn shift(
        mut self,
        shift: Term,
        subtract: bool,
        b: &mut Budget,
    ) -> Result<Term, Fault> {
        let turns = pi_steps(&shift.into_constant()?, 2).ok_or_else(|| {
            Fault::unsupported("angle shifts require an integer multiple of pi/2")
        })?;
        self.quadrant = checked(
            Q::from_integer(if subtract {
                self.quadrant - turns
            } else {
                self.quadrant + turns
            }),
            b,
        )?
        .to_integer();
        Ok(Term::Angle(Box::new(self)))
    }

    pub(crate) fn combine(self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Term, Fault> {
        let rhs = match op {
            Arithmetic::Subtract => rhs,
            Arithmetic::Add => rhs.neg(b)?,
            _ => {
                return Err(Fault::unsupported(
                    "products and quotients of inverse angles are unsupported",
                ));
            }
        };
        if self.sine_squared != rhs.sine_squared {
            return Err(Fault::unsupported(
                "this angle sum or difference needs an additional identity",
            ));
        }
        pi_multiple(Q::new(self.quadrant - rhs.quadrant, 2.into()), b)
    }

    pub(crate) fn apply(self, f: Function, b: &mut Budget) -> Result<Term, Fault> {
        let quadrant = self.quadrant.mod_floor(&BigInt::from(4)).to_u8().unwrap();
        let sin2 = if quadrant % 2 == 0 {
            self.sine_squared
        } else {
            complement(self.sine_squared, b)?
        };
        let (square, negative) = match f {
            Function::Sin => (sin2, quadrant >= 2),
            Function::Cos => (complement(sin2, b)?, matches!(quadrant, 1 | 2)),
            Function::Tan => {
                let denom = complement(sin2.clone(), b)?.inverse(b)?;
                (sin2.mul(&denom, b)?, quadrant % 2 == 1)
            }
        };
        let magnitude = Term::from_constant(square).indexed_root(2, b)?;
        if negative {
            magnitude.neg(b)
        } else {
            Ok(magnitude)
        }
    }
}
