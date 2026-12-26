use super::{Kind, Parser, Term, lex};
use crate::{AnswerType, Budget, Domain, Fault, Value};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Output {
    Function(char),
    Sequence(char),
    CartesianLine,
    PolynomialGraph,
}

// Only a literal n is bound. In particular an equation for a_{n+1}
// is not a definition of a_n, and S_n and a_n are distinct outputs.
pub(crate) fn sequence_name(text: &str) -> Option<(char, usize)> {
    let name = text.chars().next()?;
    if !matches!(name, 'a' | 'b' | 'c' | 'u' | 'v' | 'S' | 'T') {
        return None;
    }
    let index = text[1..].trim_start().strip_prefix('_')?.trim();
    let tokens = match index {
        "n" => 4,
        "{n}" => 6,
        _ => return None,
    };
    Some((name, tokens))
}

pub(super) struct Signature<'a> {
    output: Output,
    parameter: char,
    body: &'a str,
    prefix_tokens: usize,
}

impl<'a> Signature<'a> {
    pub(super) fn sequence(name: char, prefix_tokens: usize, body: &'a str) -> Self {
        Self {
            output: Output::Sequence(name),
            parameter: 'n',
            body,
            prefix_tokens,
        }
    }

    pub(super) fn read(s: &'a str, ambient: char) -> Option<Self> {
        if ambient == 'x'
            && let Some(y) = s.strip_prefix('y')
        {
            return Some(Self {
                output: Output::CartesianLine,
                parameter: 'x',
                body: y.trim_start().strip_prefix('=')?.trim_start(),
                prefix_tokens: 2,
            });
        }
        let name = match s.as_bytes().first()? {
            b @ (b'f' | b'g' | b'h') => char::from(*b),
            _ => return None,
        };
        if name == ambient {
            return None;
        }
        let head = s[1..].trim_start();
        let sized = head.starts_with(r"\left");
        let inside = head
            .strip_prefix(r"\left")
            .unwrap_or(head)
            .trim_start()
            .strip_prefix('(')?
            .trim_start();
        let parameter = inside.chars().next()?;
        if !parameter.is_ascii_lowercase() || matches!(parameter, 'e' | 'i' | 'f' | 'g' | 'h') {
            return None;
        }
        let close = inside[1..].trim_start();
        let close = if sized {
            close.strip_prefix(r"\right")?.trim_start()
        } else {
            close
        };
        let body = close
            .strip_prefix(')')?
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        Some(Self {
            output: Output::Function(name),
            parameter,
            body,
            prefix_tokens: if sized { 7 } else { 5 },
        })
    }

    pub(super) fn parse(self, input: &str, budget: &mut Budget) -> Result<(Value, usize), Fault> {
        let offset = self.body.as_ptr() as usize - input.as_ptr() as usize;
        if matches!(self.output, Output::Function(_)) && budget.limits.depth == 0 {
            return Err(Fault::limit("syntax depth exceeded by function parameter").at(offset));
        }
        budget.charge(self.prefix_tokens as u64)?;
        let domain = Domain::Math(self.parameter, AnswerType::Auto);
        let mut tokens = lex(
            self.body,
            offset,
            Some(self.parameter),
            AnswerType::Auto,
            &domain,
            budget,
        )?;
        // In a sequence formula n is an integer index, never a function.
        // Make n(n+1) explicit before the usual polynomial checks. The
        // polynomial grammar still forbids division by a variable.
        if matches!(self.output, Output::Sequence(_)) && self.body.contains('(') {
            let mut expanded = Vec::with_capacity(tokens.len());
            for token in tokens {
                if matches!(token.kind, Kind::LParen | Kind::LeftSize)
                    && let Some(super::Token {
                        kind: Kind::Variable('n'),
                        offset: n,
                    }) = expanded.last()
                {
                    if input[*n..token.offset].contains(['\r', '\n']) {
                        return Err(Fault::unsupported(
                            "separate lines require an explicit operator",
                        )
                        .at(token.offset));
                    }
                    budget.charge(1)?;
                    expanded.push(super::Token {
                        kind: Kind::Mul,
                        offset: token.offset,
                    });
                }
                expanded.push(token);
            }
            tokens = expanded;
        }
        let used = tokens.len() - 1 + self.prefix_tokens;
        if used > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded by polynomial rule").at(offset));
        }
        for (i, token) in tokens.iter().enumerate() {
            use Kind::*;
            match token.kind {
                Number(_) | Variable(_) | Plus | Minus | Mul | Div | LParen | RParen | LBrace
                | RBrace | Frac | LeftSize | RightSize | End => {}
                Comma | Semicolon | Relation(super::Op::Ne)
                    if matches!(self.output, Output::Function(_)) => {}
                Pow => {
                    let positive = |s: &str| {
                        s.bytes().all(|n| n.is_ascii_digit()) && s.bytes().any(|n| n != b'0')
                    };
                    let mut next = tokens[i + 1..].iter().map(|t| t.kind);
                    let allowed = match next.next() {
                        Some(Number(n)) => positive(n),
                        Some(open @ (LParen | LBrace)) => {
                            matches!(next.next(), Some(Number(n)) if positive(n))
                                && next.next() == Some(if open == LParen { RParen } else { RBrace })
                        }
                        _ => false,
                    };
                    if !allowed {
                        return Err(Fault::unsupported(
                            "function definitions require positive integer powers",
                        )
                        .at(token.offset));
                    }
                }
                _ => {
                    return Err(Fault::unsupported(
                        "expected a supported polynomial or rational rule",
                    )
                    .at(token.offset));
                }
            }
        }
        let mut parser = Parser::new(input, &domain, tokens, budget);
        // Only a function binds a free real input. Sequence and graph
        // signatures retain their existing polynomial grammar.
        if matches!(self.output, Output::Function(_)) {
            parser.real_fraction = Some(true);
        }
        let body = parser.sum(0)?;
        if let Output::Function(name) = self.output
            && matches!(parser.peek(), Kind::Comma | Kind::Semicolon)
        {
            let rule = parser.restricted_function(body, offset)?;
            parser.budget.charge(0)?;
            return Ok((Value::RationalDefinition(name, rule), used));
        }
        parser.end()?;
        parser.budget.charge(0)?;
        if let Output::Function(name) = self.output
            && let Term::Function(rule) = body
        {
            return Ok((Value::RationalDefinition(name, rule), used));
        }
        let polynomial = body.polynomial().map_err(|e| e.at(offset))?;
        let output = if self.output == Output::CartesianLine && polynomial.0.len() > 2 {
            Output::PolynomialGraph
        } else {
            self.output
        };
        Ok((Value::Definition(output, polynomial), used))
    }
}
