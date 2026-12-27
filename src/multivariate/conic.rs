//! Exact tests for geometric claims attached to a Cartesian equation.
//! Only the submitted polynomial determines its shape.
use super::Equation;
use crate::algebra::{Q, checked, product, quotient};
use crate::{Budget, Fault};
use num_traits::Zero;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Locus {
    Line,
    Plane,
    Circle,
    Ellipse,
    Hyperbola,
    Parabola,
}

/// Coefficients of ax² + bxy + cy² + dx + ey + f in that order.
pub(crate) struct Conic([Q; 6]);

impl Equation {
    pub(crate) fn nonconstant_affine(&self) -> bool {
        self.affine
            && self
                .residual
                .0
                .keys()
                .any(|powers| powers != &super::CONSTANT)
    }

    pub(crate) fn conic(&self, budget: &mut Budget) -> Result<Option<Conic>, Fault> {
        if self.affine || self.residual.len() > 6 {
            return Ok(None);
        }
        budget.charge(self.residual.len() as u64)?;
        let mut coefficients = std::array::from_fn(|_| Q::zero());
        for (powers, q) in &self.residual.0 {
            if powers[2..].iter().any(|&p| p != 0) {
                return Ok(None);
            }
            let i = match (powers[0], powers[1]) {
                (2, 0) => 0,
                (1, 1) => 1,
                (0, 2) => 2,
                (1, 0) => 3,
                (0, 1) => 4,
                (0, 0) => 5,
                _ => return Ok(None),
            };
            coefficients[i] = q.clone();
        }
        Ok(Some(Conic(coefficients)))
    }
}

impl Conic {
    fn delta(&self, budget: &mut Budget) -> Result<Q, Fault> {
        let [a, b, c, ..] = &self.0;
        let four_ac = product(&Q::from_unsigned(4, 1), &product(a, c, budget)?, budget)?;
        checked(four_ac - product(b, b, budget)?, budget)
    }

    /// Let delta = 4ac - b². The determinant of the homogeneous
    /// conic matrix multiplied by four is w = delta*f - cd² - ae² + bde.
    /// At a finite center the polynomial takes the value w/delta.
    pub(crate) fn shape(&self, budget: &mut Budget) -> Result<Option<Locus>, Fault> {
        let [a, b, c, d, e, f] = &self.0;
        let delta = self.delta(budget)?;
        let head = product(&delta, f, budget)?;
        let cd2 = product(c, &product(d, d, budget)?, budget)?;
        let ae2 = product(a, &product(e, e, budget)?, budget)?;
        let bde = product(b, &product(d, e, budget)?, budget)?;
        let w = checked(
            checked(checked(head - cd2, budget)? - ae2, budget)? + bde,
            budget,
        )?;
        Ok(if w.is_zero() {
            None // a point, lines, or an empty degenerate locus
        } else if delta.is_negative() {
            Some(Locus::Hyperbola)
        } else if delta.is_zero() {
            Some(Locus::Parabola)
        } else if w.is_positive() == a.is_positive() {
            None // definite form with no real points
        } else if a == c && b.is_zero() {
            Some(Locus::Circle)
        } else {
            Some(Locus::Ellipse)
        })
    }

    /// Solve the two linear gradient equations for a non-parabolic,
    /// non-degenerate conic. The determinant is the same delta as above.
    pub(crate) fn center(&self, budget: &mut Budget) -> Result<(Q, Q), Fault> {
        let [a, b, c, d, e, _] = &self.0;
        let delta = self.delta(budget)?;
        let mut coordinate = |p: &Q, u: &Q, v: &Q| {
            let head = product(b, u, budget)?;
            let tail = product(&Q::from_unsigned(2, 1), &product(p, v, budget)?, budget)?;
            quotient(&checked(head - tail, budget)?, &delta, budget)
        };
        Ok((coordinate(c, e, d)?, coordinate(a, d, e)?))
    }

    /// A nondegenerate parabola has a unique point where the gradient
    /// is parallel to the axis (the null direction of the Hessian).
    pub(crate) fn has_vertex(&self, x: &Q, y: &Q, budget: &mut Budget) -> Result<bool, Fault> {
        if !self.contains(x, y, budget)? {
            return Ok(false);
        }
        let [a, b, c, d, e, _] = &self.0;
        let aa = product(a, &Q::from_unsigned(2, 1), budget)?;
        let cc = product(c, &Q::from_unsigned(2, 1), budget)?;
        let mut apply = |p: &Q, q: &Q, u: &Q, v: &Q| {
            let px = product(p, u, budget)?;
            let qy = product(q, v, budget)?;
            checked(px + qy, budget)
        };
        let gx = apply(&aa, b, x, y)?;
        let gy = apply(b, &cc, x, y)?;
        let gx = checked(gx + d, budget)?;
        let gy = checked(gy + e, budget)?;
        Ok(product(&aa, &gx, budget)? == -product(b, &gy, budget)?
            && product(b, &gx, budget)? == -product(&cc, &gy, budget)?)
    }

    pub(crate) fn from_quadratic([c, b, a]: &[Q; 3]) -> Self {
        Self([
            a.clone(),
            Q::zero(),
            Q::zero(),
            b.clone(),
            -Q::from_unsigned(1, 1),
            c.clone(),
        ])
    }

    pub(crate) fn contains(&self, x: &Q, y: &Q, budget: &mut Budget) -> Result<bool, Fault> {
        let [a, b, c, d, e, f] = &self.0;
        let dx = checked(product(a, x, budget)? + product(b, y, budget)?, budget)?;
        let dx = checked(dx + d, budget)?;
        let dy = checked(product(c, y, budget)? + e, budget)?;
        let value = checked(product(&dx, x, budget)? + product(&dy, y, budget)?, budget)?;
        Ok(checked(value + f, budget)?.is_zero())
    }

    /// For a certified circle the radius is positive and its square
    /// follows from completing the square in both coordinates.
    pub(crate) fn radius_squared(&self, budget: &mut Budget) -> Result<Q, Fault> {
        let [a, _, _, d, e, f] = &self.0;
        let sum = checked(product(d, d, budget)? + product(e, e, budget)?, budget)?;
        let four_a = product(&Q::from_unsigned(4, 1), a, budget)?;
        let num = checked(sum - product(&four_a, f, budget)?, budget)?;
        quotient(&num, &product(&four_a, a, budget)?, budget)
    }
}
