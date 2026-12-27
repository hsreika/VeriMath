//! Exact coefficients. Each reduced fraction has a single representation, so
//! structural equality (including in ordered collections) is mathematical equality.
//! A nonzero denominator leaves room for the large variant's discriminant.
//! The fallback is boxed so the common case occupies two words on x86-64.
//! Only this module constructs raw ratios. Callers still apply the existing
//! operation and bit budgets to each coefficient in the same order.
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::num::NonZeroU64;
use std::ops::{Add, Div, Mul, MulAssign, Neg, Sub};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Q(Repr);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Repr {
    Small(i64, NonZeroU64),
    Big(Box<BigRational>),
}

impl Q {
    // The caller proves the fraction is reduced and the denominator positive.
    fn reduced(n: i64, d: u64) -> Self {
        debug_assert_eq!(n.unsigned_abs().gcd(&d), 1);
        Self(Repr::Small(
            n,
            NonZeroU64::new(d).expect("positive denominator"),
        ))
    }

    // Reduced result of an inline operation. Either component may need promotion.
    fn wide(n: i128, d: u128) -> Self {
        debug_assert_ne!(d, 0);
        if let (Ok(n), Ok(d)) = (i64::try_from(n), u64::try_from(d)) {
            Self::reduced(n, d)
        } else {
            Self(Repr::Big(Box::new(BigRational::new_raw(
                n.into(),
                d.into(),
            ))))
        }
    }

    // Demote a reduced ratio with its sign in the numerator.
    fn normalized(q: BigRational) -> Self {
        debug_assert!(q.denom().is_positive());
        if let (Some(n), Some(d)) = (q.numer().to_i64(), q.denom().to_u64()) {
            Self::reduced(n, d)
        } else {
            Self(Repr::Big(Box::new(q)))
        }
    }

    pub(crate) fn from_integer(n: BigInt) -> Self {
        match n.to_i64() {
            Some(n) => Self::reduced(n, 1),
            None => Self(Repr::Big(Box::new(BigRational::from_integer(n)))),
        }
    }

    // Both paths must select the representation *after* reducing. In
    // particular +2^63 needs a big numerator but -2^63 fits inline.
    pub(crate) fn new(n: BigInt, d: BigInt) -> Self {
        if d.is_one() {
            return Self::from_integer(n);
        }
        if let (Some(a), Some(b)) = (n.magnitude().to_u64(), d.magnitude().to_u64()) {
            return Self::from_magnitudes(a, b, n.is_negative() != d.is_negative());
        }
        assert!(!d.is_zero(), "zero denominator");
        let g = big_gcd(&n, &d);
        let (n, d) = if g.is_one() { (n, d) } else { (n / &g, d / g) };
        Self::from_reduced_parts(n, d)
    }

    // The components are coprime, but division may leave a negative denominator.
    fn from_reduced_parts(n: BigInt, d: BigInt) -> Self {
        debug_assert!(!d.is_zero());
        let q = if d.is_negative() {
            BigRational::new_raw(-n, -d)
        } else {
            BigRational::new_raw(n, d)
        };
        Self::normalized(q)
    }

    pub(crate) fn from_unsigned(n: u64, d: u64) -> Self {
        Self::from_magnitudes(n, d, false)
    }

    fn from_magnitudes(n: u64, d: u64, negative: bool) -> Self {
        assert_ne!(d, 0, "zero denominator");
        if d == 1 && !negative && n <= i64::MAX as u64 {
            return Self::reduced(n as i64, 1);
        }
        let g = n.gcd(&d);
        let m = i128::from(n / g);
        Self::wide(if negative { -m } else { m }, u128::from(d / g))
    }

    pub(crate) const IMAGE_PRIME: u64 = 65_537;

    /// Numerator and denominator residues separately. A zero denominator
    /// prevents the caller from certifying the polynomial's degree.
    pub(crate) fn image_parts(&self) -> (u64, u64) {
        const P: u64 = Q::IMAGE_PRIME;
        fn large(n: &BigInt) -> u64 {
            // 2^16 = -1 and hence 2^64 = 1 in this field. Each
            // unsigned limb has the same weight, including for negative
            // inputs whose sign is applied to the sum.
            let value = n.iter_u64_digits().fold(0, |s, x| (s + x % P) % P);
            if value != 0 && n.is_negative() {
                P - value
            } else {
                value
            }
        }
        match &self.0 {
            Repr::Small(n, d) => (n.rem_euclid(P as i64) as u64, d.get() % P),
            Repr::Big(q) => (large(q.numer()), large(q.denom())),
        }
    }

    // Start Horner evaluation using signed integers. Return the unused
    // lower coefficients so full rational evaluation can continue
    // exactly where a fraction or an overflowing operation first occurs.
    pub(crate) fn integer_horner<'a>(&self, coefficients: &'a [Q]) -> Option<(Self, &'a [Q])> {
        let integer = |q: &Q| match &q.0 {
            Repr::Small(n, d) if d.get() == 1 => Some(*n),
            _ => None,
        };
        let x = integer(self)?;
        let (leading, mut rest) = coefficients.split_last()?;
        let mut value = integer(leading)?;
        while let Some((q, lower)) = rest.split_last() {
            let Some(next) = integer(q).and_then(|a| value.checked_mul(x)?.checked_add(a)) else {
                break;
            };
            value = next;
            rest = lower;
        }
        Some((Self::reduced(value, 1), rest))
    }

    /// Magnitudes for bounded trial division. Keep the two bounds separate
    /// so a caller can check each component when it reaches that operation.
    pub(crate) fn factor_magnitudes(&self) -> (Option<u32>, Option<u32>) {
        match &self.0 {
            Repr::Small(n, d) => (n.unsigned_abs().to_u32(), d.get().to_u32()),
            Repr::Big(q) => (q.numer().magnitude().to_u32(), q.denom().to_u32()),
        }
    }

    pub(crate) fn ratio(&self) -> Cow<'_, BigRational> {
        match &self.0 {
            Repr::Small(n, d) => Cow::Owned(BigRational::new_raw((*n).into(), d.get().into())),
            Repr::Big(q) => Cow::Borrowed(q),
        }
    }

    pub(crate) fn bits(&self) -> u64 {
        match &self.0 {
            Repr::Small(n, d) => {
                u64::from(64 - n.unsigned_abs().leading_zeros().min(d.leading_zeros()))
            }
            Repr::Big(q) => q.numer().bits().max(q.denom().bits()),
        }
    }

    pub(crate) fn component_bit_sum(&self) -> u64 {
        match &self.0 {
            Repr::Small(n, d) => {
                u64::from(128 - n.unsigned_abs().leading_zeros() - d.leading_zeros())
            }
            Repr::Big(q) => q.numer().bits() + q.denom().bits(),
        }
    }

    /// The numerator and denominator of a reduced nonnegative square
    /// are both squares. Their roots are already coprime.
    pub(crate) fn exact_square_root(&self) -> Option<Self> {
        match &self.0 {
            Repr::Small(n, d) => {
                let a = n.checked_isqrt()?;
                if a * a != *n {
                    return None;
                }
                let c = d.get().isqrt();
                (c * c == d.get()).then(|| Self::reduced(a, c))
            }
            Repr::Big(q) => {
                if q.is_negative() {
                    return None;
                }
                let a = q.numer().sqrt();
                if &a * &a != *q.numer() {
                    return None;
                }
                let c = q.denom().sqrt();
                (&c * &c == *q.denom()).then(|| Self::normalized(BigRational::new_raw(a, c)))
            }
        }
    }

    // For reduced n/d with d>1 the remainder is nonzero. The truncated
    // magnitude fits in 63 bits, even for n=i64::MIN or d>i64::MAX.
    pub(crate) fn floor(&self) -> Self {
        match &self.0 {
            Repr::Small(_, NonZeroU64::MIN) => self.clone(),
            Repr::Small(n, d) => {
                let q = (n.unsigned_abs() / d.get()) as i64;
                Self::reduced(if *n < 0 { -q - 1 } else { q }, 1)
            }
            Repr::Big(q) => Self::from_integer(q.numer().div_floor(q.denom())),
        }
    }

    /// Least common multiple of two positive rational periods. The
    /// numerator LCM is coprime to the denominator GCD because each
    /// input is reduced. Inline numerators have a product below 2^126.
    pub(crate) fn period_lcm(&self, other: &Self) -> Self {
        debug_assert!(self.is_positive() && other.is_positive());
        if let (Repr::Small(a, b), Repr::Small(c, d)) = (&self.0, &other.0) {
            let num = i128::from(*a).lcm(&i128::from(*c));
            return Self::wide(num, u128::from(b.get().gcd(&d.get())));
        }
        let (p, q) = (self.ratio(), other.ratio());
        Self::from_reduced_parts(p.numer().lcm(q.numer()), p.denom().gcd(q.denom()))
    }

    pub(crate) fn is_integer(&self) -> bool {
        match &self.0 {
            Repr::Small(_, d) => d.get() == 1,
            Repr::Big(q) => q.is_integer(),
        }
    }

    pub(crate) fn to_integer(&self) -> BigInt {
        match &self.0 {
            Repr::Small(n, NonZeroU64::MIN) => BigInt::from(*n),
            Repr::Small(n, d) => BigInt::from(i128::from(*n) / i128::from(d.get())),
            Repr::Big(q) => q.to_integer(),
        }
    }

    pub(crate) fn is_positive(&self) -> bool {
        match &self.0 {
            Repr::Small(n, _) => *n > 0,
            Repr::Big(q) => q.is_positive(),
        }
    }

    pub(crate) fn is_negative(&self) -> bool {
        match &self.0 {
            Repr::Small(n, _) => *n < 0,
            Repr::Big(q) => q.is_negative(),
        }
    }

    pub(crate) fn abs(&self) -> Self {
        if self.is_negative() {
            -self
        } else {
            self.clone()
        }
    }

    pub(crate) fn recip(&self) -> Self {
        &Self::one() / self
    }

    fn sum(&self, rhs: &Self, subtract: bool) -> Self {
        if let (Repr::Small(a, b), Repr::Small(c, d)) = (&self.0, &rhs.0) {
            let (b, d) = (b.get(), d.get());
            let a = i128::from(*a);
            let c = if subtract {
                -i128::from(*c)
            } else {
                i128::from(*c)
            };
            if b == 1 && d == 1 {
                return Self::wide(a + c, 1);
            }
            // With g = gcd(b,d), t = a*(d/g) + c*(b/g) is coprime to
            // both d/g and b/g. Only factors of g can still cancel.
            let g = if b == 1 || d == 1 {
                1
            } else if b == d {
                b
            } else {
                b.gcd(&d)
            };
            let left = a * i128::from(d / g);
            let right = c * i128::from(b / g);
            // Each product fits i128, but their sum need not.
            if let Some(t) = left.checked_add(right) {
                if g == 1 {
                    return Self::wide(t, u128::from(b) * u128::from(d));
                }
                let h = ((t.unsigned_abs() % u128::from(g)) as u64).gcd(&g);
                return Self::wide(t / i128::from(h), u128::from(b / g) * u128::from(d / h));
            }
        }
        // Also handles an overflowing signed sum, using the original inputs.
        let (a, c) = (self.ratio(), rhs.ratio());
        let (a, b, c, d) = (a.numer(), a.denom(), c.numer(), c.denom());
        if b == d {
            return Self::new(if subtract { a - c } else { a + c }, b.clone());
        }
        let g = big_gcd(b, d);
        let bg = exact_div(b, &g);
        let left = a * &*exact_div(d, &g);
        let right = c * &*bg;
        let t = if subtract { left - right } else { left + right };
        if g.is_one() {
            return Self::normalized(BigRational::new_raw(t, b * d));
        }
        let h = big_gcd(&t, &g);
        Self::normalized(BigRational::new_raw(
            if h.is_one() { t } else { t / &h },
            &*bg * &*exact_div(d, &h),
        ))
    }

    fn product(&self, rhs: &Self, divide: bool) -> Self {
        if let (Repr::Small(a, b), Repr::Small(c, d)) = (&self.0, &rhs.0) {
            // Magnitudes may include 2^63 for
            // i64::MIN and the reciprocal numerator may span the full u64.
            if !divide && b.get() == 1 && d.get() == 1 {
                return Self::wide(i128::from(*a) * i128::from(*c), 1);
            }
            let negative = (*a < 0) != (*c < 0);
            let (a, b) = (a.unsigned_abs(), b.get());
            let (c, d) = if divide {
                (d.get(), c.unsigned_abs())
            } else {
                (c.unsigned_abs(), d.get())
            };
            assert_ne!(d, 0, "division by zero");
            // For small components even the unreduced products use at most
            // 62 bits. One word-sized GCD is cheaper than two cancellations.
            if (a | b | c | d) <= i32::MAX as u64 {
                let (n, den) = (a * c, b * d);
                let g = n.gcd(&den);
                let n = (n / g) as i64;
                return Self::reduced(if negative { -n } else { n }, den / g);
            }
            let g = if d == 1 { 1 } else { a.gcd(&d) };
            let h = if b == 1 { 1 } else { c.gcd(&b) };
            // a <= 2^63 and c <= 2^64 - 1. Even the unreduced product
            // therefore fits in a positive signed 128-bit intermediate.
            let n = i128::from(a / g) * i128::from(c / h);
            return Self::wide(
                if negative { -n } else { n },
                u128::from(b / h) * u128::from(d / g),
            );
        }
        let (a, c) = (self.ratio(), rhs.ratio());
        let (a, b) = (a.numer(), a.denom());
        let (c, d) = if divide {
            (c.denom(), c.numer())
        } else {
            (c.numer(), c.denom())
        };
        assert!(!d.is_zero(), "division by zero");
        if a.is_zero() || c.is_zero() {
            return Self::zero();
        }
        if b.is_one() && d.is_one() {
            return Self::from_integer(a * c);
        }
        // Both operands are reduced. Cancelling across them removes every
        // possible common factor without ever forming the unreduced products.
        let g = big_gcd(a, d);
        let h = big_gcd(c, b);
        let n = &*exact_div(a, &g) * &*exact_div(c, &h);
        let den = &*exact_div(b, &h) * &*exact_div(d, &g);
        Self::from_reduced_parts(n, den)
    }
}

// Reduce a large magnitude modulo a word once before a native GCD. This
// avoids repeated full-width shifts when just one operand is large.
fn big_gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let (s, l) = if b.bits() < a.bits() { (b, a) } else { (a, b) };
    match s.magnitude().to_u64() {
        Some(0) => l.abs(),
        Some(1) => BigInt::one(),
        Some(v) => {
            let rem = (l.magnitude() % v)
                .to_u64()
                .expect("remainder fits in one word");
            BigInt::from(rem.gcd(&v))
        }
        None => a.gcd(b),
    }
}

fn exact_div<'a>(a: &'a BigInt, g: &BigInt) -> Cow<'a, BigInt> {
    if g.is_one() {
        Cow::Borrowed(a)
    } else {
        Cow::Owned(a / g)
    }
}

impl Default for Q {
    fn default() -> Self {
        Self::zero()
    }
}
impl Zero for Q {
    fn zero() -> Self {
        Self::reduced(0, 1)
    }
    fn is_zero(&self) -> bool {
        matches!(self.0, Repr::Small(0, _))
    }
}
impl One for Q {
    fn one() -> Self {
        Self::reduced(1, 1)
    }
    fn is_one(&self) -> bool {
        matches!(self.0, Repr::Small(1, NonZeroU64::MIN))
    }
}
impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Small(n, NonZeroU64::MIN) => n.fmt(f),
            Repr::Small(n, d) => write!(f, "{n}/{d}"),
            Repr::Big(q) => q.fmt(f),
        }
    }
}

impl Ord for Q {
    fn cmp(&self, rhs: &Self) -> Ordering {
        if let (Repr::Small(a, b), Repr::Small(c, d)) = (&self.0, &rhs.0) {
            return (i128::from(*a) * i128::from(d.get()))
                .cmp(&(i128::from(*c) * i128::from(b.get())));
        }
        if let (Repr::Big(a), Repr::Big(c)) = (&self.0, &rhs.0)
            && a.denom() == c.denom()
        {
            return a.numer().cmp(c.numer());
        }
        let (a, c) = (self.ratio(), rhs.ratio());
        (a.numer() * c.denom()).cmp(&(c.numer() * a.denom()))
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}

impl Neg for &Q {
    type Output = Q;
    fn neg(self) -> Q {
        match &self.0 {
            Repr::Small(n, d) => Q::wide(-i128::from(*n), u128::from(d.get())),
            Repr::Big(q) => Q::normalized(-q.as_ref()),
        }
    }
}
impl Neg for Q {
    type Output = Self;
    fn neg(self) -> Self {
        -&self
    }
}

macro_rules! binary {
    ($trait:ident, $method:ident, $op:ident, $inverse:literal) => {
        impl $trait<&Q> for &Q {
            type Output = Q;
            fn $method(self, rhs: &Q) -> Q {
                self.$op(rhs, $inverse)
            }
        }
        impl $trait<Q> for &Q {
            type Output = Q;
            fn $method(self, rhs: Q) -> Q {
                self.$op(&rhs, $inverse)
            }
        }
        impl $trait<&Q> for Q {
            type Output = Q;
            fn $method(self, rhs: &Q) -> Q {
                self.$op(rhs, $inverse)
            }
        }
        impl $trait<Q> for Q {
            type Output = Q;
            fn $method(self, rhs: Q) -> Q {
                self.$op(&rhs, $inverse)
            }
        }
    };
}
binary!(Add, add, sum, false);
binary!(Sub, sub, sum, true);
binary!(Mul, mul, product, false);
binary!(Div, div, product, true);
impl MulAssign for Q {
    fn mul_assign(&mut self, rhs: Q) {
        *self = &*self * rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::{DefaultHasher, Hash, Hasher};

    fn hash(value: &Q) -> u64 {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        h.finish()
    }

    fn check(value: Q, expected: BigRational) {
        let (n, d) = (expected.numer(), expected.denom());
        let short = n.to_i64().is_some() && d.to_u64().is_some();
        assert_eq!(matches!(value.0, Repr::Small(..)), short);
        assert_eq!(&*value.ratio(), &expected);
        assert_eq!(value.bits(), n.bits().max(d.bits()));
        let p = BigInt::from(Q::IMAGE_PRIME);
        assert_eq!(
            value.image_parts(),
            (
                n.mod_floor(&p).to_u64().unwrap(),
                d.mod_floor(&p).to_u64().unwrap()
            )
        );
        assert_eq!(
            value.factor_magnitudes(),
            (n.magnitude().to_u32(), d.to_u32())
        );
        assert_eq!(value.to_integer(), expected.to_integer());
        assert_eq!(value.to_string(), expected.to_string());
        // Reconstruct after switching signs and adding a common large factor.
        let scale = -(BigInt::one() << 137usize);
        let other = Q::new(n * &scale, d * &scale);
        assert_eq!(value, other);
        assert_eq!(value.cmp(&other), Ordering::Equal);
        assert_eq!(hash(&value), hash(&other));
    }

    #[test]
    fn rational_square_roots_across_representation_boundaries() {
        let large = (BigInt::one() << 165usize) + 59u32;
        for (n, d) in [
            (BigInt::zero(), 1.into()),
            (3_037_000_499u64.into(), 4_294_967_295u64.into()),
            (3_037_000_500u64.into(), 1.into()),
            (3.into(), 4_294_967_296u64.into()),
            (large.clone(), 7.into()),
            (7.into(), large),
        ] {
            let expected = BigRational::new(n, d);
            let square = &expected * &expected;
            let q = Q::new(square.numer().clone(), square.denom().clone());
            assert_eq!(
                q.component_bit_sum(),
                square.numer().bits() + square.denom().bits()
            );
            check(q.exact_square_root().unwrap(), expected);
            if !q.is_zero() {
                assert_eq!((-&q).exact_square_root(), None);
                assert_eq!((&q * Q::from_unsigned(2, 1)).exact_square_root(), None);
                assert_eq!((&q / Q::from_unsigned(3, 1)).exact_square_root(), None);
            }
        }
        assert_eq!(Q::from_integer(i64::MIN.into()).exact_square_root(), None);
    }

    #[test]
    fn boundary_operations_match_reduced_big_rationals() {
        let min = i128::from(i64::MIN);
        let max = i128::from(u64::MAX);
        let pairs = [
            (0, -1),
            (1, 2),
            (-3, 4),
            (2_147_483_647, 2_147_483_646),
            (-2_147_483_648, 2_147_483_647),
            (2_147_483_649, -2_147_483_648),
            (4_294_967_295, 4_294_967_296),
            (1, max),
            (min, 1),
            (-min, 1),
            (min, max),
            (min + 1, max - 1),
            (-min - 1, max - 2),
            (max, min),
            (1, max + 1),
            (-1, max + 1),
            (min - 1, 3),
            (i128::MIN, max),
            (i128::MAX, i128::MIN),
        ];
        for (a, b) in pairs {
            let x = Q::new(a.into(), b.into());
            let p = BigRational::new(a.into(), b.into());
            check(x.clone(), p.clone());
            check(-&x, -&p);
            check(x.floor(), p.floor());
            if !p.is_zero() {
                check(x.recip(), p.recip());
            }
            for (c, d) in pairs {
                let y = Q::new(c.into(), d.into());
                let r = BigRational::new(c.into(), d.into());
                if !p.is_zero() && !r.is_zero() {
                    let a = p.numer() * r.denom();
                    let c = r.numer() * p.denom();
                    check(
                        x.abs().period_lcm(&y.abs()),
                        BigRational::new(a.lcm(&c), p.denom() * r.denom()),
                    );
                }
                assert_eq!(x.cmp(&y), p.cmp(&r));
                assert_eq!(x == y, p == r);
                check(&x + &y, &p + &r);
                check(&x - &y, &p - &r);
                check(&x * &y, &p * &r);
                if !r.is_zero() {
                    check(&x / &y, &p / &r);
                }
            }
        }
    }

    #[test]
    fn integer_horner_stops_before_the_first_inexact_machine_step() {
        let num = |n: i64| Q::from_integer(n.into());
        let half = Q::from_unsigned(1, 2);
        let two = num(2);
        let coeffs = [num(1), num(2), num(3)];
        assert_eq!(two.integer_horner(&coeffs), Some((num(17), &coeffs[..0])));
        assert_eq!(half.integer_horner(&coeffs), None);
        let mixed = [num(1), half, num(2), num(3)];
        assert_eq!(two.integer_horner(&mixed), Some((num(8), &mixed[..2])));
        for (x, a, b) in [
            (2, i64::MAX, -1),
            (-1, i64::MIN, 0),
            (1, i64::MAX, 1),
            (1, i64::MIN, -1),
        ] {
            let pair = [num(b), num(a)];
            assert_eq!(num(x).integer_horner(&pair), Some((num(a), &pair[..1])));
        }
    }

    #[test]
    fn signed_sum_overflow_restarts_from_original_operands() {
        let m = i64::MIN;
        let d = u64::MAX;
        let x = Q::new(m.into(), d.into());
        let y = Q::new(m.into(), (d - 2).into());
        let p = BigRational::new(m.into(), d.into());
        let r = BigRational::new(m.into(), (d - 2).into());
        check(&x + &y, &p + &r);
        check(&x - -&y, &p + &r);
        let mut z = x.clone();
        for _ in 0..64 {
            z = &z + &y;
            assert!(matches!(z.0, Repr::Big(_)));
            z = &z - &y;
            assert!(matches!(z.0, Repr::Small(..)));
            assert_eq!(z, x);
        }
    }

    #[test]
    #[should_panic(expected = "zero denominator")]
    fn internal_constructor_rejects_a_zero_denominator() {
        Q::new(1.into(), 0.into());
    }
}
