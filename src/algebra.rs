pub(crate) use crate::rational::Q;
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};

use crate::{Budget, Fault, Status};

pub(crate) fn product(a: &Q, c: &Q, b: &mut Budget) -> Result<Q, Fault> {
    checked(a * c, b)
}

pub(crate) fn quotient(a: &Q, c: &Q, b: &mut Budget) -> Result<Q, Fault> {
    if c.is_zero() {
        return Err(Fault::new(Status::Inconclusive, "division by zero"));
    }
    checked(a / c, b)
}

// One monomial survives the k-th derivative exactly when its exponent
// n >= k. Multiply its rational coefficient by the falling factorial
// stepwise, so every intermediate is subject to the ordinary bit limit.
pub(crate) fn differentiated(c: &Q, n: usize, k: usize, b: &mut Budget) -> Result<Q, Fault> {
    debug_assert!(k <= n);
    let mut out = c.clone();
    for j in 0..k {
        out = checked(out * Q::from_unsigned((n - j) as u64, 1), b)?;
    }
    Ok(out)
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

// Ascending powers with no trailing zeros. Storage depends on the degree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Poly(pub Coefficients);

// Zero is the empty coefficient slice. Keep constants in the value itself,
// and use the existing dense representation only at positive degree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Coefficients {
    Constant(Q),
    Dense(Vec<Q>),
}

impl Coefficients {
    pub(crate) fn as_slice(&self) -> &[Q] {
        match self {
            Self::Constant(q) if q.is_zero() => &[],
            Self::Constant(q) => std::slice::from_ref(q),
            Self::Dense(v) => v,
        }
    }

    fn as_mut_slice(&mut self) -> &mut [Q] {
        match self {
            Self::Constant(q) if q.is_zero() => &mut [],
            Self::Constant(q) => std::slice::from_mut(q),
            Self::Dense(v) => v,
        }
    }
}

impl std::ops::Deref for Coefficients {
    type Target = [Q];
    fn deref(&self) -> &[Q] {
        self.as_slice()
    }
}

pub(crate) fn checked(value: Q, budget: &mut Budget) -> Result<Q, Fault> {
    budget.charge(1)?;
    if value.bits() > budget.limits.bits {
        return Err(Fault::limit("coefficient bit limit exceeded"));
    }
    Ok(value)
}

/// Charge for both integer roots before trying the exact reduction.
pub(crate) fn exact_square_root(value: &Q, b: &mut Budget) -> Result<Option<Q>, Fault> {
    if value.is_negative() {
        return Ok(None);
    }
    b.charge(value.component_bit_sum())?;
    Ok(value.exact_square_root())
}

pub(crate) fn decimal(s: &str, budget: &mut Budget) -> Result<Q, Fault> {
    let (integer, fractional) = s.split_once('.').unwrap_or((s, ""));
    let fractional = fractional.trim_end_matches('0');
    let whole = integer.trim_start_matches('0');
    let tail = if whole.is_empty() {
        fractional.trim_start_matches('0')
    } else {
        fractional
    };
    let significant = whole.len() + tail.len();
    // log2(10) > 3. This conservative preflight bounds conversion scratch
    // while permitting reduction of common factors of ten in the next step.
    // A reduced terminating rational with denominator <= 2^bits can have up
    // to bits fractional places (e.g. 1/2^bits).
    if fractional.len() as u64 > budget.limits.bits
        || significant as u64 > budget.limits.bits * 2 + 1
    {
        return Err(Fault::limit("decimal exceeds coefficient capacity"));
    }
    // Both a 19-digit unsigned mantissa and 10^19 fit in one word.
    // Leading fractional zeros still contribute to the scale.
    if significant <= 19 && fractional.len() <= 19 {
        let n = whole.bytes().chain(tail.bytes()).try_fold(0u64, |n, c| {
            c.is_ascii_digit().then(|| n * 10 + u64::from(c - b'0'))
        });
        if let Some(n) = n {
            let scale = 10u64.pow(fractional.len() as u32);
            return checked(Q::from_unsigned(n, scale), budget);
        }
    }
    let digits = if tail.is_empty() {
        std::borrow::Cow::Borrowed(whole)
    } else if whole.is_empty() {
        std::borrow::Cow::Borrowed(tail)
    } else {
        std::borrow::Cow::Owned(format!("{whole}{tail}"))
    };
    let n = if significant <= 19 {
        BigInt::from(
            digits
                .parse::<u64>()
                .map_err(|_| Fault::parse("invalid decimal"))?,
        )
    } else {
        BigInt::parse_bytes(digits.as_bytes(), 10).ok_or(Fault::parse("invalid decimal"))?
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

    pub(crate) fn normalize(mut coefficients: Vec<Q>) -> Self {
        while coefficients.last().is_some_and(Zero::is_zero) {
            coefficients.pop();
        }
        if coefficients.len() <= 1 {
            return Self::constant(coefficients.pop().unwrap_or_default());
        }
        Self(Coefficients::Dense(coefficients))
    }

    pub fn constant(q: Q) -> Self {
        Self(Coefficients::Constant(q))
    }

    pub fn into_constant(self) -> Option<Q> {
        match self.0 {
            Coefficients::Constant(q) => Some(q),
            Coefficients::Dense(_) => None,
        }
    }

    pub fn variable(b: &mut Budget) -> Result<Self, Fault> {
        if b.limits.degree == 0 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        Ok(Self(Coefficients::Dense(vec![
            Q::zero(),
            checked(Q::one(), b)?,
        ])))
    }

    pub fn neg(mut self) -> Self {
        for q in self.0.as_mut_slice() {
            *q = -std::mem::take(q);
        }
        self
    }

    pub fn add(self, rhs: &Self, subtract: bool, b: &mut Budget) -> Result<Self, Fault> {
        if rhs.0.is_empty() {
            return Ok(self);
        }
        let combine = |a: &Q, c: &Q| if subtract { a - c } else { a + c };
        let mut out = match self.0 {
            Coefficients::Constant(a) => {
                if let Coefficients::Constant(c) = &rhs.0 {
                    return Ok(Self::constant(checked(combine(&a, c), b)?));
                }
                let mut v = Vec::with_capacity(rhs.0.len());
                v.push(a);
                v
            }
            Coefficients::Dense(terms) => terms,
        };
        out.resize_with(out.len().max(rhs.0.len()), Q::zero);
        for (slot, term) in out.iter_mut().zip(rhs.0.iter()) {
            *slot = checked(combine(slot, term), b)?;
        }
        Ok(Self::normalize(out))
    }

    // A nonzero scalar has one coefficient, so distinct products
    // land in distinct slots. Preserve the generic zero and degree
    // checks and the product and accumulation charges at each index.
    pub fn mul_owned(self, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        fn scaled(mut coefficients: Vec<Q>, k: Q, b: &mut Budget) -> Result<Poly, Fault> {
            if k.is_zero() || coefficients.is_empty() {
                return Ok(Poly::constant(Q::zero()));
            }
            if coefficients.len() > b.limits.degree + 1 {
                return Err(Fault::limit("degree limit exceeded"));
            }
            for value in &mut coefficients {
                if value.is_zero() {
                    b.charge(2)?;
                } else {
                    *value = product(value, &k, b)?;
                    b.charge(1)?;
                }
            }
            Ok(Poly::normalize(coefficients))
        }
        match (self.0, rhs.0) {
            (Coefficients::Constant(k), Coefficients::Dense(v))
            | (Coefficients::Dense(v), Coefficients::Constant(k)) => scaled(v, k, b),
            (a, c) => Self(a).mul(&Self(c), b),
        }
    }

    pub fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        if self.0.is_empty() || rhs.0.is_empty() {
            return Ok(Self::constant(Q::zero()));
        }
        let len = self.0.len() + rhs.0.len() - 1;
        if len > b.limits.degree + 1 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        if let (Coefficients::Constant(a), Coefficients::Constant(c)) = (&self.0, &rhs.0) {
            let q = product(a, c, b)?;
            b.charge(1)?;
            return Ok(Self::constant(q));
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
                for q in self.0.as_mut_slice() {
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
        let one = Self::constant(checked(Q::one(), b)?);
        if n == 0 {
            return Ok(one);
        }
        // Reach the first selected power before starting the accumulator.
        // Every square has already checked its degree and coefficient bits.
        while n & 1 == 0 {
            b.charge(1)?;
            self = self.mul(&self, b)?;
            n >>= 1;
        }
        b.charge(1)?;
        // Keep the work and limit checks of 1 * p without allocating
        // a second coefficient vector. The public parser supplies checked
        // inputs. For an unchecked internal constant, preserve error order.
        let len = self.0.len();
        if len > b.limits.degree + 1 || self.0.iter().any(|c| c.bits() > b.limits.bits) {
            self = one.mul(&self, b)?;
        } else if len != 0 {
            b.charge(2 * len as u64)?;
        }
        if n == 1 {
            return Ok(self);
        }
        let mut out = self.clone();
        while n > 1 {
            self = self.mul(&self, b)?;
            n >>= 1;
            b.charge(1)?;
            if n & 1 != 0 {
                out = out.mul(&self, b)?;
            }
        }
        Ok(out)
    }
}

#[test]
fn scaling_dense_coefficients_preserves_zero_slots_and_limits() {
    use crate::Limits;
    let p = Poly::normalize(vec![Q::one(), Q::zero(), -Q::one()]);
    for q in [Q::zero(), Q::from_unsigned(17, 3)] {
        let k = Poly::constant(q);
        for (a, c) in [(&p, &k), (&k, &p)] {
            for (degree, bits, work) in [(1, 1, 0), (2, 4, 6), (2, 5, 3), (2, 5, 5), (2, 5, 7)] {
                let limits = Limits {
                    degree,
                    bits,
                    work,
                    ..Limits::default()
                };
                let mut normal = Budget::new(&limits, None);
                let mut owned = Budget::new(&limits, None);
                let error = |f: Fault| (f.status, f.detail);
                assert_eq!(
                    a.mul(c, &mut normal).map_err(error),
                    a.clone().mul_owned(c.clone(), &mut owned).map_err(error)
                );
                assert_eq!(normal.remaining_work(), owned.remaining_work());
            }
        }
    }
}

#[test]
fn powers_charge_every_selected_product_including_the_first() {
    use crate::{Limits, Status};
    // For x^d every product succeeds exactly. A dense product costs
    // two operations per coefficient pair, including the zero pairs.
    let monomial = |d| {
        let mut terms = vec![Q::zero(); d];
        terms.push(Q::one());
        Poly::normalize(terms)
    };
    for d in [0usize, 1, 2, 4] {
        for power in 0..=16 {
            let mut expected = 1; // initial unit
            let (mut p, mut q, mut n) = (0, d, power);
            while n != 0 {
                expected += 1;
                if n & 1 != 0 {
                    expected += 2 * (p + 1) * (q + 1);
                    p += q;
                }
                n >>= 1;
                if n != 0 {
                    expected += 2 * (q + 1) * (q + 1);
                    q *= 2;
                }
            }
            let run = |work| {
                let limits = Limits {
                    work,
                    degree: 64,
                    ..Limits::default()
                };
                monomial(d).pow(power, &mut Budget::new(&limits, None))
            };
            assert_eq!(run(expected as u64).unwrap(), monomial(d * power as usize));
            assert_eq!(
                run(expected as u64 - 1).unwrap_err().status,
                Status::ResourceLimitExceeded
            );
        }
    }
}
