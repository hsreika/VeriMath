//! Exact corroboration of percentage answers and ratio conversions.
use super::{AnswerType, Budget, Domain, Fault, Kind, Magnitude, Parser, Status, lex};
use crate::extraction::pos;
use crate::units::{Dimension, Suffix, Unit};

// An unmarked expression inside an equality is a mathematical
// number. A rubric may separately give a scale to a bare response.
fn link(
    input: &str,
    text: &str,
    domain: &Domain,
    target: Unit,
    in_equality: bool,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<Magnitude, Fault> {
    let at = pos(input, text);
    budget.charge(1 + text.len() as u64).map_err(|e| e.at(at))?;
    let text = [(r"\(", r"\)"), ("$", "$")]
        .into_iter()
        .find_map(|(open, close)| text.strip_prefix(open)?.strip_suffix(close))
        .unwrap_or(text)
        .trim();
    let mut suffix = Suffix::new(input, domain);
    let scalar = suffix.peel(text)?.trim();
    if scalar.is_empty() {
        return Err(Fault::parse("missing percentage value").at(at));
    }
    let unit = match suffix.found {
        Some((unit @ Unit::Scaled(Dimension::Dimensionless, _), _)) => unit,
        Some(_) => return Err(Fault::unsupported("expected a dimensionless value").at(at)),
        None if in_equality => Unit::RATIO,
        None if matches!(domain, Domain::Numeric { .. }) => target,
        None => return Err(Fault::unsupported("missing percentage scale").at(at)),
    };
    let start = pos(input, scalar);
    let tokens = lex(scalar, start, None, AnswerType::Auto, domain, budget)?;
    *used += tokens.len() - 1 + usize::from(suffix.found.is_some());
    if *used > budget.limits.tokens {
        return Err(Fault::limit("syntax token limit exceeded by percentage claims").at(at));
    }
    let mut parser = Parser::new(input, domain, tokens, budget);
    parser.checking_calculation = true;
    parser.check_marked_quantity_scope()?;
    let attached = suffix
        .found
        .and_then(|(_, offset)| (offset == start + scalar.len()).then_some(offset));
    // The lexer always appends an end token.
    let mut last = parser.tokens.iter().rev().skip(1).map(|t| t.kind);
    let value = if matches!(
        (last.next(), last.next()),
        (Some(Kind::Number(_)), Some(Kind::Mul))
    ) {
        // No ungrouped sum or division here. This permits an exact
        // conversion such as (1/5) × 100% without reinterpreting 1/5%.
        let p = parser.signed(0)?;
        parser.require(Kind::Mul, "expected a product")?;
        let q = parser.signed(0)?;
        parser.end()?;
        let product = p.calculate(crate::term::Arithmetic::Multiply, q, parser.budget)?;
        Magnitude::Rational(product.constant()?)
    } else {
        parser.quantity_magnitude(scalar, attached, false)?
    };
    unit.convert(value, target, false, parser.budget)
}

/// Check every term with the same precision, work and token budget as
/// the final answer. Tolerance is only applied later against the key.
pub(super) fn check(
    parser: &mut Parser<'_, '_, '_>,
    visible: &str,
    answer: &str,
    value: &Magnitude,
    target: Unit,
    suffix: bool,
) -> Result<(), Fault> {
    let input = parser.input;
    // A value at the start of the validated visible slice cannot have a
    // preceding calculation. Retain the end-of-check cancellation poll.
    if pos(visible, answer) == 0 {
        return parser.budget.charge(0);
    }
    let claims = crate::extraction::check_percentage(input, visible, answer, parser.domain)?;
    let mut used = parser.tokens.len() - 1 + usize::from(suffix);
    for body in claims {
        let failure = |s: &str| {
            Fault::new(
                Status::Inconclusive,
                "earlier percentage does not confirm the submitted value",
            )
            .at(pos(input, s))
        };
        let chain = body.contains('=');
        for (i, term) in body.split('=').map(str::trim).enumerate() {
            if term.is_empty() || i >= 8 {
                return Err(failure(body));
            }
            used += usize::from(i > 0);
            let candidate = link(
                input,
                term,
                parser.domain,
                target,
                chain,
                &mut used,
                parser.budget,
            );
            match candidate {
                Ok(q) if &q == value => {}
                Err(e) if super::must_propagate(&e) => return Err(e),
                _ => return Err(failure(term)),
            }
        }
    }
    parser.budget.charge(0)
}
