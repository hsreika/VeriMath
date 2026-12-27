//! Arithmetic on fully labelled physical quantities under a declared unit.
//! The ordinary single-suffix parser runs first. Never borrow a unit from
//! the other operand or distribute a suffix over an unlabelled sum.
use super::{Budget, Fault, Magnitude, Status, Value};
use crate::algebra::{Q, checked, decimal, product, quotient};
use crate::extraction::pos;
use crate::term::Arithmetic;
use crate::units::{Dimension, Unit};

const MAX_ATOMS: usize = 64;
const MAX_POWER: i8 = 8;

// The base units for the three axes are metres, seconds and kilograms.
// Unit::convert supplies every scale, including cubic edges and rates.
struct Quantity {
    value: Q,
    powers: [i8; 3],
}

fn powers(unit: Unit) -> Result<[i8; 3], Fault> {
    match unit {
        Unit::Scaled(Dimension::Length, _) => Ok([1, 0, 0]),
        Unit::Scaled(Dimension::Area, _) => Ok([2, 0, 0]),
        Unit::Cubic(_) => Ok([3, 0, 0]),
        Unit::Scaled(Dimension::Speed, _) => Ok([1, -1, 0]),
        Unit::Scaled(Dimension::Time, _) => Ok([0, 1, 0]),
        Unit::Scaled(Dimension::Mass, _) => Ok([0, 0, 1]),
        _ => Err(Fault::unsupported("expected a physical unit")),
    }
}

impl Quantity {
    fn combine(mut self, op: Arithmetic, other: Self, b: &mut Budget) -> Result<Self, Fault> {
        use Arithmetic::*;
        match op {
            Add | Subtract => {
                if self.powers != other.powers {
                    return Err(Fault::unsupported(
                        "addition requires quantities of the same dimension",
                    ));
                }
                self.value = checked(
                    if matches!(op, Add) {
                        self.value + other.value
                    } else {
                        self.value - other.value
                    },
                    b,
                )?;
            }
            Multiply | Divide => {
                let divide = matches!(op, Divide);
                for (a, c) in self.powers.iter_mut().zip(other.powers) {
                    // Both inputs are in [-8, 8], including at zero magnitude.
                    *a += if divide { -c } else { c };
                    if a.abs() > MAX_POWER {
                        return Err(Fault::limit("physical dimension exponent limit exceeded"));
                    }
                }
                self.value = if divide {
                    quotient(&self.value, &other.value, b)?
                } else {
                    product(&self.value, &other.value, b)?
                };
            }
        }
        Ok(self)
    }
}

struct Reader<'a, 'b, 'c> {
    input: &'a str,
    rest: &'a str,
    budget: &'b mut Budget<'c>,
    tokens: usize,
    atoms: usize,
}

impl Reader<'_, '_, '_> {
    fn offset(&self) -> usize {
        pos(self.input, self.rest)
    }

    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }

    fn count(&mut self) -> Result<(), Fault> {
        self.tokens += 1;
        if self.tokens > self.budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded").at(self.offset()));
        }
        self.budget.charge(1).map_err(|e| e.at(self.offset()))
    }

    fn take(&mut self, spelling: &str) -> Result<bool, Fault> {
        if let Some(rest) = self.rest.strip_prefix(spelling) {
            self.count()?;
            self.rest = rest;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn require(&mut self, spelling: &str) -> Result<(), Fault> {
        self.space();
        if !self.take(spelling)? {
            return Err(Fault::parse("incomplete physical quantity expression").at(self.offset()));
        }
        self.space();
        Ok(())
    }

    fn depth(&self, depth: usize) -> Result<(), Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("nesting limit exceeded").at(self.offset()));
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Q, Fault> {
        let at = self.offset();
        let mut dot = false;
        let digits = self
            .rest
            .bytes()
            .take_while(|&c| {
                if c == b'.' && !dot {
                    dot = true;
                    return true;
                }
                c.is_ascii_digit()
            })
            .count();
        let (literal, rest) = self.rest.split_at(digits);
        if literal.is_empty() || literal.ends_with('.') {
            return Err(Fault::parse("expected a decimal magnitude").at(at));
        }
        self.count()?;
        self.rest = rest;
        decimal(literal, self.budget).map_err(|e| e.at(at))
    }

    fn magnitude(&mut self, depth: usize, denominator: bool) -> Result<Q, Fault> {
        let at = self.offset();
        if self.take(r"\frac")? || self.take(r"\dfrac")? || self.take(r"\tfrac")? {
            self.depth(depth + 1)?;
            self.require("{")?;
            let n = self.number()?;
            self.require("}")?;
            self.require("{")?;
            let d = self.number()?;
            self.space();
            if !self.take("}")? {
                return Err(Fault::parse("unclosed physical magnitude fraction").at(self.offset()));
            }
            return quotient(&n, &d, self.budget).map_err(|e| e.at(at));
        }
        let value = self.number()?;
        // Keep 3/4 h intact but require grouping around a fraction in a
        // divisor. In particular 1 m / 2 / 3 s has no inferred grouping.
        if !denominator && self.take("/")? {
            let d = self.number()?;
            return quotient(&value, &d, self.budget).map_err(|e| e.at(at));
        }
        Ok(value)
    }

    // The slash in m/s or km / h precedes a unit word. Arithmetic division
    // must introduce an explicit magnitude or parenthesized expression.
    fn label(&mut self, denominator: bool) -> Result<Unit, Fault> {
        let before = self.rest.len();
        self.space();
        let mut separated = self.rest.len() != before;
        for spacing in [r"\,", r"\;", r"\:", r"\quad", "~"] {
            if let Some(rest) = self.rest.strip_prefix(spacing) {
                if spacing == r"\quad" && rest.starts_with(char::is_alphabetic) {
                    return Err(Fault::unsupported("unknown spacing command").at(self.offset()));
                }
                self.rest = rest;
                self.space();
                separated = true;
                break;
            }
        }
        let at = self.offset();
        if !separated && !self.rest.starts_with('\\') {
            return Err(Fault::unsupported("separate each magnitude from its unit").at(at));
        }
        let mut end = self.rest.len();
        for (i, c) in self.rest.char_indices() {
            if i >= 96 {
                return Err(Fault::unsupported("expected a short physical unit label").at(at));
            }
            let tail = &self.rest[i..];
            if matches!(c, '+' | '-' | '−' | '*' | '×' | '·' | '(' | ')')
                || (c == '\\' && (tail.starts_with(r"\times") || tail.starts_with(r"\cdot")))
                || (c == '/'
                    && !tail[1..]
                        .trim_start_matches([' ', '\t'])
                        .starts_with(char::is_alphabetic))
            {
                end = i;
                break;
            }
        }
        let (label, rest) = self.rest.split_at(end);
        if denominator && label.contains('/') && !label.starts_with('\\') {
            return Err(Fault::unsupported("parenthesize a divisor with a rate label").at(at));
        }
        let unit = Unit::physical_label(label.trim_end_matches([' ', '\t']))
            .ok_or_else(|| Fault::unsupported("expected a complete physical unit label").at(at))?;
        self.count()?;
        self.rest = rest;
        Ok(unit)
    }

    fn factor(
        &mut self,
        depth: usize,
        initial: bool,
        denominator: bool,
    ) -> Result<Quantity, Fault> {
        self.space();
        let at = self.offset();
        let negative = initial && (self.take("-")? || self.take("−")?);
        let signed = negative || (initial && self.take("+")?);
        let depth = depth + usize::from(signed);
        self.depth(depth)?;
        self.space();
        let mut result = if self.take("(")? {
            self.depth(depth + 1)?;
            let inner = self.sum(depth + 1)?;
            self.require(")")?;
            inner
        } else {
            if self.atoms >= MAX_ATOMS {
                return Err(Fault::limit("physical quantity count limit exceeded").at(at));
            }
            let raw = self.magnitude(depth, denominator)?;
            let source = self.label(denominator)?;
            self.atoms += 1;
            let base = source
                .physical_base()
                .ok_or_else(|| Fault::unsupported("expected a physical label").at(at))?;
            let Magnitude::Rational(value) = source
                .convert(Magnitude::Rational(raw), base, false, self.budget)
                .map_err(|e| e.at(at))?
            else {
                return Err(
                    Fault::unsupported("expected an exact rational physical quantity").at(at),
                );
            };
            Quantity {
                value,
                powers: powers(base)?,
            }
        };
        if negative {
            result.value = -result.value;
        }
        Ok(result)
    }

    fn product(&mut self, depth: usize, initial: bool) -> Result<Quantity, Fault> {
        let mut lhs = self.factor(depth, initial, false)?;
        let mut multiplied = false;
        let mut divided = false;
        loop {
            self.space();
            let at = self.offset();
            let divide = self.take("/")?;
            if !divide
                && !(self.take("*")?
                    || self.take("×")?
                    || self.take("·")?
                    || self.take(r"\times")?
                    || self.take(r"\cdot")?)
            {
                return Ok(lhs);
            }
            if divided || (divide && multiplied) {
                return Err(
                    Fault::unsupported("group products and divisions of quantities").at(at),
                );
            }
            divided = divide;
            multiplied = !divide;
            let rhs = self.factor(depth, false, divide)?;
            let op = if divide {
                Arithmetic::Divide
            } else {
                Arithmetic::Multiply
            };
            lhs = lhs.combine(op, rhs, self.budget).map_err(|e| e.at(at))?;
        }
    }

    fn sum(&mut self, depth: usize) -> Result<Quantity, Fault> {
        let mut lhs = self.product(depth, true)?;
        loop {
            self.space();
            let at = self.offset();
            let op = if self.take("+")? {
                Arithmetic::Add
            } else if self.take("−")? {
                Arithmetic::Subtract
            } else if self.take("-")? {
                // A compact dash can denote a range of measurements.
                if !self.input[..at].ends_with([' ', '\t']) || !self.rest.starts_with([' ', '\t']) {
                    return Err(
                        Fault::unsupported("separate subtraction from both quantities").at(at),
                    );
                }
                Arithmetic::Subtract
            } else {
                return Ok(lhs);
            };
            let rhs = self.product(depth, false)?;
            lhs = lhs.combine(op, rhs, self.budget).map_err(|e| e.at(at))?;
        }
    }
}

pub(super) fn parse(
    input: &str,
    text: &str,
    target: Unit,
    original: Fault,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let at = pos(input, text);
    // A second quantity needs an operator after the first interior
    // label. Keep diagnostics for unrelated syntax and separate lines.
    let Some(tail) = original.offset.and_then(|i| text.get(i.checked_sub(at)?..)) else {
        return Err(original);
    };
    if !(tail.contains(['+', '-', '−', '*', '×', '·', '/'])
        || tail.contains(r"\times")
        || tail.contains(r"\cdot"))
        || super::crosses_line(text)
    {
        return Err(original);
    }
    budget.charge(1 + text.len() as u64).map_err(|e| e.at(at))?;
    let mut reader = Reader {
        input,
        rest: text,
        tokens: 0,
        atoms: 0,
        budget,
    };
    let quantity = match reader.sum(0) {
        Err(e)
            if matches!(
                e.status,
                Status::ParseFailure | Status::UnsupportedExpression
            ) && reader.atoms == 0 =>
        {
            return Err(original);
        }
        Err(e) => return Err(e),
        Ok(q) if reader.atoms >= 2 => q,
        Ok(_) => return Err(original),
    };
    if !reader.rest.is_empty() {
        return Err(
            Fault::unsupported("unexpected text after physical quantities").at(reader.offset()),
        );
    }
    if quantity.powers != powers(target)? {
        return Err(
            Fault::unsupported("quantity expression does not have the declared dimension").at(at),
        );
    }
    let base = target
        .physical_base()
        .ok_or_else(|| Fault::unsupported("expected a physical target").at(at))?;
    let magnitude = base
        .convert(Magnitude::Rational(quantity.value), target, false, budget)
        .map_err(|e| e.at(at))?;
    Ok(Value::Quantity {
        magnitude,
        missing_unit_at: None,
    })
}
