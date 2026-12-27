//! Simultaneous substitution in sparse rational functions. All images
//! live in the original ring. In particular a swap never rewrites an
//! expression that was just inserted.
use super::Fraction;
use crate::multivariate::VARIABLES;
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

// Remove every original exponent before applying any image. In
// particular a variable introduced by the first image is never visited
// again, even when it is itself among the coordinates being replaced.
fn map_terms<T>(
    p: Polynomial,
    args: &[(usize, T)],
    b: &mut Budget,
    mut product: impl FnMut(Polynomial, usize, u8, &T, &mut Budget) -> Result<Polynomial, Fault>,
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
            term = product(term, *axis, powers[*axis], arg, b)?;
        }
        // A first term already has unique, checked monomials. Keep the
        // charge for each vacant insertion while reusing its map.
        if out.0.is_empty() && term.len() <= TERM_LIMIT {
            b.charge(term.len() as u64)?;
            out = term;
        } else {
            out = out.calculate(Arithmetic::Add, term, b)?;
        }
    }
    Ok(out)
}

fn mapped(
    p: Polynomial,
    degrees: Powers,
    args: &[(usize, Fraction)],
    cache: &mut PowersCache,
    b: &mut Budget,
) -> Result<Polynomial, Fault> {
    map_terms(p, args, b, |term, axis, e, arg, b| {
        let term = cache.product(term, axis, false, &arg.top, e, b)?;
        if is_one(&arg.bottom) {
            Ok(term)
        } else {
            cache.product(term, axis, true, &arg.bottom, degrees[axis] - e, b)
        }
    })
}

// A coordinate projection or a specialization at zero or one only
// removes terms or relabels powers. Total degree can never increase.
#[derive(Clone, Copy)]
enum Image {
    Zero,
    One,
    Variable(usize),
}

impl Image {
    fn simple(p: &Polynomial) -> Option<Self> {
        if p.len() == 0 {
            return Some(Self::Zero);
        }
        let (powers, q) = p.0.first_key_value()?;
        if p.len() != 1 || !q.is_one() {
            return None;
        }
        if *powers == CONSTANT {
            return Some(Self::One);
        }
        let axis = powers.iter().position(|&e| e == 1)?;
        let mut unit = CONSTANT;
        unit[axis] = 1;
        (*powers == unit).then_some(Self::Variable(axis))
    }
}

/// A map defined on the whole real space, with one bounded cache
/// shared by all the component polynomials of a single substitution.
pub(in crate::multivariate) struct PolynomialMap {
    args: Vec<(usize, Polynomial)>,
    axes: Option<[Image; VARIABLES]>,
    cache: PowersCache,
}

impl PolynomialMap {
    fn axes(args: &[(usize, Polynomial)]) -> Option<[Image; VARIABLES]> {
        let mut axes = std::array::from_fn(Image::Variable);
        for (axis, image) in args {
            axes[*axis] = Image::simple(image)?;
        }
        Some(axes)
    }

    pub(in crate::multivariate) fn new(args: Vec<(usize, Polynomial)>) -> Self {
        Self {
            axes: Self::axes(&args),
            args,
            cache: PowersCache::default(),
        }
    }

    pub(in crate::multivariate) fn apply(
        &mut self,
        p: Polynomial,
        b: &mut Budget,
    ) -> Result<Polynomial, Fault> {
        if !p.nonconstant() {
            return Ok(p);
        }
        if let Some(axes) = self.axes {
            let mut out = Polynomial(BTreeMap::new());
            'term: for (powers, q) in p.into_terms() {
                b.charge(1)?;
                let mut next = CONSTANT;
                for (i, e) in powers.into_iter().enumerate() {
                    if e != 0 {
                        match axes[i] {
                            Image::Zero => continue 'term,
                            Image::One => (),
                            Image::Variable(axis) => next[axis] += e,
                        }
                    }
                }
                out.accumulate(next, q, b)?;
            }
            return Ok(out);
        }
        map_terms(p, &self.args, b, |term, axis, e, arg, b| {
            self.cache.product(term, axis, false, arg, e, b)
        })
    }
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
