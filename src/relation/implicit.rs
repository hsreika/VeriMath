//! Whole-line comparisons without algebraic endpoint enumeration.
use super::{Op, roots};
use crate::algebra::Poly;
use crate::{Budget, Fault, Status, Verdict};

/// A complete real polynomial comparison whose roots could not all be
/// represented as ordered endpoints. Keep it separate from a sign chart:
/// it can be compared with another such comparison, never swept as an interval.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ImplicitPredicate {
    variable: char,
    residual: Poly,
    op: Op,
    at: usize,
}

impl ImplicitPredicate {
    pub(crate) fn new(variable: char, residual: Poly, op: Op, at: usize) -> Self {
        debug_assert!(residual.0.len() > 3);
        Self {
            variable,
            residual,
            op,
            at,
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.residual.0.len()
    }

    pub(crate) fn unresolved(&self) -> Fault {
        roots::unsupported().at(self.at)
    }

    pub(crate) fn is_equation(&self) -> bool {
        matches!(self.op, Op::Eq | Op::Ne)
    }

    pub(crate) fn compare(&self, other: &Self, declared_interval: bool, b: &mut Budget) -> Verdict {
        if self.variable != other.variable {
            return Verdict::new(
                Status::Inconclusive,
                "the ranges describe different variables",
            );
        }
        if !declared_interval && self.is_equation() != other.is_equation() {
            return if self.is_equation() {
                other.unresolved().on("actual")
            } else {
                self.unresolved().on("expected")
            };
        }
        match self.same_solutions(other, b) {
            Ok(true) => Verdict::new(Status::Equivalent, "identical real solution sets"),
            Ok(false) => Verdict::new(Status::NotEquivalent, "real solution sets differ"),
            Err(e) => e.on("comparison"),
        }
    }

    fn same_solutions(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        // Independently prepared operands may have different limits. Apply
        // the current limits before copying or comparing either residual.
        b.charge((self.size() + other.size()) as u64)?;
        for p in [&self.residual, &other.residual] {
            if p.0.len() > b.limits.degree + 1 {
                return Err(Fault::limit("degree limit exceeded"));
            }
            if p.0.iter().any(|c| c.bits() > b.limits.bits) {
                return Err(Fault::limit("coefficient bit limit exceeded"));
            }
        }
        if self.op == other.op && self.residual == other.residual {
            return Ok(true);
        }
        match (self.is_equation(), other.is_equation()) {
            // The finite zero set of a nonzero polynomial cannot equal
            // the complement of another finite set in the real line.
            (true, true) => Ok(self.op == other.op
                && self
                    .residual
                    .clone()
                    .same_real_zeros(other.residual.clone(), b)?),
            (true, false) => self.matches_inequality(other, b),
            (false, true) => other.matches_inequality(self, b),
            (false, false) => self.same_inequality(other, b),
        }
    }

    // An equation or exclusion has constant truth away from its zeros.
    // The inequality must have that same truth in every open cell.
    fn matches_inequality(&self, order: &Self, b: &mut Budget) -> Result<bool, Fault> {
        let outside = self.op.holds(1);
        if order.holds_on_right() != outside || !check_extra(order.residual.clone(), None, b)? {
            return Ok(false);
        }
        if order.op.holds(0) == outside {
            // The inequality is constant even at its own zeros.
            return self.residual.clone().provably_nonzero(b);
        }
        self.residual
            .clone()
            .same_real_zeros(order.residual.clone(), b)
    }

    fn holds_on_right(&self) -> bool {
        let c = self.residual.0.last().expect("nonzero polynomial");
        self.op.holds(if c.is_positive() { 1 } else { -1 })
    }

    fn same_inequality(&self, other: &Self, b: &mut Budget) -> Result<bool, Fault> {
        let right = self.holds_on_right();
        if right != other.holds_on_right() {
            return Ok(false);
        }
        // Write the residuals as G*A and G*B. G is monic, A and B
        // are coprime. At shared roots only the two zero tests matter.
        let common = self.residual.clone().gcd(other.residual.clone(), b)?;
        if self.op.holds(0) != other.op.holds(0) && !common.clone().provably_nonzero(b)? {
            return Ok(false);
        }
        for p in [self, other] {
            let extra = p.residual.clone().quotient(&common, b)?;
            if !check_extra(extra, Some((&common, right == p.op.holds(0))), b)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

// A or B can change sign only at a root of odd multiplicity. The other
// quotient does not vanish there, so such a change separates two open
// cells on which the predicates cannot both agree. This also applies when
// G itself vanishes at the same point and flips both signs together.
fn check_extra(
    extra: Poly,
    exclusive_sign: Option<(&Poly, bool)>,
    b: &mut Budget,
) -> Result<bool, Fault> {
    if extra.0.len() <= 1 {
        return Ok(true);
    }
    if extra.0.len().is_multiple_of(2) {
        return Ok(false); // Odd degree.
    }
    let mut repeated = extra.clone().gcd(extra.derivative(b)?, b)?;
    if repeated.0.len() == 1 {
        return Ok(!extra.has_real_root(b)?);
    }
    let mut layer = extra.quotient(&repeated, b)?;
    let mut odd = true;
    while layer.0.len() > 1 {
        let (exact, shared) = roots::split_layer(layer, &repeated, b)?;
        if odd {
            if exact.has_real_root(b)? {
                return Ok(false);
            }
        } else if let Some((common, positive)) = exclusive_sign
            && exact.0.len() > 1
        {
            // At an exclusive zero of one side, the other side's truth
            // equals its truth at +infinity exactly where G is positive.
            // Common zeros were already checked separately.
            let overlap = exact.clone().gcd(common.clone(), b)?;
            let exclusive = exact.quotient(&overlap, b)?;
            if !all_have_sign(exclusive, common, positive, b)? {
                return Ok(false);
            }
        }
        repeated = repeated.quotient(&shared, b)?;
        layer = shared;
        odd = !odd;
    }
    Ok(true)
}

// D is square-free. Sturm–Tarski sums sign(G) at all real zeros of D
// using D and D'G. The polynomial part of D'G/D has no poles, so reduce
// the second term modulo D. D divides the extra quotient, hence D'G
// never reaches the degree of the original residual.
fn all_have_sign(d: Poly, g: &Poly, positive: bool, b: &mut Budget) -> Result<bool, Fault> {
    if d.0.len() <= 1 {
        return Ok(true);
    }
    if g.0.len() == 1 {
        return Ok(positive || !d.has_real_root(b)?);
    }
    let derivative = d.derivative(b)?;
    let count = d.clone().sturm_index(derivative.clone(), b)?;
    if count == 0 {
        return Ok(true);
    }
    let (_, next) = derivative.mul(g, b)?.div_rem(&d, b)?;
    let sum = d.sturm_index(next, b)?;
    Ok(sum == if positive { count } else { -count })
}
