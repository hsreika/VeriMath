//! A failed automatic lookup can still be an identity in scalar parameters.
//! Build the ring independently on each side, never from the answer key.
use super::{Kind, Parser, Term, factorization, lex, power};
use crate::{AnswerType, Budget, Domain, Extraction, Fault, Value, units::Unit};

// This is a check on the whole operand, before cancellation. The ordinary
// parser still checks parentheses, braced fractions, factor boundaries,
// integer exponents and division by zero. For diff it also enforces the
// declared variable and derivative order.
pub(super) fn rational_syntax(input: &str, tokens: &[super::Token<'_>]) -> bool {
    let Some((first, last)) = tokens.first().zip(tokens.last()) else {
        return false;
    };
    if input
        .get(first.offset..last.offset)
        .is_none_or(super::crosses_line)
    {
        return false;
    }
    // Commas belong to derivative calls only. Remember the outermost
    // such call so its result can appear on either side of an operation.
    let mut parentheses = 0usize;
    let mut derivative = None;
    tokens
        .iter()
        .enumerate()
        .all(|(i, token)| match token.kind {
            Kind::Call(super::Builtin::Differentiate) => {
                derivative.get_or_insert(parentheses);
                true
            }
            Kind::InverseTrig(super::Function::Tan) | Kind::Comma => derivative.is_some(),
            Kind::LParen => {
                parentheses += 1;
                true
            }
            Kind::RParen => {
                let Some(n) = parentheses.checked_sub(1) else {
                    return false;
                };
                parentheses = n;
                if derivative == Some(n) {
                    derivative = None;
                }
                true
            }
            Kind::Pow => power::integer_power(tokens, i, true),
            Kind::Number(_)
            | Kind::Variable(_)
            | Kind::Plus
            | Kind::Minus
            | Kind::Mul
            | Kind::Div
            | Kind::Frac
            | Kind::LBrace
            | Kind::RBrace
            | Kind::LeftSize
            | Kind::RightSize
            | Kind::End => true,
            _ => false,
        })
}

/// Returns true only after every step of the repeated formula has
/// been checked on the same real domain as the submitted result.
pub(super) fn confirm_rational_display(
    input: &str,
    visible: &str,
    answer: &str,
    domain: &Domain,
    submitted: &Value,
    mut used: usize,
    budget: &mut crate::Budget,
) -> Result<bool, Fault> {
    let at = crate::extraction::pos(input, answer);
    let Some(display) =
        crate::extraction::rational_display(visible, answer, domain, at, budget, submitted)?
    else {
        return Ok(false);
    };
    let (Domain::Math(variable, AnswerType::Auto) | Domain::RationalFunction(variable)) = domain
    else {
        unreachable!()
    };
    for (i, step) in display.split('=').map(str::trim).enumerate() {
        // Empty links have no token position. Point to the submission.
        let at = if step.is_empty() {
            at
        } else {
            crate::extraction::pos(input, step)
        };
        let conflict = || {
            Fault::new(
                crate::Status::Inconclusive,
                "the preceding rational expression is unconfirmed",
            )
            .at(at)
        };
        if i >= 8 || step.is_empty() {
            return Err(conflict());
        }
        let tokens = lex(step, at, Some(*variable), AnswerType::Auto, domain, budget)?;
        used += tokens.len() - 1 + usize::from(i != 0);
        if used > budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded by repeated expression").at(at));
        }
        budget.charge(tokens.len() as u64).map_err(|e| e.at(at))?;
        if !rational_syntax(input, &tokens) {
            return Err(conflict());
        }
        let mut earlier = Parser::new(input, domain, tokens, budget);
        earlier.real_fraction = Some(true);
        earlier.standalone_symbolic = true;
        let f = earlier.sum(0)?.into_function().map_err(|e| e.at(at))?;
        earlier.end()?;
        let agreement = match submitted {
            Value::Scalar(p) => f.compare_polynomial(p, earlier.budget),
            Value::Function(q) | Value::InferredFunction(q) => {
                q.compare(&f, *variable, earlier.budget)
            }
            _ => unreachable!(),
        };
        if agreement.map_err(|e| e.at(at))?.equivalent() != Some(true) {
            return Err(conflict());
        }
    }
    Ok(true)
}

// The low bits follow Latin alphabetical order, with lowercase Greek
// generators above them in code point order. The original schema is
// part of the result even when coefficients cancel.
const ASCII: usize = 26;
const _: () = assert!(ASCII + crate::variable::LOWER_GREEK.len() <= u64::BITS as usize);

pub(crate) fn generator(letter: char) -> Option<u64> {
    if letter.is_ascii_lowercase() {
        return Some(1 << (letter as u8 - b'a'));
    }
    let i = crate::variable::LOWER_GREEK.binary_search(&letter).ok()?;
    Some(1 << (ASCII + i))
}

fn ordered(mut mask: u64, buffer: &mut [char; 8]) -> &[char] {
    let letters = &mut buffer[..mask.count_ones() as usize];
    for letter in &mut *letters {
        let i = mask.trailing_zeros() as usize;
        *letter = if i < ASCII {
            char::from(b'a' + i as u8)
        } else {
            crate::variable::LOWER_GREEK[i - ASCII]
        };
        mask &= mask - 1;
    }
    letters
}

#[test]
fn greek_generators_follow_their_declared_order_and_round_trip() {
    use crate::variable::{LOWER_GREEK, greek, lowercase_command};
    assert!(LOWER_GREEK.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(generator('π'), None);
    for (i, &letter) in LOWER_GREEK.iter().enumerate() {
        let alias = greek(letter).unwrap().command;
        assert_eq!(lowercase_command(alias), Some(letter));
        let bit = 1 << (ASCII + i);
        assert_eq!(generator(letter), Some(bit));
        assert_eq!(ordered(bit | 1, &mut ['\0'; 8]), &['a', letter]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    Expression(u64),
    Comparison(char),
}

pub(super) fn infer(s: &str) -> Option<Surface> {
    if s.len() < 3 {
        return None;
    }
    scan(s, false)
}

fn auxiliary(s: &str) -> Option<u64> {
    match scan(s, true)? {
        Surface::Expression(names) => Some(names),
        Surface::Comparison(_) => None,
    }
}

// Only a real occurrence of the same generator disambiguates t=2*t+1
// from a closed assignment such as t=2\times3. Never search inside
// command names, erase a second parameter or consult the other operand.
pub(super) fn self_referential(s: &str, rhs: &str) -> bool {
    let name = s.as_bytes()[0] as char;
    s.len() <= 1024
        && rhs.contains(name)
        && auxiliary(rhs).is_some_and(|mask| Some(mask) == generator(name))
}

fn scan(s: &str, auxiliary: bool) -> Option<Surface> {
    if s.len() > 1024 || s.is_empty() {
        return None;
    }
    let mut mask = 0_u64;
    let mut fraction = false;
    let mut operation = false;
    let mut additive = false;
    let mut flat = true;
    let mut occurrences = 0;
    let mut variable_in_term = false;
    let mut after_operand = false;
    let mut relations = 0;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let mut len = c.len_utf8();
        let mut variable = None;
        match c {
            '\\' => {
                len += rest.as_bytes()[1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .count();
                match &rest[..len] {
                    r"\frac" | r"\dfrac" | r"\tfrac" => fraction = true,
                    r"\left" | r"\right" => {}
                    r"\times" | r"\cdot" => operation = true,
                    word if !auxiliary
                        && relations < 2
                        && super::TEX_INFIX
                            .iter()
                            .any(|(op, kind)| *op == word && matches!(kind, Kind::Relation(_))) =>
                    {
                        relations += 1;
                    }
                    word => variable = Some(crate::variable::lowercase_command(word)?),
                }
                after_operand = false;
            }
            'e' | 'i' | 'j' => return None,
            'a'..='z' => variable = Some(c),
            '0'..='9' => after_operand = true,
            ' ' | '\t' => {}
            '/' => {
                fraction = true;
                after_operand = false;
            }
            '^' => {
                let exp = rest[1..].trim_start();
                if !exp
                    .strip_prefix(['{', '('])
                    .unwrap_or(exp)
                    .trim_start()
                    .trim_start_matches('+')
                    .trim_start()
                    .starts_with(|c: char| c.is_ascii_digit())
                {
                    return None;
                }
                flat = false;
                operation = true;
                after_operand = false;
            }
            '*' | '×' => {
                operation = true;
                after_operand = false;
            }
            '(' | ')' | '{' | '}' => {
                flat = false;
                after_operand = matches!(c, ')' | '}');
                operation |= c == ')' && rest[1..].trim_start().starts_with('(');
            }
            '+' | '-' | '−' => {
                if after_operand {
                    additive = true;
                    variable_in_term = false;
                }
                after_operand = false;
            }
            '.' => after_operand = false,
            '=' | '<' | '>' | '≤' | '≥' | '⩽' | '⩾' | '≠' if !auxiliary && relations < 2 =>
            {
                if matches!(c, '<' | '>') && rest[len..].starts_with('=') {
                    len += 1;
                }
                relations += 1;
                after_operand = false;
            }
            '!' if !auxiliary && relations < 2 && rest.starts_with("!=") => {
                len = 2;
                relations += 1;
                after_operand = false;
            }
            _ if !c.is_ascii() => variable = Some(c),
            _ => return None,
        }
        if let Some(letter) = variable {
            let bit = generator(letter)?;
            if rest[len..]
                .trim_start()
                .starts_with(|ch: char| ch.is_alphanumeric() || ch == '(')
                || mask & bit == 0 && letter.is_ascii() && Unit::parse(&rest[..len]).is_some()
            {
                return None;
            }
            mask |= bit;
            occurrences += 1;
            flat &= !variable_in_term;
            variable_in_term = true;
            after_operand = true;
        }
        rest = &rest[len..];
    }
    if relations != 0 {
        if mask.count_ones() != 1 {
            return None;
        }
        let name = ordered(mask, &mut ['\0'; 8])[0];
        // Do not take over the default variable or Cartesian output.
        return (!matches!(name, 'x' | 'y')).then_some(Surface::Comparison(name));
    }
    match mask.count_ones() {
        1..=8 if auxiliary => Some(Surface::Expression(mask)),
        1 if mask >> ASCII != 0 && (fraction || operation || additive) => {
            Some(Surface::Expression(mask))
        }
        1 if fraction && !super::power::indexed(s) => Some(Surface::Expression(mask)),
        1 if !fraction && additive && occurrences > 1 && (flat || !operation) => {
            Some(Surface::Expression(mask))
        }
        1 if !fraction && !additive && flat && operation => Some(Surface::Expression(mask)),
        2..=8 if fraction || operation || additive => Some(Surface::Expression(mask)),
        _ => None,
    }
}

pub(super) fn parse(
    source: crate::extraction::AnswerSource<'_>,
    s: &str,
    names: u64,
    mode: Extraction,
    outer: &Domain,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let mut buffer = ['\0'; 8];
    let letters = ordered(names, &mut buffer);
    let domain = Domain::Multivariate(std::sync::Arc::new(crate::assignments::Fields::inferred(
        letters,
    )));
    let input = source.input;
    let (term, used) = expression(input, s, &domain, letters[0], false, budget)?;
    let result = match (letters, term) {
        ([name], Term::Multivariate(p)) if p.nonconstant() => {
            Value::NamedPolynomial(*name, p.univariate(budget)?)
        }
        (_, term) => Value::Symbolic(names, Box::new(term.into_fraction()?)),
    };
    if mode != Extraction::Strict {
        if names >> ASCII != 0 {
            // Earlier work may bind this symbol using its other spelling.
            // Accept only a standalone conclusion with no visible premises.
            if !crate::extraction::standalone_answer(source.visible, s, outer) {
                return Err(Fault::new(
                    crate::Status::Inconclusive,
                    "expected one unconditional symbolic expression",
                )
                .at(crate::extraction::pos(input, s)));
            }
        } else if let Value::NamedPolynomial(name, poly) = &result
            && poly.0.len() > 2
        {
            factorization::check_completion(source, s, outer, *name, poly, used, budget)?;
        } else if let Some(display) =
            crate::extraction::check_symbolic(source, s, outer, letters, &domain, budget)?
        {
            let mut total = used;
            for (index, step) in display.split('=').map(str::trim).enumerate() {
                let at = crate::extraction::pos(input, step);
                let conflict = || {
                    Fault::new(
                        crate::Status::Inconclusive,
                        "the preceding symbolic result is unconfirmed",
                    )
                    .at(at)
                };
                if index >= 8 || infer(step) != Some(Surface::Expression(names)) {
                    return Err(conflict());
                }
                let (previous, count) =
                    expression(input, step, &domain, letters[0], false, budget)?;
                total += count + usize::from(index != 0);
                if total > budget.limits.tokens {
                    return Err(
                        Fault::limit("syntax token limit exceeded by repeated expression").at(at),
                    );
                }
                let agrees = match (&result, previous) {
                    (Value::NamedPolynomial(_, p), Term::Multivariate(q)) => {
                        *p == q.univariate(budget)?
                    }
                    (Value::Symbolic(_, p), q) => {
                        p.compare(&q.into_fraction()?, false, budget)?.equivalent() == Some(true)
                    }
                    _ => false,
                };
                if !agrees {
                    return Err(conflict());
                }
            }
        }
    }
    budget.charge(0)?;
    Ok(result)
}

// Check an auxiliary equation in the independently established parameter
// ring. A formal identity can use only a subset of the submitted names.
// Other intermediate notation supplies no evidence for the conclusion.
pub(crate) fn check_auxiliary(
    input: &str,
    math: &str,
    letters: &[char],
    ring: &Domain,
    budget: &mut Budget,
) -> Result<bool, Fault> {
    let mask = letters.iter().fold(0_u64, |m, c| {
        m | generator(*c).expect("validated generator")
    });
    let mut steps = math.split('=').map(str::trim);
    if !steps
        .clone()
        .all(|step| auxiliary(step).is_some_and(|m| m & !mask == 0))
    {
        return Ok(false);
    }
    let links = math.bytes().filter(|b| *b == b'=').count();
    if links >= 8 {
        return Err(
            Fault::new(crate::Status::Inconclusive, "too many auxiliary steps")
                .at(crate::extraction::pos(input, math)),
        );
    }
    let mut total = links;
    let mut read = |s: &str, budget: &mut Budget| {
        let (term, count) = expression(input, s, ring, letters[0], true, budget)?;
        total += count;
        if total > budget.limits.tokens {
            return Err(
                Fault::limit("syntax token limit exceeded by auxiliary equation")
                    .at(crate::extraction::pos(input, s)),
            );
        }
        term.into_fraction()
    };
    let first = read(steps.next().expect("nonempty split"), budget)?;
    for step in steps {
        if first
            .compare(&read(step, budget)?, false, budget)?
            .equivalent()
            != Some(true)
        {
            return Err(Fault::new(
                crate::Status::Inconclusive,
                "the derivation may restrict the symbolic parameters",
            )
            .at(crate::extraction::pos(input, step)));
        }
    }
    Ok(true)
}

fn expression(
    input: &str,
    s: &str,
    domain: &Domain,
    name: char,
    auxiliary: bool,
    budget: &mut Budget,
) -> Result<(Term, usize), Fault> {
    let offset = crate::extraction::pos(input, s);
    let tokens = lex(s, offset, None, AnswerType::Auto, domain, budget)?;
    // An unknown function call, separated list or a symbol used as a
    // label cannot establish a product in an undeclared ring.
    for (i, pair) in tokens.windows(2).enumerate() {
        if pair[0].kind == Kind::Pow
            && !power::supported_power(&tokens, i, power::Notation::Named(name))
        {
            return Err(
                Fault::unsupported("inferred parameters require positive integer powers")
                    .at(pair[0].offset),
            );
        }
        if matches!(pair[0].kind, Kind::Indeterminate(_))
            && matches!(
                pair[1].kind,
                Kind::Indeterminate(_) | Kind::LParen | Kind::LeftSize
            )
        {
            return Err(Fault::unsupported(
                "use explicit multiplication between inferred parameters",
            )
            .at(pair[1].offset));
        }
    }
    let mut parser = Parser::new(input, domain, tokens, budget);
    parser.checking_calculation = auxiliary;
    let term = parser.sum(0)?;
    parser.end()?;
    Ok((term, parser.tokens.len() - 1))
}
