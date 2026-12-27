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
            let q = num_rational::Ratio::new(
                term.numer() * pivot.denom(),
                term.denom() * pivot.numer(),
            );
            row.insert(powers, Q::new((*q.numer()).into(), (*q.denom()).into()));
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
                *q = quotient(q, &pivot, b)?;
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
        let mut row = vec![Q::zero(); dimension + 1];
        for (powers, coefficient) in self.0 {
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
        Ok(row)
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
        let mut out = Self::constant(checked(Q::one(), b)?);
        while n != 0 {
            b.charge(1)?;
            if n & 1 != 0 {
                out = out.mul(&self, b)?;
            }
            n >>= 1;
            if n != 0 {
                self = self.mul(&self, b)?;
            }
        }
        Ok(out)
    }
}
