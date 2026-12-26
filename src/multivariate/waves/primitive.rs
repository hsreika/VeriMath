//! Recover a polynomial coefficient for an exact antiderivative.
//!
//! For a nonconstant phase H solve A' + H'A = C over the polynomial
//! ring itself. In particular a parameter in H' is never inverted.
//! This is the no-cancellation polynomial case of the Risch
//! differential equation, using a multivariate monomial order.

use super::{Budget, CONSTANT, Fault, GaussianPolynomial, Polynomial};
use crate::multivariate::Powers;

impl GaussianPolynomial {
    fn leading_powers(&self) -> Option<Powers> {
        [&self.real, &self.imaginary]
            .into_iter()
            .filter_map(|part| part.0.last_key_value().map(|(m, _)| *m))
            .max()
    }

    /// Copy one coefficient to a specified monomial. The two components
    /// share a monomial order but either may lack this term.
    fn relocate(&self, from: Powers, to: Powers) -> Self {
        let part = |p: &Polynomial| {
            Polynomial(
                p.0.get(&from)
                    .map(|q| (to, q.clone()))
                    .into_iter()
                    .collect(),
            )
        };
        Self {
            real: part(&self.real),
            imaginary: part(&self.imaginary),
        }
    }

    pub(super) fn primitive(
        mut self,
        slope: &Self,
        axis: usize,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let leading = slope
            .leading_powers()
            .ok_or_else(|| Fault::unsupported("expected a nonconstant exponential phase"))?;
        if leading == CONSTANT {
            // Preserve the short integration-by-parts path, including
            // large affine coefficients with small exact reciprocals.
            return super::integrated_coefficient(self, &slope.inverse_constant(b)?, axis, b);
        }
        let inverse = slope.relocate(leading, CONSTANT).inverse_constant(b)?;
        let mut primitive = Self::zero();
        let mut leader = self.leading_powers();
        while let Some(top) = leader {
            b.charge(1)?;
            // Lexicographic order on exponent vectors is multiplicative.
            // Differentiation strictly lowers a monomial on any axis.
            // The residual leader must therefore come from H' times
            // the next term of A, with no contribution from A'.
            let mut powers = top;
            for (power, remove) in powers.iter_mut().zip(leading) {
                *power = power.checked_sub(remove).ok_or_else(|| {
                    Fault::unsupported("no polynomial antiderivative coefficient for this phase")
                })?;
            }
            let term = self.relocate(top, powers).mul(&inverse, b)?;
            let contribution = term
                .mul(slope, b)?
                .add(term.nth_derivative(axis, 1, b)?, b)?;
            b.charge(contribution.size() as u64)?;
            self = self.add(contribution.neg(), b)?;
            leader = self.leading_powers();
            if leader.is_some_and(|next| next >= top) {
                return Err(Fault::unsupported(
                    "could not reduce the antiderivative residual",
                ));
            }
            primitive = primitive.add(term, b)?;
        }
        // The zero residual certifies the identity for all assignments,
        // including those at which the slope of the phase vanishes.
        Ok(primitive)
    }
}
