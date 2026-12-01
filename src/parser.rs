use crate::algebra::{Poly, decimal};
use crate::relation::{Op, Solution};
use crate::{Budget, Extraction, Fault, Status, Value};

fn unbox(s: &str) -> Result<(&str, &str), Fault> {
    let rest = s
        .strip_prefix(r"\boxed{")
        .ok_or(Fault::parse("expected boxed answer"))?;
    let mut depth = 1;
    for (i, byte) in rest.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((&rest[..i], rest[i + 1..].trim()));
                }
            }
            _ => {}
        }
    }
    Err(Fault::parse("unclosed boxed answer"))
}

fn extract(input: &str, mode: Extraction) -> Result<&str, Fault> {
    let mut s = input.trim();
    if mode == Extraction::Completion
        && let Some(thinking) = s.strip_prefix("<think>")
    {
        let (_, final_text) = thinking.split_once("</think>").ok_or(Fault::new(
            Status::Inconclusive,
            "reasoning block has no final answer",
        ))?;
        s = final_text.trim();
    }
    if mode == Extraction::Completion
        && let Some(i) = s.rfind(r"\boxed{")
    {
        let (answer, tail) = unbox(&s[i..])?;
        if s[..i].contains(r"\boxed{") {
            return Err(Fault::new(
                Status::Inconclusive,
                "multiple boxed answers in the final text",
            ));
        }
        let prefix = s[..i].trim_end();
        if !prefix.ends_with(r"\(")
            && prefix.ends_with(['+', '-', '*', '/', '^', '<', '>', '(', '{'])
        {
            return Err(Fault::new(
                Status::Inconclusive,
                "box is an operand of a larger expression",
            ));
        }
        let tail = tail.strip_suffix('.').unwrap_or(tail).trim_end();
        if !matches!(tail, "" | "$" | "$$" | r"\]" | r"\)") {
            return Err(Fault::parse("unexpected text following the final box"));
        }
        return Ok(answer);
    }
    for (left, right) in [("$$", "$$"), ("$", "$"), (r"\[", r"\]"), (r"\(", r"\)")] {
        if let Some(rest) = s.strip_prefix(left) {
            s = rest
                .strip_suffix(right)
                .ok_or(Fault::parse("unclosed math delimiter"))?
                .trim();
            if let Some(prefix) = s.strip_suffix('.')
                && prefix.ends_with(['}', ')'])
            {
                s = prefix;
            }
            break;
        }
    }
    if s.starts_with(r"\boxed{") {
        let (answer, tail) = unbox(s)?;
        if !tail.is_empty() {
            return Err(Fault::parse("unexpected text following the box"));
        }
        s = answer;
    }
    Ok(s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind<'a> {
    Number(&'a str),
    X,
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Frac,
    Relation(Op),
    End,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    kind: Kind<'a>,
    offset: usize,
}

fn lex<'a>(mut s: &'a str, mut offset: usize, b: &mut Budget) -> Result<Vec<Token<'a>>, Fault> {
    use Kind::*;
    let mut tokens = Vec::new();
    while !s.is_empty() {
        let trimmed = s.trim_start();
        offset += s.len() - trimmed.len();
        s = trimmed;
        if s.is_empty() {
            break;
        }
        if tokens.len() >= b.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded").at(offset));
        }
        b.charge(1)?;
        let bytes = s.as_bytes();
        let (kind, len) = match bytes[0] {
            b'0'..=b'9' | b'.' => {
                let whole = bytes.iter().take_while(|c| c.is_ascii_digit()).count();
                let mut len = whole;
                if bytes.get(whole) == Some(&b'.') {
                    let places = bytes[whole + 1..]
                        .iter()
                        .take_while(|c| c.is_ascii_digit())
                        .count();
                    if places == 0 {
                        return Err(
                            Fault::parse("expected digits after decimal point").at(offset + whole)
                        );
                    }
                    len += 1 + places;
                }
                (Number(&s[..len]), len)
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'\\' => {
                let start = usize::from(bytes[0] == b'\\');
                let len = start
                    + bytes[start..]
                        .iter()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .count();
                (
                    match &s[..len] {
                        "x" => X,
                        r"\frac" | r"\dfrac" | r"\tfrac" => Frac,
                        r"\cdot" | r"\times" => Mul,
                        r"\le" | r"\leq" => Relation(Op::Le),
                        r"\ge" | r"\geq" => Relation(Op::Ge),
                        r"\ne" | r"\neq" => Relation(Op::Ne),
                        _ => {
                            return Err(Fault::unsupported(
                                "unknown variable, function or command",
                            )
                            .at(offset));
                        }
                    },
                    len,
                )
            }
            _ => {
                let c = s.chars().next().expect("nonempty input");
                if s.starts_with("<=") {
                    (Relation(Op::Le), 2)
                } else if s.starts_with(">=") {
                    (Relation(Op::Ge), 2)
                } else if s.starts_with("!=") {
                    (Relation(Op::Ne), 2)
                } else {
                    (
                        match c {
                            '+' => Plus,
                            '-' | '−' => Minus,
                            '*' | '×' => Mul,
                            '/' => Div,
                            '^' => Pow,
                            '(' => LParen,
                            ')' => RParen,
                            '{' => LBrace,
                            '}' => RBrace,
                            '=' => Relation(Op::Eq),
                            '<' => Relation(Op::Lt),
                            '>' => Relation(Op::Gt),
                            '≤' => Relation(Op::Le),
                            '≥' => Relation(Op::Ge),
                            '≠' => Relation(Op::Ne),
                            _ => {
                                return Err(Fault::unsupported(
                                    "symbol outside the supported grammar",
                                )
                                .at(offset));
                            }
                        },
                        c.len_utf8(),
                    )
                }
            }
        };
        tokens.push(Token { kind, offset });
        s = &s[len..];
        offset += len;
    }
    tokens.push(Token { kind: End, offset });
    Ok(tokens)
}

struct Parser<'a, 'b, 'c> {
    tokens: Vec<Token<'a>>,
    cursor: usize,
    budget: &'b mut Budget<'c>,
}

impl<'a> Parser<'a, '_, '_> {
    fn peek(&self) -> Kind<'a> {
        self.tokens[self.cursor].kind
    }
    fn offset(&self) -> usize {
        self.tokens[self.cursor].offset
    }
    fn take(&mut self, kind: Kind) -> bool {
        if self.peek() != kind {
            return false;
        }
        self.cursor += 1;
        true
    }
    fn require(&mut self, kind: Kind, message: &'static str) -> Result<(), Fault> {
        if self.take(kind) {
            Ok(())
        } else {
            Err(Fault::parse(message).at(self.offset()))
        }
    }

    fn answer(&mut self) -> Result<Value, Fault> {
        let mut lhs = self.sum(0)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            self.end()?;
            return Ok(Value::Scalar(lhs));
        }
        let mut solution = Solution::default();
        while let Kind::Relation(op) = self.peek() {
            self.cursor += 1;
            let rhs = self.sum(0)?;
            let diff = lhs.add(&rhs, true, self.budget)?;
            solution.intersect(diff, op, self.budget)?;
            lhs = rhs;
        }
        self.end()?;
        Ok(Value::Predicate(solution.finish(self.budget)?))
    }

    fn end(&self) -> Result<(), Fault> {
        match self.peek() {
            Kind::End => Ok(()),
            Kind::X | Kind::Number(_) | Kind::LParen | Kind::Frac => Err(Fault::unsupported(
                "adjacent terms require an explicit operator",
            )
            .at(self.offset())),
            _ => Err(Fault::parse("unexpected trailing token").at(self.offset())),
        }
    }

    fn sum(&mut self, depth: usize) -> Result<Poly, Fault> {
        let mut lhs = self.product(depth)?;
        while matches!(self.peek(), Kind::Plus | Kind::Minus) {
            let subtract = self.peek() == Kind::Minus;
            self.cursor += 1;
            lhs = lhs.add(&self.product(depth)?, subtract, self.budget)?;
        }
        Ok(lhs)
    }

    fn product(&mut self, depth: usize) -> Result<Poly, Fault> {
        let mut lhs = self.signed(depth)?;
        while matches!(self.peek(), Kind::Mul | Kind::Div) {
            let divide = self.peek() == Kind::Div;
            self.cursor += 1;
            let rhs = self.signed(depth)?;
            lhs = if divide {
                lhs.div(rhs, self.budget)?
            } else {
                lhs.mul(&rhs, self.budget)?
            };
        }
        Ok(lhs)
    }

    fn signed(&mut self, depth: usize) -> Result<Poly, Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        self.budget.charge(1)?;
        if self.take(Kind::Minus) {
            return Ok(self.signed(depth + 1)?.neg());
        }
        if self.take(Kind::Plus) {
            return self.signed(depth + 1);
        }
        let base = match self.peek() {
            Kind::Number(s) => {
                self.cursor += 1;
                Poly::constant(decimal(s, self.budget)?)
            }
            Kind::X => {
                self.cursor += 1;
                Poly::variable(self.budget)?
            }
            Kind::LParen => {
                self.cursor += 1;
                let value = self.sum(depth + 1)?;
                self.require(Kind::RParen, "expected closing parenthesis")?;
                value
            }
            Kind::Frac => {
                self.cursor += 1;
                let a = self.group(depth)?;
                let b = self.group(depth)?;
                a.div(b, self.budget)?
            }
            Kind::LBrace => {
                return Err(
                    Fault::unsupported("standalone brace groups are ambiguous").at(self.offset())
                );
            }
            _ => {
                return Err(
                    Fault::parse("expected a number, variable or grouped expression")
                        .at(self.offset()),
                );
            }
        };
        if !self.take(Kind::Pow) {
            return Ok(base);
        }
        let braced = self.take(Kind::LBrace);
        let Kind::Number(s) = self.peek() else {
            return Err(Fault::unsupported("expected unsigned integer exponent").at(self.offset()));
        };
        if s.contains('.') {
            return Err(Fault::unsupported("fractional exponent").at(self.offset()));
        }
        let n: u32 = s
            .parse()
            .map_err(|_| Fault::limit("exponent exceeds 32 bits").at(self.offset()))?;
        self.cursor += 1;
        if braced {
            self.require(Kind::RBrace, "expected closing exponent brace")?;
        }
        base.pow(n, self.budget)
    }

    fn group(&mut self, depth: usize) -> Result<Poly, Fault> {
        self.require(Kind::LBrace, "fraction arguments require braces")?;
        let value = self.sum(depth + 1)?;
        self.require(Kind::RBrace, "expected closing fraction brace")?;
        Ok(value)
    }
}

pub(crate) fn parse(input: &str, mode: Extraction, budget: &mut Budget) -> Result<Value, Fault> {
    if input.len() > budget.limits.input_bytes {
        return Err(Fault::limit("input byte limit exceeded"));
    }
    budget.charge(1 + input.len() as u64)?;
    let s = extract(input, mode)?;
    let offset = s.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(s, offset, budget)?;
    let value = Parser {
        tokens,
        cursor: 0,
        budget,
    }
    .answer()?;
    budget.charge(0)?;
    Ok(value)
}
