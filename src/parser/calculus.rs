use super::{Fault, Kind, Parser, Term};

impl Parser<'_, '_, '_> {
    // Parse the body in the current ring. The second argument selects
    // a generator, never a point of evaluation or a fresh binding.
    pub(super) fn calculus(&mut self, depth: usize) -> Result<Term, Fault> {
        let derivative = self.peek() == Kind::Differentiate;
        self.cursor += 1;
        self.require(Kind::LParen, "expected a parenthesized calculus expression")?;
        let value = self.sum(depth + 1)?;
        self.require(Kind::Comma, "specify the calculus variable")?;
        let axis = match self.peek() {
            Kind::Variable(_) => 0,
            Kind::Indeterminate(i) => i,
            _ => {
                return Err(
                    Fault::unsupported("expected a declared calculus variable").at(self.offset())
                );
            }
        };
        self.cursor += 1;
        if derivative {
            self.require(Kind::RParen, "expected diff(expression, variable)")?;
            return Ok(match value {
                Term::Polynomial(p) => Term::Polynomial(p.derivative(self.budget)?),
                Term::Multivariate(p) => Term::Multivariate(p.derivative(axis, self.budget)?),
                Term::Fraction(f) => Term::Fraction(Box::new(f.derivative(axis, self.budget)?)),
                Term::Function(f) => Term::Function(Box::new(f.derivative(self.budget)?)),
                _ => {
                    return Err(Fault::unsupported(
                        "derivatives require polynomial or rational operands",
                    ));
                }
            });
        }
        let mut bound = || {
            self.require(Kind::Comma, "supply both rational integration bounds")?;
            let at = self.offset();
            self.sum(depth + 1)?.constant().map_err(|e| e.at(at))
        };
        let lo = bound()?;
        let hi = bound()?;
        self.require(
            Kind::RParen,
            "expected integrate(expression, variable, lower, upper)",
        )?;
        Ok(match value {
            Term::Polynomial(p) => Term::Polynomial(p.integral(lo, hi, self.budget)?),
            Term::Multivariate(p) => Term::Multivariate(p.integral(axis, lo, hi, self.budget)?),
            Term::Function(f) => {
                Term::Polynomial(f.into_full_polynomial()?.integral(lo, hi, self.budget)?)
            }
            _ => {
                return Err(Fault::unsupported(
                    "definite integrals require unrestricted polynomials",
                ));
            }
        })
    }
}
