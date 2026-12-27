use super::{Kind, Parser, lex, parameter_range};
use crate::{AnswerType, Budget, Domain, Fault, Status, Value, relation::Solution};

fn must_propagate(fault: &Fault) -> bool {
    matches!(
        fault.status,
        Status::ResourceLimitExceeded
            | Status::Timeout
            | Status::Cancelled
            | Status::InternalExecutionFailure
    )
}

/// Earlier claims can independently confirm a boxed literal range. Parse
/// only complete typed records under one real-variable scope and budget.
/// The final Value::OpenRange representation and comparison stay intact.
pub(super) fn confirm_history(
    input: &str,
    answer: &str,
    domain: &Domain,
    expected: &Solution,
    mut used: usize,
    budget: &mut Budget,
) -> Result<bool, Fault> {
    let Some(history) = crate::extraction::open_range_history(input, answer, domain)? else {
        return Ok(false);
    };
    for claim in history.claims {
        let actual = parse_claim(input, claim, history.variable, false, &mut used, budget)?;
        if actual.as_ref() != Some(expected) {
            return Ok(false);
        }
    }
    budget.charge(0)?;
    Ok(true)
}

pub(super) fn check_prior_bounds(
    input: &str,
    answer: &str,
    domain: &Domain,
    expected: &Solution,
    mut used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let Some(history) = crate::extraction::prior_bounds(input, answer, domain)? else {
        return Ok(());
    };
    for bound in history.claims {
        let claim = bound.text;
        let actual = parse_claim(input, claim, history.variable, true, &mut used, budget)?;
        let consistent = match &actual {
            Some(value) if bound.premise => expected.is_subset(value, budget)?,
            other => other.as_ref() == Some(expected),
        };
        if !consistent {
            let message = if actual.is_some() {
                "the preceding solved bound and boxed range differ"
            } else {
                "could not confirm a preceding bound on the same variable"
            };
            return Err(
                Fault::new(Status::Inconclusive, message).at(crate::extraction::pos(input, claim))
            );
        }
    }
    budget.charge(0)?;
    Ok(())
}

fn parse_claim(
    input: &str,
    claim: &str,
    variable: char,
    bound_only: bool,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<Option<Solution>, Fault> {
    let domain = Domain::Math(variable, AnswerType::Interval);
    let at = crate::extraction::pos(input, claim);
    // The extra parse shares the final answer's resource counter.
    budget
        .charge(1 + claim.len() as u64)
        .map_err(|e| e.at(at))?;
    let tokens = match lex(
        claim,
        at,
        Some(variable),
        AnswerType::Interval,
        &domain,
        budget,
    ) {
        Ok(tokens) => tokens,
        Err(e) if must_propagate(&e) => return Err(e),
        Err(_) => return Ok(None),
    };
    *used += tokens.len() - 1;
    if *used > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded by repeated range claims").at(at));
    }
    let has_variable = tokens
        .iter()
        .any(|token| matches!(token.kind, Kind::Variable(_)));
    if has_variable {
        // A solved bound or interval membership must use precisely the
        // declared subject. Do not interpret intermediate equations or
        // algebra whose intended solution domain is unstated.
        if !parameter_range::isolated(&tokens, variable) {
            return Ok(None);
        }
    } else if bound_only
        || !matches!(
            tokens[usize::from(tokens[0].kind == Kind::LeftSize)].kind,
            Kind::LParen | Kind::LBracket
        )
        || !tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Comma | Kind::Semicolon))
        || tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Relation(_) | Kind::In))
    {
        return Ok(None);
    }
    let mut parser = Parser::new(input, &domain, tokens, budget);
    match parser.answer(AnswerType::Interval) {
        Ok(Value::Predicate(actual, _)) => Ok(Some(actual)),
        Err(e) if must_propagate(&e) => Err(e),
        _ => Ok(None),
    }
}
