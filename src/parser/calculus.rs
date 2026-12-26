use super::{Fault, Kind, Parser, Term};

impl Parser<'_, '_, '_> {
    pub(super) fn axis(&mut self, message: &'static str) -> Result<usize, Fault> {
        let axis = match self.peek() {
            Kind::Variable(_) if self.variable_in_scope => 0,
            Kind::Indeterminate(i) => i,
            _ => return Err(Fault::unsupported(message).at(self.offset())),
        };
        self.cursor += 1;
        Ok(axis)
    }

    // Parse the body in the current ring. The second argument selects
    // a generator, never a point of evaluation or a fresh binding.
    pub(super) fn calculus(&mut self, depth: usize) -> Result<Term, Fault> {
        let derivative = self.peek() == Kind::Differentiate;
        self.cursor += 1;
        self.require(Kind::LParen, "expected a parenthesized calculus expression")?;
        let value = self.sum(depth + 1)?;
        self.require(Kind::Comma, "specify the calculus variable")?;
        let axis = self.axis("expected a declared calculus variable")?;
        if derivative {
            let order = if self.take(Kind::Comma) {
                let at = self.offset();
                let Kind::Number(literal) = self.peek() else {
                    return Err(
                        Fault::unsupported("expected a nonnegative derivative order").at(at),
                    );
                };
                if !literal.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(Fault::unsupported("expected an integer derivative order").at(at));
                }
                self.cursor += 1;
                // Bound rational quotient recurrences independently of
                // the caller's work setting and the magnitude of the input.
                literal
                    .parse::<usize>()
                    .ok()
                    .filter(|&k| k <= 128)
                    .ok_or_else(|| Fault::limit("derivative order exceeds 128").at(at))?
            } else {
                1
            };
            self.require(Kind::RParen, "expected diff(expression, variable[, order])")?;
            if order > 1 {
                self.budget.charge(order as u64)?;
            }
            return Ok(match value {
                Term::Polynomial(p) => Term::Polynomial(p.nth_derivative(order, self.budget)?),
                Term::Multivariate(p) => {
                    Term::Multivariate(p.nth_derivative(axis, order, self.budget)?)
                }
                Term::Fraction(f) => {
                    Term::Fraction(Box::new(f.nth_derivative(axis, order, self.budget)?))
                }
                Term::Function(f) => {
                    Term::Function(Box::new(f.nth_derivative(order, self.budget)?))
                }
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
            Term::Fraction(f) => Term::Multivariate(
                f.into_full_polynomial(self.budget)?
                    .integral(axis, lo, hi, self.budget)?,
            ),
            Term::Function(f) => Term::Polynomial(f.into_full_polynomial(self.budget)?.integral(
                lo,
                hi,
                self.budget,
            )?),
            _ => {
                return Err(Fault::unsupported(
                    "definite integrals require unrestricted polynomials",
                ));
            }
        })
    }
}
