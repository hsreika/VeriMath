use num_traits::Zero;

use super::{Builtin, Domain, Fault, Kind, Parser, Poly, Term};

impl Parser<'_, '_, '_> {
    pub(super) fn declared_derivative(&self) -> bool {
        self.in_derivative && matches!(self.domain, Domain::RationalFunction(_))
    }

    pub(super) fn axis(&mut self, message: &'static str) -> Result<usize, Fault> {
        let axis = match self.peek() {
            Kind::Variable(_) if self.variable_in_scope => 0,
            Kind::Indeterminate(i) => i,
            _ => return Err(Fault::unsupported(message).at(self.offset())),
        };
        self.cursor += 1;
        Ok(axis)
    }

    fn rational_point(&mut self, depth: usize) -> Result<super::Q, Fault> {
        let at = self.offset();
        let point = self.sum(depth + 1)?;
        // A nested calculation may return a constant in the rational
        // function ring. Its value is usable only on the full real line.
        let total = match point {
            Term::Function(f) if matches!(self.domain, Domain::RationalFunction(_)) => {
                Term::Polynomial(f.into_full_polynomial(self.budget).map_err(|e| e.at(at))?)
            }
            term => term,
        };
        total.constant().map_err(|e| e.at(at))
    }

    fn order(&mut self, op: Builtin) -> Result<usize, Fault> {
        let derivative = op == Builtin::Differentiate;
        let at = self.offset();
        let Kind::Number(literal) = self.peek() else {
            return Err(Fault::unsupported(if derivative {
                "expected a nonnegative derivative order"
            } else {
                "expected a nonnegative Taylor order"
            })
            .at(at));
        };
        if !literal.bytes().all(|c| c.is_ascii_digit()) {
            return Err(Fault::unsupported(if derivative {
                "expected an integer derivative order"
            } else {
                "expected an integer Taylor order"
            })
            .at(at));
        }
        self.cursor += 1;
        // Never use a user-supplied literal as an unbounded loop count.
        literal
            .parse::<usize>()
            .ok()
            .filter(|&k| k <= 128)
            .ok_or_else(|| {
                Fault::limit(if derivative {
                    "derivative order exceeds 128"
                } else {
                    "Taylor order exceeds 128"
                })
                .at(at)
            })
    }

    // Parse the body in the current ring. The second argument selects
    // a generator, never a point of evaluation or a fresh binding.
    pub(super) fn call(&mut self, op: Builtin, depth: usize) -> Result<Term, Fault> {
        if op == Builtin::Substitute {
            return self.substitution(depth);
        }
        self.cursor += 1;
        self.require(Kind::LParen, "expected a parenthesized calculus expression")?;
        // A symbolic ln or atan may supply a rational slope while parsing
        // the body of diff. Restore the scope before reading any further
        // arguments, including when the body fails.
        let previous = self.in_derivative;
        self.in_derivative = op == Builtin::Differentiate;
        let value = self.sum(depth + 1);
        self.in_derivative = previous;
        let value = value?;
        self.require(Kind::Comma, "specify the calculus variable")?;
        let axis = self.axis("expected a declared calculus variable")?;
        if matches!(op, Builtin::Limit | Builtin::Taylor | Builtin::Coefficient) {
            return self.local_series(op, value, axis, depth);
        }
        if op == Builtin::Differentiate {
            let order = if self.take(Kind::Comma) {
                self.order(op)?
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
                Term::Waves(w) => {
                    Term::Waves(Box::new(w.nth_derivative(axis, order, self.budget)?))
                }
                Term::Fraction(f) => {
                    Term::Fraction(Box::new(f.nth_derivative(axis, order, self.budget)?))
                }
                Term::Function(f) => {
                    Term::Function(Box::new(f.nth_derivative(order, self.budget)?))
                }
                // A closed angle or algebraic constant has no free variable.
                // A partial rational function never takes either form.
                Term::Angle(_) | Term::Constant(_)
                    if order > 0 && matches!(self.domain, Domain::RationalFunction(_)) =>
                {
                    Term::Polynomial(Poly::constant(super::Q::zero()))
                }
                Term::KnownDerivative(slope) => {
                    let remaining = order.checked_sub(1).ok_or_else(|| {
                        Fault::unsupported("a known slope needs a positive derivative order")
                    })?;
                    Term::Function(Box::new(slope.nth_derivative(remaining, self.budget)?))
                }
                _ => {
                    return Err(Fault::unsupported(
                        "expected a supported polynomial, rational or elementary derivative",
                    ));
                }
            });
        }
        let mut bound = || {
            self.require(Kind::Comma, "supply both rational integration bounds")?;
            self.rational_point(depth)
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
            Term::Waves(w) => Term::Waves(Box::new(w.integral(axis, lo, hi, self.budget)?)),
            Term::Fraction(f) => Term::Multivariate(
                f.into_full_polynomial(self.budget)?
                    .integral(axis, lo, hi, self.budget)?,
            ),
            Term::Function(f) if matches!(self.domain, Domain::RationalFunction(_)) => {
                Term::Polynomial(f.integral(lo, hi, self.budget)?)
            }
            Term::Function(f) => Term::Polynomial(f.into_full_polynomial(self.budget)?.integral(
                lo,
                hi,
                self.budget,
            )?),
            _ => {
                return Err(Fault::unsupported(
                    "expected an unrestricted polynomial or supported elementary integrand",
                ));
            }
        })
    }

    fn local_series(
        &mut self,
        op: Builtin,
        value: Term,
        axis: usize,
        depth: usize,
    ) -> Result<Term, Fault> {
        self.require(Kind::Comma, "specify the expansion or limit point")?;
        let at = self.offset();
        let signed = matches!(self.peek(), Kind::Plus | Kind::Minus);
        if op == Builtin::Limit
            && self
                .tokens
                .get(self.cursor + usize::from(signed))
                .is_some_and(|t| t.kind == Kind::Infinity)
        {
            let f = value.into_function()?;
            self.cursor += 1 + usize::from(signed);
            self.require(Kind::RParen, "expected limit(expression, variable, point)")?;
            let q = f.limit_at_infinity(self.budget).map_err(|e| e.at(at))?;
            return Ok(Term::Polynomial(Poly::constant(q)));
        }

        let center = self.rational_point(depth)?;
        let order = if op == Builtin::Limit {
            self.require(Kind::RParen, "expected limit(expression, variable, point)")?;
            0
        } else {
            self.require(Kind::Comma, "specify the Taylor order")?;
            let order_at = self.offset();
            let order = self.order(op)?;
            if order > self.budget.limits.degree {
                return Err(Fault::limit("Taylor order exceeds degree limit").at(order_at));
            }
            self.require(Kind::RParen, "expected a closing Taylor parenthesis")?;
            order
        };
        if matches!(
            value,
            Term::Waves(_) | Term::Multivariate(_) | Term::Fraction(_)
        ) {
            // This path admits only entire expressions, so the limit at
            // a finite point equals the constant term. Keep the elementary
            // representation even after cancellation for extraction checks.
            let sum = value
                .into_waves(self.budget)?
                .local_series(axis, center, order, op == Builtin::Coefficient, self.budget)
                .map_err(|e| e.at(at))?;
            return Ok(Term::Waves(Box::new(sum)));
        }
        let f = value.into_function()?;
        if op == Builtin::Limit {
            let q = f.limit_at(center, self.budget).map_err(|e| e.at(at))?;
            return Ok(Term::Polynomial(Poly::constant(q)));
        }
        if op == Builtin::Coefficient {
            let mut coeffs = f
                .taylor_coefficients_at(center, order, self.budget)
                .map_err(|e| e.at(at))?;
            return Ok(Term::Polynomial(Poly::constant(
                coeffs.pop().expect("coefficient zero included"),
            )));
        }
        let p = f.taylor(center, order, self.budget).map_err(|e| e.at(at))?;
        let promote = matches!(self.domain, Domain::RationalFunction(_)) && p.0.len() > 1;
        let term = Term::Polynomial(p);
        Ok(if promote {
            Term::Function(term.into_function()?)
        } else {
            term
        })
    }
}
