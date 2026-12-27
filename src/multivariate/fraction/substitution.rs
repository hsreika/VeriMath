//! Simultaneous substitution in sparse rational functions. All images
//! live in the original ring. In particular a swap never rewrites an
//! expression that was just inserted.
use super::Fraction;
use crate::multivariate::{
    Arithmetic, Budget, CONSTANT, Fault, Polynomial, Powers, Q, Status, TERM_LIMIT,
};
use crate::term::Term;
use num_traits::One;
use std::collections::BTreeMap;

fn is_one(p: &Polynomial) -> bool {
    p.len() == 1 && p.0.get(&CONSTANT).is_some_and(One::is_one)
}

#[derive(Default)]
struct PowersCache {
    values: BTreeMap<(usize, bool, u8), Polynomial>,
    terms: usize,
}

impl PowersCache {
    fn product(
        &mut self,
        mut term: Polynomial,
        axis: usize,
        denominator: bool,
        value: &Polynomial,
        degree: u8,
        b: &mut Budget,
    ) -> Result<Polynomial, Fault> {
        if degree == 0 || term.len() == 0 {
            return Ok(term);
        }
        if degree == 1 {
            return term.mul(value, b);
        }
        b.charge(1)?;
        let key = (axis, denominator, degree);
        if let Some(power) = self.values.get(&key) {
            return term.mul(power, b);
        }
        b.charge(value.len() as u64)?;
        let power = value.clone().pow(degree.into(), b)?;
        term = term.mul(&power, b)?;
        if self.terms + power.len() <= 4 * TERM_LIMIT {
            self.terms += power.len();
            self.values.insert(key, power);
        }
        Ok(term)
    }
}

// Every substituted axis i contributes a_i^e b_i^(m_i-e). The common
// denominator product b_i^m_i cancels between top and bottom. Each b_i is
// nonzero on the replacement's original domain, retained separately.
fn degrees(
    parts: &[&Polynomial],
    args: &[(usize, Fraction)],
    b: &mut Budget,
) -> Result<Powers, Fault> {
    let mut max = CONSTANT;
    for p in parts {
        b.charge((p.len() * args.len()) as u64)?;
        for powers in p.0.keys() {
            for (axis, _) in args {
                max[*axis] = max[*axis].max(powers[*axis]);
            }
        }
    }
    Ok(max)
}

fn mapped(
    p: Polynomial,
    degrees: Powers,
    args: &[(usize, Fraction)],
    cache: &mut PowersCache,
    b: &mut Budget,
) -> Result<Polynomial, Fault> {
    let mut out = Polynomial(BTreeMap::new());
    for (powers, c) in p.into_terms() {
        let mut rest = powers;
        for (axis, _) in args {
            rest[*axis] = 0;
        }
        let mut term = Polynomial(BTreeMap::from([(rest, c)]));
        for (axis, arg) in args {
            b.charge(1)?;
            let e = powers[*axis];
            term = cache.product(term, *axis, false, &arg.top, e, b)?;
            if !is_one(&arg.bottom) {
                term = cache.product(term, *axis, true, &arg.bottom, degrees[*axis] - e, b)?;
            }
        }
        out = out.calculate(Arithmetic::Add, term, b)?;
    }
    Ok(out)
}

impl Fraction {
    /// Verify a calculation in (u,x,y) when the response independently
    /// specifies u². Rewrite every even u-power as a power of a third
    /// variable in (x,y,u²), including the guard. The map is injective
    /// on these monomials. Odd powers would require a choice of sign.
    pub(crate) fn bind_square(mut self, value: Q, b: &mut Budget) -> Result<Polynomial, Fault> {
        if !value.is_positive() {
            return Err(Fault::unsupported(
                "expected a positive squared axis length",
            ));
        }
        b.charge(self.size() as u64)?;
        for p in [&mut self.top, &mut self.bottom, &mut self.guard] {
            let original = std::mem::take(&mut p.0);
            for (mut powers, c) in original {
                if powers[0] % 2 != 0 || powers[3..].iter().any(|&e| e != 0) {
                    return Err(Fault::unsupported(
                        "the calculation does not depend on the squared parameter alone",
                    ));
                }
                powers[0] /= 2;
                powers[..3].rotate_left(1);
                p.0.insert(powers, c);
            }
        }
        let argument = Self::polynomial(Polynomial::constant(value));
        self.substitute(vec![(2, argument)], b)?.into_multivariate()
    }

    pub(crate) fn substitute(
        self,
        args: Vec<(usize, Self)>,
        b: &mut Budget,
    ) -> Result<Term, Fault> {
        let mut cache = PowersCache::default();
        let common = degrees(&[&self.top, &self.bottom], &args, b)?;
        let exclusions = degrees(&[&self.guard], &args, b)?;
        let mut guard = mapped(self.guard, exclusions, &args, &mut cache, b)?;
        if guard.len() == 0 {
            return Err(Fault::new(
                Status::Inconclusive,
                "substitution leaves no admissible real input",
            ));
        }
        let bottom = mapped(self.bottom, common, &args, &mut cache, b)?;
        if bottom.len() == 0 {
            return Err(Fault::new(
                Status::Inconclusive,
                "division by zero after substitution",
            ));
        }
        let top = mapped(self.top, common, &args, &mut cache, b)?;
        // Eager coordinate maps retain the guards of unused images too.
        for (_, arg) in args {
            guard = Self::union(guard, arg.guard, b)?;
        }
        if !guard.nonconstant() && !bottom.nonconstant() {
            let value = if is_one(&bottom) {
                top
            } else {
                top.calculate(Arithmetic::Divide, bottom, b)?
            };
            Ok(Term::Multivariate(value))
        } else {
            Ok(Term::Fraction(Box::new(Self { top, bottom, guard })))
        }
    }
}
