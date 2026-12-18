use super::{AnswerType, Kind, Parser, lex};
use crate::algebra::{Q, checked};
use crate::assignments::Fields;
use crate::constant::Constant;
use crate::multivariate::Polynomial;
use crate::term::Arithmetic;
use crate::{Budget, Domain, Fault, Status, Value};
use num_traits::Zero;
use std::sync::Arc;

fn expression(
    input: &str,
    side: &str,
    domain: &Domain,
    count: &mut usize,
    budget: &mut Budget,
) -> Result<Polynomial, Fault> {
    let at = side.as_ptr() as usize - input.as_ptr() as usize;
    let tokens = lex(side, at, None, AnswerType::Auto, domain, budget)?;
    *count += tokens.len() - 1;
    if *count > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded").at(at));
    }
    for token in &tokens {
        if !matches!(
            token.kind,
            Kind::Number(_)
                | Kind::Indeterminate(_)
                | Kind::Plus
                | Kind::Minus
                | Kind::Mul
                | Kind::Div
                | Kind::Frac
                | Kind::LParen
                | Kind::RParen
                | Kind::LBrace
                | Kind::RBrace
                | Kind::LeftSize
                | Kind::RightSize
                | Kind::End
        ) {
            return Err(
                Fault::unsupported("expected rational arithmetic in the declared fields")
                    .at(token.offset),
            );
        }
    }
    let mut parser = Parser {
        input,
        tokens,
        domain,
        cursor: 0,
        variable_in_scope: true,
        budget,
    };
    let polynomial = parser.sum(0)?.into_multivariate()?;
    parser.end()?;
    Ok(polynomial)
}

pub(super) fn starts(text: &str, fields: &Fields) -> bool {
    if text.starts_with(r"\begin{cases}") {
        return true;
    }
    // Ordinary solved fields keep the assignment grammar, including its
    // duplicate-field and boxing checks. Treat arithmetic relations as a key
    // only when the caller has declared the unknowns.
    text.contains(';')
        && text.split(';').any(|row| {
            row.split_once('=').is_some_and(|(left, right)| {
                left.contains(['+', '-', '*', '/', '−', '×'])
                    || (fields.lookup(left.trim()).is_some()
                        && right
                            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .any(|word| !word.is_empty() && fields.contains_word(word)))
            })
        })
}

pub(super) fn read(
    input: &str,
    text: &str,
    fields: &Arc<Fields>,
    candidate: bool,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let at = text.as_ptr() as usize - input.as_ptr() as usize;
    if !text.starts_with(r"\begin{cases}") {
        // An existing assignment field can be named "frac" or "cdot". Give
        // the established grammar first use of a potential semicolon record.
        let domain = Domain::Assignments(Arc::clone(fields));
        let ordinary = lex(text, at, None, AnswerType::Auto, &domain, budget).and_then(|tokens| {
            Parser {
                input,
                tokens,
                domain: &domain,
                cursor: 0,
                variable_in_scope: true,
                budget,
            }
            .assignments(fields, false)
        });
        match ordinary {
            Ok(value) => {
                budget.charge(0)?;
                return Ok(value);
            }
            Err(error)
                if matches!(
                    error.status,
                    Status::ParseFailure | Status::UnsupportedExpression
                ) => {}
            Err(error) => return Err(error),
        }
    }
    if candidate {
        return Err(Fault::new(
            Status::Inconclusive,
            "submit a solved assignment for each field",
        )
        .at(at));
    }
    solve(input, text, fields, budget)
}

fn solve(
    input: &str,
    text: &str,
    fields: &Arc<Fields>,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let at = text.as_ptr() as usize - input.as_ptr() as usize;
    if fields.len() > 8 {
        return Err(Fault::limit("linear systems support at most eight unknowns").at(at));
    }
    let (body, separator, mut count) = if let Some(tex) = text.strip_prefix(r"\begin{cases}") {
        let body = tex
            .strip_suffix(r"\end{cases}")
            .ok_or_else(|| Fault::parse("expected a complete cases environment").at(at))?
            .trim_end();
        let trailing_break = body.ends_with(r"\\");
        (
            body.strip_suffix(r"\\").unwrap_or(body),
            r"\\",
            2 + usize::from(trailing_break),
        )
    } else {
        (text, ";", 0)
    };
    let domain = Domain::Multivariate(Arc::clone(fields));
    let mut rows = Vec::new();
    for line in body.split(separator) {
        let start = line.as_ptr() as usize - input.as_ptr() as usize;
        if rows.len() == 16 {
            return Err(Fault::limit("linear system exceeds sixteen equations").at(start));
        }
        let (left, right) = line
            .split_once('=')
            .ok_or_else(|| Fault::parse("expected one equality in each row").at(start))?;
        let aligned = left.trim_end();
        let lhs = if separator == ";" {
            aligned
        } else {
            aligned.strip_suffix('&').unwrap_or(aligned)
        }
        .trim();
        count += 1 + usize::from(!rows.is_empty()) + usize::from(aligned.ends_with('&'));
        let p = expression(input, lhs, &domain, &mut count, budget)?;
        let q = expression(input, right.trim(), &domain, &mut count, budget)?;
        let row = p
            .calculate(Arithmetic::Subtract, q, budget)?
            .into_linear_row(fields.len())
            .map_err(|f| f.at(start))?;
        rows.push(row);
    }
    let solution = unique_solution(&mut rows, fields.len(), budget).map_err(|f| f.at(at))?;
    Ok(Value::SystemSolution(
        solution.into_iter().map(Constant::rational).collect(),
        at,
    ))
}

/// Gauss–Jordan elimination on a bounded rational augmented matrix. An
/// assignment key requires one pivot per field and every surplus row to agree.
fn unique_solution(rows: &mut [Vec<Q>], size: usize, budget: &mut Budget) -> Result<Vec<Q>, Fault> {
    for column in 0..size {
        budget.charge(1)?;
        let pivot = (column..rows.len())
            .find(|&r| !rows[r][column].is_zero())
            .ok_or_else(|| {
                Fault::new(
                    Status::Inconclusive,
                    "system has no unique complete assignment",
                )
            })?;
        rows.swap(column, pivot);
        let scale = rows[column][column].clone();
        for value in &mut rows[column][column..] {
            *value = checked(&*value / &scale, budget)?;
        }
        let (earlier, remaining) = rows.split_at_mut(column);
        let (pivot_row, later) = remaining.split_first_mut().expect("selected pivot");
        for row in earlier.iter_mut().chain(later) {
            let factor = row[column].clone();
            if factor.is_zero() {
                continue;
            }
            for (value, entry) in row[column..].iter_mut().zip(&pivot_row[column..]) {
                let product = checked(&factor * entry, budget)?;
                *value = checked(&*value - product, budget)?;
            }
        }
    }
    if rows[size..].iter().any(|row| !row[size].is_zero()) {
        return Err(Fault::new(Status::Inconclusive, "system is inconsistent"));
    }
    budget.charge(0)?;
    Ok(rows[..size].iter().map(|row| row[size].clone()).collect())
}
