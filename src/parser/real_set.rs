//! Explicit real sets with finitely many members or excluded points.
use super::{
    AnswerType, Fault, IntervalUnion, Kind, Op, Parser, Point, Token, Value, collection, lex,
};
use crate::{Budget, Domain, Status, relation::Solution};

pub(super) fn blackboard(rest: &str) -> Option<usize> {
    let symbol = rest.trim_start();
    let tail = symbol
        .strip_prefix("{R}")
        .or_else(|| symbol.strip_prefix('R'))?;
    Some(rest.len() - tail.len())
}

pub(super) fn can_start_universe(tokens: &[Token<'_>]) -> bool {
    matches!(
        tokens,
        [] | [
            Token {
                kind: Kind::Variable(_),
                ..
            },
            Token { kind: Kind::In, .. }
        ]
    )
}

pub(super) fn can_start_pair(tokens: &[Token<'_>]) -> bool {
    matches!(
        tokens,
        [
            Token {
                kind: Kind::Variable(_),
                ..
            },
            Token {
                kind: Kind::Relation(Op::Eq),
                ..
            }
        ]
    )
}

pub(super) fn universe(tokens: &[Token<'_>]) -> bool {
    matches!(
        tokens,
        [
            Token {
                kind: Kind::Reals,
                ..
            },
            ..
        ] | [
            Token {
                kind: Kind::Variable(_),
                ..
            },
            Token { kind: Kind::In, .. },
            Token {
                kind: Kind::Reals,
                ..
            },
            ..
        ]
    )
}

pub(super) fn subject(tokens: &[Token<'_>]) -> bool {
    matches!(
        tokens,
        [Token {
            kind: Kind::Variable(_),
            ..
        }]
    )
}

// The lexer can encounter an escaped opening brace before the list
// has any tokens of its own. Preserve \in followed by an interval.
pub(super) fn membership(tokens: &[Token<'_>]) -> bool {
    matches!(
        tokens,
        [
            Token {
                kind: Kind::Variable(_),
                ..
            },
            Token {
                kind: Kind::In | Kind::NotIn,
                ..
            },
            ..
        ]
    )
}

pub(super) fn finite(tokens: &[Token<'_>]) -> bool {
    if !membership(tokens) {
        return false;
    }
    let rest = &tokens[2..];
    match rest.first().map(|t| t.kind) {
        Some(Kind::LBrace | Kind::EscapedLeftBrace | Kind::EmptySet) => true,
        Some(Kind::LeftSize) => rest
            .get(1)
            .is_some_and(|t| t.kind == Kind::EscapedLeftBrace),
        _ => false,
    }
}

pub(super) fn starts(tokens: &[Token<'_>]) -> bool {
    universe(tokens)
        || matches!(
            tokens,
            [
                Token {
                    kind: Kind::Variable(_),
                    ..
                },
                Token {
                    kind: Kind::Relation(Op::Eq),
                    ..
                },
                Token {
                    kind: Kind::BothSigns,
                    ..
                },
                ..
            ]
        )
}

impl Parser<'_, '_, '_> {
    fn closed_points(&mut self) -> Result<(), Fault> {
        // Require syntactically closed entries. A cancelled variable is
        // still not a submitted constant and can hide an excluded value.
        self.budget
            .charge((self.tokens.len() - self.cursor) as u64)?;
        if let Some(token) = self.tokens[self.cursor..]
            .iter()
            .find(|t| matches!(t.kind, Kind::Variable(_) | Kind::Join(_) | Kind::Call(_)))
        {
            return Err(Fault::unsupported("expected a closed real constant").at(token.offset));
        }
        self.checking_calculation = true;
        Ok(())
    }

    pub(super) fn real_set(&mut self) -> Result<Value, Fault> {
        let name = if let Kind::Variable(c) = self.peek() {
            self.cursor += 2; // The membership or equality is part of the recognized prefix.
            Some(c)
        } else {
            None
        };
        let all_reals = self.take(Kind::Reals);
        let complement = all_reals || self.tokens[1].kind == Kind::NotIn;
        self.closed_points()?;
        let mut points = IntervalUnion::default();
        if all_reals || membership(&self.tokens) {
            if (!all_reals || self.take(Kind::Difference)) && !self.take(Kind::EmptySet) {
                let first = self.cursor;
                self.charge_operand(1)?;
                let mut remaining = collection::MAX_ENTRIES;
                self.collection_entries(AnswerType::Set, 0, &mut remaining, |value, b, at| {
                    let point = Point::from_constant(&value, b).map_err(|e| e.at(at))?;
                    points.insert_point(point, b).map_err(|e| e.at(at))
                })?;
                // Preserve the member's own arithmetic or resource diagnostic.
                // Braces still leave grouped digits such as {1,000} ambiguous.
                collection::check_tuple_separators(&self.tokens[first..self.cursor], self.budget)?;
            }
        } else {
            self.require(Kind::BothSigns, "expected a plus-minus sign")?;
            let start = self.offset();
            if matches!(self.peek(), Kind::Plus | Kind::Minus) {
                return Err(Fault::unsupported("group the signed magnitude after ±").at(start));
            }
            // A leading ± applies to one product. A sum must be grouped
            // to distinguish ±(a+b) from the shifted pair ±a+b.
            let value = self.product(1)?.into_constant().map_err(|e| e.at(start))?;
            let point = Point::from_constant(&value, self.budget).map_err(|e| e.at(start))?;
            points
                .insert_point(point.negative(), self.budget)
                .map_err(|e| e.at(start))?;
            points
                .insert_point(point, self.budget)
                .map_err(|e| e.at(start))?;
        }
        self.end()?;
        let solution = if complement {
            points.finish_complement(self.budget)?
        } else {
            points.finish(self.budget)?
        };
        Ok(Value::Predicate(solution, name))
    }
}

fn premise_tokens<'a>(
    input: &str,
    text: &'a str,
    variable: char,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<Vec<Token<'a>>, Fault> {
    let at = crate::extraction::pos(input, text);
    let domain = Domain::Math(variable, AnswerType::Interval);
    budget.charge(1 + text.len() as u64).map_err(|e| e.at(at))?;
    let tokens = lex(
        text,
        at,
        Some(variable),
        AnswerType::Interval,
        &domain,
        budget,
    )?;
    *used += tokens.len() - 1;
    if *used > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded by the stated domain").at(at));
    }
    Ok(tokens)
}

fn prior_interval(
    input: &str,
    text: &str,
    variable: char,
    guard: bool,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<Solution, Fault> {
    let domain = Domain::Math(variable, AnswerType::Interval);
    let at = crate::extraction::pos(input, text);
    let bad = || {
        Fault::new(
            Status::Inconclusive,
            "expected an explicit interval or case condition",
        )
        .at(at)
    };
    let tokens = premise_tokens(input, text, variable, used, budget)?;
    let predicate = tokens.iter().any(|t| matches!(t.kind, Kind::Relation(_)));
    if guard {
        if !predicate || !tokens.iter().any(|t| t.kind == Kind::Variable(variable)) {
            return Err(bad());
        }
    } else {
        let first = tokens[usize::from(tokens[0].kind == Kind::LeftSize)].kind;
        let interval = matches!(first, Kind::LParen | Kind::LBracket | Kind::EmptySet)
            || tokens[0].kind == Kind::Variable(variable) && tokens[1].kind == Kind::In;
        if predicate || !interval {
            return Err(bad());
        }
    }
    let mut parser = Parser::new(input, &domain, tokens, budget);
    let Value::Predicate(value, _) = parser.answer(AnswerType::Interval)? else {
        return Err(bad());
    };
    Ok(value)
}

/// Reparse the optional conditions on the same subject, token allowance
/// and operation budget. Neither the reference nor its domain is consulted.
pub(super) fn check_premises(
    input: &str,
    premises: crate::extraction::IntervalPremises<'_>,
    variable: char,
    solution: &Solution,
    mut used: usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let domain = Domain::Math(variable, AnswerType::Interval);
    let conditions = premises
        .domain
        .into_iter()
        .map(|s| (s, false))
        .chain(premises.excluded.into_iter().map(|s| (s, true)));
    let mut points = Vec::new();
    for (text, excluded) in conditions {
        let at = crate::extraction::pos(input, text);
        let tokens = premise_tokens(input, text, variable, &mut used, budget)?;
        let incompatible = || {
            Fault::new(
                Status::Inconclusive,
                "cannot confirm the solution lies in the stated domain",
            )
            .at(at)
        };
        if tokens[0].kind != Kind::Variable(variable) {
            return Err(incompatible());
        }
        let mut parser = Parser::new(input, &domain, tokens, budget);
        if excluded {
            parser.cursor += 1;
            parser.require(
                Kind::Relation(Op::Eq),
                "expected a solved value after excluding",
            )?;
            parser.closed_points()?;
            let start = parser.offset();
            let value = parser.sum(0)?.into_constant().map_err(|e| e.at(start))?;
            parser.end()?;
            let point = Point::from_constant(&value, parser.budget).map_err(|e| e.at(start))?;
            if solution
                .contains(&point, parser.budget)
                .map_err(|e| e.at(start))?
            {
                return Err(incompatible());
            }
            if !premises.displays.is_empty() {
                points.push(point);
            }
        } else {
            if finite(&parser.tokens) {
                let Value::Predicate(set, Some(_)) = parser.real_set()? else {
                    return Err(incompatible());
                };
                if solution != &set {
                    return Err(incompatible());
                }
                continue;
            }
            if parser.tokens[1].kind == Kind::Relation(Op::Ne) {
                parser.cursor = 2;
                parser.closed_points()?;
                parser.cursor = 0;
                let Value::Predicate(set, Some(_)) = parser.answer(AnswerType::Interval)? else {
                    return Err(incompatible());
                };
                if solution != &set {
                    return Err(incompatible());
                }
                continue;
            }
            if !universe(&parser.tokens) {
                return Err(incompatible());
            }
            let Value::Predicate(set, Some(_)) = parser.real_set()? else {
                return Err(incompatible());
            };
            if !solution
                .is_subset(&set, parser.budget)
                .map_err(|e| e.at(at))?
            {
                return Err(incompatible());
            }
        }
    }
    for (text, role) in premises.displays {
        use crate::extraction::IntervalRole;
        let at = crate::extraction::pos(input, text);
        let shown = prior_interval(input, text, variable, false, &mut used, budget)?;
        let compatible = match role {
            IntervalRole::Domain(removed) => {
                // The stated domain must itself omit every point that
                // the same clause explicitly removed.
                let mut ok = solution.is_subset(&shown, budget).map_err(|e| e.at(at))?;
                for point in &points[removed] {
                    if shown.contains(point, budget).map_err(|e| e.at(at))? {
                        ok = false;
                        break;
                    }
                }
                ok
            }
            IntervalRole::Whole => solution == &shown,
            IntervalRole::Case(condition) => {
                let guard = prior_interval(input, condition, variable, true, &mut used, budget)?;
                shown
                    .is_intersection(solution, &guard, budget)
                    .map_err(|e| e.at(at))?
            }
        };
        if !compatible {
            return Err(Fault::new(
                Status::Inconclusive,
                "the earlier interval conflicts with the submitted solution",
            )
            .at(at));
        }
    }
    Ok(())
}
