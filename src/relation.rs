use std::collections::BTreeMap;

use num_traits::{Signed, Zero};

use crate::algebra::{Poly, Q, checked};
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

    fn holds(self, sign: i8) -> bool {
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

pub(crate) enum Term {
    Polynomial(Poly),
    Magnitude(Poly),
}

impl Term {
    pub fn polynomial(self) -> Result<Poly, Fault> {
        match self {
            Self::Polynomial(p) => Ok(p),
            Self::Magnitude(_) => Err(Fault::unsupported(
                "variable absolute value requires a whole relation operand",
            )),
        }
    }

    pub fn absolute(self) -> Result<Self, Fault> {
        let p = match self {
            Self::Magnitude(_) => return Ok(self),
            Self::Polynomial(p) => p,
        };
        match p.0.as_slice() {
            [] => Ok(Self::Polynomial(p)),
            [constant] => Ok(Self::Polynomial(Poly::constant(constant.abs()))),
            [_, _] => Ok(Self::Magnitude(p)),
            _ => Err(Fault::unsupported("absolute-value argument must be affine")),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Boundary {
    point: Q,
    included: bool,
    right_included: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Solution {
    left_included: bool,
    boundaries: Vec<Boundary>,
}

impl Solution {
    pub fn size(&self) -> usize {
        1 + self.boundaries.len()
    }

    fn from_counts(
        initial: i32,
        changes: BTreeMap<Q, Change>,
        contains: impl Fn(i32) -> bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut count = initial;
        let mut boundaries = Vec::new();
        for (point, change) in changes {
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

/// Count covering intervals on each open segment and at each finite endpoint.
#[derive(Default)]
pub(crate) struct IntervalUnion {
    left_count: i32,
    changes: BTreeMap<Q, Change>,
}

impl IntervalUnion {
    pub fn insert(
        &mut self,
        lower: Option<Q>,
        upper: Option<Q>,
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
                        self.changes.entry(lo.clone()).or_default().at += 1;
                    }
                    return Ok(());
                }
                std::cmp::Ordering::Less => {}
            }
        }
        if let Some(lo) = lower {
            let change = self.changes.entry(lo).or_default();
            change.at += i32::from(lower_closed);
            change.after += 1;
        } else {
            self.left_count += 1;
        }
        if let Some(hi) = upper {
            let change = self.changes.entry(hi).or_default();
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
    changes: BTreeMap<Q, Change>,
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
            (Polynomial(p), Polynomial(q)) => {
                let diff = p.add(q, true, b)?;
                self.record([&diff], op, |[d]| d, b)
            }
            (Magnitude(p), Magnitude(q)) => {
                let diff = p.clone().add(q, true, b)?;
                let sum = p.add(q, false, b)?;
                self.record([&diff, &sum], op, |[d, s]| d * s, b)
            }
            (Magnitude(p), Polynomial(q)) => self.magnitude_vs_signed(&p, op, q, b),
            (Polynomial(q), Magnitude(p)) => self.magnitude_vs_signed(p, op.reversed(), &q, b),
        }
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
            op,
            |[d, s, q]| if q < 0 { 1 } else { d * s },
            b,
        )
    }

    /// Evaluate a link on the sign cells of at most three affine factors.
    fn record<const N: usize>(
        &mut self,
        factors: [&Poly; N],
        op: Op,
        sign: impl Fn([i8; N]) -> i8,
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
                    roots.push((root, index));
                    if slope.is_positive() { -1 } else { 1 }
                }
                _ => return Err(Fault::unsupported("relation difference must be affine")),
            };
        }
        roots.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let fails = |state| i32::from(!op.holds(sign(state)));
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
                let change = self.changes.entry(root).or_default();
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
