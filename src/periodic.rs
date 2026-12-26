use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

use crate::algebra::{Q, checked};
use crate::{Budget, Fault, Status, Verdict};

pub(crate) const MAX_FAMILIES: usize = 32;
const MAX_RESIDUES: usize = 4096;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Family {
    start: Q,
    step: Q,
}

impl Family {
    fn contains(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        Ok(checked(&other.step / &self.step, b)?.is_integer()
            && checked((&other.start - &self.start) / &self.step, b)?.is_integer())
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Periodic {
    pi: bool,
    families: BTreeSet<Family>,
}

impl Periodic {
    pub(crate) fn size(&self) -> usize {
        self.families.len()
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
        let [rational, angular] = coefficients;
        let pi = angular.iter().any(|q| !q.is_zero());
        if pi && rational.iter().any(|q| !q.is_zero()) {
            return Err(Fault::unsupported(
                "use a common rational or pi scale for the period and offset",
            ));
        }
        let [start, step] = if pi { angular } else { rational };
        self.insert(pi, start, step, b)
    }

    fn insert(&mut self, pi: bool, start: Q, step: Q, b: &mut Budget) -> Result<(), Fault> {
        if step.is_zero() {
            return Err(Fault::unsupported(
                "expected a family with a nonzero period",
            ));
        }
        if !self.families.is_empty() && self.pi != pi {
            return Err(Fault::unsupported(
                "mixing rational and pi-scaled families in a union is unsupported",
            ));
        }
        self.pi = pi;
        let step = step.abs();
        let index = checked(&start / &step, b)?.ratio().floor().to_integer();
        let start = checked(start - &step * Q::from_integer(index), b)?;
        self.families.insert(Family { start, step });
        Ok(())
    }

    fn covered_by_families(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        for family in &self.families {
            let mut covered = false;
            for target in &other.families {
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

    fn residues(&self, period: &Q, b: &mut Budget) -> Result<BTreeSet<Q>, Fault> {
        let mut out = BTreeSet::new();
        let mut remaining = MAX_RESIDUES;
        for family in &self.families {
            let repetitions = checked(period / &family.step, b)?;
            debug_assert!(repetitions.is_integer());
            let count = repetitions
                .to_integer()
                .to_usize()
                .filter(|n| *n <= remaining)
                .ok_or_else(|| Fault::limit("common period exceeds the 4096-residue work limit"))?;
            remaining -= count;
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

    fn equal(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        if self == other {
            return Ok(true);
        }
        if self.pi != other.pi || self.families.is_empty() || other.families.is_empty() {
            return Ok(false);
        }
        // For single progressions the positive least period and its reduced
        // residue are unique. Large periods need no enumeration.
        if self.size() == 1 && other.size() == 1 {
            return Ok(false);
        }
        if self.covered_by_families(other, b)? && other.covered_by_families(self, b)? {
            return Ok(true);
        }
        let mut numerator = BigInt::one();
        let mut denominator = BigInt::zero();
        for family in self.families.iter().chain(&other.families) {
            numerator = checked(
                Q::from_integer(numerator.lcm(family.step.ratio().numer())),
                b,
            )?
            .to_integer();
            denominator = denominator.gcd(family.step.ratio().denom());
        }
        let period = Q::new(numerator, denominator);
        Ok(self.residues(&period, b)? == other.residues(&period, b)?)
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
