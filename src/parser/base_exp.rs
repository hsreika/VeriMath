use super::{Kind, Parser, Term};
use crate::Fault;
use crate::multivariate::{BaseExp, Polynomial};

impl Parser<'_, '_, '_> {
    // A variable token inside the exponent selects this path. Check
    // computed bases for constancy and exclusions before using them.
    pub(super) fn positive_base_exponent_ahead(&self, base: &Term, grouped: bool) -> Option<usize> {
        if !self.positive_base_exponents || !self.variable_in_scope {
            return None;
        }
        match base {
            Term::Polynomial(p) if p.0.len() <= 1 => {}
            Term::Multivariate(p) if !p.nonconstant() => {}
            Term::Fraction(_) => {}
            _ => return None,
        }
        let tokens = &self.tokens[self.cursor..];
        let is_variable = |kind: Kind| matches!(kind, Kind::Variable(_) | Kind::Indeterminate(_));
        if !grouped {
            let signed = usize::from(matches!(self.peek(), Kind::Plus | Kind::Minus));
            return tokens
                .get(signed)
                .filter(|token| is_variable(token.kind))
                .map(|_| 1 + signed);
        }
        // Only scan the present group, not following outer operands. The
        // bounded lookahead is charged if it selects a variable power.
        let mut nested = 0usize;
        for (index, token) in tokens.iter().enumerate() {
            if is_variable(token.kind) {
                return Some(index + 1);
            }
            match token.kind {
                Kind::LParen | Kind::LBrace => nested += 1,
                Kind::RParen | Kind::RBrace if nested == 0 => break,
                Kind::RParen | Kind::RBrace => nested -= 1,
                Kind::End => break,
                _ => {}
            }
        }
        None
    }

    pub(super) fn positive_base_power(
        &mut self,
        base: Term,
        closing: Option<Kind>,
        depth: usize,
        at: usize,
    ) -> Result<Term, Fault> {
        if self.input[..at]
            .trim_end_matches([' ', '\t'])
            .ends_with(char::is_whitespace)
        {
            return Err(Fault::unsupported("a power must follow its base on the same line").at(at));
        }
        let number = match base {
            Term::Polynomial(_) => base.constant().map_err(|e| e.at(at))?,
            _ => {
                let p = base.argument(self.budget).map_err(|e| e.at(at))?;
                if p.nonconstant() {
                    return Err(Fault::unsupported("expected a constant rational base").at(at));
                }
                p.into_terms().next().map(|(_, q)| q).unwrap_or_default()
            }
        };
        if !number.is_positive() {
            return Err(Fault::unsupported(
                "a variable exponent requires a positive rational base",
            )
            .at(at));
        }
        let exponent_at = self.offset();
        let exponent = if let Some(end) = closing {
            let expression = self.sum(depth + 1)?;
            self.require(end, "expected closing polynomial exponent delimiter")?;
            expression
                .argument(self.budget)
                .map_err(|e| e.at(exponent_at))?
        } else {
            if !self.follows_on_same_line() {
                return Err(Fault::unsupported("group a multiline polynomial exponent").at(at));
            }
            let negative = self.negative_sign();
            if !self.follows_on_same_line() {
                return Err(Fault::unsupported("group a multiline polynomial exponent").at(at));
            }
            self.charge_operand(depth)?;
            // An ungrouped exponent binds just one named generator, optionally
            // signed. Do not absorb later operators or adjacent factors.
            let index = match self.peek() {
                Kind::Variable(_) => 0,
                Kind::Indeterminate(index) => index,
                _ => return Err(Fault::unsupported("expected a polynomial exponent").at(at)),
            };
            self.cursor += 1;
            let variable =
                Polynomial::variable(index, self.budget).map_err(|e| e.at(exponent_at))?;
            if negative { variable.neg() } else { variable }
        };
        Ok(Term::BaseExp(Box::new(
            BaseExp::apply(number, exponent, self.budget).map_err(|e| e.at(at))?,
        )))
    }
}
