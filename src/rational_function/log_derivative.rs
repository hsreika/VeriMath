use num_traits::Zero;

use super::{Poly, Q, RationalFunction, one};
use crate::{Budget, Fault, Status};

const LOG_DOMAIN: &str = "cannot certify a logarithm domain with only finitely many exclusions";

impl Poly {
    /// Given w=p/gcd(p,p') and repeated=gcd(p,p') for monic p, certify
    /// that none of p's odd-multiplicity roots are real.
    fn even_real_multiplicities(
        mut w: Self,
        mut repeated: Self,
        b: &mut Budget,
    ) -> Result<bool, Fault> {
        // Square-free decomposition over characteristic zero. At step i,
        // w contains each irreducible factor of multiplicity at least i;
        // repeated contains that factor to the power multiplicity-i.
        let mut odd = true;
        while w.0.len() > 1 {
            b.charge((1 + w.0.len() + repeated.0.len()) as u64)?;
            let next = w.clone().gcd(repeated.clone(), b)?;
            if odd && w.quotient(&next, b)?.has_real_root(b)? {
                return Ok(false);
            }
            repeated = repeated.quotient(&next, b)?;
            w = next;
            odd = !odd;
        }
        Ok(true)
    }

    /// For nonzero p, return the reduced numerator and monic square-free
    /// denominator of p'/p. Its denominator vanishes at exactly p's roots.
    /// When requested, certify nonnegativity using the same gcd and radical.
    fn log_slope(self, require_nonnegative: bool, b: &mut Budget) -> Result<(Self, Self), Fault> {
        debug_assert!(!self.0.is_empty());
        let check_multiplicities = if require_nonnegative {
            b.charge(self.0.len() as u64 + 1)?;
            if self.0.len().is_multiple_of(2)
                || self.0.last().expect("nonzero polynomial").is_negative()
            {
                return Err(Fault::unsupported(LOG_DOMAIN));
            }
            // Nonnegative coefficients at even powers already prove the
            // sign, without needing a square-free decomposition.
            !self
                .0
                .iter()
                .enumerate()
                .all(|(power, c)| c.is_zero() || power.is_multiple_of(2) && c.is_positive())
        } else {
            false
        };
        if self.0.len() == 1 {
            return Ok((Poly::constant(Q::zero()), one()));
        }
        let p = self.scaled_to_monic(b)?;
        let dp = p.derivative(b)?;
        b.charge((p.0.len() + dp.0.len()) as u64)?;
        let common = p.clone().gcd(dp.clone(), b)?;
        let numerator = dp.quotient(&common, b)?;
        let radical = p.quotient(&common, b)?;
        if check_multiplicities {
            b.charge(radical.0.len() as u64)?;
            if !Self::even_real_multiplicities(radical.clone(), common, b)? {
                return Err(Fault::unsupported(LOG_DOMAIN));
            }
        }
        Ok((numerator, radical))
    }
}

impl RationalFunction {
    pub(crate) fn constant_on_domain(&self) -> bool {
        self.numerator.0.len() <= 1 && self.denominator.0.len() == 1
    }

    /// First derivative of ln(P) or ln(|P|) with the original logarithm domain.
    /// Only finite exclusions can be represented by a RationalFunction.
    pub(crate) fn logarithmic_derivative(
        self,
        absolute: bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        if self.numerator.0.is_empty() {
            return Err(Fault::new(
                Status::Inconclusive,
                "real logarithm has an identically zero argument",
            ));
        }
        // P=N/D is reduced with monic D, so N and D are coprime.
        // Since d/dx ln(|P|)=N'/N-D'/D at every defined nonzero input,
        // each summand has a square-free denominator W (its polynomial's
        // radical). W_N and W_D are coprime, so the difference is reduced.
        // The original exclusion guard contains the roots of D, and we
        // add exactly the roots of N before differentiating further.
        b.charge(1)?;
        let (a, wn) = self.numerator.log_slope(!absolute, b)?;
        let (c, wd) = self.denominator.log_slope(!absolute, b)?;
        b.charge(wn.0.len() as u64)?;
        let excluded = Self::union(self.excluded, wn.clone(), b)?;
        let numerator = a.mul(&wd, b)?.add(&c.mul(&wn, b)?, true, b)?;
        let denominator = wn.mul(&wd, b)?;
        Ok(Self {
            numerator,
            denominator,
            excluded,
        })
    }
}
