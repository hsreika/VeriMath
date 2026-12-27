//! Exact real zero sets and geometric claims for plane equations.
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

/// The rank-one case still needs a univariate discriminant to decide
/// between two parallel lines, a double line and the empty set.
enum Geometry {
    Proper(Locus),
    IntersectingLines,
    RankOne,
    Point,
    Empty,
}

/// Non-proportional residuals can define the same real point, line or
/// empty set. The other plane quadratics are determined up to scale.
#[derive(PartialEq, Eq)]
enum PlaneSet<'a> {
    ByResidual(&'a Equation),
    Empty,
    Point(Q, Q),
    LineX(Q, Q), // x + s*y + t = 0
    LineY(Q),    // y + t = 0
}

impl PlaneSet<'_> {
    fn line(d: &Q, e: &Q, f: &Q, budget: &mut Budget) -> Result<Self, Fault> {
        if d.is_zero() {
            Ok(Self::LineY(quotient(f, e, budget)?))
        } else {
            Ok(Self::LineX(
                quotient(e, d, budget)?,
                quotient(f, d, budget)?,
            ))
        }
    }
}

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
        if self.affine {
            return Ok(None);
        }
        self.plane_coefficients(budget)
    }

    /// Called only for two explicitly declared real coordinates. Both
    /// residuals must have total degree at most two, including after
    /// moving *all* terms to one side.
    pub(crate) fn same_plane_set(
        &self,
        other: &Self,
        budget: &mut Budget,
    ) -> Result<Option<bool>, Fault> {
        let Some(left) = self.plane_coefficients(budget)? else {
            return Ok(None);
        };
        let Some(right) = other.plane_coefficients(budget)? else {
            return Ok(None);
        };
        Ok(Some(
            left.real_set(self, budget)? == right.real_set(other, budget)?,
        ))
    }

    fn plane_coefficients(&self, budget: &mut Budget) -> Result<Option<Conic>, Fault> {
        if self.residual.len() > 6 {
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
    fn geometry(&self, budget: &mut Budget) -> Result<Geometry, Fault> {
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
            if delta.is_negative() {
                Geometry::IntersectingLines
            } else if delta.is_zero() {
                Geometry::RankOne
            } else {
                Geometry::Point
            }
        } else if delta.is_negative() {
            Geometry::Proper(Locus::Hyperbola)
        } else if delta.is_zero() {
            Geometry::Proper(Locus::Parabola)
        } else if w.is_positive() == a.is_positive() {
            Geometry::Empty
        } else if a == c && b.is_zero() {
            Geometry::Proper(Locus::Circle)
        } else {
            Geometry::Proper(Locus::Ellipse)
        })
    }

    /// A geometric label in a completion requires a proper real locus.
    pub(crate) fn shape(&self, budget: &mut Budget) -> Result<Option<Locus>, Fault> {
        Ok(match self.geometry(budget)? {
            Geometry::Proper(kind) => Some(kind),
            _ => None,
        })
    }

    fn real_set<'a>(&self, eq: &'a Equation, budget: &mut Budget) -> Result<PlaneSet<'a>, Fault> {
        let [a, b, c, d, e, f] = &self.0;
        if eq.affine {
            if !d.is_zero() || !e.is_zero() {
                return PlaneSet::line(d, e, f, budget);
            }
            return Ok(if f.is_zero() {
                PlaneSet::ByResidual(eq) // only the zero polynomial vanishes everywhere
            } else {
                PlaneSet::Empty
            });
        }
        match self.geometry(budget)? {
            // On v=u² a quadratic vanishing identically must be a
            // multiple of v-u² (compare the five coefficients). On
            // u²±v²=1 both signs of v occur on an interval, forcing
            // the odd part to vanish. Substituting v² fixes the rest
            // up to scale. Invertible affine changes preserve this.
            // For two distinct lines both linear factors must divide
            // the quadratic, again determining it up to scale.
            Geometry::Proper(_) | Geometry::IntersectingLines => Ok(PlaneSet::ByResidual(eq)),
            Geometry::Empty => Ok(PlaneSet::Empty),
            Geometry::Point => {
                let (x, y) = self.center(budget)?;
                Ok(PlaneSet::Point(x, y))
            }
            Geometry::RankOne => {
                // With delta=w=0 and a!=0, 2ae=bd and
                // 4aP=(2ax+by+d)²-(d²-4af). Swap axes if needed.
                let swap = a.is_zero();
                let (leading, linear) = if swap { (c, e) } else { (a, d) };
                let twice = product(&Q::from_unsigned(2, 1), leading, budget)?;
                let twice_f = product(&Q::from_unsigned(2, 1), f, budget)?;
                let discriminant = checked(
                    product(linear, linear, budget)? - product(&twice, &twice_f, budget)?,
                    budget,
                )?;
                if discriminant.is_negative() {
                    Ok(PlaneSet::Empty)
                } else if discriminant.is_positive() {
                    Ok(PlaneSet::ByResidual(eq)) // two distinct parallel lines
                } else if swap {
                    PlaneSet::line(b, &twice, linear, budget)
                } else {
                    PlaneSet::line(&twice, b, linear, budget)
                }
            }
        }
    }

    /// Solve the two linear gradient equations when delta is nonzero.
    /// The solution also locates a singleton real zero set.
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
