use std::collections::BTreeMap;
mod cube;
mod signed_root;
use cube::CubeClass;
pub(crate) use signed_root::SignedRoot;

use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status};

// The square and fourth-root factors encode prime exponents modulo four.
// The independent cube-root factor encodes them modulo three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Basis {
    pub(crate) power: i32,
    pub(crate) radicand: u64,
    pub(crate) fourth: u64,
    pub(crate) cube: CubeClass,
}

impl Basis {
    pub const PI: Self = Self {
        power: 1,
        ..Self::ONE
    };
    pub const ONE: Self = Self {
        power: 0,
        radicand: 1,
        fourth: 1,
        cube: CubeClass::ONE,
    };
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Constant(pub BTreeMap<Basis, Q>);

pub(crate) enum Denesting {
    Exact(Constant),
    Outside(Constant, &'static str),
}

pub(crate) fn factor(
    mut n: u32,
    b: &mut Budget,
    mut visit: impl FnMut(u64, u32),
) -> Result<(), Fault> {
    let mut divisor = 2;
    while divisor <= n / divisor {
        b.charge(1)?;
        let mut exponent = 0;
        while n.is_multiple_of(divisor) {
            b.charge(1)?;
            n /= divisor;
            exponent += 1;
        }
        if exponent != 0 {
            visit(u64::from(divisor), exponent);
        }
        divisor = if divisor == 2 { 3 } else { divisor + 2 };
    }
    if n > 1 {
        visit(u64::from(n), 1);
    }
    Ok(())
}

fn square_parts(n: u32, b: &mut Budget) -> Result<(u64, u64), Fault> {
    let (mut outside, mut inside) = (1, 1);
    factor(n, b, |p, e| {
        outside *= p.pow(e / 2);
        if e % 2 != 0 {
            inside *= p;
        }
    })?;
    Ok((outside, inside))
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
        Ok(Self(BTreeMap::from([(Basis::PI, checked(Q::one(), b)?)])))
    }

    pub fn has_pi(&self) -> bool {
        self.0.keys().any(|basis| basis.power != 0)
    }

    pub fn has_fourth_root(&self) -> bool {
        self.0.keys().any(|basis| basis.fourth != 1)
    }

    pub fn has_cube_root(&self) -> bool {
        self.0.keys().any(|basis| !basis.cube.is_one())
    }

    // Each prime belongs to at most one side of a reduced rational.
    // Its d-th root is
    // representable precisely when 12*e/d is integral for every signed
    // prime exponent e. Use the existing basis for the real root.
    pub(crate) fn higher_root(q: Q, index: u32, b: &mut Budget) -> Result<Self, Fault> {
        if q.is_negative() && index.is_multiple_of(2) {
            return Err(Fault::new(
                Status::Inconclusive,
                "negative even root in the real domain",
            ));
        }
        if q.is_zero() {
            return Ok(Self::default());
        }
        let bound = || Fault::limit("radicand numerator or denominator exceeds 32 bits");
        let unsupported = || Fault::unsupported("root outside the supported radical basis");
        let (n, d) = q.factor_magnitudes();
        let (n, d) = (n.ok_or_else(bound)?, d.ok_or_else(bound)?);
        // Nonunit prime powers have at most bits - 1 factors.
        if n.max(d) > 1 && u64::from(index / num_integer::gcd(index, 12)) >= q.bits() {
            return Err(unsupported());
        }
        let mut basis = Basis::ONE;
        let (mut top, mut bottom) = (1u64, 1u64);
        for (v, sign) in [(n, 1i32), (d, -1)] {
            let mut exact = true;
            factor(v, b, |p, e| {
                if !(12 * e).is_multiple_of(index) {
                    exact = false;
                    return;
                }
                // In twelfths a cube contributes 4, a fourth 3 and a
                // square root 6. Remove the signed cube component mod 3.
                let twelfths = sign * ((12 * e / index) as i32);
                let cube = match twelfths.rem_euclid(3) {
                    1 => {
                        basis.cube.top *= p;
                        1
                    }
                    2 => {
                        basis.cube.bottom *= p;
                        -1
                    }
                    _ => 0,
                };
                let quarters = (twelfths - 4 * cube) / 3;
                let rest = quarters.rem_euclid(4);
                if rest >= 2 {
                    basis.radicand *= p;
                }
                if rest % 2 == 1 {
                    basis.fourth *= p;
                }
                // Each key and coefficient component divides n*d:
                // a prime contributes at most its original multiplicity.
                let outside = quarters.div_euclid(4);
                if outside < 0 {
                    bottom *= p.pow(outside.unsigned_abs());
                } else {
                    top *= p.pow(outside as u32);
                }
            })?;
            if !exact {
                return Err(unsupported());
            }
        }
        let coefficient = Q::from_unsigned(top, bottom);
        let coefficient = checked(
            if q.is_negative() {
                -coefficient
            } else {
                coefficient
            },
            b,
        )?;
        Ok(Self(BTreeMap::from([(basis, coefficient)])))
    }

    pub fn cube_root(q: Q, b: &mut Budget) -> Result<Self, Fault> {
        if q.is_zero() {
            return Ok(Self::default());
        }
        let bound = || Fault::limit("radicand numerator or denominator exceeds 32 bits");
        let (num, den) = q.factor_magnitudes();
        let (a, n) = CubeClass::decompose(num.ok_or_else(bound)?, b)?;
        let (c, d) = CubeClass::decompose(den.ok_or_else(bound)?, b)?;
        // The reduced numerator and denominator have disjoint prime factors.
        let cube = CubeClass {
            top: n.top * d.bottom,
            bottom: n.bottom * d.top,
        };
        let coefficient = Q::from_unsigned(a, c);
        let coefficient = checked(
            if q.is_negative() {
                -coefficient
            } else {
                coefficient
            },
            b,
        )?;
        Ok(Self(BTreeMap::from([(
            Basis { cube, ..Basis::ONE },
            coefficient,
        )])))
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
        Self::scaled_root(q, 1, 0, b)
    }

    pub fn nested_root(self, b: &mut Budget) -> Result<Self, Fault> {
        match self.reduce_square_root(b)? {
            Denesting::Exact(value) => Ok(value),
            Denesting::Outside(_, why) => Err(Fault::unsupported(why)),
        }
    }

    // Only a missing representation is recoverable. In particular, never
    // reinterpret a failed factorization or a resource fault as an atom.
    pub(crate) fn reduce_square_root(mut self, b: &mut Budget) -> Result<Denesting, Fault> {
        use Denesting::{Exact, Outside};
        let mut terms = self.0.iter();
        let Some((&basis, coefficient)) = terms.next() else {
            return Ok(Exact(Self::default()));
        };
        // A common even power of pi is positive. The rational factor
        // sorts before every other radical with the same pi exponent.
        if self.0.len() == 2 {
            if basis
                == (Basis {
                    power: basis.power,
                    ..Basis::ONE
                })
                && basis.power % 2 == 0
                && let Some((other, coeff)) = terms.next()
                && other.power == basis.power
                && other.fourth == 1
                && other.cube.is_one()
            {
                if let Some(value) =
                    Self::quadratic_root(coefficient, coeff, other.radicand, basis.power / 2, b)?
                {
                    return Ok(Exact(value));
                }
                return Ok(Outside(
                    self,
                    "nested square root requires a rational square norm",
                ));
            }
            return Ok(Outside(
                self,
                "expected a rational constant plus a single square root",
            ));
        }
        if self.0.len() != 1 || basis.power % 2 != 0 || basis.fourth != 1 || !basis.cube.is_one() {
            return Ok(Outside(
                self,
                "nested square root requires a rational multiple of one square root",
            ));
        }
        // sqrt(c * sqrt(d)) = sqrt(c) * fourth_root(d), for real c >= 0.
        let (_, coefficient) = self.0.pop_first().expect("one radical");
        Self::scaled_root(coefficient, basis.radicand, basis.power / 2, b).map(Exact)
    }

    /// Compute the principal root of a + c sqrt(d). If the rational norm
    /// is a square, split a into u >= v with 4uv = c²d. Then
    /// sqrt(u) + sign(c) sqrt(v) has the desired square and is nonnegative.
    fn quadratic_root(
        a: &Q,
        c: &Q,
        d: u64,
        power: i32,
        b: &mut Budget,
    ) -> Result<Option<Self>, Fault> {
        let negative = || {
            Fault::new(
                Status::Inconclusive,
                "negative square root in the real domain",
            )
        };
        if a.is_negative() && c.is_negative() {
            return Err(negative());
        }
        let aa = checked(a * a, b)?;
        let cc = checked(c * c, b)?;
        let square = checked(cc * Q::from_unsigned(d, 1), b)?;
        let norm = checked(aa - square, b)?;
        if (a.is_negative() && norm.is_positive()) || (c.is_negative() && norm.is_negative()) {
            return Err(negative());
        }
        // The inner square root is irrational and c is nonzero, so the
        // rational norm cannot vanish. A negative norm may still describe
        // a positive real radicand outside the supported basis.
        let Some(diff) = crate::algebra::exact_square_root(&norm, b)? else {
            return Ok(None);
        };
        let two = Q::from_unsigned(2, 1);
        let sum = checked(a + &diff, b)?;
        let difference = checked(a - &diff, b)?;
        let u = checked(sum / &two, b)?;
        let v = checked(difference / two, b)?;
        Self::scaled_root(u, 1, power, b)?
            .add(Self::scaled_root(v, 1, power, b)?, c.is_negative(), b)
            .map(Some)
    }

    /// pi^power times sqrt(q) times the positive fourth root of fourth.
    fn scaled_root(q: Q, fourth: u64, power: i32, b: &mut Budget) -> Result<Self, Fault> {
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
        let (num, den) = q.factor_magnitudes();
        let (a, m) = square_parts(num.ok_or_else(bound)?, b)?;
        let (c, n) = square_parts(den.ok_or_else(bound)?, b)?;
        // m and n are coprime because the input fraction was reduced.
        let coeff = checked(Q::from_unsigned(a, c * n), b)?;
        let basis = Basis {
            power,
            radicand: m * n,
            fourth,
            ..Basis::ONE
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
        use std::collections::btree_map::Entry;
        let full = self.0.len() == 32;
        match self.0.entry(key) {
            Entry::Occupied(mut entry) => {
                let sum = checked(q + std::mem::take(entry.get_mut()), b)?;
                if sum.is_zero() {
                    entry.remove();
                } else {
                    *entry.get_mut() = sum;
                }
            }
            Entry::Vacant(entry) => {
                let q = checked(q, b)?;
                if !q.is_zero() {
                    if full {
                        return Err(Fault::limit("exact constant exceeds 32 basis terms"));
                    }
                    entry.insert(q);
                }
            }
        }
        Ok(())
    }

    pub fn add(mut self, other: Self, subtract: bool, b: &mut Budget) -> Result<Self, Fault> {
        for (key, q) in other.0 {
            self.accumulate(key, if subtract { -q } else { q }, b)?;
        }
        Ok(self)
    }

    /// Matrix dot products and determinant expansions often add a single
    /// rational product. Avoid constructing a one-entry tree for it. Still
    /// check the intermediate coefficient and charge the original insertion.
    pub fn add_product(
        mut self,
        left: &Self,
        right: &Self,
        subtract: bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        if left.0.is_empty() || right.0.is_empty() {
            return Ok(self);
        }
        if left.0.len() == 1
            && right.0.len() == 1
            && let Some(a) = left.0.get(&Basis::ONE)
            && let Some(c) = right.0.get(&Basis::ONE)
        {
            let product = checked(a * c, b)?;
            b.charge(1)?;
            self.accumulate(Basis::ONE, if subtract { -product } else { product }, b)?;
            Ok(self)
        } else {
            self.add(left.mul(right, b)?, subtract, b)
        }
    }

    /// A rational scale leaves every radical and pi basis key intact.
    /// Keep the intermediate norm check of inverse_quadratic, and charge
    /// the same coefficient check and insertion as a generic product.
    pub fn scale_rational(mut self, q: Q, divide: bool, b: &mut Budget) -> Result<Self, Fault> {
        if q.is_zero() {
            return if divide {
                Err(Fault::new(Status::Inconclusive, "division by zero"))
            } else {
                Ok(Self::default())
            };
        }
        let scale = if divide {
            let norm = checked(&q * &q, b)?;
            checked(q / norm, b)?
        } else {
            q
        };
        for (key, coeff) in &mut self.0 {
            if key.power.unsigned_abs() as usize > b.limits.degree {
                return Err(Fault::limit("degree limit exceeded"));
            }
            *coeff = checked(&*coeff * &scale, b)?;
            b.charge(1)?;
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
                let mut coeff = a * c;
                if common != 1 {
                    coeff *= Q::from_unsigned(common, 1);
                }
                let cube = i.cube.product(j.cube, &mut coeff)?;
                let (radicand, fourth) = if i.fourth == 1 || j.fourth == 1 {
                    (square, i.fourth.max(j.fourth))
                } else {
                    let (carry, fourth) = combine(i.fourth, j.fourth)?;
                    let (integer, radicand) = combine(square, carry)?;
                    if integer != 1 {
                        coeff *= Q::from_unsigned(integer, 1);
                    }
                    (radicand, fourth)
                };
                out.accumulate(
                    Basis {
                        power,
                        radicand,
                        fourth,
                        cube,
                    },
                    checked(coeff, b)?,
                    b,
                )?;
            }
        }
        Ok(out)
    }

    pub fn inverse(self, b: &mut Budget) -> Result<Self, Fault> {
        if self.has_cube_root() {
            if self.0.len() > 2 {
                return Err(Fault::unsupported(
                    "radical denominator has more than two basis terms",
                ));
            }
            let mut terms = self.0.into_iter();
            let (key, coeff) = terms.next().expect("cube root term");
            let Some(second) = terms.next() else {
                // Inverting the cube class only swaps its coprime radicands.
                let (common, radicand) = combine(key.radicand, key.fourth)?;
                let scale = BigInt::from(key.radicand / common) * key.fourth;
                let reciprocal = checked(coeff.recip() / Q::from_integer(scale), b)?;
                let basis = Basis {
                    power: -key.power,
                    radicand,
                    fourth: key.fourth,
                    cube: CubeClass {
                        top: key.cube.bottom,
                        bottom: key.cube.top,
                    },
                };
                return Ok(Self(BTreeMap::from([(basis, reciprocal)])));
            };
            let a = Self(BTreeMap::from([(key, coeff)]));
            let b_term = Self(BTreeMap::from([second]));
            // (A+B)(A²-AB+B²) = A³+B³. Cubing a monomial eliminates its cube class.
            let a2 = a.mul(&a, b)?;
            let b2 = b_term.mul(&b_term, b)?;
            let norm = a2.mul(&a, b)?.add(b2.mul(&b_term, b)?, false, b)?;
            let multiplier = a2.add(a.mul(&b_term, b)?, true, b)?.add(b2, false, b)?;
            return multiplier.mul(&norm.inverse_without_cube(b)?, b);
        }
        self.inverse_without_cube(b)
    }

    fn inverse_without_cube(self, b: &mut Budget) -> Result<Self, Fault> {
        debug_assert!(!self.has_cube_root());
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
        let mut norm = checked(&*a * &*a * Q::from_unsigned(d.radicand, 1), b)?;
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
            norm = checked(
                norm - checked(&*c * &*c * Q::from_unsigned(e.radicand, 1), b)?,
                b,
            )?;
            *c = -std::mem::take(c);
        }
        // Distinct square-free keys cannot have a rational square ratio.
        if d.power == 0 {
            for coeff in self.0.values_mut() {
                *coeff = checked(std::mem::take(coeff) / &norm, b)?;
            }
            return Ok(self);
        }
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

#[test]
fn rational_scaling_preserves_generic_products_and_limits() {
    let radical = Constant(BTreeMap::from([
        (
            Basis {
                radicand: 2,
                ..Basis::ONE
            },
            Q::from_unsigned(3, 5),
        ),
        (Basis::PI, -Q::one()),
    ]));
    for scale in [Q::zero(), -Q::one(), Q::from_unsigned(7, 3)] {
        for divide in [false, true] {
            for work in 0..=7 {
                for (degree, bits) in [(0, 32), (1, 4), (1, 32)] {
                    let limits = crate::Limits {
                        degree,
                        bits,
                        work,
                        ..Default::default()
                    };
                    let mut fast = Budget::new(&limits, None);
                    let mut general = Budget::new(&limits, None);
                    let actual = radical
                        .clone()
                        .scale_rational(scale.clone(), divide, &mut fast);
                    let c = Constant::rational(scale.clone());
                    let factor = if divide {
                        c.inverse(&mut general)
                    } else {
                        Ok(c)
                    };
                    let expected = factor.and_then(|f| radical.mul(&f, &mut general));
                    let error = |e: Fault| (e.status, e.detail, e.offset);
                    assert_eq!(actual.map_err(error), expected.map_err(error));
                    assert_eq!(fast.remaining_work(), general.remaining_work());
                }
            }
        }
    }
}
