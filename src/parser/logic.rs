//! Explicit conjunctions and disjunctions over one real variable.
use super::{Conjunction, Fault, Kind, Parser, Solution, Term};
use crate::relation::Composition;

// A wedge can also denote a product. Only a comparison can introduce
// a logical connective. Stop at the previous join to keep this linear.
pub(super) fn after_comparison(tokens: &[super::Token<'_>]) -> bool {
    tokens
        .iter()
        .rev()
        .take_while(|token| !matches!(token.kind, Kind::Join(_)))
        .any(|token| matches!(token.kind, Kind::Relation(_)))
}

impl Parser<'_, '_, '_> {
    pub(super) fn formula(&mut self) -> Result<Solution, Fault> {
        // A comparison inside a pair of parentheses marks a formula.
        // Leave ordinary arithmetic parentheses to sum(). Mark the
        // openings once so nested formulas need no repeated lookahead.
        self.budget.charge(self.tokens.len() as u64)?;
        let mut groups = vec![false; self.tokens.len()];
        let mut stack = Vec::new();
        let mut last_comparison = None;
        for (i, token) in self.tokens.iter().enumerate() {
            match token.kind {
                Kind::Relation(_) => last_comparison = Some(i),
                Kind::LParen => {
                    if stack.len() >= self.budget.limits.depth {
                        return Err(Fault::limit("syntax depth exceeded").at(token.offset));
                    }
                    stack.push(i);
                }
                Kind::RParen => {
                    let open = stack.pop().ok_or_else(|| {
                        Fault::parse("unexpected closing parenthesis").at(token.offset)
                    })?;
                    groups[open] = last_comparison.is_some_and(|j| j > open);
                }
                Kind::Number(_)
                | Kind::Variable(_)
                | Kind::Plus
                | Kind::Minus
                | Kind::Mul
                | Kind::Div
                | Kind::Pow
                | Kind::Join(_)
                | Kind::Frac
                | Kind::LeftSize
                | Kind::RightSize
                | Kind::LBrace
                | Kind::RBrace
                | Kind::Root(_)
                | Kind::TexRoot
                | Kind::Abs
                | Kind::Bar
                | Kind::LVert
                | Kind::RVert
                | Kind::LeftBar
                | Kind::RightBar
                | Kind::End => {}
                _ => {
                    return Err(Fault::unsupported(
                        "expected polynomial comparisons in a logical formula",
                    )
                    .at(token.offset));
                }
            }
        }

        // A solution set records truth, not definedness. Never turn
        // excluded points into false clauses, even after cancellation.
        self.standalone_symbolic = false;
        self.real_fraction = Some(false);
        let result = self.logical_group(&groups, 0)?;
        self.end()?;
        Ok(result)
    }

    fn logical_group(&mut self, groups: &[bool], depth: usize) -> Result<Solution, Fault> {
        let first = self.logical_clause(groups, depth)?;
        let Kind::Join(op) = self.peek() else {
            return Ok(first);
        };
        let mut combined = Composition::default();
        combined.add(first, self.budget)?;
        while let Kind::Join(next) = self.peek() {
            let at = self.offset();
            if next != op {
                return Err(Fault::unsupported("parenthesize mixed logical connectives").at(at));
            }
            self.cursor += 1;
            // No short circuit. Every clause needs a complete proof.
            let clause = self.logical_clause(groups, depth)?;
            combined.add(clause, self.budget).map_err(|e| e.at(at))?;
        }
        combined.finish(op, self.budget)
    }

    fn logical_clause(&mut self, groups: &[bool], depth: usize) -> Result<Solution, Fault> {
        let sized = self.peek() == Kind::LeftSize;
        if self.opens_parenthesis() && groups[self.cursor + usize::from(sized)] {
            self.cursor += 1 + usize::from(sized);
            let inner = self.logical_group(groups, depth + 1)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            self.require(Kind::RParen, "expected a closing formula parenthesis")?;
            return Ok(inner);
        }
        let start = self.cursor;
        let lhs = self.sum(depth)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            return Err(Fault::unsupported("expected a complete comparison").at(self.offset()));
        }
        let mut solution = Conjunction::default();
        self.each_comparison(lhs, depth, |p, lhs, op, rhs| {
            let total = |t: &Term| {
                matches!(
                    t,
                    Term::Polynomial(_) | Term::Magnitude(_) | Term::Constant(_)
                )
            };
            if !total(&lhs) || !total(rhs) {
                return Err(Fault::unsupported(
                    "logical clauses must be defined for all real inputs",
                ));
            }
            solution.intersect(lhs, op, rhs, p.budget)
        })?;
        if !self.tokens[start..self.cursor]
            .iter()
            .any(|t| matches!(t.kind, Kind::Variable(_)))
        {
            return Err(
                Fault::unsupported("each logical clause must use the variable")
                    .at(self.tokens[start].offset),
            );
        }
        solution.finish(self.budget)
    }
}
