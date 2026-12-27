use std::collections::BTreeSet;

use super::{AnswerType, Conjunction, Constant, Kind, Parser, Point, Token};
use crate::algebra::{Poly, Q};
use crate::constant::Basis;
use crate::term::Term;
use crate::{Budget, Fault, Status, Value};
use num_traits::Zero;

pub(super) const MAX_ENTRIES: usize = 64;
const FILTER_OPERANDS: &str =
    "a finite filter needs polynomials, absolute values of polynomials or exact real constants";

fn sign_of_difference(
    left: &Term,
    right: Option<&Term>,
    x: &Constant,
    b: &mut Budget,
) -> Result<i8, Fault> {
    if right.is_none()
        && let Term::Polynomial(p) = left
        && x.0.len() <= 1
    {
        let zero = Q::zero();
        let q = if x.0.is_empty() {
            Some(&zero)
        } else {
            x.0.get(&Basis::ONE)
        };
        if let Some(q) = q {
            return Ok(p.evaluate_at(q, b)?.cmp(&zero) as i8);
        }
    }
    let mut value = value_at(left, x, b)?;
    if let Some(other) = right {
        value = value.add(value_at(other, x, b)?, true, b)?;
    }
    Ok(value.sign(b)? as i8)
}

// Only total expressions of the declared variable can be substituted.
// Never infer a domain for division or a principal root from the list.
fn total(term: &Term) -> bool {
    matches!(
        term,
        Term::Polynomial(_) | Term::Magnitude(_) | Term::Constant(_)
    )
}

fn value_at(term: &Term, x: &Constant, b: &mut Budget) -> Result<Constant, Fault> {
    let p = match term {
        Term::Constant(c) => {
            b.charge(1 + c.0.len() as u64)?;
            return Ok(c.clone());
        }
        Term::Polynomial(p) | Term::Magnitude(p) => p,
        _ => {
            return Err(Fault::unsupported(FILTER_OPERANDS));
        }
    };
    let y = substitute(p, x, b)?;
    if matches!(term, Term::Magnitude(_)) && y.sign(b)?.is_lt() {
        Ok(y.neg())
    } else {
        Ok(y)
    }
}

fn substitute(p: &Poly, x: &Constant, b: &mut Budget) -> Result<Constant, Fault> {
    if x.0.is_empty() {
        b.charge(1)?;
        return Ok(Constant::rational(p.0.first().cloned().unwrap_or_default()));
    }
    if x.0.len() == 1
        && let Some(q) = x.0.get(&Basis::ONE)
    {
        return Ok(Constant::rational(p.evaluate_at(q, b)?));
    }
    // Horner evaluation in the exact constant ring also covers
    // nonrational members such as radicals and rational multiples of pi.
    b.charge(1)?;
    let Some((leading, lower)) = p.0.split_last() else {
        return Ok(Constant::default());
    };
    let mut y = Constant::rational(leading.clone());
    for c in lower.iter().rev() {
        b.charge(1)?;
        y = y.mul(x, b)?.add(Constant::rational(c.clone()), false, b)?;
    }
    Ok(y)
}

// Even an explicit vector call can contain a digit grouping separator
// whose reading changes the coordinates. Keep the same conservative rule
// as the automatic tuple parser.
pub(super) fn check_tuple_separators(
    tokens: &[Token<'_>],
    budget: &mut Budget,
) -> Result<(), Fault> {
    budget.charge(tokens.len() as u64)?;
    for three in tokens.windows(3) {
        let [left, comma, right] = three else {
            unreachable!()
        };
        if let (Kind::Number(lhs), Kind::Comma, Kind::Number(rhs)) =
            (left.kind, comma.kind, right.kind)
            && !lhs.contains('.')
            && rhs.split('.').next().is_some_and(|whole| {
                whole.len() == 3 && (comma.offset + 1 == right.offset || whole.starts_with('0'))
            })
        {
            return Err(
                Fault::unsupported("comma may be a digit grouping separator").at(comma.offset),
            );
        }
    }
    Ok(())
}

/// Leave possible decimal commas and grouped digits alone. In particular
/// a compact pair such as 1,2 cannot supply the list interpretation.
pub(super) fn integer_key(text: &str) -> bool {
    let Some((first, rest)) = text.split_once(',') else {
        return false;
    };
    if !rest.contains(',') && !rest.starts_with([' ', '\t', '-']) && !first.ends_with([' ', '\t']) {
        return false;
    }
    if text.contains(['\n', '\r']) || !text.split(',').all(|s| integer(s.trim())) {
        return false;
    }
    !rest
        .split(',')
        .all(|s| s.trim().len() == 3 && !s.trim().starts_with('-'))
}

fn integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty()
        && (digits.len() == 1 || !digits.starts_with('0'))
        && digits.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn ordered_integers(
    input: &str,
    text: &str,
    boxed: bool,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let pos = |s: &str| s.as_ptr() as usize - input.as_ptr() as usize;
    let review = |at| {
        Fault::new(
            crate::Status::Inconclusive,
            "expected one complete list of boxed integers",
        )
        .at(at)
    };
    let outer = !boxed && input[..pos(text)].trim_end().ends_with(r"\boxed{");
    if (boxed || outer) && budget.limits.depth == 0 {
        return Err(Fault::limit("box depth exceeded").at(pos(text)));
    }
    let mut values = Vec::new();
    let mut tokens = if outer { 3 } else { 0 };
    let mut remaining = text;
    let mut inline = None;
    let mut joined = false;
    loop {
        let at = pos(remaining);
        if values.len() == MAX_ENTRIES {
            return Err(Fault::limit("integer list exceeds 64 parts").at(at));
        }
        let (term, tail) = if boxed {
            remaining
                .strip_prefix(r"\boxed{")
                .and_then(|s| s.split_once('}'))
                .ok_or_else(|| review(at))?
        } else {
            remaining.split_once(',').unwrap_or((remaining, ""))
        };
        let term = term.trim();
        if !integer(term) {
            return Err(review(pos(term)));
        }
        let negative = term.starts_with('-');
        tokens += if boxed { 4 } else { 1 } + usize::from(negative);
        if tokens > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded by integer list").at(at));
        }
        let q =
            super::decimal(term.trim_start_matches('-'), budget).map_err(|e| e.at(pos(term)))?;
        values.push(if negative { -q } else { q });
        if tail.is_empty() {
            break;
        }
        if joined {
            return Err(review(pos(tail)));
        }
        tokens += 1;
        if !boxed {
            remaining = tail;
            continue;
        }
        let next = tail.find(r"\boxed{").ok_or_else(|| review(pos(tail)))?;
        let mut gap = tail[..next].trim();
        remaining = &tail[next..];
        let separate = gap.starts_with(r"\)");
        if *inline.get_or_insert(separate) != separate {
            return Err(review(pos(tail)));
        }
        if separate {
            gap = gap[2..]
                .strip_suffix(r"\(")
                .ok_or_else(|| review(pos(tail)))?
                .trim();
            tokens += 2;
        }
        let comma = gap.starts_with(',');
        gap = gap.strip_prefix(',').unwrap_or(gap).trim();
        if let Some(rest) = gap.strip_prefix(r"\quad") {
            if rest.starts_with(char::is_alphabetic) {
                return Err(review(pos(tail)));
            }
            gap = rest.trim_start();
            tokens += 1;
        }
        if gap == "and" {
            joined = true;
        } else if let Some((word, rest)) =
            gap.strip_prefix(r"\text{").and_then(|s| s.split_once('}'))
        {
            if word.trim() != "and" || !matches!(rest.trim(), "" | r"\quad") {
                return Err(review(pos(tail)));
            }
            joined = true;
            tokens += 3 + usize::from(!rest.trim().is_empty());
        } else if !comma || !gap.is_empty() {
            return Err(review(pos(tail)));
        }
        tokens += usize::from(joined && comma);
    }
    if values.len() < 2 {
        return Err(review(pos(text)));
    }
    budget.charge(tokens as u64)?;
    Ok(Value::OrderedIntegers(values))
}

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
    // Keep optional prose validation off the general scalar parser's stack.
    #[inline(never)]
    pub(super) fn automatic_listed_set(
        &mut self,
        text: &str,
        mode: crate::Extraction,
    ) -> Result<Value, Fault> {
        let set = self.listed_set()?;
        if mode != crate::Extraction::Strict
            && let Some(previous) =
                crate::extraction::check_listed_set(self.input, text, self.domain)?
        {
            self.check_repeated_set(previous, &set)?;
        }
        Ok(set)
    }

    fn listed_set(&mut self) -> Result<Value, Fault> {
        let at = self.offset();
        let mut remaining = MAX_ENTRIES;
        let set = self.set_atom(0, &mut remaining)?;
        self.end()?;
        if remaining == MAX_ENTRIES - 1 {
            return Err(
                Fault::unsupported("singleton braces require an explicit set rubric").at(at),
            );
        }
        Ok(Value::Set(set))
    }

    fn check_repeated_set(&mut self, previous: &str, set: &Value) -> Result<(), Fault> {
        let at = previous.as_ptr() as usize - self.input.as_ptr() as usize;
        let agrees = if previous.eq_ignore_ascii_case("empty") {
            matches!(set, Value::Set(entries) if entries.is_empty())
        } else if super::listed_set_text(previous) {
            let earlier = super::lex(
                previous,
                at,
                None,
                AnswerType::Set,
                self.domain,
                self.budget,
            )?;
            if self.tokens.len() + earlier.len() - 2 > self.budget.limits.tokens {
                return Err(Fault::limit("syntax token limit exceeded by the repeated set").at(at));
            }
            let mut prior_parser =
                Parser::new(self.input, self.domain, earlier, self.budget).without_variable();
            let prior = prior_parser.listed_set()?;
            prior_parser.budget.charge(previous.len() as u64)?;
            &prior == set
        } else {
            false
        };
        if !agrees {
            return Err(Fault::new(
                crate::Status::Inconclusive,
                "earlier set result disagrees or needs review",
            )
            .at(at));
        }
        Ok(())
    }

    pub(super) fn collection(&mut self, answer_type: AnswerType) -> Result<Value, Fault> {
        let mut remaining = MAX_ENTRIES;
        let result = if answer_type == AnswerType::Set {
            Value::Set(self.set_expression(0, &mut remaining)?)
        } else {
            Value::Tuple(self.tuple(0, &mut remaining)?)
        };
        self.end()?;
        Ok(result)
    }

    // Only the outermost pair can delimit the entries. In particular,
    // (a,b), (c,d) must not be reparsed as a single automatic tuple.
    pub(super) fn has_tuple_shape(&self) -> bool {
        let mut depth = 0usize;
        let mut commas = 0usize;
        for (i, t) in self.tokens.iter().enumerate() {
            match t.kind {
                Kind::LParen => depth += 1,
                Kind::RParen if depth <= 1 => {
                    return depth == 1 && i + 2 == self.tokens.len() && commas >= 2;
                }
                Kind::RParen => depth -= 1,
                Kind::Comma if depth == 1 => commas += 1,
                Kind::Semicolon => return false,
                _ => {}
            }
        }
        false
    }

    // A parenthesized list of three or more closed scalars has no interval
    // reading, but commas could belong to a grouped decimal. Reuse the typed
    // tuple grammar and its shared entry, token, coefficient and depth bounds.
    pub(super) fn automatic_tuple(&mut self) -> Result<Value, Fault> {
        let at = self.offset();
        check_tuple_separators(&self.tokens, self.budget)?;
        if let Some(t) = self.tokens.iter().find(|t| {
            matches!(
                t.kind,
                Kind::Variable(_) | Kind::Indeterminate(_) | Kind::Field(_) | Kind::PointName(_)
            )
        }) {
            return Err(
                Fault::unsupported("automatic tuple entries must be closed constants").at(t.offset),
            );
        }
        self.variable_in_scope = false;
        let tuple = self.tuple_values()?;
        if tuple.len() < 3 {
            return Err(Fault::unsupported(
                "ambiguous pair or list; use explicit interval membership",
            )
            .at(at));
        }
        Ok(Value::Tuple(tuple))
    }

    pub(super) fn tuple_values(&mut self) -> Result<Vec<Constant>, Fault> {
        let mut remaining = MAX_ENTRIES;
        let tuple = self.tuple(0, &mut remaining)?;
        self.end()?;
        Ok(tuple)
    }

    pub(super) fn tuple(
        &mut self,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Vec<Constant>, Fault> {
        let mut tuple = Vec::new();
        self.collection_entries(AnswerType::Tuple, depth, remaining, |entry, _, _| {
            tuple.push(entry);
            Ok(())
        })?;
        Ok(tuple)
    }

    pub(super) fn tuple_set(&mut self) -> Result<Value, Fault> {
        let mut result = BTreeSet::new();
        if self.take(Kind::EmptySet) {
            self.end()?;
            return Ok(Value::TupleSet(result));
        }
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
        let end = if sized {
            Kind::RightSize
        } else {
            close.unwrap_or(Kind::End)
        };
        if close.is_none() || self.peek() != end {
            let mut coordinates = MAX_ENTRIES;
            let mut final_member = false;
            for n in 0..=MAX_ENTRIES {
                let at = self.offset();
                if n == MAX_ENTRIES {
                    return Err(Fault::limit("tuple set exceeds 64 members").at(at));
                }
                let inline_close = if self.take(Kind::InlineOpen) {
                    Some(Kind::InlineClose)
                } else if self.take(Kind::DollarOpen) {
                    Some(Kind::DollarClose)
                } else {
                    None
                };
                let boxed = self.take(Kind::Boxed);
                if boxed {
                    self.require(Kind::LBrace, "expected a braced tuple in the box")?;
                }
                let depth = usize::from(close.is_some()) + usize::from(boxed);
                if depth > self.budget.limits.depth {
                    return Err(Fault::limit("syntax depth exceeded").at(at));
                }
                let tuple = self.tuple(depth, &mut coordinates)?;
                if boxed {
                    self.require(Kind::RBrace, "a member box must contain one complete tuple")?;
                }
                if let Some(delimiter) = inline_close {
                    self.require(delimiter, "expected matching tuple math delimiter")?;
                }
                let terms = 1 + tuple.iter().map(|v| 1 + v.0.len()).sum::<usize>();
                self.budget.charge(1 + (result.len() * terms) as u64)?;
                result.insert(tuple);
                if self.peek() == end {
                    break;
                }
                if final_member {
                    return Err(
                        Fault::parse("unexpected text after the final tuple").at(self.offset())
                    );
                }
                let separated = self.take(Kind::Comma) || self.take(Kind::Semicolon);
                final_member = self.take(Kind::And);
                if !separated && !final_member {
                    return Err(
                        Fault::unsupported("expected a separator between complete tuples")
                            .at(self.offset()),
                    );
                }
            }
        }
        if let Some(close) = close {
            self.close_collection(sized, close)?;
        }
        self.end()?;
        Ok(Value::TupleSet(result))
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
            self.collection_entries(AnswerType::Set, depth, remaining, |entry, budget, _| {
                budget.charge(1 + (set.len() * entry.0.len()) as u64)?;
                set.insert(entry);
                Ok(())
            })?;
        }
        Ok(set)
    }

    pub(super) fn collection_entries(
        &mut self,
        answer_type: AnswerType,
        depth: usize,
        remaining: &mut usize,
        mut insert: impl FnMut(Constant, &mut Budget, usize) -> Result<(), Fault>,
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
        if matches!(self.domain, crate::Domain::Math(_, AnswerType::Set))
            && answer_type == AnswerType::Set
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
            let included = self.filter_members(depth + 1, &candidates, domain_at);
            self.variable_in_scope = false;
            // Both iterations visit the same distinct entries in sorted order.
            for (member, selected) in candidates.into_iter().zip(included?) {
                if selected {
                    insert(member, self.budget, domain_at)?;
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
            // A complete decimal member needs no intermediate polynomial.
            // Keep the same operand depth, work charge and coefficient checks.
            let entry = if let Kind::Number(digits) = self.peek()
                && [Kind::Comma, end].contains(&self.tokens[self.cursor + 1].kind)
            {
                self.charge_operand(depth + 1)?;
                self.cursor += 1;
                Constant::rational(super::decimal(digits, self.budget).map_err(|e| e.at(pos))?)
            } else {
                self.sum(depth + 1)?
                    .into_constant()
                    .map_err(|e| e.at(pos))?
            };
            insert(entry, self.budget, pos)?;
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

    fn filter_members(
        &mut self,
        depth: usize,
        entries: &BTreeSet<Constant>,
        domain_at: usize,
    ) -> Result<[bool; MAX_ENTRIES], Fault> {
        let cursor = self.cursor;
        let lhs = self.sum(depth)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            return Err(
                Fault::unsupported("a finite-set filter requires a real comparison")
                    .at(self.offset()),
            );
        }
        debug_assert!(entries.len() <= MAX_ENTRIES);
        let mut included = [false; MAX_ENTRIES];
        let mut chart = Conjunction::default();
        let mut can_substitute = false;
        // Prefer the existing chart. It can decide membership without
        // forming high powers of large values or approximating surds.
        let attempt = self
            .each_comparison(lhs, depth, |parser, left, op, right| {
                let supported = total(&left) && total(right);
                let link = chart.intersect(left, op, right, parser.budget);
                can_substitute = supported && link.is_err();
                link
            })
            .and_then(|()| {
                let solved = chart.finish(self.budget)?;
                for (member, flag) in entries.iter().zip(&mut included) {
                    let point = Point::from_constant(member, self.budget).map_err(|e| {
                        can_substitute = true;
                        e.at(domain_at)
                    })?;
                    *flag = solved.contains(&point, self.budget)?;
                }
                Ok(())
            });
        match attempt {
            Ok(()) => return Ok(included),
            Err(e) if can_substitute && e.status == Status::UnsupportedExpression => {}
            Err(e) => return Err(e),
        };
        // An unrepresentable boundary or member can still admit a
        // finite proof. Reuse the same tokens once. Keep all prior charges.
        self.cursor = cursor;
        included.fill(true);
        let first = self.sum(depth)?;
        self.each_comparison(first, depth, |parser, lhs, op, rhs| {
            if !total(&lhs) || !total(rhs) {
                return Err(Fault::unsupported(FILTER_OPERANDS));
            }
            let b = &mut *parser.budget;
            b.charge(entries.len() as u64)?;
            // A false link cannot hide an unsupported later condition.
            // Cancel equal polynomial terms once before evaluation.
            let (left, right) = match (lhs, rhs) {
                (Term::Polynomial(p), Term::Polynomial(q)) => {
                    (Term::Polynomial(p.add(q, true, b)?), None)
                }
                (l, r) => (l, Some(r)),
            };
            for (x, keep) in entries.iter().zip(&mut included) {
                *keep &= op.holds(sign_of_difference(&left, right, x, b)?);
            }
            Ok(())
        })?;
        Ok(included)
    }

    fn close_collection(&mut self, sized: bool, close: Kind<'_>) -> Result<(), Fault> {
        if sized {
            self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
        }
        self.require(close, "expected the collection's closing delimiter")
    }
}
