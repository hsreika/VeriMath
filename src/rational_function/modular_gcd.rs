//! Certifying small common factors of rational polynomials.
//! A finite-field calculation supplies a degree bound. Only a proof
//! over the rationals can certify a nonconstant common divisor.

use super::one;
use crate::algebra::{Poly, Q};
use crate::{Budget, Fault};
use num_traits::One;

const P: u64 = Q::IMAGE_PRIME;
const LIFT_LIMIT: u64 = 181;
const _: () = assert!(2 * LIFT_LIMIT * LIFT_LIMIT < P);

fn image<'s>(poly: &Poly, storage: &'s mut [u64]) -> Option<&'s mut [u64]> {
    let out = storage.get_mut(..poly.0.len())?;
    // Prefix and suffix products clear all denominators except the
    // current coefficient's without forming a large common denominator.
    let mut unit_denominators = true;
    let mut scale = 1;
    for (v, value) in out.iter_mut().zip(poly.0.iter()) {
        let (n, d) = value.image_parts();
        *v = n * scale % P;
        unit_denominators &= d == 1;
        scale = scale * d % P;
    }
    if scale == 0 || *out.last()? == 0 {
        return None;
    }
    if !unit_denominators {
        scale = 1;
        for (v, q) in out.iter_mut().zip(poly.0.iter()).rev() {
            *v = *v * scale % P;
            scale = scale * q.image_parts().1 % P;
        }
    }
    Some(out)
}

// Reconstruct a candidate with coefficients n/d, where |n|,d ≤ 181
// (2 * 181^2 < 65537). Never trust the lift without exact trial division.
fn small_factor(image: &[u64]) -> Option<Poly> {
    fn lift(c: u64) -> Option<Q> {
        // Each remainder satisfies r = c*s (mod P).
        let (mut old_r, mut r) = (P as i64, c as i64);
        let (mut old_s, mut s) = (0_i64, 1_i64);
        while r > LIFT_LIMIT as i64 {
            let k = old_r / r;
            (old_r, r) = (r, old_r - k * r);
            (old_s, s) = (s, old_s - k * s);
        }
        if s == 0 || s.unsigned_abs() > LIFT_LIMIT {
            return None;
        }
        let q = Q::from_unsigned(r as u64, s.unsigned_abs());
        Some(if s < 0 { -q } else { q })
    }
    // Scale to monic. Each iteration doubles the exponent and adds
    // one, ending at 2^16 - 1 = P - 2.
    let (&leading, lower) = image.split_last()?;
    let mut inverse = 1;
    for _ in 0..16 {
        inverse = (inverse * inverse % P) * leading % P;
    }
    let mut terms = Vec::with_capacity(image.len());
    for &v in lower {
        terms.push(lift(v * inverse % P)?);
    }
    terms.push(Q::one());
    Some(Poly::normalize(terms))
}

// Upper bound for a monic trial division. All coefficients can share
// the product of their denominators, and their magnitudes are below
// 2^max_bits. Each subtraction step multiplies the common denominator
// by that of the divisor and the magnitude bound by at most
// 1 + max |divisor coefficient|. This also bounds each product.
// Skip speculative work that could consume the coefficient allowance
// on a factor that exists only in the finite field.
fn trial_height(p: &Poly) -> u64 {
    let mut max_bits = 0;
    let mut denominator = 0;
    for q in p.0.iter() {
        let bits = q.bits();
        max_bits = max_bits.max(bits);
        if !q.is_integer() {
            denominator += bits;
        }
    }
    max_bits + denominator
}

// Reduction modulo 65537 gives an exact upper bound for the degree.
// Clear rational denominators up to a nonzero scalar in the field and
// require both degrees to survive. By Gauss's lemma any common rational
// factor then has an integer representative whose degree also survives.
// A nonconstant modular gcd alone does not prove a common factor.
pub(super) fn certify(a: &Poly, c: &Poly, b: &mut Budget) -> Result<Option<Poly>, Fault> {
    // Preserve room for exact Euclid. A short polynomial can still have
    // several thousand bits per coefficient, so reserve the cost of
    // reading the images independently of the degree.
    let width = (a.0.len() + c.0.len()) as u64;
    let reserve = 8 * width * width;
    if b.remaining_work() < reserve {
        return Ok(None);
    }
    // Count whole numerator and denominator limbs for both passes.
    // Rounding each component up costs at most one additional word.
    let words =
        a.0.iter()
            .chain(c.0.iter())
            .map(|q| q.component_bit_sum().div_ceil(64) + 1)
            .sum::<u64>();
    if b.remaining_work() < reserve + 2 * words {
        return Ok(None);
    }
    b.charge(2 * words)?;
    let mut left = [0u64; crate::budget::MAX_POLYNOMIAL_DEGREE + 1];
    let mut right = [0u64; crate::budget::MAX_POLYNOMIAL_DEGREE + 1];
    let Some(mut x) = image(a, &mut left) else {
        return Ok(None);
    };
    let Some(mut y) = image(c, &mut right) else {
        return Ok(None);
    };
    let mut effort = 0;
    while y.len() > 1 {
        let lead = y[y.len() - 1];
        while x.len() >= y.len() {
            effort += x.len() as u64;
            if effort >= 256 {
                b.charge(effort)?;
                effort = 0;
            }
            let offset = x.len() - y.len();
            let (factor, remaining) = x.split_last_mut().expect("positive degree");
            let factor = *factor;
            x = remaining;
            // Nonzero leading coefficients are units. Scaling instead
            // of dividing needs at most 34 bits for these expressions.
            let (low, high) = x.split_at_mut(offset);
            if lead != 1 {
                for v in low {
                    *v = *v * lead % P;
                }
            }
            for (v, &d) in high.iter_mut().zip(y.iter()) {
                *v = (*v * lead + P * P - factor * d) % P;
            }
            while x.last() == Some(&0) {
                x = x.split_last_mut().unwrap().1;
            }
        }
        std::mem::swap(&mut x, &mut y);
    }
    b.charge(effort)?;
    if y.len() == 1 {
        return Ok(Some(one()));
    }
    // A degree-preserving reduction bounds the rational gcd's degree
    // from above. A monic factor of that degree dividing both inputs over
    // Q is therefore the gcd. An unsuccessful trial leaves Euclid available.
    if x.len() > 5 || x.len() >= a.0.len().min(c.0.len()) || b.limits.bits < 64 {
        return Ok(None);
    }
    b.charge(32 + 24 * x.len() as u64)?;
    let Some(candidate) = small_factor(x) else {
        return Ok(None);
    };
    let height = trial_height(&candidate);
    for poly in [a, c] {
        let steps = (poly.0.len() - candidate.0.len() + 1) as u64;
        if trial_height(poly) + steps * height > b.limits.bits {
            return Ok(None);
        }
    }
    for poly in [a, c] {
        let (_, r) = poly.clone().div_rem(&candidate, b)?;
        if !r.0.is_empty() {
            return Ok(None);
        }
    }
    Ok(Some(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, Status};
    use num_traits::Zero;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn reconstruct_all_small_signed_coefficients() {
        for n in 0..=LIFT_LIMIT {
            for d in 1..=LIFT_LIMIT {
                let q = Q::from_unsigned(n, d);
                for (residue, expected) in [(n, q.clone()), ((P - n) % P, -q)] {
                    let factor = small_factor(&[residue, d]).unwrap();
                    assert_eq!(factor.0[0], expected);
                    assert_eq!(factor.0[1], Q::one());
                }
            }
        }
    }

    fn poly(terms: &[i64]) -> Poly {
        Poly::normalize(terms.iter().map(|&v| Q::from_integer(v.into())).collect())
    }

    #[test]
    fn only_accept_common_factors_with_the_certified_degree() {
        let limits = Limits::default();
        let b = &mut Budget::new(&limits, None);
        let a = poly(&[3, 1, 0, 2, 0, 1]);
        let c = poly(&[4, 1, 0, 2, 0, 1]);
        assert_eq!(certify(&a, &c, b).unwrap(), Some(one()));
        for factor in [poly(&[-1, 3]), poly(&[3, -1, 2]), poly(&[-1, 3, 0, 0, 1])] {
            let left = a.mul(&factor, b).unwrap();
            let right = c.mul(&factor, b).unwrap();
            assert_eq!(
                certify(&left, &right, b).unwrap(),
                Some(factor.scaled_to_monic(b).unwrap())
            );
            let miss = right.add(&poly(&[65537]), false, b).unwrap();
            assert_eq!(certify(&left, &miss, b).unwrap(), None);
        }
        let mut scaled = vec![Q::one(); 6];
        for q in [Q::from_unsigned(P, 1), Q::from_unsigned(1, P)] {
            scaled[5] = q;
            assert_eq!(
                certify(&Poly::normalize(scaled.clone()), &c, b).unwrap(),
                None
            );
        }
    }

    #[test]
    fn check_the_maximum_degree_and_cancellation() {
        let limits = Limits {
            degree: crate::budget::MAX_POLYNOMIAL_DEGREE,
            work: 1_000_000,
            ..Limits::default()
        };
        let mut terms = vec![Q::zero(); limits.degree + 1];
        terms[limits.degree] = Q::one();
        terms[0] = Q::one();
        let a = Poly::normalize(terms.clone());
        terms[0] = -Q::one();
        let c = Poly::normalize(terms);
        assert_eq!(
            certify(&a, &c, &mut Budget::new(&limits, None)).unwrap(),
            Some(one())
        );
        let cancel = AtomicBool::new(true);
        let fault = certify(&a, &c, &mut Budget::new(&limits, Some(&cancel))).unwrap_err();
        assert_eq!(fault.status, Status::Cancelled);
    }
}
