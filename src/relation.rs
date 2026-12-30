use std::collections::BTreeMap;
mod implicit;
mod magnitude;
mod point;
mod roots;
pub(crate) use implicit::ImplicitPredicate;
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
    /// Match a solved binding only at a single, isolated real point.
    /// Containment alone would lose the other root of e.g. t^2=4.
    pub(crate) fn singleton(&self) -> Option<&Point> {
        match self.boundaries.as_slice() {
            [
                Boundary {
                    point,
                    included: true,
                    right_included: false,
                },
            ] if !self.left_included => Some(point),
            _ => None,
        }
    }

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

    /// Every operand has constant membership between consecutive cuts.
    /// Test every open cell and the points themselves, without allocating
    /// a copy of any solution or choosing approximate sample points.
    fn check_cells<const N: usize>(
        sets: [&Self; N],
        budget: &mut Budget,
        accepts: impl Fn([bool; N]) -> bool,
    ) -> Result<bool, Fault> {
        let mut edges = sets.map(|set| set.boundaries.as_slice());
        let mut left = sets.map(|set| set.left_included);
        while let Some(next) = edges
            .into_iter()
            .filter_map(|e| e.first().map(|b| &b.point))
            .min()
        {
            budget.charge((N - 1) as u64)?;
            if !accepts(left) {
                return Ok(false);
            }
            let mut at = [false; N];
            for i in 0..N {
                (at[i], left[i]) = membership_at(&mut edges[i], Some(next), left[i]);
            }
            if !accepts(at) {
                return Ok(false);
            }
        }
        Ok(accepts(left))
    }

    pub(crate) fn is_subset(&self, other: &Self, budget: &mut Budget) -> Result<bool, Fault> {
        Self::check_cells([self, other], budget, |[a, b]| !a || b)
    }

    pub(crate) fn is_intersection(
        &self,
        a: &Self,
        b: &Self,
        budget: &mut Budget,
    ) -> Result<bool, Fault> {
        Self::check_cells([self, a, b], budget, |[part, a, b]| part == (a && b))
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

/// Combine *total* real predicates. Undefined points in a partial
/// predicate cannot be reconstructed from its solution set alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Connective {
    All,
    Any,
}

#[derive(Default)]
pub(crate) struct Composition {
    clauses: i32,
    left_count: i32,
    changes: Changes,
}

impl Composition {
    // At each endpoint the point and the open cell to its right can
    // differ independently from the cell on its left. Count both
    // differences before applying the connective at coincident points.
    pub fn add(&mut self, clause: Solution, b: &mut Budget) -> Result<(), Fault> {
        self.clauses += 1;
        let mut left = i32::from(clause.left_included);
        self.left_count += left;
        b.charge(1 + clause.boundaries.len() as u64)?;
        for edge in clause.boundaries {
            let event = self.changes.event(edge.point, b)?;
            let right = i32::from(edge.right_included);
            event.at += i32::from(edge.included) - left;
            event.after += right - left;
            left = right;
        }
        Ok(())
    }

    pub fn finish(self, op: Connective, b: &mut Budget) -> Result<Solution, Fault> {
        let required = match op {
            Connective::All => self.clauses,
            Connective::Any => 1,
        };
        Solution::from_counts(self.left_count, self.changes, |n| n >= required, b)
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
    let Some(radical) = crate::algebra::exact_square_root(&discriminant, b)? else {
        let center = checked(-linear / &twice_a, b)?;
        let square = checked(discriminant / (&twice_a * &twice_a), b)?;
        return Ok(Some([
            Point::irrational(center.clone(), square.clone(), false),
            Point::irrational(center, square, true),
        ]));
    };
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

    pub fn insert_point(&mut self, point: Point, b: &mut Budget) -> Result<(), Fault> {
        self.changes.event(point, b)?.at += 1;
        Ok(())
    }

    pub fn finish_complement(self, b: &mut Budget) -> Result<Solution, Fault> {
        Solution::from_counts(self.left_count, self.changes, |n| n == 0, b)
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
            (Term::SignedRoot(_), _) | (_, Term::SignedRoot(_)) => Err(Fault::unsupported(
                "an unreduced square root requires a closed scalar comparison",
            )),
            (Term::PrincipalRoot { radicand, negative }, q) => {
                self.root_vs_term(&radicand, negative, op, q, b)
            }
            (p, Term::PrincipalRoot { radicand, negative }) => {
                self.root_vs_term(radicand, *negative, op.reversed(), &p, b)
            }
            (Term::InferredRoot(_), _) | (_, Term::InferredRoot(_)) => Err(Fault::unsupported(
                "an inferred root cannot stand for a relation operand",
            )),
            (Term::Waves(_) | Term::BaseExp(_), _) | (_, Term::Waves(_) | Term::BaseExp(_)) => Err(
                Fault::unsupported("elementary function relations require a solution set"),
            ),
            (Term::Angle(_), _) | (_, Term::Angle(_)) => Err(Fault::unsupported(
                "inverse angles as relation bounds are unsupported",
            )),
            (Term::Log(_) | Term::KnownDerivative(_), _)
            | (_, Term::Log(_) | Term::KnownDerivative(_)) => Err(Fault::unsupported(
                "logarithmic relation bounds require a certified ordering",
            )),
            (Term::Complex(_), _) | (_, Term::Complex(_)) => Err(Fault::unsupported(
                "complex values do not define real predicates",
            )),
            (Term::Multivariate(_) | Term::Fraction(_), _)
            | (_, Term::Multivariate(_) | Term::Fraction(_)) => Err(Fault::unsupported(
                "a multivariate polynomial answer must be an expression",
            )),
            (Term::Function(_) | Term::RationalMagnitude(_), _)
            | (_, Term::Function(_) | Term::RationalMagnitude(_)) => Err(Fault::unsupported(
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
                self.intersect_polynomial(&diff, op, b)
            }
            (Magnitude(p), Magnitude(q)) => self.two_magnitudes(p, op, q, b),
            (Magnitude(p), Polynomial(q)) => self.magnitude_vs_signed(&p, op, q, b),
            (Polynomial(q), Magnitude(p)) => self.magnitude_vs_signed(p, op.reversed(), &q, b),
        }
    }

    pub(crate) fn intersect_polynomial(
        &mut self,
        diff: &Poly,
        op: Op,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        self.record([diff], |[d]| op.holds(d), b)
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
        if matches!(&lhs, Term::PrincipalRoot { .. }) || matches!(rhs, Term::PrincipalRoot { .. }) {
            return self.intersect(lhs, op, rhs, b);
        }
        if matches!(&lhs, Term::Magnitude(_) | Term::RationalMagnitude(_))
            || matches!(rhs, Term::Magnitude(_) | Term::RationalMagnitude(_))
        {
            return self.intersect_rational_magnitude(&lhs, op, rhs, b);
        }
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

#[test]
fn containment_checks_cells_and_endpoint_membership() {
    // Two cut points separate the line into five independent regions:
    // three open cells and the two points themselves. Omit redundant cuts
    // so that the two operands need not share the same boundaries.
    fn set(mask: u8) -> Solution {
        let mut boundaries = Vec::new();
        for i in [0, 1] {
            let bits = (mask >> (2 * i)) & 7;
            if bits != 0 && bits != 7 {
                boundaries.push(Boundary {
                    point: Point::Rational(Q::from_integer(i.into())),
                    included: bits & 2 != 0,
                    right_included: bits & 4 != 0,
                });
            }
        }
        Solution {
            left_included: mask & 1 != 0,
            boundaries,
        }
    }

    let limits = crate::Limits::default();
    let mut budget = Budget::new(&limits, None);
    for a in 0..32 {
        for b in 0..32 {
            assert_eq!(
                set(a).is_subset(&set(b), &mut budget).unwrap(),
                a & !b == 0,
                "{a:b} in {b:b}"
            );
            let mut check = Budget::new(&limits, None);
            for c in 0..32 {
                assert_eq!(
                    set(c)
                        .is_intersection(&set(a), &set(b), &mut check)
                        .unwrap(),
                    c == a & b,
                    "{c:b} = {a:b} & {b:b}"
                );
            }
        }
    }
}
