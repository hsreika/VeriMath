use super::{Kind, Op, Parser, lex};
use crate::{AnswerType, Budget, Domain, Fault, Status, Value, relation::Solution};

fn direction(kind: Kind<'_>) -> Option<bool> {
    match kind {
        Kind::Relation(Op::Lt | Op::Le) => Some(true),
        Kind::Relation(Op::Gt | Op::Ge) => Some(false),
        _ => None,
    }
}

// Only the immediately adjacent comparisons can bind the parameter.
// For a two-sided range both comparisons must point the same way.
pub(super) fn isolated(tokens: &[super::Token<'_>], name: char) -> bool {
    let Some(index) = tokens.iter().position(|t| t.kind == Kind::Variable(name)) else {
        return false;
    };
    if index == 0 && tokens[1].kind == Kind::In {
        return !tokens[2..]
            .iter()
            .any(|t| matches!(t.kind, Kind::Variable(_) | Kind::Relation(_) | Kind::In));
    }
    let left = index.checked_sub(1).and_then(|i| direction(tokens[i].kind));
    let right = direction(tokens[index + 1].kind);
    if (index > 0 && left.is_none())
        || (index + 2 < tokens.len() && right.is_none())
        || left.zip(right).is_some_and(|(a, b)| a != b)
        || left.or(right).is_none()
    {
        return false;
    }
    !tokens.iter().enumerate().any(|(i, t)| match t.kind {
        Kind::Variable(_) => i != index,
        Kind::Relation(_) => i.abs_diff(index) != 1,
        Kind::In => true,
        _ => false,
    })
}

pub(super) fn subject(text: &str, at: usize) -> Option<char> {
    let name = text
        .get(at..)?
        .chars()
        .next()
        .filter(|&n| crate::assignments::parameter(n))?;
    if at == 0 {
        let rest = text[1..].trim_start();
        return (rest.starts_with(['<', '>', '≤', '≥', '∈'])
            || [r"\in", r"\le", r"\ge"].iter().any(|p| rest.starts_with(p)))
        .then_some(name);
    }
    let head = text[..at].trim_end();
    (head.ends_with(['<', '>', '≤', '≥'])
        || head.ends_with("<=")
        || head.ends_with(">=")
        || super::TEX_INFIX
            .iter()
            .any(|(op, k)| direction(*k).is_some() && head.ends_with(op)))
    .then_some(name)
}

/// One isolated variable, compared with a closed expression or bound
/// by interval membership. No implicit variable declaration on the RHS.
pub(super) fn constraint(
    input: &str,
    s: &str,
    name: char,
    budget: &mut Budget,
) -> Result<(Solution, usize), Fault> {
    let domain = Domain::Math(name, AnswerType::Interval);
    let at = s.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(s, at, Some(name), AnswerType::Interval, &domain, budget)?;
    if !isolated(&tokens, name) {
        return Err(Fault::unsupported("expected one solved parameter bound").at(at));
    }
    let used = tokens.len() - 1;
    let mut parser = Parser::new(input, &domain, tokens, budget);
    let Value::Predicate(solution, _) = parser.answer(AnswerType::Interval)? else {
        return Err(Fault::unsupported("expected a real solution set").at(at));
    };
    parser.budget.charge(0)?;
    Ok((solution, used))
}

/// A complete relation in an independently discovered scalar symbol.
/// Preserve the existing isolated-bound route where it applies, and use
/// the ordinary exact predicate solver for other real relations.
pub(super) fn inferred_relation(
    input: &str,
    s: &str,
    name: char,
    legacy_bound: bool,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    use super::power::{self, Notation};
    use crate::NamedRelationKind;
    let at = crate::extraction::pos(input, s);
    let syntax = if legacy_bound {
        AnswerType::Interval
    } else {
        AnswerType::Auto
    };
    let domain = Domain::Math(name, syntax);
    let tokens = lex(s, at, Some(name), syntax, &domain, budget)?;
    if legacy_bound && isolated(&tokens, name) {
        let mut parser = Parser::new(input, &domain, tokens, budget);
        let Value::Predicate(solution, _) = parser.answer(AnswerType::Interval)? else {
            return Err(Fault::unsupported("expected a real solution set").at(at));
        };
        parser.budget.charge(0)?;
        return Ok(Value::ParameterRange(name, solution));
    }

    // Restrict inference to rational polynomial arithmetic. Admit
    // a single comparison or a monotone two-sided inequality, never
    // function application or a chain of competing equalities.
    let unsupported = |offset| {
        Fault::unsupported("expected a rational comparison in the named parameter").at(offset)
    };
    budget.charge(tokens.len() as u64)?;
    let mut relation = None;
    let mut comparisons = 0;
    let mut variable = false;
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Variable(v) if v == name => {
                variable = true;
                if matches!(
                    tokens[i + 1].kind,
                    Kind::Variable(_) | Kind::LParen | Kind::LeftSize
                ) {
                    return Err(unsupported(tokens[i + 1].offset));
                }
            }
            Kind::Relation(op) if comparisons < 2 => {
                if let Some(first) = relation
                    && !direction(Kind::Relation(first))
                        .zip(direction(token.kind))
                        .is_some_and(|(left, right)| left == right)
                {
                    return Err(unsupported(token.offset));
                }
                relation = Some(op);
                comparisons += 1;
            }
            Kind::Pow if power::supported_power(&tokens, i, Notation::Named(name)) => {}
            Kind::Number(_)
            | Kind::Plus
            | Kind::Minus
            | Kind::Mul
            | Kind::Div
            | Kind::Frac
            | Kind::LParen
            | Kind::RParen
            | Kind::LBrace
            | Kind::RBrace
            | Kind::LeftSize
            | Kind::RightSize
            | Kind::End => {}
            _ => return Err(unsupported(token.offset)),
        }
    }
    let op = relation
        .filter(|_| variable)
        .ok_or_else(|| unsupported(at))?;
    let kind = if matches!(op, Op::Eq | Op::Ne) {
        NamedRelationKind::Equation
    } else {
        NamedRelationKind::Order
    };
    let mut parser = Parser::new(input, &domain, tokens, budget);
    // The scan has established a real comparison with no Euler or
    // exponential tokens. Preserve every denominator through the
    // ordinary rational solver, including removed factors.
    parser.real_fraction = Some(true);
    let result = match parser.parse_answer(AnswerType::Auto, Some(name))? {
        Value::Predicate(solution, Some(v)) if v == name => {
            Value::NamedPredicate(name, kind, solution)
        }
        Value::ImplicitPredicate(predicate) => Value::NamedImplicitPredicate(predicate),
        _ => return Err(unsupported(at)),
    };
    parser.budget.charge(0)?;
    Ok(result)
}

impl Parser<'_, '_, '_> {
    pub(super) fn boxed_range(
        &mut self,
        text: &str,
        name: char,
        prior: Option<&str>,
    ) -> Result<Value, Fault> {
        let at = self.offset();
        let statement = prior
            .map(|s| constraint(self.input, s, name, self.budget))
            .transpose()?;
        // The heading contributes a name, replacing the end sentinel.
        if self.tokens.len() + statement.as_ref().map_or(0, |(_, n)| *n) > self.budget.limits.tokens
        {
            return Err(Fault::limit("syntax token limit exceeded by range calculation").at(at));
        }
        self.budget.charge(1)?;
        if self
            .tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Variable(_)))
        {
            return Err(Fault::unsupported("expected constant range endpoints").at(at));
        }
        let range = self.interval_union()?;
        if statement.is_some_and(|(solution, _)| solution != range) {
            return Err(Fault::new(
                Status::Inconclusive,
                "the stated bound and boxed range disagree",
            )
            .at(at));
        }
        self.budget.charge(0)?;
        // Keep independently recognizable ranges available to other
        // references in a mixed batch. A finite pair never gets this route.
        let first = self.tokens[usize::from(self.tokens[0].kind == Kind::LeftSize)].kind;
        let last = self.tokens[self.tokens.len() - 2].kind;
        if matches!(
            (first, last),
            (Kind::LParen, Kind::RBracket) | (Kind::LBracket, Kind::RParen)
        ) || self.tokens.iter().any(|t| t.kind == Kind::Union)
        {
            return Ok(Value::Predicate(range, Some(name)));
        }
        if self.tokens.iter().any(|t| t.kind == Kind::Infinity)
            && !self.tokens.iter().any(|t| t.kind == Kind::Semicolon)
            && crate::extraction::standalone_open_range(self.input, text, self.domain)
                .is_ok_and(|yes| yes)
        {
            return Ok(Value::OpenRange(range));
        }
        Ok(Value::ParameterRange(name, range))
    }
}
