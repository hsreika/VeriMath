//! Bounded exact sparse division and certificates of real nonvanishing.
use std::collections::BTreeMap;

use num_traits::Zero;

use super::{CONSTANT, Polynomial, Q, VARIABLES, product, product_powers, quotient};
use crate::{Budget, Fault, Status, algebra::checked};

fn zero_divisor() -> Fault {
    Fault::new(Status::Inconclusive, "division by the zero polynomial")
}

impl Polynomial {
    /// Algebraic divisibility in Q[x_1, ..., x_n]. Some(q) means the
    /// exact identity self = divisor*q; None means no polynomial quotient.
    /// This alone says nothing about the real domain of a written fraction.
    pub(crate) fn exact_quotient(
        &self,
        divisor: &Self,
        b: &mut Budget,
    ) -> Result<Option<Self>, Fault> {
        b.charge(1)?;
        if divisor.0.is_empty() {
            return Err(zero_divisor());
        }
        b.charge(self.len() as u64)?;
        self.clone().into_exact_quotient(divisor, b)
    }

    /// The consuming path avoids cloning an already owned numerator.
    pub(super) fn into_exact_quotient(
        mut self,
        divisor: &Self,
        b: &mut Budget,
    ) -> Result<Option<Self>, Fault> {
        b.charge(1)?;
        let Some((leading, coefficient)) = divisor.0.last_key_value() else {
            return Err(zero_divisor());
        };
        if *leading == CONSTANT {
            for q in self.0.values_mut() {
                *q = quotient(q, coefficient, b)?;
            }
            return Ok(Some(self));
        }

        // The existing lexicographic order of the exponent vectors is
        // multiplicative and well ordered. If the residual were divisible,
        // its leading monomial would be divisible by the leading monomial
        // of the divisor. Canceling the latter times a quotient term
        // strictly lowers the leading residual monomial. Every step
        // preserves divisibility by exactly that divisor.
        let mut result = Self(BTreeMap::new());
        while !self.0.is_empty() {
            b.charge(1)?;
            let (power, value) = self.0.pop_last().expect("nonzero residual");
            let mut shift = CONSTANT;
            for (i, exponent) in shift.iter_mut().enumerate() {
                let Some(n) = power[i].checked_sub(leading[i]) else {
                    return Ok(None);
                };
                *exponent = n;
            }
            let factor = quotient(&value, coefficient, b)?;
            // The leading residual term was removed exactly by construction;
            // subtract only the lower terms of factor * x^shift * divisor.
            for (powers, c) in divisor.0.iter().rev().skip(1) {
                let powers = product_powers(&shift, powers, b)?;
                let contribution = product(&factor, c, b)?;
                self.accumulate(powers, -contribution, b)?;
            }
            result.accumulate(shift, factor, b)?;
        }
        Ok(Some(result))
    }

    /// A true result certifies that every assignment of independent real
    /// variables gives a nonzero value. False means no such certificate
    /// was obtained. Univariate and quadratic cases are exact within
    /// the configured resource limits.
    pub(crate) fn provably_nonzero(&self, b: &mut Budget) -> Result<bool, Fault> {
        b.charge(1)?;
        let Some(constant) = self.0.get(&CONSTANT) else {
            // In particular, the zero polynomial and any polynomial
            // without a constant term vanish at the origin.
            return Ok(false);
        };
        let positive = constant.is_positive();
        let mut same_sign_even = true;
        let mut quadratic = true;
        let mut axes = 0u8;
        for (powers, q) in &self.0 {
            b.charge(1)?;
            let mut degree = 0usize;
            same_sign_even &= q.is_positive() == positive;
            for (axis, &power) in powers.iter().enumerate() {
                if power != 0 {
                    axes |= 1 << axis;
                }
                degree += usize::from(power);
                same_sign_even &= power.is_multiple_of(2);
            }
            quadratic &= degree <= 2;
        }
        if same_sign_even {
            // The nonzero constant alone has strict sign. Every other
            // term is either zero or contributes to the same sign.
            return Ok(true);
        }
        if axes.count_ones() == 1 {
            return self
                .univariate_on_axis(axes.trailing_zeros() as usize, b)?
                .provably_nonzero(b);
        }
        if quadratic {
            return self.quadratic_nonvanishing(positive, b);
        }
        Ok(false)
    }

    /// Complete a rational quadratic by squares, after choosing its sign
    /// so the value at the origin is positive. Use upper triangular A in
    /// x^T A x + linear^T x + c (off-diagonal terms are halved).
    fn quadratic_nonvanishing(&self, positive: bool, b: &mut Budget) -> Result<bool, Fault> {
        b.charge((VARIABLES * VARIABLES + VARIABLES) as u64)?;
        let mut matrix: [[Q; VARIABLES]; VARIABLES] =
            std::array::from_fn(|_| std::array::from_fn(|_| Q::zero()));
        let mut linear: [Q; VARIABLES] = std::array::from_fn(|_| Q::zero());
        let mut minimum = Q::zero();
        let two = Q::from_unsigned(2, 1);
        for (powers, q) in &self.0 {
            b.charge(1)?;
            let coefficient = if positive { q.clone() } else { -q };
            let mut nonzero = powers.iter().enumerate().filter(|(_, n)| **n != 0);
            match (nonzero.next(), nonzero.next()) {
                (None, None) => minimum = coefficient,
                (Some((i, 1)), None) => linear[i] = coefficient,
                (Some((i, 2)), None) => matrix[i][i] = coefficient,
                (Some((i, 1)), Some((j, 1))) => matrix[i][j] = quotient(&coefficient, &two, b)?,
                _ => unreachable!("quadratic degree established"),
            }
        }

        // A positive pivot a is removed by a(x_i + L/(2a))^2.
        // A negative pivot or a zero pivot with a nonzero linear factor
        // permits arbitrarily negative values along some real line.
        for i in 0..VARIABLES {
            b.charge(1)?;
            let pivot = matrix[i][i].clone();
            if pivot.is_negative() {
                return Ok(false);
            }
            if pivot.is_zero() {
                if !linear[i].is_zero() || matrix[i][i + 1..].iter().any(|c| !c.is_zero()) {
                    return Ok(false);
                }
                continue;
            }
            let half_linear = quotient(&linear[i], &two, b)?;
            let factor = quotient(&half_linear, &pivot, b)?;
            minimum = checked(minimum - product(&half_linear, &factor, b)?, b)?;
            if !minimum.is_positive() {
                return Ok(false);
            }
            for j in i + 1..VARIABLES {
                b.charge(1)?;
                if matrix[i][j].is_zero() {
                    continue;
                }
                let factor = quotient(&matrix[i][j], &pivot, b)?;
                let adjustment = product(&linear[i], &factor, b)?;
                linear[j] = checked(&linear[j] - adjustment, b)?;
                for k in j..VARIABLES {
                    let adjustment = product(&matrix[i][k], &factor, b)?;
                    matrix[j][k] = checked(&matrix[j][k] - adjustment, b)?;
                }
            }
        }
        // All eliminated squares have nonnegative terms and the
        // remaining constant is strictly positive.
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, multivariate::Fraction, term::Arithmetic};

    fn polynomial(terms: &[(i64, &[(usize, u8)])]) -> Polynomial {
        let mut out = BTreeMap::new();
        for &(coefficient, exponents) in terms {
            if coefficient != 0 {
                let mut powers = CONSTANT;
                for &(axis, n) in exponents {
                    powers[axis] = n;
                }
                assert!(
                    out.insert(powers, Q::from_integer(coefficient.into()))
                        .is_none()
                );
            }
        }
        Polynomial(out)
    }

    fn constant(value: i64) -> Polynomial {
        Polynomial::constant(Q::from_integer(value.into()))
    }

    #[test]
    fn exact_quotients_use_sparse_monomial_divisibility() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let x_plus_y = x
            .clone()
            .calculate(Arithmetic::Add, y.clone(), &mut b)
            .unwrap();
        assert_eq!(x_plus_y.exact_quotient(&x, &mut b).unwrap(), None);
        assert_eq!(y.exact_quotient(&x, &mut b).unwrap(), None);
        assert_eq!(
            constant(0).exact_quotient(&x, &mut b).unwrap(),
            Some(constant(0))
        );
        assert_eq!(
            x.exact_quotient(&constant(0), &mut b).unwrap_err().status,
            Status::Inconclusive
        );
        let doubled = x.mul(&constant(2), &mut b).unwrap();
        assert_eq!(
            doubled.exact_quotient(&constant(2), &mut b).unwrap(),
            Some(x.clone())
        );

        // Lex order selects x, despite y^3 having a greater total degree.
        let divisor = polynomial(&[(2, &[(0, 1)]), (-3, &[(1, 3)]), (1, &[])]);
        let q = polynomial(&[(3, &[(0, 1), (1, 2)]), (2, &[(1, 1)]), (-4, &[])]);
        let dividend = divisor.mul(&q, &mut b).unwrap();
        assert_eq!(dividend.exact_quotient(&divisor, &mut b).unwrap(), Some(q));

        // Division by a nonmonic, nonconstant monomial and a rational
        // coefficient exercises exact coefficient division as well.
        let monomial = Polynomial(BTreeMap::from([(
            [1, 2, 0, 0, 0, 0, 0, 0],
            Q::new(2.into(), 3.into()),
        )]));
        let q = polynomial(&[(1, &[(2, 1)]), (-1, &[])]);
        let dividend = monomial.mul(&q, &mut b).unwrap();
        assert_eq!(dividend.exact_quotient(&monomial, &mut b).unwrap(), Some(q));
    }

    #[test]
    fn generated_products_recover_the_known_quotient_and_reject_perturbations() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        for shift in -3..=3 {
            let divisor = polynomial(&[
                (shift + 5, &[(0, 1), (2, 1)]),
                (2, &[(1, 3)]),
                (-1, &[(2, 2)]),
                (shift, &[]),
            ]);
            let q = polynomial(&[
                (shift - 1, &[(0, 1)]),
                (-2, &[(1, 2)]),
                (3, &[(2, 1)]),
                (shift + 1, &[]),
            ]);
            let product = divisor.mul(&q, &mut b).unwrap();
            let quotient = product.exact_quotient(&divisor, &mut b).unwrap().unwrap();
            assert_eq!(quotient, q);
            assert_eq!(quotient.mul(&divisor, &mut b).unwrap(), product);
            // A nonconstant divisor cannot also divide this perturbation,
            // since the difference from the original product is one.
            let near = product
                .calculate(Arithmetic::Add, constant(1), &mut b)
                .unwrap();
            assert_eq!(near.exact_quotient(&divisor, &mut b).unwrap(), None);
        }
    }

    #[test]
    fn exact_division_honors_degree_bits_work_and_cancellation() {
        let limits = Limits {
            degree: 4,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let dividend = polynomial(&[(1, &[(0, 4)])]);
        let divisor = polynomial(&[(1, &[(0, 1)]), (1, &[(1, 4)])]);
        // The first lexicographic cancellation would create x^3*y^4.
        // Resource exhaustion must not be reported as nondivisibility.
        assert_eq!(
            dividend
                .exact_quotient(&divisor, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );

        let limits = Limits {
            bits: 7,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let dividend = polynomial(&[(127, &[(0, 1)])]);
        let divisor = Polynomial(BTreeMap::from([(
            [1, 0, 0, 0, 0, 0, 0, 0],
            Q::new(1.into(), 127.into()),
        )]));
        assert_eq!(
            dividend
                .exact_quotient(&divisor, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );

        let limits = Limits {
            work: 5,
            ..Limits::default()
        };
        let dividend = polynomial(&[(1, &[(0, 2)]), (-1, &[])]);
        let divisor = polynomial(&[(1, &[(0, 1)]), (-1, &[])]);
        let mut b = Budget::new(&limits, None);
        assert_eq!(
            dividend
                .exact_quotient(&divisor, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let mut b = Budget::new(&limits, Some(&cancel));
        assert_eq!(
            dividend
                .exact_quotient(&divisor, &mut b)
                .unwrap_err()
                .status,
            Status::Cancelled
        );
    }

    #[test]
    fn compact_terms_cannot_expand_beyond_the_sparse_quotient_cap() {
        let limits = Limits {
            work: 500_000,
            timeout: std::time::Duration::from_secs(5),
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let mut dividend = constant(1);
        let mut divisor = constant(1);
        // prod(x_i^6-1)/prod(x_i-1) has 6^4=1296 terms, although
        // both inputs have only 16 terms and low total degree.
        for axis in 0..4 {
            let x = Polynomial::variable(axis, &mut b).unwrap();
            let d = x
                .clone()
                .calculate(Arithmetic::Subtract, constant(1), &mut b)
                .unwrap();
            let p = x
                .pow(6, &mut b)
                .unwrap()
                .calculate(Arithmetic::Subtract, constant(1), &mut b)
                .unwrap();
            dividend = dividend.mul(&p, &mut b).unwrap();
            divisor = divisor.mul(&d, &mut b).unwrap();
        }
        let fault = dividend.exact_quotient(&divisor, &mut b).unwrap_err();
        assert_eq!(fault.status, Status::ResourceLimitExceeded);
        assert_eq!(fault.detail, "polynomial term limit exceeded");
    }

    #[test]
    fn even_terms_and_univariate_nonvanishing_on_any_axis() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        assert!(constant(1).provably_nonzero(&mut b).unwrap());
        assert!(constant(-3).provably_nonzero(&mut b).unwrap());
        assert!(!constant(0).provably_nonzero(&mut b).unwrap());
        let sign_definite = polynomial(&[(2, &[(0, 2), (1, 4)]), (3, &[(2, 6)]), (1, &[])]);
        assert!(sign_definite.provably_nonzero(&mut b).unwrap());
        assert!(sign_definite.neg().provably_nonzero(&mut b).unwrap());
        assert!(
            !polynomial(&[(1, &[(0, 2)]), (1, &[(1, 2)])])
                .provably_nonzero(&mut b)
                .unwrap()
        );

        for axis in 0..VARIABLES {
            let positive = polynomial(&[(1, &[(axis, 2)]), (1, &[(axis, 1)]), (1, &[])]);
            assert!(positive.provably_nonzero(&mut b).unwrap());
            assert!(
                positive
                    .clone()
                    .pow(2, &mut b)
                    .unwrap()
                    .provably_nonzero(&mut b)
                    .unwrap()
            );
            assert!(positive.neg().provably_nonzero(&mut b).unwrap());
            let quartic = polynomial(&[(1, &[(axis, 4)]), (-3, &[(axis, 2)]), (3, &[])]);
            assert!(quartic.provably_nonzero(&mut b).unwrap());
            let repeated = polynomial(&[(1, &[(axis, 2)]), (-2, &[(axis, 1)]), (1, &[])]);
            assert!(!repeated.provably_nonzero(&mut b).unwrap());
            assert!(
                !polynomial(&[(1, &[(axis, 2)]), (-2, &[])])
                    .provably_nonzero(&mut b)
                    .unwrap()
            );
            assert!(
                !polynomial(&[(1, &[(axis, 3)]), (2, &[])])
                    .provably_nonzero(&mut b)
                    .unwrap()
            );
        }
    }

    #[test]
    fn multivariate_quadratic_nonvanishing_uses_exact_square_completion() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        // Positive semidefinite quadratic, with a compatible shift.
        let square = polynomial(&[(1, &[(0, 1)]), (1, &[(1, 1)]), (2, &[])])
            .pow(2, &mut b)
            .unwrap();
        assert!(!square.provably_nonzero(&mut b).unwrap());
        let shifted = square
            .calculate(Arithmetic::Add, constant(1), &mut b)
            .unwrap();
        assert!(shifted.provably_nonzero(&mut b).unwrap());
        assert!(shifted.neg().provably_nonzero(&mut b).unwrap());

        // Independent positive-definite and zero-minimum quadratics.
        for a in -2..=2 {
            let f = polynomial(&[(1, &[(0, 1)]), (a, &[(1, 1)]), (2, &[])]);
            let g = polynomial(&[(1, &[(1, 1)]), (-3, &[])]);
            let squares = f
                .pow(2, &mut b)
                .unwrap()
                .calculate(Arithmetic::Add, g.pow(2, &mut b).unwrap(), &mut b)
                .unwrap();
            // The squares have a common zero at y=3, x=-3a-2.
            assert!(!squares.provably_nonzero(&mut b).unwrap());
            let positive = squares
                .calculate(Arithmetic::Add, constant(1), &mut b)
                .unwrap();
            assert!(positive.provably_nonzero(&mut b).unwrap());
        }
        let positive = polynomial(&[
            (1, &[(0, 2)]),
            (1, &[(0, 1), (1, 1)]),
            (1, &[(1, 2)]),
            (1, &[(0, 1)]),
            (1, &[(1, 1)]),
            (1, &[]),
        ]);
        assert!(positive.provably_nonzero(&mut b).unwrap());
        for p in [
            polynomial(&[(1, &[(0, 2)]), (-1, &[(1, 2)]), (1, &[])]),
            polynomial(&[(1, &[(0, 2)]), (1, &[(1, 1)]), (1, &[])]),
            polynomial(&[(1, &[(0, 1), (1, 1)]), (1, &[])]),
            polynomial(&[
                (1, &[(0, 2)]),
                (2, &[(0, 1), (1, 1)]),
                (1, &[(1, 2)]),
                (1, &[(0, 1)]),
                (1, &[]),
            ]),
        ] {
            assert!(!p.provably_nonzero(&mut b).unwrap());
        }
        // This quartic truly is positive, but is outside the current
        // multivariate certificates (false is not a proof of a real zero).
        let unresolved = polynomial(&[(1, &[(0, 1)]), (1, &[(1, 1)])])
            .pow(4, &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, constant(1), &mut b)
            .unwrap();
        assert!(!unresolved.provably_nonzero(&mut b).unwrap());
    }

    #[test]
    fn nonvanishing_certificate_respects_intermediate_budgets() {
        let positive = polynomial(&[
            (1, &[(0, 2)]),
            (1, &[(0, 1), (1, 1)]),
            (1, &[(1, 2)]),
            (1, &[(0, 1)]),
            (1, &[(1, 1)]),
            (1, &[]),
        ]);
        // Original coefficients fit 2 bits. Fractions such as 1/4
        // and 3/4 generated during square completion do not.
        let limits = Limits {
            bits: 2,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        assert_eq!(
            positive.provably_nonzero(&mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
        let limits = Limits {
            work: 1,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        assert_eq!(
            positive.provably_nonzero(&mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
    }

    fn divide(top: Polynomial, bottom: Polynomial, b: &mut Budget) -> Fraction {
        Fraction::polynomial(top)
            .calculate(Arithmetic::Divide, Fraction::polynomial(bottom), b)
            .unwrap()
    }

    #[test]
    fn rational_conversion_requires_exact_division_and_no_real_holes() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let q = polynomial(&[(1, &[(0, 1)]), (2, &[(1, 1)]), (3, &[])]);
        let denominator = polynomial(&[
            (1, &[(0, 2)]),
            (2, &[(0, 1), (1, 1)]),
            (1, &[(1, 2)]),
            (1, &[]),
        ]);
        let numerator = denominator.mul(&q, &mut b).unwrap();
        let f = divide(numerator, denominator.clone(), &mut b);
        assert_eq!(f.into_full_polynomial(&mut b).unwrap(), q);
        assert_eq!(
            divide(constant(1), denominator, &mut b)
                .into_full_polynomial(&mut b)
                .unwrap_err()
                .status,
            Status::UnsupportedExpression
        );

        let x = Polynomial::variable(0, &mut b).unwrap();
        for f in [
            divide(x.clone(), x.clone(), &mut b),
            divide(constant(0), x.clone(), &mut b),
            divide(constant(1), x.clone(), &mut b)
                .pow(0, &mut b)
                .unwrap(),
            Fraction::polynomial(constant(1))
                .calculate(
                    Arithmetic::Divide,
                    divide(constant(1), x.clone(), &mut b),
                    &mut b,
                )
                .unwrap(),
        ] {
            // The formulas simplify to polynomials but the original
            // expression still excludes x=0.
            assert_eq!(
                f.into_full_polynomial(&mut b).unwrap_err().status,
                Status::UnsupportedExpression
            );
        }
        let total = polynomial(&[(1, &[(0, 2)]), (1, &[])]);
        let reciprocal = divide(constant(1), total.clone(), &mut b);
        let recovered = Fraction::polynomial(constant(1))
            .calculate(Arithmetic::Divide, reciprocal, &mut b)
            .unwrap();
        assert_eq!(recovered.into_full_polynomial(&mut b).unwrap(), total);
    }

    #[test]
    fn partial_derivative_keeps_original_domain_and_exact_formula() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let p = polynomial(&[(1, &[(0, 1)]), (1, &[(1, 1)])]);
        let q = polynomial(&[(1, &[(0, 1)]), (-1, &[(1, 1)])]);
        let first = divide(p.clone(), q.clone(), &mut b)
            .nth_derivative(0, 1, &mut b)
            .unwrap();
        let first_expected = divide(
            polynomial(&[(-2, &[(1, 1)])]),
            q.clone().pow(2, &mut b).unwrap(),
            &mut b,
        );
        assert_eq!(
            first
                .compare(&first_expected, true, &mut b)
                .unwrap()
                .equivalent(),
            Some(true)
        );
        let second = divide(p, q.clone(), &mut b)
            .nth_derivative(0, 2, &mut b)
            .unwrap();
        let second_expected = divide(
            polynomial(&[(4, &[(1, 1)])]),
            q.pow(3, &mut b).unwrap(),
            &mut b,
        );
        assert_eq!(
            second
                .compare(&second_expected, true, &mut b)
                .unwrap()
                .equivalent(),
            Some(true)
        );

        let x = Polynomial::variable(0, &mut b).unwrap();
        let hole = divide(x.clone(), x.clone(), &mut b)
            .nth_derivative(0, 1, &mut b)
            .unwrap();
        assert_eq!(
            hole.into_full_polynomial(&mut b).unwrap_err().status,
            Status::UnsupportedExpression
        );
        let total_den = polynomial(&[(1, &[(0, 2)]), (1, &[])]);
        let total_num = total_den.mul(&x, &mut b).unwrap();
        let derivative = divide(total_num, total_den, &mut b)
            .nth_derivative(0, 1, &mut b)
            .unwrap();
        assert_eq!(
            derivative.into_full_polynomial(&mut b).unwrap(),
            constant(1)
        );
    }
}
