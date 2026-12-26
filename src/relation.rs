use std::collections::BTreeMap;
mod point;
mod roots;
pub(crate) use point::Point;

use num_traits::Zero;

use crate::algebra::{Poly, Q, checked};
use crate::rational_function::RationalFunction;
use crate::term::{Arithmetic, Term};
use crate::{Budget, Fault};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Op {
    fn reversed(self) -> Self {
        match self {
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
            other => other,
        }
    }

    pub(crate) fn holds(self, sign: i8) -> bool {
        match self {
            Self::Eq => sign == 0,
            Self::Ne => sign != 0,
            Self::Lt => sign < 0,
            Self::Le => sign <= 0,
            Self::Gt => sign > 0,
            Self::Ge => sign >= 0,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Boundary {
    point: Point,
    included: bool,
    right_included: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Solution {
    left_included: bool,
    boundaries: Vec<Boundary>,
}

/// An exact point in the symmetric difference of two real solution sets.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MembershipWitness {
    pub variable: char,
    /// Reduced rational, written as an integer or a numerator/denominator pair.
    pub value: String,
    pub in_expected: bool,
    pub in_actual: bool,
}

impl MembershipWitness {
    fn new(variable: char, point: &Q, in_expected: bool) -> Self {
        Self {
            variable,
            value: point.to_string(),
            in_expected,
            in_actual: !in_expected,
        }
    }
}

impl std::fmt::Display for MembershipWitness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let side = if self.in_expected {
            "expected"
        } else {
            "submitted"
        };
        write!(
            f,
            "{} = {} belongs only to the {side} solution set",
            self.variable, self.value
        )
    }
}

// On a boundary, read the point and right-hand cell before advancing this side.
// A boundary supplied only by the other set leaves this side constant.
fn membership_at(edges: &mut &[Boundary], point: Option<&Point>, left: bool) -> (bool, bool) {
    if let Some((edge, rest)) = edges.split_first()
        && Some(&edge.point) == point
    {
        *edges = rest;
        (edge.included, edge.right_included)
    } else {
        (left, left)
    }
}

fn interior_point(lower: Option<&Q>, upper: Option<&Q>) -> Q {
    if lower.is_none_or(|v| v.is_negative()) && upper.is_none_or(|v| v.is_positive()) {
        return Q::zero();
    }
    match (lower, upper) {
        // The mediant is strictly inside for ordered fractions with positive denominators.
        (Some(lo), Some(hi)) => {
            let (lo, hi) = (lo.ratio(), hi.ratio());
            Q::new(lo.numer() + hi.numer(), lo.denom() + hi.denom())
        }
        (Some(lo), None) => Q::from_integer(lo.ratio().floor().to_integer() + 1),
        (None, Some(hi)) => Q::from_integer(hi.ratio().ceil().to_integer() - 1),
        (None, None) => Q::zero(),
    }
}

fn rational_between(
    lower: Option<&Point>,
    upper: Option<&Point>,
    b: &mut Budget,
) -> Result<Option<Q>, Fault> {
    let mut precision = 0;
    loop {
        let lo = lower.map(|p| p.bound(true, precision, b)).transpose()?;
        let hi = upper.map(|p| p.bound(false, precision, b)).transpose()?;
        if lo.as_deref().zip(hi.as_deref()).is_none_or(|(a, c)| a < c) {
            let q = interior_point(lo.as_deref(), hi.as_deref());
            return Ok((q.bits() <= b.limits.bits).then_some(q));
        }
        if precision == b.limits.bits {
            return Ok(None);
        }
        precision = (2 * precision).max(8).min(b.limits.bits);
    }
}

impl Solution {
    pub fn size(&self) -> usize {
        1 + self.boundaries.len()
    }

    /// Membership is constant between adjacent boundaries; at a boundary the
    /// included flag also distinguishes open endpoints and isolated points.
    pub(crate) fn contains(&self, point: &Point, budget: &mut Budget) -> Result<bool, Fault> {
        budget.charge(1 + self.size().ilog2() as u64)?;
        Ok(
            match self
                .boundaries
                .binary_search_by(|edge| edge.point.cmp(point))
            {
                Ok(i) => self.boundaries[i].included,
                Err(0) => self.left_included,
                Err(i) => self.boundaries[i - 1].right_included,
            },
        )
    }

    /// Find one rational where the two canonical membership functions disagree.
    pub(crate) fn distinguish(
        &self,
        other: &Self,
        variable: char,
        budget: &mut Budget,
    ) -> Result<Option<MembershipWitness>, Fault> {
        let (mut expected_edges, mut actual_edges) =
            (self.boundaries.as_slice(), other.boundaries.as_slice());
        let (mut expected_left, mut actual_left) = (self.left_included, other.left_included);
        let mut lower = None;
        loop {
            budget.charge(1)?;
            let next = match (expected_edges.first(), actual_edges.first()) {
                (Some(p), Some(q)) => Some((&p.point).min(&q.point)),
                (Some(p), None) | (None, Some(p)) => Some(&p.point),
                (None, None) => None,
            };
            let (expected_at, expected_right) =
                membership_at(&mut expected_edges, next, expected_left);
            let (actual_at, actual_right) = membership_at(&mut actual_edges, next, actual_left);
            if let Some(Point::Rational(point)) = next
                && expected_at != actual_at
            {
                return Ok(Some(MembershipWitness::new(variable, point, expected_at)));
            }
            if expected_left != actual_left
                && let Some(point) = rational_between(lower, next, budget)?
            {
                return Ok(Some(MembershipWitness::new(
                    variable,
                    &point,
                    expected_left,
                )));
            }
            if next.is_none() {
                return Ok(None);
            }
            lower = next;
            (expected_left, actual_left) = (expected_right, actual_right);
        }
    }

    fn from_counts(
        initial: i32,
        changes: Changes,
        contains: impl Fn(i32) -> bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut count = initial;
        let mut boundaries = Vec::new();
        for (point, change) in changes.map {
            b.charge(1)?;
            let left_included = contains(count);
            let included = contains(count + change.at);
            count += change.after;
            let right_included = contains(count);
            if included != left_included || right_included != left_included {
                boundaries.push(Boundary {
                    point,
                    included,
                    right_included,
                });
            }
        }
        Ok(Self {
            left_included: contains(initial),
            boundaries,
        })
    }
}

#[derive(Default)]
struct Change {
    at: i32,
    after: i32,
}

#[derive(Default)]
struct Changes {
    map: BTreeMap<Point, Change>,
    has_irrational: bool,
}

impl Changes {
    fn event(&mut self, point: Point, b: &mut Budget) -> Result<&mut Change, Fault> {
        self.has_irrational |= matches!(point, Point::Irrational(_));
        if self.has_irrational {
            // A tree search uses logarithmically many comparisons. Each costs
            // a fixed number of rational operations on bounded coefficients.
            b.charge(8 * u64::from(self.map.len().max(1).ilog2() + 1))?;
        }
        Ok(self.map.entry(point).or_default())
    }
}

/// Roots occur with multiplicity. The sweep flips sign at a simple root
/// and flips twice at a double root, where only the point itself is zero.
fn quadratic_roots(
    a: &Q,
    linear: &Q,
    constant: &Q,
    b: &mut Budget,
) -> Result<Option<[Point; 2]>, Fault> {
    let linear_squared = checked(linear * linear, b)?;
    let product = checked(a * constant, b)?;
    let four_ac = checked(product * Q::from_integer(4.into()), b)?;
    let discriminant = checked(linear_squared - four_ac, b)?;
    if discriminant.is_negative() {
        return Ok(None);
    }
    let twice_a = checked(a * Q::from_integer(2.into()), b)?;
    if discriminant.is_zero() {
        let root = checked(-linear / twice_a, b)?;
        return Ok(Some([Point::Rational(root.clone()), Point::Rational(root)]));
    }
    // The discriminant is reduced. Its square root is rational exactly
    // when its numerator and denominator are both perfect squares.
    let fraction = discriminant.ratio();
    b.charge(fraction.numer().bits() + fraction.denom().bits())?;
    let numerator = fraction.numer().sqrt();
    let denominator = fraction.denom().sqrt();
    if &numerator * &numerator != *fraction.numer()
        || &denominator * &denominator != *fraction.denom()
    {
        let center = checked(-linear / &twice_a, b)?;
        let square = checked(discriminant / (&twice_a * &twice_a), b)?;
        return Ok(Some([
            Point::irrational(center.clone(), square.clone(), false),
            Point::irrational(center, square, true),
        ]));
    }
    let radical = Q::new(numerator, denominator);
    let minus = checked(-linear - &radical, b)?;
    let plus = checked(-linear + radical, b)?;
    Ok(Some([
        Point::Rational(checked(minus / &twice_a, b)?),
        Point::Rational(checked(plus / twice_a, b)?),
    ]))
}

/// Count covering intervals on each open segment and at each finite endpoint.
#[derive(Default)]
pub(crate) struct IntervalUnion {
    left_count: i32,
    changes: Changes,
}

impl IntervalUnion {
    pub fn insert(
        &mut self,
        lower: Option<Point>,
        upper: Option<Point>,
        lower_closed: bool,
        upper_closed: bool,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        b.charge(2)?;
        if let (Some(lo), Some(hi)) = (&lower, &upper) {
            match lo.cmp(hi) {
                std::cmp::Ordering::Greater => {
                    return Err(Fault::new(
                        crate::Status::Inconclusive,
                        "interval endpoints are reversed",
                    ));
                }
                std::cmp::Ordering::Equal => {
                    if lower_closed && upper_closed {
                        self.changes.event(lo.clone(), b)?.at += 1;
                    }
                    return Ok(());
                }
                std::cmp::Ordering::Less => {}
            }
        }
        if let Some(lo) = lower {
            let change = self.changes.event(lo, b)?;
            change.at += i32::from(lower_closed);
            change.after += 1;
        } else {
            self.left_count += 1;
        }
        if let Some(hi) = upper {
            let change = self.changes.event(hi, b)?;
            change.at -= i32::from(!upper_closed);
            change.after -= 1;
        }
        Ok(())
    }

    pub fn finish(self, b: &mut Budget) -> Result<Solution, Fault> {
        Solution::from_counts(self.left_count, self.changes, |n| n > 0, b)
    }
}

/// Sum changes in the number of false links. Both deltas at a root are
/// relative to the open interval on its left. A point satisfies the whole
/// chain when its count is zero. The token limit bounds all counts.
#[derive(Default)]
pub(crate) struct Conjunction {
    left_failures: i32,
    changes: Changes,
}

impl Conjunction {
    pub fn intersect(
        &mut self,
        lhs: Term,
        op: Op,
        rhs: &Term,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        use Term::{Magnitude, Polynomial};
        match (lhs, rhs) {
            (Term::Waves(_), _) | (_, Term::Waves(_)) => Err(Fault::unsupported(
                "elementary function relations require a solution set",
            )),
            (Term::Angle(_), _) | (_, Term::Angle(_)) => Err(Fault::unsupported(
                "inverse angles as relation bounds are unsupported",
            )),
            (Term::Log(_), _) | (_, Term::Log(_)) => Err(Fault::unsupported(
                "logarithmic relation bounds require a certified ordering",
            )),
            (Term::Complex(_), _) | (_, Term::Complex(_)) => Err(Fault::unsupported(
                "complex values do not define real predicates",
            )),
            (Term::Multivariate(_) | Term::Fraction(_), _)
            | (_, Term::Multivariate(_) | Term::Fraction(_)) => Err(Fault::unsupported(
                "a multivariate polynomial answer must be an expression",
            )),
            (Term::Function(_), _) | (_, Term::Function(_)) => Err(Fault::unsupported(
                "a rational-function answer must be an expression",
            )),
            (Term::Constant(p), Term::Constant(q)) => {
                let cmp = Point::from_constant(&p, b)?.cmp(&Point::from_constant(q, b)?);
                self.left_failures += i32::from(!op.holds(cmp as i8));
                Ok(())
            }
            (Polynomial(p), Term::Constant(c)) => {
                self.affine_vs_constant(&p, op, Point::from_constant(c, b)?, b)
            }
            (Term::Constant(c), Polynomial(p)) => {
                self.affine_vs_constant(p, op.reversed(), Point::from_constant(&c, b)?, b)
            }
            (Magnitude(p), Term::Constant(c)) => {
                self.magnitude_vs_constant(&p, op, Point::from_constant(c, b)?, b)
            }
            (Term::Constant(c), Magnitude(p)) => {
                self.magnitude_vs_constant(p, op.reversed(), Point::from_constant(&c, b)?, b)
            }
            (Polynomial(p), Polynomial(q)) => {
                let diff = p.add(q, true, b)?;
                self.record([&diff], |[d]| op.holds(d), b)
            }
            (Magnitude(p), Magnitude(q)) => {
                let diff = p.clone().add(q, true, b)?;
                let sum = p.add(q, false, b)?;
                self.record([&diff, &sum], |[d, s]| op.holds(d * s), b)
            }
            (Magnitude(p), Polynomial(q)) => self.magnitude_vs_signed(&p, op, q, b),
            (Polynomial(q), Magnitude(p)) => self.magnitude_vs_signed(p, op.reversed(), &q, b),
        }
    }

    /// This entry is for real-variable fractions only. The parser must
    /// distinguish them from the rational representation of powers of e.
    pub fn intersect_rational(
        &mut self,
        lhs: Term,
        op: Op,
        rhs: &Term,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let right = match rhs {
            Term::Polynomial(p) => RationalFunction::polynomial(p.clone()),
            Term::Function(f) => (**f).clone(),
            _ => {
                return Err(Fault::unsupported(
                    "rational predicates require rational polynomial operands",
                ));
            }
        };
        let difference = lhs
            .into_function()?
            .calculate(Arithmetic::Subtract, right, b)?;
        // The denominator and all canceled holes are undefined inputs,
        // regardless of the requested comparison (including !=).
        self.record(
            difference.relation_factors(),
            |[n, d, excluded]| excluded != 0 && d != 0 && op.holds(n * d),
            b,
        )
    }

    fn affine_vs_constant(
        &mut self,
        p: &Poly,
        op: Op,
        value: Point,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let sign = match p.0.as_slice() {
            [] => Point::Rational(Q::zero()).cmp(&value),
            [c] => Point::Rational(c.clone()).cmp(&value),
            [offset, slope] => {
                let root = value.affine_preimage(offset, slope, b)?;
                let left = if slope.is_positive() { -1 } else { 1 };
                return self.sweep([left], vec![(root, 0)], |[s]| op.holds(s), b);
            }
            _ => {
                return Err(Fault::unsupported(
                    "square-root boundary requires an affine operand",
                ));
            }
        };
        self.left_failures += i32::from(!op.holds(sign as i8));
        Ok(())
    }

    fn magnitude_vs_constant(
        &mut self,
        p: &Poly,
        op: Op,
        value: Point,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if value < Point::Rational(Q::zero()) {
            self.left_failures += i32::from(!op.holds(1));
            return Ok(());
        }
        // A nonconstant magnitude contains exactly one affine polynomial.
        let [offset, slope] = p.0.as_slice() else {
            return Err(Fault::unsupported("absolute-value argument must be affine"));
        };
        let lower = value.negative().affine_preimage(offset, slope, b)?;
        let upper = value.affine_preimage(offset, slope, b)?;
        self.sweep([1], vec![(lower, 0), (upper, 0)], |[s]| op.holds(s), b)
    }

    fn magnitude_vs_signed(
        &mut self,
        p: &Poly,
        op: Op,
        q: &Poly,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if q.0.len() > 2 {
            return Err(Fault::unsupported(
                "signed operand of an absolute-value comparison must be affine",
            ));
        }
        let diff = p.clone().add(q, true, b)?;
        let sum = p.clone().add(q, false, b)?;
        self.record(
            [&diff, &sum, q],
            |[d, s, q]| op.holds(if q < 0 { 1 } else { d * s }),
            b,
        )
    }

    /// Evaluate a comparison from a fully certified real-root sign chart.
    fn record<const N: usize>(
        &mut self,
        factors: [&Poly; N],
        holds: impl Fn([i8; N]) -> bool,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let mut signs = [0; N];
        let mut roots = Vec::with_capacity(N);
        for (index, factor) in factors.iter().enumerate() {
            b.charge(1)?;
            signs[index] = match factor.0.as_slice() {
                [] => 0,
                [constant] => constant.cmp(&Q::zero()) as i8,
                [constant, slope] => {
                    let root = checked(-constant / slope, b)?;
                    roots.push((Point::Rational(root), index));
                    if slope.is_positive() { -1 } else { 1 }
                }
                [constant, linear, a] => {
                    if let Some(pair) = quadratic_roots(a, linear, constant, b)? {
                        roots.extend(pair.into_iter().map(|r| (r, index)));
                    }
                    if a.is_positive() { 1 } else { -1 }
                }
                _ => {
                    roots.extend(
                        roots::higher_degree_roots(factor, b)?
                            .into_iter()
                            .map(|point| (point, index)),
                    );
                    let leading = factor.0.last().expect("nonzero polynomial");
                    if leading.is_positive() == !factor.0.len().is_multiple_of(2) {
                        1
                    } else {
                        -1
                    }
                }
            };
        }
        self.sweep(signs, roots, holds, b)
    }

    fn sweep<const N: usize>(
        &mut self,
        mut signs: [i8; N],
        mut roots: Vec<(Point, usize)>,
        holds: impl Fn([i8; N]) -> bool,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if roots.len() > 3 {
            // Sorting higher-degree roots requires logarithmically many
            // bounded exact comparisons per root.
            b.charge(8 * roots.len() as u64 * u64::from(roots.len().ilog2() + 1))?;
        }
        roots.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let fails = |state| i32::from(!holds(state));
        let mut before = fails(signs);
        self.left_failures += before;
        let mut roots = roots.into_iter().peekable();
        while let Some((root, first)) = roots.next() {
            b.charge(1)?;
            let mut at = signs;
            at[first] = 0;
            signs[first] *= -1;
            while let Some((_, other)) = roots.next_if(|(next, _)| next == &root) {
                at[other] = 0;
                signs[other] *= -1;
            }
            let here = fails(at);
            let after = fails(signs);
            if here != before || after != before {
                let change = self.changes.event(root, b)?;
                change.at += here - before;
                change.after += after - before;
            }
            before = after;
        }
        Ok(())
    }

    pub fn finish(self, b: &mut Budget) -> Result<Solution, Fault> {
        Solution::from_counts(self.left_failures, self.changes, |n| n == 0, b)
    }
}
