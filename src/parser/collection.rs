use std::collections::BTreeSet;

use super::{AnswerType, Constant, Kind, Parser, Point};
use crate::relation::Solution;
use crate::{Budget, Fault, Value};

const MAX_ENTRIES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SetOp {
    Union,
    Intersection,
    Difference,
}

impl SetOp {
    fn from_token(token: Kind<'_>) -> Option<Self> {
        match token {
            Kind::Union => Some(Self::Union),
            Kind::Intersection => Some(Self::Intersection),
            Kind::Difference | Kind::Minus => Some(Self::Difference),
            _ => None,
        }
    }

    fn apply(
        self,
        left: &mut BTreeSet<Constant>,
        mut right: BTreeSet<Constant>,
        budget: &mut Budget,
    ) -> Result<(), Fault> {
        // Each structural comparison can visit the stored basis terms. Both
        // operands together contain at most MAX_ENTRIES original members.
        let terms: usize = left.iter().chain(&right).map(|x| 1 + x.0.len()).sum();
        budget.charge(1 + (terms * (1 + left.len() + right.len())) as u64)?;
        match self {
            Self::Union => left.append(&mut right),
            Self::Intersection => left.retain(|entry| right.contains(entry)),
            Self::Difference => left.retain(|entry| !right.contains(entry)),
        }
        Ok(())
    }
}

impl Parser<'_, '_, '_> {
    pub(super) fn collection(&mut self, answer_type: AnswerType) -> Result<Value, Fault> {
        let mut remaining = MAX_ENTRIES;
        let result = if answer_type == AnswerType::Set {
            Value::Set(self.set_expression(0, &mut remaining)?)
        } else {
            let mut tuple = Vec::new();
            self.collection_entries(AnswerType::Tuple, 0, &mut remaining, |entry, _| {
                tuple.push(entry);
                Ok(())
            })?;
            Value::Tuple(tuple)
        };
        self.end()?;
        Ok(result)
    }

    fn set_expression(
        &mut self,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<BTreeSet<Constant>, Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        let mut left = self.set_atom(depth, remaining)?;
        let mut previous = None;
        while let Some(op) = SetOp::from_token(self.peek()) {
            let at = self.offset();
            if previous.is_some_and(|p| p != op || op == SetOp::Difference) {
                return Err(Fault::unsupported(
                    "parenthesize mixed set operations or repeated set differences",
                )
                .at(at));
            }
            self.cursor += 1;
            let right = self.set_atom(depth, remaining)?;
            op.apply(&mut left, right, self.budget)
                .map_err(|e| e.at(at))?;
            previous = Some(op);
        }
        Ok(left)
    }

    fn set_atom(
        &mut self,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<BTreeSet<Constant>, Fault> {
        if self.opens_parenthesis() {
            let sized = self.take(Kind::LeftSize);
            self.cursor += 1;
            let inner = self.set_expression(depth + 1, remaining)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            self.require(Kind::RParen, "expected closing set parenthesis")?;
            return Ok(inner);
        }
        let mut set = BTreeSet::new();
        if !self.take(Kind::EmptySet) {
            self.collection_entries(AnswerType::Set, depth, remaining, |entry, budget| {
                budget.charge(1 + (set.len() * entry.0.len()) as u64)?;
                set.insert(entry);
                Ok(())
            })?;
        }
        Ok(set)
    }

    fn collection_entries(
        &mut self,
        answer_type: AnswerType,
        depth: usize,
        remaining: &mut usize,
        mut insert: impl FnMut(Constant, &mut Budget) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let sized = self.take(Kind::LeftSize);
        let close = match (answer_type, self.peek()) {
            (AnswerType::Tuple, Kind::LParen) => Kind::RParen,
            (AnswerType::Set, Kind::LBrace) if !sized => Kind::RBrace,
            (AnswerType::Set, Kind::EscapedLeftBrace) => Kind::EscapedRightBrace,
            _ => {
                return Err(Fault::unsupported(
                    "expected a parenthesized tuple or a braced finite set",
                )
                .at(self.offset()));
            }
        };
        self.cursor += 1;
        if answer_type == AnswerType::Set
            && matches!(self.peek(), Kind::Variable(_))
            && self.tokens[self.cursor + 1].kind == Kind::In
        {
            self.cursor += 2;
            let domain_at = self.offset();
            let candidates = self.set_expression(depth + 1, remaining)?;
            if !self.take(Kind::Bar) && !self.take(Kind::SuchThat) {
                return Err(
                    Fault::parse("expected a condition after the finite domain").at(self.offset())
                );
            }
            self.variable_in_scope = true;
            let predicate = self.set_predicate(depth + 1);
            self.variable_in_scope = false;
            let predicate = predicate?;
            for member in candidates {
                let point =
                    Point::from_constant(&member, self.budget).map_err(|e| e.at(domain_at))?;
                if predicate.contains(&point, self.budget)? {
                    insert(member, self.budget)?;
                }
            }
            return self.close_collection(sized, close);
        }
        let end = if sized { Kind::RightSize } else { close };
        let mut first = true;
        while self.peek() != end {
            if *remaining == 0 {
                return Err(Fault::limit("collection exceeds 64 entries").at(self.offset()));
            }
            *remaining -= 1;
            let pos = self.offset();
            let entry = self
                .sum(depth + 1)?
                .into_constant()
                .map_err(|e| e.at(pos))?;
            insert(entry, self.budget)?;
            if !self.take(Kind::Comma) {
                if answer_type == AnswerType::Tuple && first {
                    return Err(Fault::unsupported("use (value,) for a one-element tuple")
                        .at(self.offset()));
                }
                break;
            }
            if answer_type == AnswerType::Set && self.peek() == end {
                return Err(Fault::parse("expected a set member after the comma").at(self.offset()));
            }
            first = false;
        }
        self.close_collection(sized, close)
    }

    fn set_predicate(&mut self, depth: usize) -> Result<Solution, Fault> {
        let lhs = self.sum(depth)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            return Err(
                Fault::unsupported("a finite-set filter requires a real comparison")
                    .at(self.offset()),
            );
        }
        self.conjunction(lhs, depth)?.finish(self.budget)
    }

    fn close_collection(&mut self, sized: bool, close: Kind<'_>) -> Result<(), Fault> {
        if sized {
            self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
        }
        self.require(close, "expected the collection's closing delimiter")
    }
}
