//! Integer coefficients and principal square roots of grouped constants.
//! All factors are parsed and evaluated under the original limits first.
use super::{Budget, Constant, Fault, Kind, Poly, Q, Term, Token, checked};
use crate::algebra::{exact_square_root, quotient};

// The parser has validated every delimiter. Return the end of one
// group, so adjacent factors cannot be mistaken for a single base.
fn group_length(tokens: &[Token], open: Kind, close: Kind) -> Option<usize> {
    if tokens.first()?.kind != open {
        return None;
    }
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == open {
            depth += 1;
        }
        if t.kind == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(i + 1);
            }
        }
    }
    None
}

// An integer can scale a grouped radical or pi expression. A
// parenthesized TeX fraction is also a distinct factor when it
// carries its own exponent. Leave decimal prefixes, plain fractions
// and adjacent numeral groups ambiguous.
pub(super) fn scaled_product(input: &str, coefficient: &[Token], factor: &[Token]) -> bool {
    use Kind::*;
    let integer = |kind| matches!(kind, Number(n) if n.bytes().all(|b| b.is_ascii_digit()));
    let number = match coefficient {
        [n] => n,
        [s, n] if matches!(s.kind, Plus | Minus) => n,
        _ => return false,
    };
    if !integer(number.kind) {
        return false;
    }
    let sized = usize::from(factor.first().is_some_and(|t| t.kind == LeftSize));
    let factor = &factor[sized..];
    let Some(end) = group_length(factor, LParen, RParen) else {
        return false;
    };
    let Some(gap) = input.get(coefficient[0].offset..factor[0].offset) else {
        return false;
    };
    if gap.contains(|c: char| c.is_whitespace() && !matches!(c, ' ' | '\t')) {
        return false;
    }
    // The group and its optional sizing commands have already
    // been matched by signed(). Inspect only its contents.
    let Some(body) = factor.get(1..end - 1 - sized) else {
        return false;
    };
    if body
        .iter()
        .any(|t| matches!(t.kind, Root(_) | TexRoot | Pi))
    {
        return true;
    }
    if factor.get(end).is_none_or(|t| t.kind != Pow) {
        return false;
    }
    let mut tok = body.iter().map(|t| t.kind);
    if tok.next() != Some(Frac) {
        return false;
    }
    for _ in 0..2 {
        if tok.next() != Some(LBrace)
            || !tok.next().is_some_and(integer)
            || tok.next() != Some(RBrace)
        {
            return false;
        }
    }
    tok.next().is_none()
}

fn exponent(tokens: &[Token]) -> Option<u32> {
    use Kind::*;
    let at = tokens.iter().rposition(|t| t.kind == Pow)?;
    if !tokens.iter().all(|t| {
        matches!(
            t.kind,
            Number(_)
                | Plus
                | Minus
                | Mul
                | Div
                | Pow
                | Frac
                | LParen
                | RParen
                | LBrace
                | RBrace
                | LeftSize
                | RightSize
        )
    }) {
        return None;
    }
    // A single integer exponent follows the last power operator.
    // The sign is already reflected in the evaluated rational.
    let mut base = &tokens[..at];
    let mut rest = tokens[at + 1..].iter().map(|t| t.kind).peekable();
    let end = match rest.peek()? {
        LParen => Some(RParen),
        LBrace => Some(RBrace),
        _ => None,
    };
    if end.is_some() {
        rest.next();
    }
    rest.next_if(|t| matches!(t, Plus | Minus));
    let Number(n) = rest.next()? else {
        return None;
    };
    let n = n.parse::<u32>().ok()?;
    if n < 2 || end.is_some_and(|e| rest.next() != Some(e)) {
        return None;
    }

    // Only parenthesis pairs enclosing the entire power may remain.
    let mut rest = rest.rev().peekable();
    while let Some(close) = rest.next() {
        if close != RParen {
            return None;
        }
        if rest.next_if_eq(&RightSize).is_some() {
            if base.first()?.kind != LeftSize {
                return None;
            }
            base = &base[1..];
        }
        if base.first()?.kind != LParen {
            return None;
        }
        base = &base[1..];
    }
    let len = match base.first()?.kind {
        Number(_) => 1,
        LParen => group_length(base, LParen, RParen)?,
        LeftSize => 1 + group_length(&base[1..], LParen, RParen)?,
        Frac => {
            let first = 1 + group_length(&base[1..], LBrace, RBrace)?;
            first + group_length(&base[first..], LBrace, RBrace)?
        }
        _ => return None,
    };
    (len == base.len()).then_some(n)
}

// For a positive nonunit n-th power, at least one reduced component
// has n+1 or more bits. Only the residual root needs factorization.
pub(super) fn square_root(q: &Q, tokens: &[Token], b: &mut Budget) -> Result<Option<Term>, Fault> {
    if tokens.len() < 3 {
        return Ok(None);
    }
    b.charge(tokens.len() as u64)?;
    let Some(n) = exponent(tokens) else {
        return Ok(None);
    };
    if u64::from(n) >= q.bits() {
        return Ok(None);
    }
    if n.is_multiple_of(2) {
        return exact_square_root(q, b)?
            .map(|c| checked(c, b).map(|v| Term::Polynomial(Poly::constant(v))))
            .transpose();
    }
    if q.bits() > 32 * u64::from(n) {
        return Ok(None);
    }

    // Integer roots are only candidates. Check the reduced power
    // exactly and require q/r to be a nonnegative rational square.
    b.charge(q.component_bit_sum())?;
    let rat = q.ratio();
    let r = checked(Q::new(rat.numer().nth_root(n), rat.denom().nth_root(n)), b)?;
    if r.bits() > 32 {
        return Ok(None);
    }
    let power = Poly::constant(r.clone()).pow(n, b)?.into_constant();
    if power.as_ref() != Some(q) {
        return Ok(None);
    }
    let Some(c) = exact_square_root(&quotient(q, &r, b)?, b)? else {
        return Ok(None);
    };
    let scale = Constant::rational(checked(c, b)?);
    let value = scale.mul(&Constant::root(r, b)?, b)?;
    Ok(Some(Term::from_constant(value)))
}

#[test]
fn radical_reduction_observes_cancellation_and_work() {
    use crate::{Limits, Status, Verifier};
    use std::sync::atomic::AtomicBool;
    let limits = Limits::default();
    let stop = AtomicBool::new(true);
    let q = Q::from_unsigned(1 << 39, 1);
    let tokens = [
        Token {
            kind: Kind::Number("2"),
            offset: 0,
        },
        Token {
            kind: Kind::Pow,
            offset: 1,
        },
        Token {
            kind: Kind::Number("39"),
            offset: 2,
        },
    ];
    let mut b = Budget::new(&limits, Some(&stop));
    assert!(matches!(square_root(&q,&tokens,&mut b),Err(e) if e.status==Status::Cancelled));
    let limits = Limits { work: 3, ..limits };
    let mut b = Budget::new(&limits, None);
    assert!(matches!(square_root(&q,&tokens,&mut b),Err(e) if e.detail=="work budget exceeded"));
    let grade = Verifier::default();
    assert_eq!(
        grade
            .verify_cancellable("524288*sqrt(2)", "sqrt(2^39)", &stop)
            .status,
        Status::Cancelled
    );
    assert_eq!(
        grade.verify("524288*sqrt(2)", "sqrt(2^39)").status,
        Status::Equivalent
    );
}
