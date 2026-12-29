use super::{Domain, Kind, Parser};
use crate::algebra::{Q, decimal};
use crate::term::{Arithmetic, Term};
use crate::{Fault, logarithm::Logarithm};

impl Parser<'_, '_, '_> {
    pub(super) fn logarithm(&mut self, depth: usize) -> Result<Term, Fault> {
        let call = self.offset();
        let based = self.peek() == Kind::Log;
        if matches!(self.domain, Domain::RationalFunction(_)) && !self.declared_derivative() {
            return Err(Fault::unsupported(
                "a natural logarithm in a rational function requires differentiation",
            )
            .at(call));
        }
        self.cursor += 1;
        let base = if based {
            if !self.follows_on_same_line() || !self.take(Kind::Subscript) {
                return Err(Fault::unsupported("specify a logarithm base or use ln").at(call));
            }
            let at = self.offset();
            if !self.follows_on_same_line() {
                return Err(
                    Fault::unsupported("expected a logarithm base on the same line").at(at),
                );
            }
            let base = if self.peek() == Kind::LBrace {
                self.group(depth)?.constant().map_err(|e| e.at(at))?
            } else if let Kind::Number(s) = self.peek()
                && s.len() == 1
            {
                self.cursor += 1;
                decimal(s, self.budget).map_err(|e| e.at(at))?
            } else {
                return Err(Fault::unsupported(
                    "enclose a multi-digit or fractional logarithm base in braces",
                )
                .at(at));
            };
            Some(base)
        } else {
            None
        };
        if !self.follows_on_same_line() {
            return Err(
                Fault::unsupported("expected a logarithm argument on the same line").at(call),
            );
        }
        let at = self.offset();
        let grouped = if self.peek() == Kind::LBrace {
            Some(self.group(depth)?)
        } else if self.opens_parenthesis() {
            let sized = self.take(Kind::LeftSize);
            self.cursor += 1;
            let arg = self.sum(depth + 1)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            self.require(Kind::RParen, "expected closing logarithm parenthesis")?;
            Some(arg)
        } else {
            None
        };
        if self.declared_derivative() && !based {
            // Certify the original domain before an outer sum or zero
            // multiplier can cancel this operand. Its value is not known.
            let (argument, absolute) = match grouped {
                Some(Term::RationalMagnitude(argument)) => (argument, true),
                Some(Term::Magnitude(p)) => (Term::Polynomial(p).into_function()?, true),
                Some(arg) => (arg.into_function().map_err(|e| e.at(at))?, false),
                None => {
                    return Err(Fault::unsupported("group the natural logarithm argument").at(at));
                }
            };
            let slope = argument
                .logarithmic_derivative(absolute, self.budget)
                .map_err(|e| e.at(call))?;
            return Ok(Term::KnownDerivative(Box::new(slope)));
        }
        let arg = match grouped {
            Some(arg) => arg.constant(),
            None => self.bare_log_argument(depth),
        }
        .map_err(|e| if e.offset.is_some() { e } else { e.at(at) })?;
        Logarithm::evaluate(arg, base, self.budget).map_err(|e| e.at(call))
    }

    fn bare_log_argument(&mut self, depth: usize) -> Result<Q, Fault> {
        let q = match self.peek() {
            Kind::Variable(_) if self.substitution.is_some() => self
                .substituted_atom()?
                .into_rational()
                .map_err(|_| Fault::unsupported("expected a rational logarithm argument"))?,
            Kind::Number(s) => {
                self.cursor += 1;
                decimal(s, self.budget)?
            }
            Kind::Frac => {
                self.cursor += 1;
                let a = self.group(depth)?;
                let b = self.group(depth)?;
                a.calculate(Arithmetic::Divide, b, self.budget)?
                    .constant()?
            }
            _ => {
                return Err(Fault::unsupported(
                    "expected a grouped rational logarithm argument or a numeric literal",
                ));
            }
        };
        if !matches!(
            self.peek(),
            Kind::End
                | Kind::Plus
                | Kind::Minus
                | Kind::RParen
                | Kind::RBrace
                | Kind::RightSize
                | Kind::Comma
                | Kind::RBracket
                | Kind::Relation(_)
        ) {
            return Err(
                Fault::unsupported("group the logarithm argument to clarify its extent")
                    .at(self.offset()),
            );
        }
        Ok(q)
    }
}
