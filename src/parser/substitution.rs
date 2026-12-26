use super::{Domain, Fault, Kind, Parser, Term};

impl Parser<'_, '_, '_> {
    pub(super) fn substitution(&mut self, depth: usize) -> Result<Term, Fault> {
        self.cursor += 1;
        self.require(
            Kind::LParen,
            "expected subs(expression, variable, value, ...)",
        )?;
        let body = self.sum(depth + 1)?;
        self.require(Kind::Comma, "specify a substitution variable and value")?;
        let mut args = Vec::new();
        loop {
            let at = self.offset();
            let axis = self.axis("expected a declared substitution variable")?;
            if args.iter().any(|(i, _)| *i == axis) {
                return Err(Fault::unsupported("duplicate substitution variable").at(at));
            }
            self.require(Kind::Comma, "specify a replacement expression")?;
            let arg = self.sum(depth + 1)?;
            args.push((axis, arg));
            if !self.take(Kind::Comma) {
                break;
            }
        }
        self.require(Kind::RParen, "expected a closing substitution parenthesis")?;
        if matches!(self.domain, Domain::Multivariate(_)) {
            let args = args
                .into_iter()
                .map(|(i, value)| Ok((i, value.into_fraction()?)))
                .collect::<Result<_, Fault>>()?;
            return body.into_fraction()?.substitute(args, self.budget);
        }
        let (_, arg) = args.pop().expect("one declared generator");
        if matches!(self.domain, Domain::RationalFunction(_)) {
            return Ok(Term::Function(Box::new(
                body.into_function()?
                    .substitute(*arg.into_function()?, self.budget)?,
            )));
        }
        Ok(Term::Polynomial(
            body.polynomial()?
                .substitute(&arg.polynomial()?, self.budget)?,
        ))
    }
}
