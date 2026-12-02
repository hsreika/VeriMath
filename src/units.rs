use crate::{Budget, Fault, Status, algebra::Q, tolerance::Magnitude};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Time,
    Length,
    Mass,
    Volume,
    Dimensionless,
}

/// Scale in the smallest supported unit of the dimension (percent for dimensionless values).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unit {
    dimension: Dimension,
    scale: u32,
}

impl Unit {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        use Dimension::*;
        let (dimension, scale) = match name {
            "ms" | "millisecond" | "milliseconds" => (Time, 1),
            "s" | "second" | "seconds" => (Time, 1_000),
            "min" | "minute" | "minutes" => (Time, 60_000),
            "h" | "hour" | "hours" => (Time, 3_600_000),
            "d" | "day" | "days" => (Time, 86_400_000),
            "µm" | "μm" | "micrometer" | "micrometers" | "micrometre" | "micrometres" => {
                (Length, 1)
            }
            "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => (Length, 1_000),
            "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => (Length, 10_000),
            "m" | "meter" | "meters" | "metre" | "metres" => (Length, 1_000_000),
            "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
                (Length, 1_000_000_000)
            }
            "mg" | "milligram" | "milligrams" => (Mass, 1),
            "g" | "gram" | "grams" => (Mass, 1_000),
            "kg" | "kilogram" | "kilograms" => (Mass, 1_000_000),
            "mL" | "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
                (Volume, 1)
            }
            "L" | "l" | "liter" | "liters" | "litre" | "litres" => (Volume, 1_000),
            "%" | r"\%" | "％" | "percent" => (Dimensionless, 1),
            "ratio" => (Dimensionless, 100),
            _ => return None,
        };
        Some(Self { dimension, scale })
    }

    pub(crate) fn convert(
        self,
        value: Magnitude,
        target: Self,
        reference: bool,
        budget: &mut Budget,
    ) -> Result<Magnitude, Fault> {
        budget.charge(0)?;
        if self.dimension != target.dimension {
            let status = if reference {
                Status::UnsupportedExpression
            } else {
                Status::NotEquivalent
            };
            return Err(Fault::new(
                status,
                "unit has a different physical dimension from the declared unit",
            ));
        }
        if self == target {
            return Ok(value);
        }
        value.scale(Q::new(self.scale.into(), target.scale.into()), budget)
    }
}

pub(crate) struct Suffix<'a> {
    input: &'a str,
    enabled: bool,
    pub(crate) found: Option<(Unit, usize)>,
}

impl<'a> Suffix<'a> {
    pub(crate) fn new(input: &'a str, enabled: bool) -> Self {
        Self {
            input,
            enabled,
            found: None,
        }
    }

    /// Remove one known suffix while unwrapping a quantity. Keeping the
    /// original slices preserves diagnostics for both the magnitude and unit.
    pub(crate) fn peel(&mut self, text: &'a str) -> Result<&'a str, Fault> {
        if !self.enabled {
            return Ok(text);
        }
        let s = text.trim_end();
        let (before, word) = if let Some(end) = s.strip_suffix('}') {
            let Some((command, body)) = end.rsplit_once('{') else {
                return Ok(text);
            };
            let Some(before) = command
                .strip_suffix(r"\text")
                .or_else(|| command.strip_suffix(r"\mathrm"))
            else {
                return Ok(text);
            };
            (before, body.trim().trim_start_matches('~').trim_start())
        } else if let Some(before) = s
            .strip_suffix(r"\%")
            .or_else(|| s.strip_suffix(['%', '％']))
        {
            (before, &s[before.len()..])
        } else {
            let before =
                s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || matches!(c, 'µ' | 'μ'));
            (before, &s[before.len()..])
        };
        let Some(unit) = Unit::parse(word) else {
            return Ok(text);
        };
        let offset = word.as_ptr() as usize - self.input.as_ptr() as usize;
        if self.found.is_some() {
            return Err(Fault::parse("a quantity must have one unit").at(offset));
        }
        self.found = Some((unit, offset));
        if let Some(prefix) = before.trim_end_matches(' ').strip_suffix('\\')
            && before.ends_with(' ')
        {
            return Ok(prefix.trim_end());
        }
        let before = before.trim_end();
        for space in [r"\,", r"\;", r"\:", r"\quad", "~"] {
            if let Some(prefix) = before.strip_suffix(space) {
                return Ok(prefix.trim_end());
            }
        }
        Ok(before)
    }
}
