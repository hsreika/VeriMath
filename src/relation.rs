use num_traits::{Signed, Zero};
use std::cmp::Ordering;
use std::collections::BTreeSet;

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
    fn holds(self, order: Ordering) -> bool {
        match self {
            Self::Eq => order.is_eq(),
            Self::Ne => order.is_ne(),
            Self::Lt => order.is_lt(),
            Self::Le => order.is_le(),
            Self::Gt => order.is_gt(),
            Self::Ge => order.is_ge(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Interval {
    lower: Option<(Q, bool)>,
    upper: Option<(Q, bool)>,
    holes: BTreeSet<Q>,
}

// None represents the unique empty solution set.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Solution(Option<Interval>);

impl Default for Solution {
    fn default() -> Self {
        Self(Some(Interval {
            lower: None,
            upper: None,
            holes: BTreeSet::new(),
        }))
    }
}

fn tighten(bound: &mut Option<(Q, bool)>, root: &Q, closed: bool, tighter: Ordering) {
    if let Some((old, included)) = bound {
        let order = root.cmp(old);
        if order == Ordering::Equal {
            *included &= closed;
        }
        if order != tighter {
            return;
        }
    }
    *bound = Some((root.clone(), closed));
}

impl Solution {
    pub fn size(&self) -> usize {
        self.0.as_ref().map_or(0, |i| 2 + i.holes.len())
    }

    pub fn intersect(&mut self, diff: Poly, op: Op, b: &mut Budget) -> Result<(), Fault> {
        b.charge(1)?;
        if diff.0.len() > 2 {
            return Err(Fault::unsupported("relation difference must be affine"));
        }
        let Some(interval) = &mut self.0 else {
            return Ok(());
        };
        let constant = diff.0.first().cloned().unwrap_or_else(Q::zero);
        let Some(slope) = diff.0.get(1) else {
            if !op.holds(constant.cmp(&Q::zero())) {
                self.0 = None;
            }
            return Ok(());
        };
        let root = checked(-constant / slope, b)?;
        let op = if slope.is_negative() {
            op.reversed()
        } else {
            op
        };
        match op {
            Op::Ne => {
                interval.holes.insert(root);
            }
            Op::Eq => {
                tighten(&mut interval.lower, &root, true, Ordering::Greater);
                tighten(&mut interval.upper, &root, true, Ordering::Less);
            }
            Op::Lt | Op::Le => tighten(&mut interval.upper, &root, op == Op::Le, Ordering::Less),
            Op::Gt | Op::Ge => tighten(&mut interval.lower, &root, op == Op::Ge, Ordering::Greater),
        }
        Ok(())
    }

    pub fn finish(mut self, b: &mut Budget) -> Result<Self, Fault> {
        if let Some(interval) = &mut self.0 {
            for (point, included) in [&mut interval.lower, &mut interval.upper]
                .into_iter()
                .flatten()
            {
                if interval.holes.contains(point) {
                    *included = false;
                }
            }
            if let (Some((a, l)), Some((z, r))) = (&interval.lower, &interval.upper)
                && (a > z || (a == z && !(*l && *r)))
            {
                return Ok(Self(None));
            }
            let mut interior = BTreeSet::new();
            for point in std::mem::take(&mut interval.holes) {
                b.charge(1)?;
                if interval.lower.as_ref().is_none_or(|(a, _)| &point > a)
                    && interval.upper.as_ref().is_none_or(|(z, _)| &point < z)
                {
                    interior.insert(point);
                }
            }
            interval.holes = interior;
        }
        Ok(self)
    }
}
