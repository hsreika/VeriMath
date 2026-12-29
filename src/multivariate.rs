mod base_exp;
pub(crate) use base_exp::BaseExp;
mod conic;
pub(crate) use conic::{Conic, Locus};
mod exact;
mod fraction;
pub(crate) use fraction::Fraction;
mod waves;
pub(crate) use waves::{WaveKind, Waves};

use std::collections::BTreeMap;

use num_traits::{One, Zero};

use crate::algebra::{Q, checked, product, quotient};
use crate::assignments::Fields;
use crate::term::Arithmetic;
use crate::{Budget, Fault, Status};

const VARIABLES: usize = 8;
const TERM_LIMIT: usize = 1024;
type Powers = [u8; VARIABLES];
const CONSTANT: Powers = [0; VARIABLES];

fn product_powers(left: &Powers, right: &Powers, b: &Budget) -> Result<Powers, Fault> {
    let mut powers = CONSTANT;
    let mut degree = 0usize;
    for (i, power) in powers.iter_mut().enumerate() {
        degree += usize::from(left[i]) + usize::from(right[i]);
        if degree > b.limits.degree {
            return Err(Fault::limit("total polynomial degree limit exceeded"));
        }
        *power = left[i] + right[i];
    }
    Ok(powers)
}

pub(crate) fn declarations(names: &str) -> Result<Fields, &'static str> {
    let fields = Fields::parse(names)
        .map_err(|_| "expected distinct, comma-separated polynomial variable names")?;
    if fields.len() > VARIABLES {
        return Err("declare at most eight polynomial variables");
    }
    for name in names.split(',').map(str::trim) {
        if !(name.bytes().all(|c| c.is_ascii_lowercase())
            || name
                .parse::<char>()
                .ok()
                .and_then(crate::variable::greek)
                .is_some())
            || matches!(name, "e" | "cbrt" | "log" | "ln" | "exp" | "and")
        {
            return Err(
                "use lowercase names or supported Greek letters and avoid reserved mathematical names",
            );
        }
    }
    Ok(fields)
}

/// Nonzero rational coefficients indexed by the powers of the sorted generators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Polynomial(BTreeMap<Powers, Q>);

/// Residual of an equation over all declared real variables. Nonzero
/// rational rescaling preserves the zero set, including the empty set.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Equation {
    pub residual: Polynomial,
    pub affine: bool,
}

impl Equation {
    /// For the automatic x,y grammar, compare the residual with
    /// y - graph(x) up to a nonzero rational factor. No other monomial,
    /// missing coefficient, or extra coordinate can be discarded.
    pub(crate) fn matches_graph(
        &self,
        graph: &crate::algebra::Poly,
        b: &mut Budget,
    ) -> Result<bool, Fault> {
        let mut y = CONSTANT;
        y[1] = 1;
        let Some(scale) = self.residual.0.get(&y) else {
            return Ok(false);
        };
        b.charge(1 + self.residual.len() as u64 + graph.0.len() as u64)?;
        let mut matched = 0;
        for (powers, q) in &self.residual.0 {
            if *powers == y {
                continue;
            }
            if powers[1..].iter().any(|&power| power != 0) {
                return Ok(false);
            }
            let Some(coefficient) = graph.0.get(usize::from(powers[0])) else {
                return Ok(false);
            };
            if q != &-product(scale, coefficient, b)? {
                return Ok(false);
            }
            matched += 1;
        }
        Ok(matched == graph.0.iter().filter(|q| !q.is_zero()).count())
    }

    // Same pivot order as the sparse polynomial (constant, y, x).
    // The lexer shortcut supplies at most nine decimal digits per factor,
    // so each product of two factors fits in a signed 64-bit word.
    pub(crate) fn flat_line(terms: [num_rational::Ratio<i64>; 3]) -> Self {
        let pivot = if terms[2].is_zero() {
            terms[1]
        } else {
            terms[2]
        };
        let mut row = BTreeMap::new();
        for (index, term) in terms.into_iter().enumerate() {
            if term.is_zero() {
                continue;
            }
            let mut powers = CONSTANT;
            if index < 2 {
                powers[index] = 1;
            }
            // Normalize the signed cross-products once in the small
            // rational representation. Both denominators are nonzero.
            let n = term.numer() * pivot.denom();
            let d = term.denom() * pivot.numer();
            let q = Q::from_unsigned(n.unsigned_abs(), d.unsigned_abs());
            row.insert(powers, if (n < 0) != (d < 0) { -q } else { q });
        }
        Self {
            residual: Polynomial(row),
            affine: true,
        }
    }

    /// A line through a fixed point with a prescribed direction is unique.
    /// Compare the normals without dividing by a slope or sampling points.
    pub(crate) fn verifies_line_through(
        &self,
        given: &Self,
        point: [i32; 2],
        perpendicular: bool,
        budget: &mut Budget,
    ) -> Result<bool, Fault> {
        if !self.affine || !given.affine || self == given {
            return Ok(false);
        }
        fn normal(e: &Equation) -> [Option<&Q>; 2] {
            [0, 1].map(|axis| {
                let mut powers = CONSTANT;
                powers[axis] = 1;
                e.residual.0.get(&powers)
            })
        }
        let ([Some(a), Some(b)], [Some(c), Some(d)]) = (normal(self), normal(given)) else {
            return Ok(false);
        };
        let direction = if perpendicular {
            product(a, c, budget)? == -product(b, d, budget)?
        } else {
            product(a, d, budget)? == product(b, c, budget)?
        };
        if !direction {
            return Ok(false);
        }
        let [x, y] = point.map(|n| Q::from_integer(n.into()));
        let ax = product(a, &checked(x, budget)?, budget)?;
        let by = product(b, &checked(y, budget)?, budget)?;
        let constant = self.residual.0.get(&CONSTANT).cloned().unwrap_or_default();
        Ok(checked(ax + by, budget)? == -constant)
    }

    /// A necessary coefficient pattern for a heading in a worked x,y
    /// derivation. This does not classify the locus or assert existence.
    pub fn coordinate_heading(&self) -> Option<&'static str> {
        if self.affine {
            return Some("line");
        }
        let mut squares = [None; 2];
        for (powers, coefficient) in &self.residual.0 {
            match (powers[0], powers[1]) {
                (0, 0) | (1, 0) | (0, 1) => {}
                (2, 0) => squares[0] = Some(coefficient),
                (0, 2) => squares[1] = Some(coefficient),
                _ => return None,
            }
        }
        match squares {
            [Some(a), Some(b)] if a == b => Some("circle"),
            [Some(a), Some(b)] if a.is_positive() == b.is_positive() => Some("ellipse"),
            [Some(_), Some(_)] => Some("hyperbola"),
            [Some(_), None] | [None, Some(_)] => Some("parabola"),
            _ => None,
        }
    }

    /// Automatic coordinate equations must retain every inferred symbol.
    pub fn uses_coordinates(&self, count: usize) -> bool {
        (0..count).all(|i| self.residual.0.keys().any(|powers| powers[i] != 0))
    }
}

impl Polynomial {
    /// The automatic polynomial grammar has exactly one generator. Its
    /// index is zero in the sparse representation, regardless of spelling.
    pub(crate) fn from_dense(p: &crate::algebra::Poly, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1 + p.0.len() as u64)?;
        let mut terms = BTreeMap::new();
        for (i, c) in p.0.iter().enumerate() {
            if !c.is_zero() {
                let mut powers = CONSTANT;
                powers[0] = u8::try_from(i)
                    .map_err(|_| Fault::limit("polynomial degree limit exceeded"))?;
                terms.insert(powers, c.clone());
            }
        }
        Ok(Self(terms))
    }

    pub(crate) fn univariate(&self, b: &mut Budget) -> Result<crate::algebra::Poly, Fault> {
        self.univariate_on_axis(0, b)
    }

    fn univariate_on_axis(
        &self,
        axis: usize,
        b: &mut Budget,
    ) -> Result<crate::algebra::Poly, Fault> {
        let mut coefficients = Vec::new();
        for (powers, q) in &self.0 {
            if powers.iter().enumerate().any(|(i, &n)| i != axis && n != 0) {
                return Err(Fault::unsupported("expected one polynomial parameter"));
            }
            let i = usize::from(powers[axis]);
            b.charge((i + 1 - coefficients.len()) as u64)?;
            coefficients.resize(i + 1, Q::zero());
            coefficients[i] = q.clone();
        }
        Ok(crate::algebra::Poly::normalize(coefficients))
    }

    pub(crate) fn nth_derivative(
        &self,
        axis: usize,
        order: usize,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut out = Self(BTreeMap::new());
        b.charge(self.len() as u64)?;
        for (key, q) in &self.0 {
            let mut powers = *key;
            let n = usize::from(powers[axis]);
            if n >= order {
                powers[axis] = (n - order) as u8;
                out.accumulate(powers, crate::algebra::differentiated(q, n, order, b)?, b)?;
            }
        }
        Ok(out)
    }

    pub(crate) fn integral(
        self,
        axis: usize,
        lower: Q,
        upper: Q,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let n = self
            .0
            .keys()
            .map(|p| usize::from(p[axis]))
            .max()
            .map_or(0, |d| d + 1);
        let factors = crate::algebra::moments(n, lower, upper, b)?;
        let mut out = Self(BTreeMap::new());
        for (mut powers, q) in self.0 {
            let degree = std::mem::take(&mut powers[axis]);
            let term = product(&q, &factors[usize::from(degree)], b)?;
            if !term.is_zero() {
                out.accumulate(powers, term, b)?;
            }
        }
        Ok(out)
    }

    pub fn equation(self, rhs: Self, b: &mut Budget) -> Result<Equation, Fault> {
        let mut residual = self.calculate(Arithmetic::Subtract, rhs, b)?;
        let mut affine = true;
        if let Some((_, pivot)) = residual.0.first_key_value() {
            let pivot = pivot.clone();
            for (powers, q) in &mut residual.0 {
                affine &= powers.iter().copied().map(u16::from).sum::<u16>() <= 1;
                *q = if pivot.is_one() {
                    checked(q.clone(), b)?
                } else if !pivot.is_zero() && *q == pivot {
                    checked(Q::one(), b)?
                } else {
                    quotient(q, &pivot, b)?
                };
            }
        }
        Ok(Equation { residual, affine })
    }

    pub fn constant(q: Q) -> Self {
        if q.is_zero() {
            Self(BTreeMap::new())
        } else {
            Self(BTreeMap::from([(CONSTANT, q)]))
        }
    }

    pub(crate) fn into_linear_row(self, dimension: usize) -> Result<Vec<Q>, Fault> {
        Self::linear_row(self.0, vec![Q::zero(); dimension + 1])
    }

    // Checking a property of an existing plane equation needs just its
    // three coefficients, without cloning the sparse polynomial.
    pub(crate) fn plane_row(&self) -> Result<[Q; 3], Fault> {
        Self::linear_row(
            self.0.iter().map(|(p, q)| (*p, q.clone())),
            [Q::zero(), Q::zero(), Q::zero()],
        )
    }

    fn linear_row<R: AsMut<[Q]>>(
        terms: impl IntoIterator<Item = (Powers, Q)>,
        mut result: R,
    ) -> Result<R, Fault> {
        let row = result.as_mut();
        let dimension = row.len() - 1;
        for (powers, coefficient) in terms {
            if powers == CONSTANT {
                row[dimension] = -coefficient;
                continue;
            }
            let mut nonzero = powers.iter().enumerate().filter(|(_, power)| **power != 0);
            match (nonzero.next(), nonzero.next()) {
                (Some((i, 1)), None) if i < dimension => row[i] = coefficient,
                _ => {
                    return Err(Fault::unsupported(
                        "system equations must be affine in the declared fields",
                    ));
                }
            }
        }
        Ok(result)
    }

    pub fn variable(index: usize, b: &mut Budget) -> Result<Self, Fault> {
        if b.limits.degree == 0 {
            return Err(Fault::limit("degree limit exceeded"));
        }
        let mut powers = CONSTANT;
        powers[index] = 1;
        Ok(Self(BTreeMap::from([(powers, checked(Q::one(), b)?)])))
    }

    pub(crate) fn into_terms(self) -> impl Iterator<Item = (Powers, Q)> {
        self.0.into_iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn neg(mut self) -> Self {
        for q in self.0.values_mut() {
            *q = -std::mem::take(q);
        }
        self
    }

    fn accumulate(&mut self, powers: Powers, q: Q, b: &mut Budget) -> Result<(), Fault> {
        use std::collections::btree_map::Entry;
        let full = self.len() >= TERM_LIMIT;
        match self.0.entry(powers) {
            Entry::Occupied(mut slot) => {
                let sum = checked(slot.get() + q, b)?;
                if sum.is_zero() {
                    slot.remove();
                } else {
                    slot.insert(sum);
                }
            }
            Entry::Vacant(slot) => {
                b.charge(1)?;
                if full {
                    return Err(Fault::limit("polynomial term limit exceeded"));
                }
                slot.insert(q);
            }
        }
        Ok(())
    }

    fn mul(&self, rhs: &Self, b: &mut Budget) -> Result<Self, Fault> {
        let mut out = Self(BTreeMap::new());
        for (left, a) in &self.0 {
            for (right, c) in &rhs.0 {
                let powers = product_powers(left, right, b)?;
                let q = product(a, c, b)?;
                out.accumulate(powers, q, b)?;
            }
        }
        Ok(out)
    }

    // A numeric right operand does not need its own sparse map. A
    // nonzero scale preserves the monomials and visits every term in
    // the same order as a one-term product, including the insertion cost.
    pub(super) fn with_scalar(
        mut self,
        op: Arithmetic,
        q: Q,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        use Arithmetic::*;
        match op {
            Add | Subtract if !q.is_zero() => {
                self.accumulate(CONSTANT, if matches!(op, Subtract) { -q } else { q }, b)?
            }
            Add | Subtract => {}
            Multiply if q.is_zero() => return Ok(Self::constant(q)),
            Multiply if self.len() > TERM_LIMIT => return self.mul(&Self::constant(q), b),
            Multiply => {
                for (powers, value) in &mut self.0 {
                    product_powers(powers, &CONSTANT, b)?;
                    *value = product(value, &q, b)?;
                    b.charge(1)?;
                }
            }
            Divide => {
                if q.is_zero() {
                    return Err(Fault::new(Status::Inconclusive, "division by zero"));
                }
                for value in self.0.values_mut() {
                    *value = quotient(value, &q, b)?;
                }
            }
        }
        Ok(self)
    }

    pub fn calculate(mut self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        match op {
            Arithmetic::Add | Arithmetic::Subtract => {
                for (powers, q) in rhs.0 {
                    self.accumulate(
                        powers,
                        if matches!(op, Arithmetic::Subtract) {
                            -q
                        } else {
                            q
                        },
                        b,
                    )?;
                }
            }
            Arithmetic::Multiply => return self.mul(&rhs, b),
            Arithmetic::Divide => {
                if rhs.0.is_empty() {
                    return Err(Fault::new(Status::Inconclusive, "division by zero"));
                }
                let divisor =
                    rhs.0
                        .get(&CONSTANT)
                        .filter(|_| rhs.len() == 1)
                        .ok_or(Fault::unsupported(
                            "polynomial division requires a nonzero constant denominator",
                        ))?;
                for q in self.0.values_mut() {
                    *q = quotient(q, divisor, b)?;
                }
            }
        }
        Ok(self)
    }

    pub fn pow(mut self, mut n: u32, b: &mut Budget) -> Result<Self, Fault> {
        let one = checked(Q::one(), b)?;
        if n == 0 {
            return Ok(Self::constant(one));
        }

        // The first selected factor becomes the accumulator. Squaring
        // checks every resulting monomial and coefficient on the way.
        let original_factor = n & 1 != 0;
        while n & 1 == 0 {
            b.charge(1)?;
            self = self.mul(&self, b)?;
            n >>= 1;
        }
        b.charge(1)?;
        // Multiplication by one has no collisions. Charge one product
        // and one insertion per term. For an unchecked input, retain
        // the original operation and its diagnostic order.
        if original_factor
            && (self.len() > TERM_LIMIT
                || self.0.iter().any(|(powers, q)| {
                    powers.iter().copied().map(usize::from).sum::<usize>() > b.limits.degree
                        || q.bits() > b.limits.bits
                }))
        {
            self = Self::constant(one).mul(&self, b)?;
        } else if !self.0.is_empty() {
            b.charge(2 * self.len() as u64)?;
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
fn sparse_powers_retain_the_work_of_the_first_selected_product() {
    use crate::Limits;
    let default = Limits::default();
    let b = &mut Budget::new(&default, None);
    let x = Polynomial::variable(0, b).unwrap();
    let y = Polynomial::variable(1, b).unwrap();
    let base = x.calculate(Arithmetic::Subtract, y, b).unwrap();
    let unit = Polynomial::constant(Q::one());
    let mut expected = unit;
    for exponent in 0..=16 {
        // Every (x-y)^d has d+1 nonzero terms. Each pair contributes
        // a product and an accumulation, even when two powers coincide.
        let (mut acc, mut factor, mut n, mut cost) = (0u64, 1u64, exponent, 1u64);
        while n != 0 {
            cost += 1;
            if n & 1 != 0 {
                cost += 2 * (acc + 1) * (factor + 1);
                acc += factor;
            }
            n >>= 1;
            if n != 0 {
                cost += 2 * (factor + 1).pow(2);
                factor *= 2;
            }
        }
        let run = |work| {
            let limits = Limits {
                work,
                ..Limits::default()
            };
            base.clone().pow(exponent, &mut Budget::new(&limits, None))
        };
        assert_eq!(run(cost).unwrap(), expected);
        assert_eq!(run(cost - 1).unwrap_err().detail, "work budget exceeded");
        expected = expected.mul(&base, b).unwrap();
    }
}

#[test]
fn sparse_scaling_charges_each_product_and_insertion() {
    use crate::Limits;
    let mut xy = CONSTANT;
    xy[0] = 1;
    xy[1] = 1;
    let p = Polynomial(BTreeMap::from([(CONSTANT, -Q::one()), (xy, Q::one())]));
    for q in [Q::zero(), Q::from_unsigned(17, 3)] {
        for (degree, bits, work) in [(1, 5, 4), (2, 4, 4), (2, 5, 3), (2, 5, 5)] {
            let limits = Limits {
                degree,
                bits,
                work,
                ..Limits::default()
            };
            let mut normal = Budget::new(&limits, None);
            let mut scaled = Budget::new(&limits, None);
            let error = |f: Fault| (f.status, f.detail);
            assert_eq!(
                p.mul(&Polynomial::constant(q.clone()), &mut normal)
                    .map_err(error),
                p.clone()
                    .with_scalar(Arithmetic::Multiply, q.clone(), &mut scaled)
                    .map_err(error)
            );
            assert_eq!(normal.remaining_work(), scaled.remaining_work());
        }
    }
}

#[test]
fn sparse_identity_checks_untrusted_coefficients_degrees_and_empty_products() {
    use crate::Limits;
    let run = |base: Polynomial, work, degree, bits| {
        let limits = Limits {
            work,
            degree,
            bits,
            ..Limits::default()
        };
        base.pow(1, &mut Budget::new(&limits, None))
    };
    let zero = Polynomial::constant(Q::zero());
    assert_eq!(run(zero.clone(), 2, 1, 1).unwrap(), zero);
    let mut powers = CONSTANT;
    powers[0] = 1;
    powers[1] = 2;
    let term = Polynomial(BTreeMap::from([(powers, Q::from_unsigned(8, 1))]));
    assert_eq!(
        run(term.clone(), 2, 2, 1).unwrap_err().detail,
        "total polynomial degree limit exceeded"
    );
    assert_eq!(
        run(term.clone(), 2, 3, 1).unwrap_err().detail,
        "work budget exceeded"
    );
    assert_eq!(
        run(term.clone(), 3, 3, 3).unwrap_err().detail,
        "coefficient bit limit exceeded"
    );
    assert_eq!(run(term.clone(), 4, 3, 4).unwrap(), term);
}

#[test]
fn borrowed_plane_coefficients_match_owned_affine_rows() {
    use crate::Limits;
    let limits = Limits::default();
    let b = &mut Budget::new(&limits, None);
    let x = Polynomial::variable(0, b).unwrap();
    let y = Polynomial::variable(1, b).unwrap();
    let z = Polynomial::variable(2, b).unwrap();
    let big = Q::new(num_bigint::BigInt::one() << 98usize, 3.into());
    let line = x
        .clone()
        .calculate(Arithmetic::Subtract, y.clone(), b)
        .unwrap()
        .calculate(Arithmetic::Add, Polynomial::constant(big.clone()), b)
        .unwrap();
    let expected = [Q::one(), -Q::one(), -big];
    assert_eq!(line.plane_row().unwrap(), expected);
    for p in [line, x.clone(), y, Polynomial::constant(Q::zero())] {
        assert_eq!(
            p.plane_row().unwrap().as_slice(),
            p.clone().into_linear_row(2).unwrap()
        );
    }
    for p in [z, x.pow(2, b).unwrap()] {
        assert_eq!(
            p.plane_row().unwrap_err().detail,
            p.into_linear_row(2).unwrap_err().detail
        );
    }
}
