mod inverse;
pub(crate) use inverse::{Angle, on_angle_grid};

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::constant::Constant;
use crate::{Budget, Fault, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Function {
    Sin,
    Cos,
    Tan,
}

fn off_grid() -> Fault {
    Fault::unsupported("supported trigonometric angles are exact multiples of pi/12 or 15 degrees")
}

// Fold into the first quadrant. The two-term entries are sin(45° ± 30°).
fn sine(step: u8, b: &mut Budget) -> Result<Constant, Fault> {
    let half = step % 12;
    let index = half.min(12 - half);
    let ratio = |n: i32, d: i32| Q::new(n.into(), d.into());
    let result = match index {
        0 => Constant::default(),
        2 => Constant::rational(checked(ratio(1, 2), b)?),
        6 => Constant::rational(checked(ratio(1, 1), b)?),
        3 | 4 => Constant::root(ratio(if index == 3 { 2 } else { 3 }, 4), b)?,
        1 | 5 => {
            let high = Constant::root(ratio(6, 16), b)?;
            high.add(Constant::root(ratio(2, 16), b)?, index == 1, b)?
        }
        _ => unreachable!("first quadrant contains seven grid points"),
    };
    Ok(if step >= 12 { result.neg() } else { result })
}

impl Function {
    pub(crate) fn radians(self, angle: Constant, b: &mut Budget) -> Result<Constant, Fault> {
        let mut terms = angle.0.into_iter();
        let step = match (terms.next(), terms.next()) {
            (None, None) => 0,
            (Some((crate::constant::Basis::PI, q)), None) => {
                let q = q.ratio();
                let denominator = q
                    .denom()
                    .to_u8()
                    .filter(|d| 12 % d == 0)
                    .ok_or_else(off_grid)?;
                let residue = q.numer().mod_floor(&BigInt::from(24)).to_u8().unwrap();
                (u16::from(residue) * u16::from(12 / denominator) % 24) as u8
            }
            _ => return Err(off_grid()),
        };
        self.evaluate(step, b)
    }

    pub(crate) fn degrees(self, angle: Q, b: &mut Budget) -> Result<Constant, Fault> {
        if !angle.is_integer() {
            return Err(off_grid());
        }
        let residue = angle.ratio().numer().mod_floor(&BigInt::from(360));
        let (step, remainder) = residue.div_rem(&BigInt::from(15));
        if !remainder.is_zero() {
            return Err(off_grid());
        }
        self.evaluate(step.to_u8().unwrap(), b)
    }

    fn evaluate(self, step: u8, b: &mut Budget) -> Result<Constant, Fault> {
        b.charge(1)?;
        let cosine_step = (step + 6) % 24;
        match self {
            Self::Sin => sine(step, b),
            Self::Cos => sine(cosine_step, b),
            Self::Tan if step % 12 == 6 => Err(Fault::new(
                Status::Inconclusive,
                "tangent is undefined at an odd multiple of pi/2",
            )),
            Self::Tan => sine(step, b)?.mul(&sine(cosine_step, b)?.inverse(b)?, b),
        }
    }
}
