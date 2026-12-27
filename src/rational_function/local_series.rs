//! Exact local operations for real rational functions at rational centers.
//! The reduced denominator decides continuity of the formula, while the
//! original exclusions decide whether the function is defined there.
//! A removable hole can have a finite limit but no Taylor polynomial of
//! the original partial function at that point.

use num_traits::Zero;

use super::RationalFunction;
use crate::algebra::{Poly, Q, checked, product, quotient};
use crate::{Budget, Fault, Status};

const TAYLOR_ORDER_LIMIT: usize = 128;

impl Poly {
    fn check_local_degree(&self, b: &Budget) -> Result<(), Fault> {
        let degree = self.0.len().saturating_sub(1);
        if degree > b.limits.degree || degree > TAYLOR_ORDER_LIMIT {
            return Err(Fault::limit("polynomial degree limit exceeded"));
        }
        Ok(())
    }

    /// Exact Horner evaluation over Q, with bounded intermediate terms.
    pub(crate) fn evaluate_at(&self, center: &Q, b: &mut Budget) -> Result<Q, Fault> {
        b.charge(1)?;
        self.check_local_degree(b)?;
        if center.bits() > b.limits.bits {
            return Err(Fault::limit("coefficient bit limit exceeded"));
        }
        if center.is_zero() {
            return checked(self.0.first().cloned().unwrap_or_default(), b);
        }
        let Some((leading, rest)) = self.0.split_last() else {
            return checked(Q::zero(), b);
        };
        // Debit the same multiply/add pairs in one bounded step.
        // The initial check still applies to the current clock, degree
        // and center. With smaller bit limits, check each intermediate.
        let (mut value, rest) = if b.limits.bits >= 64
            && b.remaining_work() > 2 * rest.len() as u64
            && let Some((v, left)) = center.integer_horner(&self.0)
        {
            b.charge(1 + 2 * (rest.len() - left.len()) as u64)?;
            (v, left)
        } else {
            (checked(leading.clone(), b)?, rest)
        };
        for coefficient in rest.iter().rev() {
            value = checked(product(&value, center, b)? + coefficient, b)?;
        }
        Ok(value)
    }

    /// Coefficients of P(center+h) through order, omitting degrees above
    /// that of P. Truncated Horner steps multiply by center+h without
    /// constructing unnecessary higher powers or polynomial products.
    fn shifted_coefficients(
        &self,
        center: &Q,
        order: usize,
        b: &mut Budget,
    ) -> Result<Vec<Q>, Fault> {
        self.check_local_degree(b)?;
        let capacity = self.0.len().min(order + 1);
        b.charge(1 + capacity as u64)?;
        if center.is_zero() || capacity == 0 {
            return Ok(self.0[..capacity].to_vec());
        }
        let (leading, rest) = self.0.split_last().expect("nonzero polynomial");
        let mut out = Vec::with_capacity(capacity);
        out.push(leading.clone());
        for source in rest.iter().rev() {
            if out.len() < capacity {
                out.push(Q::zero());
            }
            // Descend so the coefficient from the previous lower
            // power is still available when its successor is updated.
            for k in (1..out.len()).rev() {
                let scaled = product(&out[k], center, b)?;
                out[k] = checked(scaled + &out[k - 1], b)?;
            }
            out[0] = checked(product(&out[0], center, b)? + source, b)?;
        }
        Ok(out)
    }
}

impl RationalFunction {
    fn check_local_inputs(&self, b: &mut Budget) -> Result<(), Fault> {
        b.charge(1)?;
        self.numerator.check_local_degree(b)?;
        self.denominator.check_local_degree(b)?;
        self.excluded.check_local_degree(b)?;
        if self.denominator.0.is_empty() || self.excluded.0.is_empty() {
            return Err(Fault::new(
                Status::Inconclusive,
                "rational function has no admissible neighborhood",
            ));
        }
        Ok(())
    }

    /// A nonzero rational polynomial has only finitely many real zeros.
    /// The retained exclusions therefore leave a punctured neighborhood
    /// at every finite center, even if the center itself is excluded.
    /// After exact reduction, a nonzero denominator value proves the
    /// finite two-sided limit by continuity.
    pub(crate) fn limit_at(&self, center: Q, b: &mut Budget) -> Result<Q, Fault> {
        self.check_local_inputs(b)?;
        let center = checked(center, b)?;
        let denominator = self.denominator.evaluate_at(&center, b)?;
        if denominator.is_zero() {
            return Err(Fault::new(
                Status::Inconclusive,
                "no finite two-sided rational limit at a pole",
            ));
        }
        let numerator = self.numerator.evaluate_at(&center, b)?;
        quotient(&numerator, &denominator, b)
    }

    /// A finite rational limit at either +infinity or -infinity has
    /// the same value. Divide by the highest denominator power; any
    /// excluded inputs are finite in number and cannot affect the tail.
    pub(crate) fn limit_at_infinity(&self, b: &mut Budget) -> Result<Q, Fault> {
        self.check_local_inputs(b)?;
        match self.numerator.0.len().cmp(&self.denominator.0.len()) {
            std::cmp::Ordering::Less => checked(Q::zero(), b),
            std::cmp::Ordering::Equal => quotient(
                self.numerator.0.last().expect("nonzero numerator"),
                self.denominator.0.last().expect("nonzero denominator"),
                b,
            ),
            std::cmp::Ordering::Greater => Err(Fault::new(
                Status::Inconclusive,
                "rational limit at infinity is not finite",
            )),
        }
    }

    /// The requested order is inclusive. The returned coefficients are
    /// in h=x-center, including zeros through the requested order.
    pub(crate) fn taylor_coefficients_at(
        &self,
        center: Q,
        order: usize,
        b: &mut Budget,
    ) -> Result<Vec<Q>, Fault> {
        let center = checked(center, b)?;
        self.check_taylor_center(&center, order, b)?;
        self.local_coefficients(&center, order, b)
    }

    fn check_taylor_center(&self, center: &Q, order: usize, b: &mut Budget) -> Result<(), Fault> {
        self.check_local_inputs(b)?;
        if order > TAYLOR_ORDER_LIMIT || order > b.limits.degree {
            return Err(Fault::limit("Taylor order exceeds degree limit"));
        }
        if self.excluded.evaluate_at(center, b)?.is_zero() {
            return Err(Fault::new(
                Status::Inconclusive,
                "Taylor center is excluded by the original expression",
            ));
        }
        Ok(())
    }

    fn local_coefficients(
        &self,
        center: &Q,
        order: usize,
        b: &mut Budget,
    ) -> Result<Vec<Q>, Fault> {
        let denominator = self.denominator.shifted_coefficients(center, order, b)?;
        let d0 = &denominator[0]; // nonzero denominator polynomial
        if d0.is_zero() {
            return Err(Fault::new(
                Status::Inconclusive,
                "Taylor center has a zero reduced denominator",
            ));
        }
        let numerator = self.numerator.shifted_coefficients(center, order, b)?;

        // With P(a+h)=sum n_k h^k and Q(a+h)=sum d_k h^k,
        // the Taylor series coefficients satisfy Q*T=P modulo h^(order+1).
        // d0 is invertible in Q, so the recurrence determines the unique
        // finite truncation, equal to the Taylor polynomial of P/Q.
        b.charge((order + 1) as u64)?;
        let mut out: Vec<Q> = Vec::with_capacity(order + 1);
        for k in 0..=order {
            b.charge(1)?;
            let mut residual = numerator.get(k).cloned().unwrap_or_default();
            for (j, d) in denominator.iter().enumerate().skip(1).take(k) {
                let earlier = &out[k - j];
                if d.is_zero() || earlier.is_zero() {
                    b.charge(2)?;
                    continue;
                }
                residual = checked(residual - product(d, earlier, b)?, b)?;
            }
            out.push(quotient(&residual, d0, b)?);
        }
        Ok(out)
    }

    /// The ordinary-x polynomial sum c_k*(x-center)^k through order.
    /// Once the local coefficients have been proved, the polynomial
    /// itself is total even if the original function has other holes.
    pub(crate) fn taylor(&self, center: Q, order: usize, b: &mut Budget) -> Result<Poly, Fault> {
        let center = checked(center, b)?;
        self.check_taylor_center(&center, order, b)?;
        if self.denominator.0.len() == 1 && self.numerator.0.len() <= order + 1 {
            // A polynomial of degree at most the requested order is its
            // own Taylor polynomial. Avoid producing intermediate shifted
            // coefficients that might be large even for a small result.
            b.charge(1 + self.numerator.0.len() as u64)?;
            return self.numerator.clone().div(self.denominator.clone(), b);
        }
        let local = Poly::normalize(self.local_coefficients(&center, order, b)?);
        if center.is_zero() || local.0.len() <= 1 {
            return Ok(local);
        }
        Ok(Poly::normalize(
            local.shifted_coefficients(&-center, order, b)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Limits, term::Arithmetic};
    use num_traits::One;

    fn integer(n: i64) -> Q {
        Q::from_integer(n.into())
    }

    fn ratio(n: i64, d: u64) -> Q {
        Q::new(n.into(), d.into())
    }

    fn polynomial(values: &[i64]) -> Poly {
        Poly::normalize(values.iter().copied().map(integer).collect())
    }

    fn fraction(n: &[i64], d: &[i64], b: &mut Budget) -> RationalFunction {
        RationalFunction::polynomial(polynomial(n))
            .calculate(
                Arithmetic::Divide,
                RationalFunction::polynomial(polynomial(d)),
                b,
            )
            .unwrap()
    }

    #[test]
    fn integer_horner_keeps_charges_and_checks_intermediate_products() {
        let p = polynomial(&[1, 2, 3]);
        for bits in [63, 64, 1024] {
            let mut limits = Limits {
                bits,
                work: 6,
                ..Limits::default()
            };
            let mut b = Budget::new(&limits, None);
            assert_eq!(p.evaluate_at(&integer(2), &mut b).unwrap(), integer(17));
            assert_eq!(b.remaining_work(), 0);
            limits.work -= 1;
            let err = p
                .evaluate_at(&integer(2), &mut Budget::new(&limits, None))
                .unwrap_err();
            assert_eq!(err.status, Status::ResourceLimitExceeded);
        }
        // The product 2^63 exceeds 63 bits before the subtraction.
        let overflow = polynomial(&[-1, 1_i64 << 62]);
        let mut limits = Limits {
            bits: 63,
            ..Limits::default()
        };
        let err = overflow
            .evaluate_at(&integer(2), &mut Budget::new(&limits, None))
            .unwrap_err();
        assert_eq!(err.status, Status::ResourceLimitExceeded);
        limits.bits = 64;
        assert_eq!(
            overflow
                .evaluate_at(&integer(2), &mut Budget::new(&limits, None))
                .unwrap(),
            integer(i64::MAX)
        );
        let mixed = Poly::normalize(vec![ratio(1, 2), integer(2), integer(3)]);
        assert_eq!(
            mixed
                .evaluate_at(&integer(2), &mut Budget::new(&limits, None))
                .unwrap(),
            ratio(33, 2)
        );
    }

    #[test]
    fn finite_limits_keep_removable_holes_distinct_from_value_at_center() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let f = fraction(&[1, 0, 1], &[2, 1], &mut b);
        assert_eq!(f.limit_at(integer(1), &mut b).unwrap(), ratio(2, 3));

        // (x^2-1)/(x-1) cancels to x+1, but retains x=1 as excluded.
        let hole = fraction(&[-1, 0, 1], &[-1, 1], &mut b);
        assert_eq!(hole.limit_at(integer(1), &mut b).unwrap(), integer(2));
        assert_eq!(
            hole.taylor(integer(1), 0, &mut b).unwrap_err().status,
            Status::Inconclusive
        );
        assert_eq!(
            hole.taylor(integer(2), 2, &mut b).unwrap(),
            polynomial(&[1, 1])
        );

        let x_over_x = fraction(&[0, 1], &[0, 1], &mut b);
        let zero = RationalFunction::polynomial(polynomial(&[0]))
            .calculate(Arithmetic::Multiply, x_over_x.clone(), &mut b)
            .unwrap();
        let power_zero = x_over_x.pow(0, &mut b).unwrap();
        for (f, expected) in [(zero, integer(0)), (power_zero, integer(1))] {
            assert_eq!(f.limit_at(integer(0), &mut b).unwrap(), expected);
            assert_eq!(
                f.taylor_coefficients_at(integer(0), 2, &mut b)
                    .unwrap_err()
                    .status,
                Status::Inconclusive
            );
        }

        let restricted = RationalFunction::polynomial(polynomial(&[3, 1]))
            .restrict_nonzero(RationalFunction::polynomial(polynomial(&[-1, 2])), &mut b)
            .unwrap();
        assert_eq!(
            restricted.limit_at(ratio(1, 2), &mut b).unwrap(),
            ratio(7, 2)
        );
        assert_eq!(
            restricted
                .taylor(ratio(1, 2), 1, &mut b)
                .unwrap_err()
                .status,
            Status::Inconclusive
        );
    }

    #[test]
    fn genuine_poles_and_unbounded_infinity_limits_are_ungraded() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        for (f, center) in [
            (fraction(&[1], &[0, 1], &mut b), integer(0)),
            (fraction(&[-1, 1], &[1, -2, 1], &mut b), integer(1)),
            (fraction(&[1], &[-1, 2], &mut b), ratio(1, 2)),
        ] {
            let fault = f.limit_at(center.clone(), &mut b).unwrap_err();
            assert_eq!(fault.status, Status::Inconclusive);
            assert_eq!(fault.detail, "no finite two-sided rational limit at a pole");
            assert_eq!(
                f.taylor(center, 3, &mut b).unwrap_err().status,
                Status::Inconclusive
            );
        }
        let f = fraction(&[1], &[1, 0, 1], &mut b);
        assert_eq!(f.limit_at_infinity(&mut b).unwrap(), integer(0));
        let f = fraction(&[1, 0, -2], &[-1, 0, 3], &mut b);
        assert_eq!(f.limit_at_infinity(&mut b).unwrap(), ratio(-2, 3));
        let f = RationalFunction::polynomial(polynomial(&[2, 1]));
        assert_eq!(
            f.limit_at_infinity(&mut b).unwrap_err().status,
            Status::Inconclusive
        );
        let f = fraction(&[0, 1], &[0, 1], &mut b);
        assert_eq!(f.limit_at_infinity(&mut b).unwrap(), integer(1));
    }

    #[test]
    fn exact_local_coefficients_and_expanded_taylor_polynomials() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let geometric = fraction(&[1], &[1, -1], &mut b);
        assert_eq!(
            geometric
                .taylor_coefficients_at(integer(0), 5, &mut b)
                .unwrap(),
            vec![integer(1); 6]
        );
        assert_eq!(
            geometric.taylor(integer(0), 5, &mut b).unwrap(),
            polynomial(&[1, 1, 1, 1, 1, 1])
        );
        // The local variable is h=x-1/2, not the original x.
        assert_eq!(
            geometric
                .taylor_coefficients_at(ratio(1, 2), 2, &mut b)
                .unwrap(),
            vec![integer(2), integer(4), integer(8)]
        );
        assert_eq!(
            geometric.taylor(ratio(1, 2), 2, &mut b).unwrap(),
            polynomial(&[2, -4, 8])
        );
        let reciprocal = fraction(&[1], &[1, 1], &mut b);
        assert_eq!(
            reciprocal
                .taylor_coefficients_at(integer(1), 3, &mut b)
                .unwrap(),
            vec![ratio(1, 2), ratio(-1, 4), ratio(1, 8), ratio(-1, 16)]
        );
        assert_eq!(
            reciprocal.taylor(integer(1), 2, &mut b).unwrap(),
            Poly::normalize(vec![ratio(7, 8), ratio(-1, 2), ratio(1, 8)])
        );
        let repeated = fraction(&[1], &[1, -2, 1], &mut b);
        assert_eq!(
            repeated
                .taylor_coefficients_at(integer(0), 5, &mut b)
                .unwrap(),
            (1..=6).map(integer).collect::<Vec<_>>()
        );
        let zero_constant = fraction(&[0, 1], &[1, -1], &mut b);
        assert_eq!(
            zero_constant
                .taylor_coefficients_at(integer(0), 3, &mut b)
                .unwrap(),
            vec![integer(0), integer(1), integer(1), integer(1)]
        );
    }

    #[test]
    fn ordinary_polynomial_truncation_preserves_center_and_trailing_zeros() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let f = RationalFunction::polynomial(polynomial(&[0, 0, 0, 1]));
        assert_eq!(f.taylor(integer(2), 0, &mut b).unwrap(), polynomial(&[8]));
        assert_eq!(
            f.taylor(integer(2), 1, &mut b).unwrap(),
            polynomial(&[-16, 12])
        );
        assert_eq!(
            f.taylor(integer(2), 6, &mut b).unwrap(),
            polynomial(&[0, 0, 0, 1])
        );
        assert_eq!(
            f.taylor_coefficients_at(integer(2), 6, &mut b).unwrap(),
            [8, 12, 6, 1, 0, 0, 0].map(integer)
        );
        let zero = RationalFunction::polynomial(polynomial(&[0]));
        assert_eq!(
            zero.taylor(integer(2), 4, &mut b).unwrap(),
            polynomial(&[0])
        );
        assert_eq!(
            zero.taylor_coefficients_at(integer(2), 4, &mut b).unwrap(),
            vec![integer(0); 5]
        );
    }

    #[test]
    fn series_coefficients_agree_with_independently_computed_derivatives() {
        let limits = Limits::default();
        let center = ratio(1, 2);
        for a in -2..=2 {
            // At this rational center the denominator is always nonzero.
            let mut b = Budget::new(&limits, None);
            let f = fraction(&[a, 2, -1], &[3, a, 1], &mut b);
            let coefficients = f.taylor_coefficients_at(center.clone(), 6, &mut b).unwrap();
            let mut factorial = Q::one();
            for (order, coefficient) in coefficients.iter().enumerate() {
                let mut b = Budget::new(&limits, None);
                if order != 0 {
                    factorial =
                        product(&factorial, &Q::from_unsigned(order as u64, 1), &mut b).unwrap();
                }
                let derivative = f.clone().nth_derivative(order, &mut b).unwrap();
                let value = derivative.limit_at(center.clone(), &mut b).unwrap();
                assert_eq!(*coefficient, quotient(&value, &factorial, &mut b).unwrap());
            }
        }
    }

    #[test]
    fn expanded_polynomial_satisfies_exact_truncation_identity() {
        let limits = Limits::default();
        let mut b = Budget::new(&limits, None);
        let center = ratio(-2, 3);
        let f = fraction(&[1, 2, 0, -1], &[2, -1, 1], &mut b);
        let taylor = f.taylor(center.clone(), 5, &mut b).unwrap();
        let divisor = Poly::normalize(vec![-&center, Q::one()])
            .pow(6, &mut b)
            .unwrap();
        // Use the existing independent Euclidean division to verify that
        // D*T-P has a zero remainder modulo (x-center)^6.
        let residual = f
            .denominator
            .mul(&taylor, &mut b)
            .unwrap()
            .add(&f.numerator, true, &mut b)
            .unwrap();
        assert!(residual.div_rem(&divisor, &mut b).unwrap().1.0.is_empty());
        // Adding an erroneous constant does not preserve the identity.
        let wrong = taylor.add(&polynomial(&[1]), false, &mut b).unwrap();
        let residual = f
            .denominator
            .mul(&wrong, &mut b)
            .unwrap()
            .add(&f.numerator, true, &mut b)
            .unwrap();
        assert!(!residual.div_rem(&divisor, &mut b).unwrap().1.0.is_empty());
    }

    #[test]
    fn order_coefficient_degree_work_and_cancellation_limits_are_enforced() {
        let limits = Limits {
            degree: 128,
            ..Limits::default()
        };
        let mut b = Budget::new(&limits, None);
        let geometric = fraction(&[1], &[1, -1], &mut b);
        let coefficients = geometric
            .taylor_coefficients_at(integer(0), 128, &mut b)
            .unwrap();
        assert_eq!(coefficients, vec![integer(1); 129]);
        assert_eq!(
            geometric
                .taylor(integer(0), 129, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        let small = Limits {
            degree: 3,
            ..Limits::default()
        };
        let mut b = Budget::new(&small, None);
        assert_eq!(
            geometric.taylor(integer(0), 4, &mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
        let bits = Limits {
            bits: 8,
            ..Limits::default()
        };
        let mut b = Budget::new(&bits, None);
        let increasing = fraction(&[1], &[1, -2], &mut b);
        assert_eq!(
            increasing.taylor(integer(0), 8, &mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
        let large_value = RationalFunction::polynomial(polynomial(&[0, 0, 0, 0, 1]));
        assert_eq!(
            large_value
                .limit_at(integer(10), &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        // The full ordinary-x Taylor polynomial is known, even though
        // shifting would create coefficients too large for this budget.
        assert_eq!(
            large_value.taylor(integer(10), 4, &mut b).unwrap(),
            polynomial(&[0, 0, 0, 0, 1])
        );
        assert_eq!(
            large_value
                .taylor_coefficients_at(integer(10), 4, &mut b)
                .unwrap_err()
                .status,
            Status::ResourceLimitExceeded
        );
        let small = Limits {
            work: 12,
            ..Limits::default()
        };
        let mut b = Budget::new(&small, None);
        assert_eq!(
            geometric.taylor(integer(0), 5, &mut b).unwrap_err().status,
            Status::ResourceLimitExceeded
        );
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let mut b = Budget::new(&limits, Some(&cancel));
        assert_eq!(
            geometric.limit_at(integer(0), &mut b).unwrap_err().status,
            Status::Cancelled
        );
    }
}
