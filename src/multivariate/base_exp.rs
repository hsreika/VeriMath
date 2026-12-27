//! Entire sums of real polynomial amplitudes times positive rational-base
//! exponentials. Factor each reduced positive rational base into primes;
//! store their separate rational polynomial exponents after separating the
//! constant term. An integral constant prime exponent is a rational scale.
//!
//! Distinct normalized phases give distinct real polynomial phases
//! sum_p log(p)*P_p(x): the logarithms of distinct primes are Q-linearly
//! independent by unique factorization. Their pairwise differences have no
//! constant term. Choose a rational ray avoiding the zero sets of the
//! finitely many leading homogeneous parts of these differences and nonzero
//! amplitudes. Along that ray the phases are eventually strictly ordered,
//! and the largest exponential dominates the others and all polynomial
//! factors. Hence no nontrivial normalized sum vanishes identically.

use std::{cmp::Ordering, collections::BTreeMap};

use num_traits::{One, Zero};

use super::fraction::PolynomialMap;
use super::{Arithmetic, CONSTANT, Polynomial, Q};
use crate::algebra::{Poly, checked, product, quotient};
use crate::{Budget, Fault, Status, Verdict};

const PHASE_LIMIT: usize = 128;
// Count prime entries, phase/coefficient monomials and each sum term.
const SUM_SIZE_LIMIT: usize = 4096;
const PRIME_LIMIT: usize = 32;

// A constant part of a prime exponent is a rational factor exactly
// when it is integral. Use the same bit and work bounds at construction
// and after a change of variables.
fn shift_coefficient(mut coefficient: Q, prime: u64, shift: Q, b: &mut Budget) -> Result<Q, Fault> {
    if !shift.is_integer() {
        return Err(Fault::unsupported(
            "constant prime exponents must be integers for rational coefficients",
        ));
    }
    if !shift.is_zero() {
        let magnitude = shift
            .factor_magnitudes()
            .0
            .ok_or_else(|| Fault::limit("constant prime exponent exceeds 32 bits"))?;
        let p = if shift.is_negative() {
            Q::from_unsigned(1, prime)
        } else {
            Q::from_unsigned(prime, 1)
        };
        let power = Poly::constant(checked(p, b)?)
            .pow(magnitude, b)?
            .into_constant()
            .expect("constant prime power");
        coefficient = product(&coefficient, &power, b)?;
    }
    Ok(coefficient)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Phase(BTreeMap<u64, Polynomial>);

impl Phase {
    fn size(&self) -> usize {
        self.0.values().map(|p| 1 + p.len()).sum()
    }

    fn check_size(&self) -> Result<(), Fault> {
        if self.0.len() > PRIME_LIMIT || self.size() > SUM_SIZE_LIMIT {
            return Err(Fault::limit(
                "positive-base exponential phase limit exceeded",
            ));
        }
        Ok(())
    }

    // The source prime maps are sorted and have nonzero polynomials, with
    // no constant coefficients. Their structural order is exact.
    fn cmp(&self, other: &Self, b: &mut Budget) -> Result<Ordering, Fault> {
        b.charge(1 + self.size().min(other.size()) as u64)?;
        Ok(self
            .0
            .iter()
            .map(|(prime, poly)| (prime, &poly.0))
            .cmp(other.0.iter().map(|(prime, poly)| (prime, &poly.0))))
    }

    fn combined(&self, other: &Self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1 + (self.size() + other.size()) as u64)?;
        let mut out = self.clone();
        for (&prime, right) in &other.0 {
            let sum = match out.0.remove(&prime) {
                Some(left) => left.calculate(Arithmetic::Add, right.clone(), b)?,
                None => right.clone(),
            };
            if !sum.0.is_empty() {
                out.0.insert(prime, sum);
            }
            out.check_size()?;
        }
        Ok(out)
    }

    // A map need not preserve the origin. Remove each new constant
    // exponent and omit primes with no remaining variable dependence.
    fn substitute(self, map: &mut PolynomialMap, b: &mut Budget) -> Result<(Self, Q), Fault> {
        let mut out = Self::default();
        let mut scale = checked(Q::one(), b)?;
        for (prime, p) in self.0 {
            b.charge(1)?;
            let mut exponent = map.apply(p, b)?;
            if let Some(shift) = exponent.0.remove(&CONSTANT) {
                scale = shift_coefficient(scale, prime, shift, b)?;
            }
            if !exponent.0.is_empty() {
                out.0.insert(prime, exponent);
                out.check_size()?;
            }
        }
        Ok((out, scale))
    }

    fn neg(self) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|(prime, p)| (prime, p.neg()))
                .collect(),
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ExponentialTerm {
    phase: Phase,
    coefficient: Polynomial,
}

impl ExponentialTerm {
    fn size(&self) -> usize {
        1 + self.phase.size() + self.coefficient.len()
    }
}

/// A bounded sorted sum without zero amplitudes. All operands have the
/// same ordered real generators, as established by the enclosing domain.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct BaseExp {
    terms: Vec<ExponentialTerm>,
    size: usize,
}

impl BaseExp {
    pub(crate) fn polynomial(p: Polynomial) -> Self {
        if p.0.is_empty() {
            return Self::default();
        }
        let term = ExponentialTerm {
            phase: Phase::default(),
            coefficient: p,
        };
        Self {
            size: term.size(),
            terms: vec![term],
        }
    }

    fn one(b: &mut Budget) -> Result<Self, Fault> {
        Ok(Self::polynomial(Polynomial::constant(checked(
            Q::one(),
            b,
        )?)))
    }

    pub(crate) fn apply(base: Q, mut exponent: Polynomial, b: &mut Budget) -> Result<Self, Fault> {
        if !base.is_positive() {
            return Err(Fault::unsupported(
                "a variable exponent requires a positive rational base",
            ));
        }
        b.charge(1)?;
        let (numerator, denominator) = base.factor_magnitudes();
        let (Some(numerator), Some(denominator)) = (numerator, denominator) else {
            return Err(Fault::limit(
                "positive exponential base exceeds the 32-bit factoring bound",
            ));
        };
        // The reduced numerator and denominator have disjoint prime factors.
        let mut factors = Vec::new();
        for (part, sign) in [(numerator, 1), (denominator, -1)] {
            crate::constant::factor(part, b, |prime, count| {
                factors.push((prime, sign * count as i32));
            })?;
        }

        let constant = exponent.0.remove(&CONSTANT).unwrap_or_default();
        let mut coefficient = checked(Q::one(), b)?;
        let mut phase = Phase::default();
        for (i, &(prime, multiplicity)) in factors.iter().enumerate() {
            let factor = Q::from_unsigned(u64::from(multiplicity.unsigned_abs()), 1);
            let scale = checked(if multiplicity < 0 { -factor } else { factor }, b)?;
            let shift = product(&constant, &scale, b)?;
            coefficient = shift_coefficient(coefficient, prime, shift, b)?;

            if !exponent.0.is_empty() {
                // Scaling by a nonzero integer preserves every monomial.
                // Reuse the parsed map for the final (often only) prime.
                b.charge(exponent.len() as u64)?;
                let mut scaled = if i + 1 == factors.len() {
                    std::mem::take(&mut exponent.0)
                } else {
                    exponent.0.clone()
                };
                if !scale.is_one() {
                    for q in scaled.values_mut() {
                        *q = product(q, &scale, b)?;
                    }
                }
                phase.0.insert(prime, Polynomial(scaled));
                phase.check_size()?;
            }
        }
        let mut out = Self::default();
        out.insert(
            ExponentialTerm {
                phase,
                coefficient: Polynomial::constant(coefficient),
            },
            b,
        )?;
        Ok(out)
    }

    pub(crate) fn substitute(
        self,
        args: Vec<(usize, Polynomial)>,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut map = PolynomialMap::new(args);
        let mut out = Self::default();
        for term in self.terms {
            b.charge(1)?;
            let (phase, scale) = term.phase.substitute(&mut map, b)?;
            let mut coefficient = map.apply(term.coefficient, b)?;
            if !scale.is_one() {
                for q in coefficient.0.values_mut() {
                    *q = product(q, &scale, b)?;
                }
            }
            out.insert(ExponentialTerm { phase, coefficient }, b)?;
        }
        Ok(out)
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    pub(crate) fn neg(mut self) -> Self {
        for term in &mut self.terms {
            let p = std::mem::replace(&mut term.coefficient, Polynomial::constant(Q::zero()));
            term.coefficient = p.neg();
        }
        self
    }

    fn locate(&self, phase: &Phase, b: &mut Budget) -> Result<Result<usize, usize>, Fault> {
        let (mut lo, mut hi) = (0, self.terms.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.terms[mid].phase.cmp(phase, b)? {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => return Ok(Ok(mid)),
            }
        }
        Ok(Err(lo))
    }

    fn insert(&mut self, term: ExponentialTerm, b: &mut Budget) -> Result<(), Fault> {
        b.charge(1)?;
        if term.coefficient.0.is_empty() {
            return Ok(());
        }
        match self.locate(&term.phase, b)? {
            Ok(index) => {
                let existing = &mut self.terms[index];
                let old_size = existing.size();
                let old =
                    std::mem::replace(&mut existing.coefficient, Polynomial::constant(Q::zero()));
                let merged = old.calculate(Arithmetic::Add, term.coefficient, b)?;
                if merged.0.is_empty() {
                    b.charge((self.terms.len() - index) as u64)?;
                    self.terms.remove(index);
                    self.size -= old_size;
                } else {
                    let size = self.size - old_size + 1 + existing.phase.size() + merged.len();
                    if size > SUM_SIZE_LIMIT {
                        return Err(Fault::limit(
                            "positive-base exponential term limit exceeded",
                        ));
                    }
                    existing.coefficient = merged;
                    self.size = size;
                }
            }
            Err(index) => {
                let size = self.size + term.size();
                if self.terms.len() == PHASE_LIMIT || size > SUM_SIZE_LIMIT {
                    return Err(Fault::limit("positive-base exponential sum limit exceeded"));
                }
                b.charge(1 + (self.terms.len() - index) as u64)?;
                self.terms.insert(index, term);
                self.size = size;
            }
        }
        Ok(())
    }

    fn mul(&self, other: &Self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        let mut out = Self::default();
        // Merge each candidate directly; never materialize the full expansion
        // of every pair of phases in the two sums.
        for left in &self.terms {
            for right in &other.terms {
                b.charge(1)?;
                let phase = left.phase.combined(&right.phase, b)?;
                let coefficient = left.coefficient.mul(&right.coefficient, b)?;
                out.insert(ExponentialTerm { phase, coefficient }, b)?;
            }
        }
        Ok(out)
    }

    fn inverse(self, b: &mut Budget) -> Result<Self, Fault> {
        b.charge(1)?;
        let mut terms = self.terms.into_iter();
        let Some(term) = terms.next() else {
            return Err(Fault::new(Status::Inconclusive, "division by zero"));
        };
        let invalid = || {
            Fault::unsupported(
                "division requires one positive-base exponential times a nonzero rational constant",
            )
        };
        if terms.next().is_some() {
            return Err(invalid());
        }
        let constant = term
            .coefficient
            .0
            .get(&CONSTANT)
            .filter(|_| term.coefficient.len() == 1)
            .ok_or_else(invalid)?;
        let coefficient = Polynomial::constant(quotient(&Q::one(), constant, b)?);
        b.charge(term.phase.size() as u64)?;
        let mut out = Self::default();
        out.insert(
            ExponentialTerm {
                phase: term.phase.neg(),
                coefficient,
            },
            b,
        )?;
        Ok(out)
    }

    pub(crate) fn calculate(
        mut self,
        op: Arithmetic,
        rhs: Self,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        b.charge(1)?;
        match op {
            Arithmetic::Add | Arithmetic::Subtract => {
                let rhs = if matches!(op, Arithmetic::Subtract) {
                    b.charge(rhs.size() as u64)?;
                    rhs.neg()
                } else {
                    rhs
                };
                for term in rhs.terms {
                    self.insert(term, b)?;
                }
                Ok(self)
            }
            Arithmetic::Multiply => self.mul(&rhs, b),
            Arithmetic::Divide => self.mul(&rhs.inverse(b)?, b),
        }
    }

    pub(crate) fn pow(mut self, mut n: u32, b: &mut Budget) -> Result<Self, Fault> {
        // All operands have already been proved total on the real domain.
        // As for polynomials and waves, the empty product is one.
        if n == 0 {
            return Self::one(b);
        }
        // Move the first selected power into the accumulator. In particular,
        // a power of two needs only squarings, never a product with one.
        let mut lower: Option<Self> = None;
        while n > 1 {
            b.charge(1)?;
            let square = self.mul(&self, b)?;
            if n & 1 != 0 {
                lower = Some(match lower {
                    None => self,
                    Some(p) => p.mul(&self, b)?,
                });
            }
            self = square;
            n >>= 1;
        }
        match lower {
            Some(p) => p.mul(&self, b),
            None => Ok(self),
        }
    }

    pub(crate) fn compare(
        &self,
        other: &Self,
        declared: bool,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        b.charge(1)?;
        let mut same = self.terms.len() == other.terms.len();
        if same {
            for (left, right) in self.terms.iter().zip(&other.terms) {
                b.charge(1 + left.size().min(right.size()) as u64)?;
                if left != right {
                    same = false;
                    break;
                }
            }
        }
        Ok(if same {
            Verdict::new(
                Status::Equivalent,
                "identical positive-base exponential sums",
            )
        } else if declared {
            Verdict::new(
                Status::NotEquivalent,
                "distinct sums on the declared real domain",
            )
        } else {
            Verdict::new(
                Status::Inconclusive,
                "different sums may agree on a restricted input domain",
            )
        })
    }

    pub(crate) fn compare_polynomial(
        &self,
        other: &Polynomial,
        declared: bool,
        b: &mut Budget,
    ) -> Result<Verdict, Fault> {
        b.charge(1 + other.len() as u64)?;
        self.compare(&Self::polynomial(other.clone()), declared, b)
    }

    pub(crate) fn compare_dense(&self, other: &Poly, b: &mut Budget) -> Result<Verdict, Fault> {
        self.compare(
            &Self::polynomial(Polynomial::from_dense(other, b)?),
            false,
            b,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Limits;

    #[test]
    fn aggregate_prime_phase_storage_is_bounded() {
        let mut terms = BTreeMap::new();
        for i in 0..8 {
            for j in 0..8 {
                for k in 0..8 {
                    let mut powers = CONSTANT;
                    powers[0] = i;
                    powers[1] = j;
                    powers[2] = k;
                    terms.insert(powers, Q::one());
                }
            }
        }
        // Each of nine prime factors would require the 511 nonconstant
        // monomials, in addition to a prime-map entry. Each component fits
        // its polynomial cap while the combined phase must still stop.
        let limits = Limits::default();
        let mut budget = Budget::new(&limits, None);
        let fault = BaseExp::apply(
            Q::from_unsigned(223_092_870, 1),
            Polynomial(terms),
            &mut budget,
        )
        .unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
    }

    #[test]
    fn merging_amplitudes_obeys_aggregate_limit() {
        let mut terms = BTreeMap::new();
        for i in 0..8 {
            for j in 0..8 {
                let mut powers = CONSTANT;
                powers[0] = i;
                powers[1] = j;
                terms.insert(powers, Q::one());
            }
        }
        let coefficient = Polynomial(terms);
        let limits = Limits::default();
        let mut budget = Budget::new(&limits, None);
        let mut sum = BaseExp::default();
        for i in 1..=61 {
            let mut powers = CONSTANT;
            powers[0] = 1;
            let phase = Phase(BTreeMap::from([(
                2,
                Polynomial(BTreeMap::from([(powers, Q::from_unsigned(i, 1))])),
            )]));
            sum.insert(
                ExponentialTerm {
                    phase,
                    coefficient: coefficient.clone(),
                },
                &mut budget,
            )
            .unwrap();
        }
        assert_eq!(sum.size(), 61 * 67);
        let phase = sum.terms[0].phase.clone();
        let mut extra = BTreeMap::new();
        for k in 1..=16 {
            let mut powers = CONSTANT;
            powers[2] = k;
            extra.insert(powers, Q::one());
        }
        let fault = sum
            .insert(
                ExponentialTerm {
                    phase,
                    coefficient: Polynomial(extra),
                },
                &mut budget,
            )
            .unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
    }
}
