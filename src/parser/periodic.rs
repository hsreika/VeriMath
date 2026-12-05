use super::{Kind, Op, Parser};
use crate::Fault;
use crate::periodic::{MAX_FAMILIES, Periodic};

fn integer_name(s: &str) -> Option<char> {
    let name = s
        .strip_prefix(r"\(")
        .and_then(|n| n.strip_suffix(r"\)"))
        .or_else(|| s.strip_prefix('$').and_then(|n| n.strip_suffix('$')))
        .unwrap_or(s)
        .trim();
    (name.len() == 1 && name.as_bytes()[0].is_ascii_lowercase())
        .then(|| char::from(name.as_bytes()[0]))
}

fn integer_clause(tail: &str) -> Option<char> {
    let tail = tail.strip_prefix(r"\quad").unwrap_or(tail).trim_start();
    let words = tail
        .strip_prefix("where ")
        .or_else(|| tail.strip_prefix(r"\text{where }"))?
        .trim();
    for suffix in [
        " is an integer",
        " is any integer",
        r"\text{ is any integer}",
        r"\text{ is an integer}",
    ] {
        if let Some(name) = words.strip_suffix(suffix) {
            return integer_name(name);
        }
    }
    None
}

// Preserve the original math delimiter when a complete integer declaration
// follows a box either inside or outside its display.
pub(crate) fn boxed_binding(tail: &str) -> Option<(&str, char)> {
    let tail = tail.trim();
    if tail.len() > 256 {
        return None;
    }
    let tail = tail.strip_suffix('.').unwrap_or(tail).trim_end();
    for delimiter in [r"\]", r"\)", "$$", "$"] {
        if let Some(clause) = tail.strip_prefix(delimiter)
            && let Some(index) = integer_clause(clause.trim())
        {
            return Some((delimiter, index));
        }
        if let Some(clause) = tail.strip_suffix(delimiter)
            && let Some(index) = integer_clause(clause.trim())
        {
            return Some((delimiter, index));
        }
    }
    integer_clause(tail).map(|i| ("", i))
}

impl Parser<'_, '_, '_> {
    pub(super) fn periodic(
        &mut self,
        target: char,
        external_index: Option<char>,
    ) -> Result<Periodic, Fault> {
        let mut result = Periodic::default();
        let mut count = 0;
        loop {
            count += 1;
            if count > MAX_FAMILIES {
                return Err(Fault::limit("periodic union exceeds 32 families").at(self.offset()));
            }
            if !self.take(Kind::EmptySet) {
                let sized = self.peek() == Kind::LeftSize
                    && self.tokens[self.cursor + 1].kind == Kind::EscapedLeftBrace;
                if sized {
                    self.cursor += 1;
                }
                let close = if self.take(Kind::LBrace) {
                    Some(Kind::RBrace)
                } else if self.take(Kind::EscapedLeftBrace) {
                    Some(Kind::EscapedRightBrace)
                } else {
                    None
                };
                let closing = if sized { Some(Kind::RightSize) } else { close };
                if closing != Some(self.peek()) {
                    self.periodic_family(target, external_index, &mut result)?;
                }
                if sized {
                    self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
                }
                if let Some(end) = close {
                    self.require(end, "expected closing periodic set brace")?;
                }
            }
            if !self.take(Kind::Union) {
                break;
            }
            if external_index.is_some() {
                return Err(Fault::unsupported(
                    "declare the integer index inside each union member",
                )
                .at(self.offset()));
            }
        }
        self.end()?;
        Ok(result)
    }

    fn periodic_family(
        &mut self,
        target: char,
        external: Option<char>,
        result: &mut Periodic,
    ) -> Result<(), Fault> {
        if self.peek() == Kind::Variable(target)
            && self.tokens[self.cursor + 1].kind == Kind::Relation(Op::Eq)
        {
            self.cursor += 2;
        }
        let start = self.cursor;
        let mut split = start;
        while !matches!(
            self.tokens[split].kind,
            Kind::Comma | Kind::Bar | Kind::SuchThat | Kind::Union | Kind::End
        ) {
            if self.tokens[split].kind == Kind::LParen
                && self
                    .tokens
                    .get(split + 2)
                    .is_some_and(|t| t.kind == Kind::In)
            {
                break;
            }
            split += 1;
        }
        let explicit = !matches!(self.tokens[split].kind, Kind::Union | Kind::End);
        let index = if explicit {
            if external.is_some() {
                return Err(
                    Fault::unsupported("use one integer declaration per periodic family")
                        .at(self.tokens[split].offset),
                );
            }
            let binder = self
                .tokens
                .get(split + 1)
                .ok_or_else(|| Fault::parse("expected an integer index"))?;
            let Kind::Variable(index) = binder.kind else {
                return Err(
                    Fault::unsupported("expected one named integer index").at(binder.offset)
                );
            };
            index
        } else {
            external.ok_or_else(|| {
                Fault::unsupported("declare the periodic index over all integers").at(self.offset())
            })?
        };
        if index == target && start >= 2 && self.tokens[start - 1].kind == Kind::Relation(Op::Eq) {
            return Err(Fault::unsupported(
                "give the integer index a different name from the solution variable",
            )
            .at(self.offset()));
        }
        // Normalize the bound index and pi as separate polynomial generators.
        // Polynomial division rejects variable denominators before cancellation.
        for token in &mut self.tokens[start..split] {
            match token.kind {
                Kind::Variable(v) if v == index => token.kind = Kind::Indeterminate(0),
                Kind::Variable(_) => {
                    return Err(
                        Fault::unsupported("free variable in periodic family").at(token.offset)
                    );
                }
                Kind::Pi => token.kind = Kind::Indeterminate(1),
                _ => {}
            }
        }
        let at = self.offset();
        // A parenthesized membership clause terminates the formula even after
        // an expression that would otherwise allow implicit multiplication.
        let separator = self.tokens[split].kind;
        self.tokens[split].kind = Kind::End;
        let value = self.sum(0)?.into_multivariate().map_err(|e| e.at(at))?;
        self.tokens[split].kind = separator;
        if self.cursor != split {
            return Err(
                Fault::unsupported("expected one affine periodic expression").at(self.offset()),
            );
        }
        if explicit {
            let parenthesized = self.peek() == Kind::LParen;
            self.cursor += 2; // separator and bound index
            self.require(Kind::In, "expected membership in the integers")?;
            self.require(
                Kind::Integers,
                "the periodic index must range over all integers",
            )?;
            if parenthesized {
                self.require(
                    Kind::RParen,
                    "expected closing integer declaration parenthesis",
                )?;
            }
        }
        result
            .insert_polynomial(value, self.budget)
            .map_err(|e| e.at(at))
    }
}
