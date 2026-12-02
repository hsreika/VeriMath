use crate::algebra::{Poly, Q, decimal};
use crate::choice;
use crate::radical::Radical;
use crate::relation::{Conjunction, IntervalUnion, Op};
use crate::term::{Arithmetic, Term};
use crate::{Budget, Domain, Extraction, Fault, Status, Value};

// A final box can designate a whole answer, but boxing an operand does not
// remove the operation around it. Share the named operators with the lexer.
const TEX_INFIX: &[(&str, Kind<'static>)] = &[
    (r"\cdot", Kind::Mul),
    (r"\times", Kind::Mul),
    (r"\le", Kind::Relation(Op::Le)),
    (r"\leq", Kind::Relation(Op::Le)),
    (r"\ge", Kind::Relation(Op::Ge)),
    (r"\geq", Kind::Relation(Op::Ge)),
    (r"\ne", Kind::Relation(Op::Ne)),
    (r"\neq", Kind::Relation(Op::Ne)),
    (r"\cup", Kind::Union),
    (r"\in", Kind::In),
];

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

fn ends_in_single_letter(s: &str) -> bool {
    let mut chars = s.chars().rev();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && !chars.next().is_some_and(char::is_alphabetic)
}

fn extract(input: &str, mode: Extraction, domain: Domain) -> Result<&str, Fault> {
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
        let leading = &s[..i];
        let prefix = leading.trim_end();
        let tail = tail.strip_suffix('.').unwrap_or(tail).trim_end();
        let operand = || {
            Fault::new(
                Status::Inconclusive,
                "box is an operand of a larger expression",
            )
        };
        let open = match tail {
            "" => "",
            "$" => "$",
            "$$" => "$$",
            r"\]" => r"\[",
            r"\)" => r"\(",
            _ => return Err(Fault::parse("unexpected text following the final box")),
        };
        if open.is_empty() {
            if prefix.ends_with('$') {
                return Err(Fault::parse(
                    "expected closing dollar delimiter after final box",
                ));
            }
            // An unwrapped box appended to a number, a group, or an identifier
            // can be a factor in a larger product rather than a final answer.
            let attached = leading.len() == prefix.len() && prefix.ends_with(char::is_alphanumeric);
            if attached
                || ends_in_single_letter(prefix)
                || prefix.ends_with(|c: char| c.is_ascii_digit() || matches!(c, ')' | ']' | '}'))
            {
                return Err(operand());
            }
        }
        // With an explicit closing delimiter, the box must fill the math span.
        let before = prefix.strip_suffix(open).ok_or_else(operand)?;
        if open.starts_with('$') && before.ends_with('$') {
            return Err(Fault::parse("mismatched dollar delimiter around final box"));
        }
        if matches!(domain, Domain::Choices(_)) {
            // Require a distinct final-answer line. Inline prose can discuss
            // or reject an option even when its letter is boxed.
            let context = if open.is_empty() { leading } else { before };
            let (previous, line) = context.rsplit_once('\n').unwrap_or(("", context));
            if choice::earlier_declaration(previous)
                || !(line.trim().is_empty() || choice::declaration(line) == Some(""))
            {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "expected a single final choice on its own answer line",
                ));
            }
            // A Markdown heading ending in ** on the previous line is a label
            // for the box, even though * is an arithmetic operator in math mode.
            let heading = previous.trim_end().rsplit('\n').next().unwrap_or("").trim();
            if line.trim().is_empty()
                && let Some(title) = heading
                    .strip_prefix("**")
                    .and_then(|s| s.strip_suffix("**"))
                && ["answer", "final answer", "correct answer"]
                    .iter()
                    .any(|s| title.trim_end_matches(':').eq_ignore_ascii_case(s))
            {
                return Ok(answer);
            }
        }
        let before = before.trim_end();
        if before.ends_with([
            '+', '-', '−', '*', '×', '/', '^', '<', '>', '=', '≤', '≥', '≠', '(', '{', '|', '∈',
            '∪', '[',
        ]) || before.ends_with("sqrt")
            || before.ends_with('√')
            || TEX_INFIX.iter().any(|(op, _)| before.ends_with(op))
            || before.strip_suffix("in").is_some_and(|s| {
                s.ends_with(char::is_whitespace) && ends_in_single_letter(s.trim_end())
            })
        {
            return Err(operand());
        }
        return Ok(answer);
    }
    if mode == Extraction::Completion && matches!(domain, Domain::Choices(_)) {
        let (previous, final_line) = s.rsplit_once('\n').unwrap_or(("", s));
        if let Some(label) = choice::declaration(final_line) {
            if choice::earlier_declaration(previous) {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "multiple final choice declarations",
                ));
            }
            s = label
                .strip_suffix('.')
                .filter(|inner| inner.trim_end().ends_with(['$', ')', ']']))
                .map_or(label, str::trim_end);
        }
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
    Variable,
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Separator,
    LeftSize,
    RightSize,
    In,
    Union,
    Infinity,
    LBrace,
    RBrace,
    Frac,
    Root,
    TexRoot,
    Abs,
    Bar,
    LVert,
    RVert,
    LeftBar,
    RightBar,
    Relation(Op),
    End,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    kind: Kind<'a>,
    offset: usize,
}

fn lex<'a>(
    mut s: &'a str,
    mut offset: usize,
    variable: char,
    b: &mut Budget,
) -> Result<Vec<Token<'a>>, Fault> {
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
                let mut len = start
                    + bytes[start..]
                        .iter()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .count();
                (
                    match &s[..len] {
                        _ if len == 1 && bytes[0] == variable as u8 => Variable,
                        "in" => In,
                        "inf" | r"\infty" => Infinity,
                        "abs" => Abs,
                        "sqrt" => Root,
                        r"\sqrt" => TexRoot,
                        r"\lvert" => LVert,
                        r"\rvert" => RVert,
                        r"\left" if s[len..].starts_with('|') => {
                            len += 1;
                            LeftBar
                        }
                        r"\right" if s[len..].starts_with('|') => {
                            len += 1;
                            RightBar
                        }
                        r"\left" => LeftSize,
                        r"\right" => RightSize,
                        r"\frac" | r"\dfrac" | r"\tfrac" => Frac,
                        _ => TEX_INFIX
                            .iter()
                            .find(|(op, _)| *op == &s[..len])
                            .map(|(_, kind)| *kind)
                            .ok_or_else(|| {
                                Fault::unsupported("unknown variable, function or command")
                                    .at(offset)
                            })?,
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
                            '|' => Bar,
                            '(' => LParen,
                            ')' => RParen,
                            '[' => LBracket,
                            ']' => RBracket,
                            ',' | ';' => Separator,
                            '∈' => In,
                            '∪' => Union,
                            '∞' => Infinity,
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
        if self.peek() == Kind::Variable && self.tokens[1].kind == Kind::In {
            self.cursor += 2;
            return self.interval_union();
        }
        let first = self.tokens[usize::from(self.peek() == Kind::LeftSize)].kind;
        if matches!(first, Kind::LParen | Kind::LBracket)
            && self.tokens.iter().any(|t| t.kind == Kind::Separator)
        {
            let last = self.tokens[self.tokens.len() - 2].kind;
            let half_open = matches!(
                (first, last),
                (Kind::LParen, Kind::RBracket) | (Kind::LBracket, Kind::RParen)
            );
            if half_open || self.tokens.iter().any(|t| t.kind == Kind::Union) {
                return self.interval_union();
            }
            return Err(Fault::unsupported(
                "ambiguous pair or list; use explicit interval membership",
            )
            .at(self.offset()));
        }
        let mut lhs = self.sum(0)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            self.end()?;
            return lhs.scalar();
        }
        let mut solution = Conjunction::default();
        while let Kind::Relation(op) = self.peek() {
            self.cursor += 1;
            let rhs = self.sum(0)?;
            solution.intersect(lhs, op, &rhs, self.budget)?;
            lhs = rhs;
        }
        self.end()?;
        Ok(Value::Predicate(solution.finish(self.budget)?))
    }

    fn interval_union(&mut self) -> Result<Value, Fault> {
        let mut union = IntervalUnion::default();
        loop {
            let sized = self.take(Kind::LeftSize);
            let lower_closed = self.take(Kind::LBracket);
            if !lower_closed {
                self.require(Kind::LParen, "expected an interval opening delimiter")?;
            }
            let lower = self.endpoint(true)?;
            self.require(Kind::Separator, "expected an interval endpoint separator")?;
            let upper = self.endpoint(false)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            let upper_closed = self.take(Kind::RBracket);
            if !upper_closed {
                self.require(Kind::RParen, "expected an interval closing delimiter")?;
            }
            if (lower_closed && lower.is_none()) || (upper_closed && upper.is_none()) {
                return Err(Fault::parse("infinite endpoints must be open"));
            }
            union.insert(lower, upper, lower_closed, upper_closed, self.budget)?;
            if !self.take(Kind::Union) {
                break;
            }
        }
        self.end()?;
        Ok(Value::Predicate(union.finish(self.budget)?))
    }

    fn endpoint(&mut self, lower: bool) -> Result<Option<Q>, Fault> {
        let pos = self.offset();
        let sign = self.peek();
        let signed = matches!(sign, Kind::Plus | Kind::Minus);
        if self
            .tokens
            .get(self.cursor + usize::from(signed))
            .is_some_and(|t| t.kind == Kind::Infinity)
        {
            self.cursor += 1 + usize::from(signed);
            if lower != (sign == Kind::Minus) {
                return Err(Fault::parse("infinity has the wrong sign for this endpoint").at(pos));
            }
            return Ok(None);
        }
        let p = self.sum(1)?.polynomial()?;
        if p.0.len() > 1 {
            return Err(
                Fault::unsupported("interval endpoints must be rational constants").at(pos),
            );
        }
        Ok(Some(p.0.into_iter().next().unwrap_or_default()))
    }

    fn end(&self) -> Result<(), Fault> {
        match self.peek() {
            Kind::End => Ok(()),
            Kind::Separator => {
                Err(Fault::unsupported("a sequence of answers is ambiguous").at(self.offset()))
            }
            Kind::Variable | Kind::Number(_) | Kind::LParen | Kind::Frac => Err(
                Fault::unsupported("adjacent terms require an explicit operator").at(self.offset()),
            ),
            _ => Err(Fault::parse("unexpected trailing token").at(self.offset())),
        }
    }

    fn sum(&mut self, depth: usize) -> Result<Term, Fault> {
        let mut lhs = self.product(depth)?;
        while matches!(self.peek(), Kind::Plus | Kind::Minus) {
            let op = if self.peek() == Kind::Minus {
                Arithmetic::Subtract
            } else {
                Arithmetic::Add
            };
            self.cursor += 1;
            lhs = lhs.calculate(op, self.product(depth)?, self.budget)?;
        }
        Ok(lhs)
    }

    fn product(&mut self, depth: usize) -> Result<Term, Fault> {
        let mut start = self.cursor;
        let mut saw_slash = false;
        let mut lhs = self.signed(depth)?;
        loop {
            let op = if self.take(Kind::Mul) {
                Arithmetic::Multiply
            } else if self.take(Kind::Div) {
                saw_slash = true;
                Arithmetic::Divide
            } else if matches!(self.peek(), Kind::Root | Kind::TexRoot) {
                let factor = &self.tokens[start..self.cursor];
                if saw_slash
                    || !matches!(factor.last().map(|t| t.kind), Some(Kind::Number(_)))
                    || !factor[..factor.len() - 1]
                        .iter()
                        .all(|t| matches!(t.kind, Kind::Plus | Kind::Minus))
                {
                    return Err(Fault::unsupported(
                        "use explicit multiplication or group the radical denominator",
                    )
                    .at(self.offset()));
                }
                Arithmetic::Multiply
            } else {
                break;
            };
            start = self.cursor;
            lhs = lhs.calculate(op, self.signed(depth)?, self.budget)?;
        }
        Ok(lhs)
    }

    fn signed(&mut self, depth: usize) -> Result<Term, Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        self.budget.charge(1)?;
        if self.take(Kind::Minus) {
            return self.signed(depth + 1)?.neg();
        }
        if self.take(Kind::Plus) {
            return self.signed(depth + 1);
        }
        let base = match self.peek() {
            Kind::Number(s) => {
                self.cursor += 1;
                Term::Polynomial(Poly::constant(decimal(s, self.budget)?))
            }
            Kind::Variable => {
                self.cursor += 1;
                Term::Polynomial(Poly::variable(self.budget)?)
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
                a.calculate(Arithmetic::Divide, b, self.budget)?
            }
            kind @ (Kind::Root | Kind::TexRoot) => {
                let offset = self.offset();
                self.cursor += 1;
                let arg = if kind == Kind::TexRoot {
                    self.group(depth)?
                } else {
                    self.require(Kind::LParen, "sqrt requires a parenthesized argument")?;
                    let arg = self.sum(depth + 1)?;
                    self.require(Kind::RParen, "expected closing square-root parenthesis")?;
                    arg
                };
                let q = arg.constant().map_err(|e| e.at(offset))?;
                Term::from_radical(Radical::root(q, self.budget).map_err(|e| e.at(offset))?)
            }
            open @ (Kind::Bar | Kind::Abs | Kind::LVert | Kind::LeftBar) => {
                self.cursor += 1;
                let close = match open {
                    Kind::Abs => {
                        self.require(Kind::LParen, "abs requires a parenthesized argument")?;
                        Kind::RParen
                    }
                    Kind::LVert => Kind::RVert,
                    Kind::LeftBar => Kind::RightBar,
                    _ => Kind::Bar,
                };
                let inner = self.sum(depth + 1)?;
                self.require(close, "expected matching absolute-value delimiter")?;
                inner.absolute()?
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

    fn group(&mut self, depth: usize) -> Result<Term, Fault> {
        self.require(Kind::LBrace, "TeX argument requires braces")?;
        let value = self.sum(depth + 1)?;
        self.require(Kind::RBrace, "expected closing argument brace")?;
        Ok(value)
    }
}

pub(crate) fn parse(
    input: &str,
    mode: Extraction,
    domain: Domain,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    if input.len() > budget.limits.input_bytes {
        return Err(Fault::limit("input byte limit exceeded"));
    }
    budget.charge(1 + input.len() as u64)?;
    let s = extract(input, mode, domain)?;
    let variable = match domain {
        Domain::Choices(labels) => return choice::parse(input, s, labels, budget),
        Domain::Math(variable) => variable,
    };
    let offset = s.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(s, offset, variable, budget)?;
    let value = Parser {
        tokens,
        cursor: 0,
        budget,
    }
    .answer()?;
    budget.charge(0)?;
    Ok(value)
}
