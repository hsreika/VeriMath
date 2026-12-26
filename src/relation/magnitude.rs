//! A magnitude can be a whole operand in a real predicate. Keep the
//! sign factors separate so the proof need not expand either square.
use super::{Conjunction, Op, Point};
use crate::algebra::{Poly, Q};
use crate::term::Term;
use crate::{Budget, Fault};
use num_traits::{One, Zero};

/// Equal or opposite polynomial values have the same magnitude everywhere,
/// even if some of their individual real roots cannot be represented.
fn same_magnitude(p: &Poly, q: &Poly, b: &mut Budget) -> Result<bool, Fault> {
    if p.0.len() != q.0.len() {
        return Ok(false);
    }
    b.charge(p.0.len() as u64)?;
    if p == q {
        return Ok(true);
    }
    b.charge(p.0.len() as u64)?;
    Ok(p.0.iter().zip(q.0.iter()).all(|(a, c)| a == &-c))
}

/// A signed or magnitude operand in the real rational-predicate grammar.
/// Polynomial operands have denominator and exclusion guard one.
fn rational_operand<'a>(term: &'a Term, one: &'a Poly) -> Result<([&'a Poly; 3], bool), Fault> {
    match term {
        Term::Polynomial(p) => Ok(([p, one, one], false)),
        Term::Magnitude(p) => Ok(([p, one, one], true)),
        Term::Function(f) => Ok((f.relation_factors(), false)),
        Term::RationalMagnitude(f) => Ok((f.relation_factors(), true)),
        _ => Err(Fault::unsupported(
            "rational predicates require rational polynomial operands",
        )),
    }
}

impl Conjunction {
    pub(super) fn two_magnitudes(
        &mut self,
        p: Poly,
        op: Op,
        q: &Poly,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        // Keep the affine path, and avoid solving irrelevant
        // roots when two higher-degree magnitudes are identical.
        if p.0.len().max(q.0.len()) > 2 && same_magnitude(&p, q, b)? {
            self.left_failures += i32::from(!op.holds(0));
            return Ok(());
        }
        let diff = p.clone().add(q, true, b)?;
        let sum = p.add(q, false, b)?;
        // sign(|P|-|Q|) = sign(P-Q) * sign(P+Q).
        // The common factor |P|+|Q| can be zero only when both
        // expressions vanish, where the two signs are also zero.
        self.record([&diff, &sum], |[d, s]| op.holds(d * s), b)
    }

    /// A rational magnitude has the same original domain as its argument.
    /// For A=N/D and B=M/E on that domain, write U=N*E and V=M*D.
    /// The sign of |A|-|B| is the sign of (U-V)(U+V), since |D*E|
    /// is positive. For a signed B<0 the difference is positive;
    /// otherwise the same product sign applies.
    pub(super) fn intersect_rational_magnitude(
        &mut self,
        lhs: &Term,
        mut op: Op,
        rhs: &Term,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let one = Poly::constant(Q::one());
        let (mut left, left_magnitude) = rational_operand(lhs, &one)?;
        let (mut right, mut right_magnitude) = rational_operand(rhs, &one)?;
        if !left_magnitude {
            debug_assert!(right_magnitude);
            std::mem::swap(&mut left, &mut right);
            right_magnitude = false;
            op = op.reversed();
        }
        let [n, d, excluded] = left;
        let [m, e, other_excluded] = right;
        let domain = [d, e, excluded, other_excluded];
        b.charge(1 + d.0.len().min(e.0.len()) as u64)?;
        let same_denominator = d == e;

        // A single signed comparison can use its original denominator
        // and both original guards. Do not require roots of unrelated
        // numerators when the magnitude difference is already known.
        if same_denominator && same_magnitude(n, m, b)? {
            if right_magnitude || op.holds(0) == op.holds(1) {
                return self.record_domain(domain, op.holds(0), b);
            }
            return self.record_signed_rational_magnitude(domain, m, op, b);
        }
        if m.0.is_empty() {
            if op.holds(0) == op.holds(1) {
                return self.record_domain(domain, op.holds(0), b);
            }
            if n.0.len() <= 1 {
                return self.record_domain(domain, op.holds(i8::from(!n.0.is_empty())), b);
            }
            return self.record_shared(
                [n, d, e, excluded, other_excluded],
                |[n, d, e, g, h]| d != 0 && e != 0 && g != 0 && h != 0 && op.holds(n.abs()),
                b,
            );
        }
        if !right_magnitude
            && let ([m], [e]) = (m.0.as_slice(), e.0.as_slice())
            && m.is_negative() != e.is_negative()
        {
            return self.record_domain(domain, op.holds(1), b);
        }
        if n.0.is_empty() {
            if right_magnitude {
                if op.holds(-1) == op.holds(0) {
                    return self.record_domain(domain, op.holds(0), b);
                }
                // The zero-right case has already returned.
                if m.0.len() == 1 {
                    return self.record_domain(domain, op.holds(-1), b);
                }
            }
            return self.record_shared(
                [m, d, e, excluded, other_excluded],
                |[m, d, e, g, h]| {
                    let sign = if right_magnitude { -m.abs() } else { -m * e };
                    d != 0 && e != 0 && g != 0 && h != 0 && op.holds(sign)
                },
                b,
            );
        }

        let (u, v) = if same_denominator {
            b.charge((n.0.len() + m.0.len()) as u64)?;
            (n.clone(), m.clone())
        } else {
            (n.mul(e, b)?, m.mul(d, b)?)
        };
        b.charge(u.0.len() as u64)?;
        let diff = u.clone().add(&v, true, b)?;
        let sum = u.add(&v, false, b)?;
        if right_magnitude {
            self.record_shared(
                [&diff, &sum, d, e, excluded, other_excluded],
                |[p, q, d, e, g, h]| d != 0 && e != 0 && g != 0 && h != 0 && op.holds(p * q),
                b,
            )
        } else {
            self.record_shared(
                [&diff, &sum, m, d, e, excluded, other_excluded],
                |[p, q, m, d, e, g, h]| {
                    let sign = if m * e < 0 { 1 } else { p * q };
                    d != 0 && e != 0 && g != 0 && h != 0 && op.holds(sign)
                },
                b,
            )
        }
    }

    fn record_signed_rational_magnitude(
        &mut self,
        [d, e, excluded, other_excluded]: [&Poly; 4],
        numerator: &Poly,
        op: Op,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        // Here |A|=|B|, and |A|-B is positive exactly where B<0.
        if let ([n], [den]) = (numerator.0.as_slice(), e.0.as_slice()) {
            let negative = n.is_negative() != den.is_negative();
            return self.record_domain(
                [d, e, excluded, other_excluded],
                op.holds(i8::from(negative)),
                b,
            );
        }
        self.record_shared(
            [numerator, d, e, excluded, other_excluded],
            |[n, d, e, g, h]| d != 0 && e != 0 && g != 0 && h != 0 && op.holds(i8::from(n * e < 0)),
            b,
        )
    }

    fn record_domain(
        &mut self,
        domain: [&Poly; 4],
        holds_everywhere_defined: bool,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if !holds_everywhere_defined {
            // The empty solution requires no real-root representation.
            b.charge(1)?;
            self.left_failures += 1;
            return Ok(());
        }
        self.record_shared(domain, |signs| signs.into_iter().all(|s| s != 0), b)
    }

    /// Rational magnitude links often repeat the very same denominator
    /// or guard. Prove each identical polynomial once, while keeping its
    /// sign in every original position of the logical comparison.
    fn record_shared<const N: usize>(
        &mut self,
        factors: [&Poly; N],
        holds: impl Fn([i8; N]) -> bool,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        let one = Poly::constant(Q::one());
        let mut unique = factors;
        let mut source: [usize; N] = std::array::from_fn(|i| i);
        for i in 0..N {
            for j in 0..i {
                if source[j] != j || factors[i].0.len() != factors[j].0.len() {
                    continue;
                }
                b.charge(1 + factors[i].0.len() as u64)?;
                if factors[i] == factors[j] {
                    source[i] = j;
                    unique[i] = &one;
                    break;
                }
            }
        }
        self.record(unique, |signs| holds(source.map(|i| signs[i])), b)
    }

    pub(super) fn magnitude_vs_constant(
        &mut self,
        p: &Poly,
        op: Op,
        value: Point,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if value < Point::Rational(Q::zero()) {
            self.left_failures += i32::from(!op.holds(1));
            return Ok(());
        }
        // An irrational constant boundary still needs an affine magnitude.
        let [offset, slope] = p.0.as_slice() else {
            return Err(Fault::unsupported(
                "irrational absolute-value boundary requires an affine argument",
            ));
        };
        let lower = value.negative().affine_preimage(offset, slope, b)?;
        let upper = value.affine_preimage(offset, slope, b)?;
        self.sweep([1], vec![(lower, 0), (upper, 0)], |[s]| op.holds(s), b)
    }

    pub(super) fn magnitude_vs_signed(
        &mut self,
        p: &Poly,
        op: Op,
        q: &Poly,
        b: &mut Budget,
    ) -> Result<(), Fault> {
        if p.0.len().max(q.0.len()) > 2 {
            // In these cases the difference can only be zero or positive.
            let constant_membership = op.holds(0) == op.holds(1);
            if q.0.is_empty() {
                if constant_membership {
                    self.left_failures += i32::from(!op.holds(1));
                    return Ok(());
                }
                return self.record([p], |[s]| op.holds(s.abs()), b);
            }

            // A nonzero polynomial with only negative even-power terms
            // is nonpositive. It is strictly negative everywhere if its
            // constant is negative, and otherwise vanishes only at zero.
            b.charge(q.0.len() as u64)?;
            if q.0
                .iter()
                .enumerate()
                .all(|(power, c)| c.is_zero() || power.is_multiple_of(2) && c.is_negative())
            {
                if constant_membership || q.0[0].is_negative() || !p.0[0].is_zero() {
                    self.left_failures += i32::from(!op.holds(1));
                    return Ok(());
                }
                // Here |P|-Q vanishes exactly at zero and is positive on
                // either side. Two occurrences leave that sign unchanged.
                let root = Point::Rational(Q::zero());
                return self.sweep(
                    [1],
                    vec![(root.clone(), 0), (root, 0)],
                    |[s]| op.holds(s),
                    b,
                );
            }

            if same_magnitude(p, q, b)? {
                if constant_membership {
                    self.left_failures += i32::from(!op.holds(1));
                    return Ok(());
                }
                // |P|=|Q|; the difference is positive exactly where Q<0.
                return self.record([q], |[s]| op.holds(i8::from(s < 0)), b);
            }

            // A polynomial which is negative at zero and has no real
            // roots is negative everywhere. Also check the degree and
            // tail sign before invoking the exact nonvanishing proof.
            if q.0[0].is_negative()
                && !q.0.len().is_multiple_of(2)
                && q.0.last().is_some_and(Q::is_negative)
            {
                b.charge(q.0.len() as u64)?;
                if q.clone().provably_nonzero(b)? {
                    self.left_failures += i32::from(!op.holds(1));
                    return Ok(());
                }
            }
        }
        let diff = p.clone().add(q, true, b)?;
        let sum = p.clone().add(q, false, b)?;
        // For Q<0, |P|-Q is positive. Otherwise multiply it by |P|+Q:
        // the sign equals sign(P-Q)*sign(P+Q), including common zeros.
        self.record(
            [&diff, &sum, q],
            |[d, s, q]| op.holds(if q < 0 { 1 } else { d * s }),
            b,
        )
    }
}
