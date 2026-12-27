use super::{Budget, Domain, Fault, Kind, Parser, Term};

impl Parser<'_, '_, '_> {
    fn substitution_arguments<T>(
        &mut self,
        depth: usize,
        image: impl Fn(Term, &mut Budget) -> Result<T, Fault>,
    ) -> Result<Vec<(usize, T)>, Fault> {
        let mut args = Vec::new();
        loop {
            let at = self.offset();
            let axis = self.axis("expected a declared substitution variable")?;
            if args.iter().any(|(i, _)| *i == axis) {
                return Err(Fault::unsupported("duplicate substitution variable").at(at));
            }
            self.require(Kind::Comma, "specify a replacement expression")?;
            let start = self.offset();
            let value = self.sum(depth + 1)?;
            let arg = image(value, self.budget).map_err(|e| e.at(start))?;
            args.push((axis, arg));
            if !self.take(Kind::Comma) {
                break;
            }
        }
        self.require(Kind::RParen, "expected a closing substitution parenthesis")?;
        Ok(args)
    }

    pub(super) fn substitution(&mut self, depth: usize) -> Result<Term, Fault> {
        self.cursor += 1;
        self.require(
            Kind::LParen,
            "expected subs(expression, variable, value, ...)",
        )?;
        let body = self.sum(depth + 1)?;
        self.require(Kind::Comma, "specify a substitution variable and value")?;
        if let Term::Waves(body) = body {
            // Validate even unused images and images of a canceled term.
            // Entire analytic expressions cannot retain a rational hole.
            let images = self.substitution_arguments(depth, Term::argument)?;
            return Ok(Term::Waves(Box::new(body.substitute(images, self.budget)?)));
        }
        if let Term::BaseExp(body) = body {
            let images = self.substitution_arguments(depth, Term::argument)?;
            return Ok(Term::BaseExp(Box::new(
                body.substitute(images, self.budget)?,
            )));
        }
        let mut args = self.substitution_arguments(depth, |arg, _| Ok(arg))?;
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
