use std::collections::BTreeSet;

use num_traits::{ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status, Verdict};

pub(crate) const MAX_FAMILIES: usize = 32;
const MAX_RESIDUES: usize = 4096;

// Irrationality of pi makes (u, v) -> u + v*pi an injection on Q^2.
// Select the rational coordinate as a parameter when its step is nonzero;
// otherwise the pi coordinate is the parameter and u is constant.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Line {
    AlongRational { pi_slope: Q, pi_intercept: Q },
    AlongPi { rational_offset: Q },
}

impl Line {
    // Preserve the prepared comparison cost of a pure rational or pure pi
    // family. A mixed line has additional nonzero coefficients to compare.
    fn extra_cost(&self) -> usize {
        match self {
            Self::AlongRational {
                pi_slope,
                pi_intercept,
            } => usize::from(!pi_slope.is_zero()) + usize::from(!pi_intercept.is_zero()),
            Self::AlongPi { rational_offset } => usize::from(!rational_offset.is_zero()),
        }
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Family {
    start: Q,
    step: Q,
}

impl Family {
    fn new(start: Q, step: Q, b: &mut Budget) -> Result<Self, Fault> {
        if step.is_zero() {
            return Err(Fault::unsupported(
                "expected a family with a nonzero period",
            ));
        }
        let step = step.abs();
        let index = checked(&start / &step, b)?.floor();
        let start = checked(start - &step * index, b)?;
        Ok(Self { start, step })
    }

    fn contains(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        Ok(checked(&other.step / &self.step, b)?.is_integer()
            && checked((&other.start - &self.start) / &self.step, b)?.is_integer())
    }
}

// A nonempty group of progressions in one common rational coordinate.
#[derive(PartialEq, Eq)]
struct Progressions<'a> {
    members: &'a [(Line, Family)],
}

impl Progressions<'_> {
    fn covered_by_families(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        for (_, family) in self.members {
            let mut covered = false;
            for (_, target) in other.members {
                if target.contains(family, b)? {
                    covered = true;
                    break;
                }
            }
            if !covered {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn residues(
        &self,
        period: &Q,
        remaining: &mut usize,
        b: &mut Budget,
    ) -> Result<BTreeSet<Q>, Fault> {
        let mut out = BTreeSet::new();
        for (_, family) in self.members {
            let repetitions = checked(period / &family.step, b)?;
            debug_assert!(repetitions.is_integer());
            let count = repetitions
                .to_integer()
                .to_usize()
                .filter(|n| *n <= *remaining)
                .ok_or_else(|| Fault::limit("common period exceeds the 4096-residue work limit"))?;
            *remaining -= count;
            let mut value = family.start.clone();
            for i in 0..count {
                b.charge(1 + u64::from(out.len().checked_ilog2().unwrap_or(0)))?;
                out.insert(value.clone());
                if i + 1 < count {
                    value = checked(value + &family.step, b)?;
                }
            }
        }
        Ok(out)
    }

    fn equal(
        &self,
        other: &Self,
        left_remaining: &mut usize,
        right_remaining: &mut usize,
        b: &mut Budget,
    ) -> Result<bool, Fault> {
        if self == other {
            return Ok(true);
        }
        // For single progressions the positive least period and its reduced
        // residue are unique. Large periods need no enumeration.
        if self.members.len() == 1 && other.members.len() == 1 {
            return Ok(false);
        }
        if self.covered_by_families(other, b)? && other.covered_by_families(self, b)? {
            return Ok(true);
        }
        let mut period = checked(self.members[0].1.step.clone(), b)?;
        for (_, family) in self.members[1..].iter().chain(other.members) {
            period = checked(period.period_lcm(&family.step), b)?;
        }
        Ok(self.residues(&period, left_remaining, b)?
            == other.residues(&period, right_remaining, b)?)
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Periodic {
    // At most 32 entries. Keep a single sorted allocation, so a single
    // progression needs no extra container for its supporting line.
    entries: Vec<(Line, Family)>,
}

impl Periodic {
    fn groups(&self) -> impl Iterator<Item = (&Line, Progressions<'_>)> {
        self.entries
            .chunk_by(|a, b| a.0 == b.0)
            .map(|members| (&members[0].0, Progressions { members }))
    }

    pub(crate) fn size(&self) -> usize {
        self.entries.len()
            + self
                .groups()
                .map(|(line, _)| line.extra_cost())
                .sum::<usize>()
    }

    // Slots zero and one represent the bound index and pi, respectively.
    pub(crate) fn insert_polynomial(
        &mut self,
        polynomial: crate::multivariate::Polynomial,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let mut coefficients = [[Q::zero(), Q::zero()], [Q::zero(), Q::zero()]];
        for (powers, coeff) in polynomial.into_terms() {
            b.charge(1)?;
            if powers[0] > 1 || powers[1] > 1 || powers[2..].iter().any(|p| *p != 0) {
                return Err(Fault::unsupported(
                    "periodic families require an affine integer index and at most one pi factor",
                ));
            }
            coefficients[usize::from(powers[1])][usize::from(powers[0])] = coeff;
        }
        let [[rational_start, rational_step], [pi_start, pi_step]] = coefficients;
        let (line, start, step) = if rational_step.is_zero() {
            (
                Line::AlongPi {
                    rational_offset: rational_start,
                },
                pi_start,
                pi_step,
            )
        } else {
            // v = slope * u + intercept on this affine line. A pure rational
            // direction needs no division or multiplication to form the line.
            let pi_slope = if pi_step.is_zero() {
                Q::zero()
            } else {
                checked(&pi_step / &rational_step, b)?
            };
            let pi_intercept = if pi_slope.is_zero() || rational_start.is_zero() {
                pi_start
            } else {
                let linear = checked(&pi_slope * &rational_start, b)?;
                checked(pi_start - linear, b)?
            };
            (
                Line::AlongRational {
                    pi_slope,
                    pi_intercept,
                },
                rational_start,
                rational_step,
            )
        };
        let family = Family::new(start, step, b)?;
        let entry = (line, family);
        if let Err(i) = self.entries.binary_search(&entry) {
            self.entries.insert(i, entry);
        }
        Ok(())
    }

    fn equal(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        if self == other {
            return Ok(true);
        }
        // A family with nonzero step is infinite. Different affine lines
        // intersect at most once. On any one line, a nonempty difference of
        // finite unions of rational progressions repeats with a common period
        // and is infinite. The finitely many intersections with other lines
        // therefore cannot fill any such difference. The line keys and the
        // progression sets on every corresponding line must agree.
        if !self
            .groups()
            .map(|(line, _)| line)
            .eq(other.groups().map(|(line, _)| line))
        {
            return Ok(false);
        }

        // Keep the original cap across the entire operand, not once per line.
        let mut left_remaining = MAX_RESIDUES;
        let mut right_remaining = MAX_RESIDUES;
        for ((_, left), (_, right)) in self.groups().zip(other.groups()) {
            if !left.equal(&right, &mut left_remaining, &mut right_remaining, b)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) fn compare(&self, other: &Self, b: &mut Budget) -> Result<Verdict, Fault> {
        if self.equal(other, b)? {
            Ok(Verdict::new(
                Status::Equivalent,
                "same periodic solution set",
            ))
        } else {
            Ok(Verdict::new(
                Status::NotEquivalent,
                "periodic solution sets differ",
            ))
        }
    }
}
