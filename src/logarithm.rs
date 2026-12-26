use std::collections::BTreeMap;

use crate::algebra::{Poly, Q, checked};
use crate::constant::factor;
use crate::term::{Arithmetic, Term};
use crate::{Budget, Fault, Status, Verdict};
use num_traits::{One, ToPrimitive, Zero};

// Key 1 denotes the rational offset, every other key denotes ln(prime).
// These basis elements are linearly independent over the rationals.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Linear(BTreeMap<u32, Q>);

impl Linear {
    fn rational(q: Q) -> Self {
        if q.is_zero() {
            Self(BTreeMap::new())
        } else {
            Self(BTreeMap::from([(1, q)]))
        }
    }

    fn ln(q: Q, b: &mut Budget) -> Result<Self, Fault> {
        if !q.is_positive() {
            return Err(Fault::new(
                Status::Inconclusive,
                "real logarithm requires a positive argument",
            ));
        }
        let mut out = BTreeMap::new();
        let q = q.ratio();
        for (value, sign) in [(q.numer(), 1), (q.denom(), -1)] {
            let n = value
                .to_u32()
                .ok_or(Fault::limit("logarithm factorization exceeds 32 bits"))?;
            // The numerator and denominator of Q are already coprime.
            factor(n, b, |prime, exponent| {
                out.insert(
                    prime as u32,
                    Q::from_integer((i64::from(sign) * i64::from(exponent)).into()),
                );
            })?;
        }
        for q in out.values() {
            checked(q.clone(), b)?;
        }
        Ok(Self(out))
    }

    fn scale(mut self, by: &Q, b: &mut Budget) -> Result<Self, Fault> {
        if by.is_zero() {
            self.0.clear();
        }
        for q in self.0.values_mut() {
            *q = checked(&*q * by, b)?;
        }
        Ok(self)
    }

    fn as_rational(&self) -> Option<Q> {
        match self.0.last_key_value() {
            None => Some(Q::zero()),
            Some((1, q)) => Some(q.clone()),
            _ => None,
        }
    }

    fn add(mut self, rhs: Self, subtract: bool, b: &mut Budget) -> Result<Self, Fault> {
        for (key, term) in rhs.0 {
            let old = self.0.remove(&key).unwrap_or_default();
            let sum = checked(if subtract { old - term } else { old + term }, b)?;
            if !sum.is_zero() {
                if self.0.len() == 32 {
                    return Err(Fault::limit("logarithm exceeds 32 basis terms"));
                }
                self.0.insert(key, sum);
            }
        }
        Ok(self)
    }

    // The divisor is a nonzero linear form. Exact proportionality identifies
    // every rational quotient without comparing transcendental approximations.
    fn ratio(&self, divisor: &Self, b: &mut Budget) -> Result<Option<Q>, Fault> {
        if self.0.is_empty() {
            return Ok(Some(Q::zero()));
        }
        if self.0.len() != divisor.0.len() {
            return Ok(None);
        }
        let (key, a) = self.0.first_key_value().expect("nonzero numerator");
        let Some(d) = divisor.0.get(key) else {
            return Ok(None);
        };
        let scale = checked(a / d, b)?;
        for (k, d) in &divisor.0 {
            if self.0.get(k) != Some(&checked(&scale * d, b)?) {
                return Ok(None);
            }
        }
        Ok(Some(scale))
    }

    fn product(self, other: Self, b: &mut Budget) -> Result<Self, Fault> {
        if let Some(q) = self.as_rational() {
            return other.scale(&q, b);
        }
        if let Some(q) = other.as_rational() {
            return self.scale(&q, b);
        }
        Err(Fault::unsupported(
            "nonlinear products of logarithms require additional identities",
        ))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Logarithm {
    num: Linear,
    den: Linear,
}

impl Logarithm {
    fn reduced(num: Linear, den: Linear, b: &mut Budget) -> Result<Term, Fault> {
        let Some((_, leading)) = den.0.first_key_value() else {
            return Err(Fault::new(Status::Inconclusive, "division by zero"));
        };
        if let Some(q) = num.ratio(&den, b)? {
            return Ok(Term::Polynomial(Poly::constant(q)));
        }
        let scale = checked(leading.recip(), b)?;
        Ok(Term::Log(Box::new(Self {
            num: num.scale(&scale, b)?,
            den: den.scale(&scale, b)?,
        })))
    }

    pub fn evaluate(arg: Q, base: Option<Q>, b: &mut Budget) -> Result<Term, Fault> {
        let den = match base {
            Some(q) if q.is_one() || !q.is_positive() => {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "real logarithm base must be positive and different from one",
                ));
            }
            Some(q) => Linear::ln(q, b)?,
            None => Linear::rational(Q::one()),
        };
        Self::reduced(Linear::ln(arg, b)?, den, b)
    }

    pub fn rational(q: Q) -> Self {
        Self {
            num: Linear::rational(q),
            den: Linear::rational(Q::one()),
        }
    }

    pub fn size(&self) -> usize {
        self.num.0.len() + self.den.0.len()
    }

    pub fn neg(mut self) -> Self {
        for q in self.num.0.values_mut() {
            *q = -std::mem::take(q);
        }
        self
    }

    pub fn compare(&self, rhs: &Self, b: &mut Budget) -> Result<Verdict, Fault> {
        if self == rhs {
            return Ok(Verdict::new(
                Status::Equivalent,
                "equal exact logarithmic values",
            ));
        }
        if self.den == rhs.den || self.num.ratio(&rhs.num, b)?.is_some() {
            return Ok(Verdict::new(
                Status::NotEquivalent,
                "exact logarithmic values differ",
            ));
        }
        Ok(Verdict::new(
            Status::Inconclusive,
            "comparison needs an identity between products of logarithms",
        ))
    }

    pub fn calculate(self, op: Arithmetic, mut rhs: Self, b: &mut Budget) -> Result<Term, Fault> {
        use Arithmetic::*;
        if matches!(op, Add | Subtract) {
            let subtract = matches!(op, Subtract);
            let (lhs, right, den) = if self.den == rhs.den {
                (self.num, rhs.num, self.den)
            } else if let Some(q) = self.as_rational() {
                let adjustment = rhs.den.clone().scale(&q, b)?;
                (adjustment, rhs.num, rhs.den)
            } else if let Some(q) = rhs.as_rational() {
                let adjustment = self.den.clone().scale(&q, b)?;
                (self.num, adjustment, self.den)
            } else {
                return Err(Fault::unsupported(
                    "addition needs a common logarithmic denominator",
                ));
            };
            return Self::reduced(lhs.add(right, subtract, b)?, den, b);
        }
        if matches!(op, Divide) {
            if rhs.num.0.is_empty() {
                return Err(Fault::new(Status::Inconclusive, "division by zero"));
            }
            std::mem::swap(&mut rhs.num, &mut rhs.den);
        }
        if let Some(q) = self.num.ratio(&rhs.den, b)? {
            return Self::reduced(rhs.num.scale(&q, b)?, self.den, b);
        }
        if let Some(q) = rhs.num.ratio(&self.den, b)? {
            return Self::reduced(self.num.scale(&q, b)?, rhs.den, b);
        }
        Self::reduced(
            self.num.product(rhs.num, b)?,
            self.den.product(rhs.den, b)?,
            b,
        )
    }

    fn as_rational(&self) -> Option<Q> {
        // Only the rational operands promoted by Term can get here as rationals.
        self.den.as_rational().and_then(|_| self.num.as_rational())
    }
}
