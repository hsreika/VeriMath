//! Finite local expansions of C exp(H) about a rational coordinate.
//! Coefficients are polynomials in the other coordinates. The constant
//! phase stays symbolic, even when it still depends on several parameters.

use super::{
    Arithmetic, Budget, Fault, GaussianPolynomial, Polynomial, Q, WAVE_SIZE_LIMIT, WaveTerm, Waves,
    endpoint_powers, product, quotient,
};
use num_traits::{One, Zero};

/// Share one monomial cap between the translated amplitude, phase and
/// normalized exponential coefficients for a source term. No Taylor
/// expansion needs to retain the scratch vectors of another term.
#[derive(Default)]
struct Scratch(usize);

impl Scratch {
    fn replace(&mut self, before: usize, after: usize) -> Result<(), Fault> {
        self.0 = self.0 - before + after;
        if self.0 > WAVE_SIZE_LIMIT {
            return Err(Fault::limit("Taylor coefficient storage limit exceeded"));
        }
        Ok(())
    }
}

impl GaussianPolynomial {
    /// Translate one monomial at a time, removing the active generator.
    /// The j-th slot multiplies (x-a)^j, including j = 0.
    fn translate(
        self,
        axis: usize,
        powers: &[Q],
        order: usize,
        scratch: &mut Scratch,
        b: &mut Budget,
    ) -> Result<Vec<Self>, Fault> {
        let size = 1 + order.min(self.axis_degree(axis, b)?);
        b.charge(size as u64)?;
        let mut out: Vec<_> = (0..size).map(|_| Self::zero()).collect();
        for (component, imaginary) in [(self.real, false), (self.imaginary, true)] {
            for (mut monomial, q) in component.0 {
                let d = usize::from(std::mem::take(&mut monomial[axis]));
                let top = d.min(order);
                // At zero only the original degree survives.
                let first = if d > 0 && powers[1].is_zero() { d } else { 0 };
                let mut choose = Q::one();
                for (j, slot) in out.iter_mut().enumerate().take(top + 1).skip(first) {
                    let value = if j == d {
                        q.clone()
                    } else {
                        product(&product(&q, &powers[d - j], b)?, &choose, b)?
                    };
                    let part = if imaginary {
                        &mut slot.imaginary
                    } else {
                        &mut slot.real
                    };
                    let before = part.len();
                    part.accumulate(monomial, value, b)?;
                    scratch.replace(before, part.len())?;
                    if j < top {
                        choose = quotient(
                            &product(&choose, &Q::from_unsigned((d - j) as u64, 1), b)?,
                            &Q::from_unsigned((j + 1) as u64, 1),
                            b,
                        )?;
                    }
                }
            }
        }
        Ok(out)
    }

    // At a zero center the powers occupy disjoint monomials. Attach
    // each power once instead of repeatedly multiplying the partial sum.
    fn append_power(
        &mut self,
        term: Self,
        axis: usize,
        k: usize,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let mut shift = super::CONSTANT;
        shift[axis] =
            u8::try_from(k).map_err(|_| Fault::limit("Taylor power exceeds degree limit"))?;
        for (source, target) in [
            (term.real, &mut self.real),
            (term.imaginary, &mut self.imaginary),
        ] {
            for (monomial, q) in source.0 {
                debug_assert_eq!(monomial[axis], 0);
                let powers = crate::multivariate::product_powers(&monomial, &shift, b)?;
                target.accumulate(powers, q, b)?;
            }
        }
        Ok(())
    }

    // The factors j and 1/k of the differential recurrence are nonzero.
    fn scaled(mut self, factor: Q, b: &mut Budget) -> Result<Self, Fault> {
        if !factor.is_one() {
            for q in self
                .real
                .0
                .values_mut()
                .chain(self.imaginary.0.values_mut())
            {
                *q = product(q, &factor, b)?;
            }
        }
        Ok(self)
    }
}

/// Write H(a+t) = H_0 + sum H_j t^j. For B = exp(H-H_0) we have
/// B_0 = 1 and B' = H' B, hence k B_k = sum_{j=1}^k j H_j B_{k-j}.
fn exponential(
    phase: &mut [GaussianPolynomial],
    order: usize,
    scratch: &mut Scratch,
    b: &mut Budget,
) -> Result<Vec<GaussianPolynomial>, Fault> {
    let mut coefficients = vec![GaussianPolynomial::one(b)?];
    scratch.replace(0, 1)?;
    let mut derivative = Vec::new();
    for (j, term) in phase.iter_mut().enumerate().skip(1) {
        if !term.is_zero() {
            let term = std::mem::replace(term, GaussianPolynomial::zero());
            derivative.push((j, term.scaled(Q::from_unsigned(j as u64, 1), b)?));
        }
    }
    if derivative.is_empty() {
        return Ok(coefficients);
    }
    b.charge(order as u64)?;
    coefficients.reserve(order);
    for k in 1..=order {
        let mut sum = GaussianPolynomial::zero();
        for (j, h) in &derivative {
            if *j > k {
                break;
            }
            b.charge(1)?;
            let prior = &coefficients[k - j];
            if !prior.is_zero() {
                sum = sum.add(h.mul(prior, b)?, b)?;
            }
        }
        scratch.replace(0, sum.size())?;
        coefficients.push(sum.scaled(Q::from_unsigned(1, k as u64), b)?);
    }
    Ok(coefficients)
}

fn convolve(
    amplitude: &[GaussianPolynomial],
    series: &[GaussianPolynomial],
    k: usize,
    b: &mut Budget,
) -> Result<GaussianPolynomial, Fault> {
    let mut coefficient = GaussianPolynomial::zero();
    for (j, a) in amplitude
        .iter()
        .enumerate()
        .take(k + 1)
        .skip((k + 1).saturating_sub(series.len()))
    {
        b.charge(1)?;
        if !a.is_zero() && !series[k - j].is_zero() {
            coefficient = coefficient.add(a.mul(&series[k - j], b)?, b)?;
        }
    }
    Ok(coefficient)
}

impl Waves {
    pub(crate) fn local_series(
        self,
        axis: usize,
        center: Q,
        order: usize,
        coefficient_only: bool,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        let mut out = Self::default();
        let mut powers = Vec::new();
        let step = if coefficient_only || order == 0 || center.is_zero() {
            None
        } else {
            Some(GaussianPolynomial::real(
                Polynomial::variable(axis, b)?.calculate(
                    Arithmetic::Subtract,
                    Polynomial::constant(center.clone()),
                    b,
                )?,
            ))
        };
        for WaveTerm { phase, coefficient } in self.terms {
            let max_power = phase
                .axis_degree(axis, b)?
                .max(coefficient.axis_degree(axis, b)?);
            let powers = endpoint_powers(&mut powers, &center, max_power, b)?;
            if order == 0 {
                out.insert(
                    WaveTerm {
                        phase: phase.at_axis(axis, powers, b)?,
                        coefficient: coefficient.at_axis(axis, powers, b)?,
                    },
                    b,
                )?;
                continue;
            }
            let mut scratch = Scratch::default();
            let mut phases = phase.translate(axis, powers, order, &mut scratch, b)?;
            let amplitude = coefficient.translate(axis, powers, order, &mut scratch, b)?;
            let series = exponential(&mut phases, order, &mut scratch, b)?;
            let coefficient = if coefficient_only {
                convolve(&amplitude, &series, order, b)?
            } else if let Some(step) = &step {
                // Reconstruct in the original variable by Horner's rule.
                let mut result = convolve(&amplitude, &series, order, b)?;
                for k in (0..order).rev() {
                    let next = convolve(&amplitude, &series, k, b)?;
                    result = result.mul(step, b)?.add(next, b)?;
                }
                result
            } else {
                let mut result = GaussianPolynomial::zero();
                for k in 0..=order {
                    b.charge(1)?;
                    result.append_power(convolve(&amplitude, &series, k, b)?, axis, k, b)?;
                }
                result
            };
            // Specialization can identify phases which were distinct in x.
            out.insert(
                WaveTerm {
                    phase: phases.swap_remove(0),
                    coefficient,
                },
                b,
            )?;
        }
        b.charge(0)?;
        Ok(out)
    }
}
