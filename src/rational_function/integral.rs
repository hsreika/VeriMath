//! Definite integrals whose rational primitive can be certified over Q.
use num_traits::Zero;

use super::RationalFunction;
use crate::algebra::{Poly, Q, checked, product, quotient};
use crate::{Budget, Fault, Status};

fn no_primitive() -> Fault {
    Fault::unsupported("expected a rational antiderivative")
}

impl RationalFunction {
    pub(crate) fn integral(self, lo: Q, hi: Q, b: &mut Budget) -> Result<Poly, Fault> {
        if self.denominator.0.len() == 1 {
            return self.into_full_polynomial(b)?.integral(lo, hi, b);
        }

        // The original exclusion guard includes poles and cancelled
        // factors. A finite endpoint difference cannot justify crossing one.
        if self.excluded.0.is_empty() || self.excluded.has_real_root(b)? {
            return Err(Fault::unsupported(
                "integration requires a function defined on the whole real line",
            ));
        }
        let (polynomial, r) = self.numerator.div_rem(&self.denominator, b)?;
        let (u, d) = proper_primitive(r, self.denominator, b)?;
        let value_at =
            |x: &Q, b: &mut Budget| quotient(&u.evaluate_at(x, b)?, &d.evaluate_at(x, b)?, b);
        let difference = checked(value_at(&hi, b)? - value_at(&lo, b)?, b)?;
        polynomial
            .integral(lo, hi, b)?
            .add(&Poly::constant(difference), false, b)
    }
}

/// Find a proper U/D with derivative R/Q, where R/Q is reduced.
/// Differentiation raises every pole order by one, so D = gcd(Q,Q').
/// Writing W = Q/D and A = Q'/D - W' gives W U' - A U = R.
fn proper_primitive(r: Poly, q: Poly, b: &mut Budget) -> Result<(Poly, Poly), Fault> {
    // A proper rational derivative decays at least as fast as 1/x².
    if r.0.len() + 1 == q.0.len() {
        return Err(no_primitive());
    }
    // W has degree at least two because Q has no real root. The
    // leading term below rules out a nonzero constant remainder.
    let crate::algebra::Coefficients::Dense(mut residual) = r.0 else {
        return Err(no_primitive());
    };
    let (denominator, radical, factor) = q.pole_factors(b)?;
    if denominator.0.len() <= 1 || radical.0.len() <= 1 {
        return Err(no_primitive());
    }
    let d = denominator.0.len() - 1;
    let w = radical.0.len() - 1;
    let a = factor.add(&radical.derivative(b)?, true, b)?;
    b.charge((d + residual.len()) as u64)?;
    let mut u = vec![Q::zero(); d];

    // The image of x^k has leading term (k-d)x^(k+w-1). Subtract
    // c times that image in place. Only an exact zero residual succeeds.
    while let Some(leading) = residual.last() {
        let len = residual.len();
        let k = len
            .checked_sub(w)
            .filter(|&k| k < d)
            .ok_or_else(no_primitive)?;
        let pivot = -Q::from_unsigned((d - k) as u64, 1);
        let c = quotient(leading, &pivot, b)?;
        if k != 0 {
            let slope = product(&c, &Q::from_unsigned(k as u64, 1), b)?;
            for (slot, value) in residual[k - 1..].iter_mut().zip(radical.0.iter()) {
                *slot = checked(&*slot - product(&slope, value, b)?, b)?;
            }
        }
        for (slot, value) in residual[k..].iter_mut().zip(a.0.iter()) {
            *slot = checked(&*slot + product(&c, value, b)?, b)?;
        }
        u[k] = c;
        while residual.last().is_some_and(Zero::is_zero) {
            residual.pop();
        }
        if residual.len() == len {
            return Err(Fault::new(
                Status::InternalExecutionFailure,
                "rational primitive failed to reduce the residual",
            ));
        }
    }
    Ok((Poly::normalize(u), denominator))
}
