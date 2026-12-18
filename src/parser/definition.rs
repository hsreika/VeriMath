use super::{Kind, Parser, lex};
use crate::{AnswerType, Budget, Domain, Fault, Poly};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Output {
    Function(char),
    CartesianLine,
    PolynomialGraph,
}

pub(super) struct Signature<'a> {
    output: Output,
    parameter: char,
    body: &'a str,
    prefix_tokens: usize,
}

impl<'a> Signature<'a> {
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

    pub(super) fn parse(
        self,
        input: &str,
        budget: &mut Budget,
    ) -> Result<(Output, Poly, usize), Fault> {
        let offset = self.body.as_ptr() as usize - input.as_ptr() as usize;
        if matches!(self.output, Output::Function(_)) && budget.limits.depth == 0 {
            return Err(Fault::limit("syntax depth exceeded by function parameter").at(offset));
        }
        budget.charge(self.prefix_tokens as u64)?;
        let domain = Domain::Math(self.parameter, AnswerType::Auto);
        let tokens = lex(
            self.body,
            offset,
            Some(self.parameter),
            AnswerType::Auto,
            &domain,
            budget,
        )?;
        let used = tokens.len() - 1 + self.prefix_tokens;
        if used > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded by polynomial rule").at(offset));
        }
        for (i, token) in tokens.iter().enumerate() {
            use Kind::*;
            match token.kind {
                Number(_) | Variable(_) | Plus | Minus | Mul | Div | LParen | RParen | LBrace
                | RBrace | Frac | LeftSize | RightSize | End => {}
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
                    return Err(
                        Fault::unsupported("expected a rational polynomial function body")
                            .at(token.offset),
                    );
                }
            }
        }
        let mut parser = Parser {
            input,
            domain: &domain,
            tokens,
            cursor: 0,
            variable_in_scope: true,
            budget,
        };
        let polynomial = parser.sum(0)?.polynomial().map_err(|e| e.at(offset))?;
        parser.end()?;
        parser.budget.charge(0)?;
        let output = if self.output == Output::CartesianLine && polynomial.0.len() > 2 {
            Output::PolynomialGraph
        } else {
            self.output
        };
        Ok((output, polynomial, used))
    }
}
