use crate::{Budget, Fault, Status, algebra::Q, tolerance::Magnitude};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dimension {
    Time,
    Length,
    Area,
    Mass,
    Volume,
    Dimensionless,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Scale in the smallest supported unit (percent for dimensionless values).
    Scaled(Dimension, u64),
    Degrees,
    Radians,
}

fn strip_square_power(text: &str) -> Option<&str> {
    text.strip_suffix('²')
        .or_else(|| text.strip_suffix("^2"))
        .or_else(|| text.strip_suffix("^{2}"))
}

impl Unit {
    fn squared(self) -> Option<Self> {
        match self {
            Self::Scaled(Dimension::Length, scale) => {
                Some(Self::Scaled(Dimension::Area, scale * scale))
            }
            _ => None,
        }
    }

    pub(crate) fn parse(name: &str) -> Option<Self> {
        if let Some(length) = name
            .strip_prefix("square ")
            .or_else(|| strip_square_power(name))
        {
            return Self::simple(length)?.squared();
        }
        Self::simple(name)
    }

    fn simple(name: &str) -> Option<Self> {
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
            "deg" | "degree" | "degrees" | "°" | r"^\circ" | r"^{\circ}" => {
                return Some(Self::Degrees);
            }
            "rad" | "radian" | "radians" => return Some(Self::Radians),
            _ => return None,
        };
        Some(Self::Scaled(dimension, scale))
    }

    pub(crate) fn convert(
        self,
        value: Magnitude,
        target: Self,
        reference: bool,
        budget: &mut Budget,
    ) -> Result<Magnitude, Fault> {
        budget.charge(0)?;
        match (self, target) {
            _ if self == target => Ok(value),
            (Self::Scaled(a, from), Self::Scaled(b, to)) if a == b => {
                value.scale(Q::new(from.into(), to.into()), budget)
            }
            (Self::Degrees, Self::Radians) => value.convert_angle(true, budget),
            (Self::Radians, Self::Degrees) => value.convert_angle(false, budget),
            _ => Err(Fault::new(
                if reference {
                    Status::UnsupportedExpression
                } else {
                    Status::NotEquivalent
                },
                "unit has a different physical dimension from the declared unit",
            )),
        }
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
        // TeX can place the exponent outside the unit command, as in \mathrm{cm}^{2}.
        let stem = strip_square_power(s);
        let label = stem.unwrap_or(s).trim_end();
        let (before, word) = if let Some(before) = label
            .strip_suffix(r"^{\circ}")
            .or_else(|| label.strip_suffix(r"^\circ"))
            .or_else(|| label.strip_suffix('°'))
        {
            (before, &label[before.len()..])
        } else if let Some(end) = label.strip_suffix('}') {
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
        } else if let Some(before) = label
            .strip_suffix(r"\%")
            .or_else(|| label.strip_suffix(['%', '％']))
        {
            (before, &label[before.len()..])
        } else {
            let prefix =
                label.trim_end_matches(|c: char| c.is_ascii_alphabetic() || matches!(c, 'µ' | 'μ'));
            let before = prefix.strip_suffix("square ").unwrap_or(prefix);
            (before, &label[before.len()..])
        };
        let unit = if stem.is_some() {
            Unit::simple(word).and_then(Unit::squared)
        } else {
            Unit::parse(word)
        };
        let Some(unit) = unit else {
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
