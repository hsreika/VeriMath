use crate::{Budget, Fault, Status, algebra::Q, tolerance::Magnitude};

const DAY_MS: u64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dimension {
    Time,
    Length,
    Speed,
    Area,
    Mass,
    Dimensionless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Scale in the smallest supported unit (percent for dimensionless values).
    Scaled(Dimension, u64),
    /// Edge length in micrometres of a cube containing one unit of volume.
    Cubic(u64),
    Degrees,
    Radians,
}

#[derive(Clone, Copy)]
enum LengthPower {
    Square,
    Cube,
}

impl LengthPower {
    fn suffix(text: &str) -> Option<(&str, Self)> {
        [
            ("²", Self::Square),
            ("^2", Self::Square),
            ("^{2}", Self::Square),
            ("³", Self::Cube),
            ("^3", Self::Cube),
            ("^{3}", Self::Cube),
        ]
        .into_iter()
        .find_map(|(suffix, power)| Some((text.strip_suffix(suffix)?, power)))
    }

    fn unit(self, name: &str) -> Option<Unit> {
        let Unit::Scaled(Dimension::Length, scale) = Unit::simple(name)? else {
            return None;
        };
        Some(match self {
            Self::Square => Unit::Scaled(Dimension::Area, scale * scale),
            Self::Cube => Unit::Cubic(scale),
        })
    }
}

impl Unit {
    pub(crate) const PERCENT: Self = Self::Scaled(Dimension::Dimensionless, 1);
    pub(crate) const RATIO: Self = Self::Scaled(Dimension::Dimensionless, 100);

    pub(crate) fn physical_base(self) -> Option<Self> {
        const METER: u64 = 1_000_000; // micrometres
        const SECOND: u64 = 1_000; // milliseconds
        Some(match self {
            Self::Scaled(Dimension::Length, _) => Self::Scaled(Dimension::Length, METER),
            Self::Scaled(Dimension::Area, _) => Self::Scaled(Dimension::Area, METER * METER),
            Self::Cubic(_) => Self::Cubic(METER),
            Self::Scaled(Dimension::Speed, _) => {
                Self::Scaled(Dimension::Speed, METER * (DAY_MS / SECOND))
            }
            Self::Scaled(Dimension::Time, _) => Self::Scaled(Dimension::Time, SECOND),
            Self::Scaled(Dimension::Mass, _) => Self::Scaled(Dimension::Mass, 1_000_000),
            _ => return None,
        })
    }

    pub(crate) fn parse(name: &str) -> Option<Self> {
        if name.len() <= 1 {
            return Self::simple(name);
        }
        if let Some((length, period)) = name.split_once('/').or_else(|| name.split_once(" per ")) {
            let Self::Scaled(Dimension::Length, distance) =
                Self::simple(length.trim_end_matches([' ', '\t']))?
            else {
                return None;
            };
            let Self::Scaled(Dimension::Time, duration) =
                Self::simple(period.trim_start_matches([' ', '\t']))?
            else {
                return None;
            };
            // Every supported time unit divides a day. Even km/ms fits in u64
            // when expressed in micrometres per day.
            return DAY_MS
                .is_multiple_of(duration)
                .then(|| Self::Scaled(Dimension::Speed, distance * (DAY_MS / duration)));
        }
        if let Some(length) = name.strip_prefix("square ") {
            return LengthPower::Square.unit(length);
        }
        if let Some(length) = name.strip_prefix("cubic ") {
            return LengthPower::Cube.unit(length);
        }
        if let Some((length, power)) = LengthPower::suffix(name) {
            return power.unit(length);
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
            "d" | "day" | "days" => (Time, DAY_MS),
            "µm" | "μm" | "micrometer" | "micrometers" | "micrometre" | "micrometres" => {
                (Length, 1)
            }
            "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => (Length, 1_000),
            "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => (Length, 10_000),
            "dm" | "decimeter" | "decimeters" | "decimetre" | "decimetres" => (Length, 100_000),
            "m" | "meter" | "meters" | "metre" | "metres" => (Length, 1_000_000),
            "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
                (Length, 1_000_000_000)
            }
            "mg" | "milligram" | "milligrams" => (Mass, 1),
            "g" | "gram" | "grams" => (Mass, 1_000),
            "kg" | "kilogram" | "kilograms" => (Mass, 1_000_000),
            "mL" | "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
                return Some(Self::Cubic(10_000)); // 1 mL = 1 cm³
            }
            "L" | "l" | "liter" | "liters" | "litre" | "litres" => {
                return Some(Self::Cubic(100_000)); // 1 L = 1 dm³
            }
            "%" | r"\%" | "％" | "percent" => return Some(Self::PERCENT),
            "ratio" => return Some(Self::RATIO),
            "deg" | "degree" | "degrees" | "°" | r"^\circ" | r"^{\circ}" => {
                return Some(Self::Degrees);
            }
            "rad" | "radian" | "radians" => return Some(Self::Radians),
            _ => return None,
        };
        Some(Self::Scaled(dimension, scale))
    }

    // A quantity expression must consume a complete unit field. The same
    // suffix grammar handles plain words, upright TeX and unit powers.
    pub(crate) fn physical_label(text: &str) -> Option<Self> {
        let ("", unit, _) = split_label(text)? else {
            return None;
        };
        unit.physical_base().map(|_| unit)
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
            (Self::Cubic(from), Self::Cubic(to)) => {
                // The largest supported edge is 10^9 µm. Its cube fits in u128.
                let cube = |edge: u64| u128::from(edge).pow(3);
                value.scale(Q::new(cube(from).into(), cube(to).into()), budget)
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

fn split_label(s: &str) -> Option<(&str, Unit, &str)> {
    // TeX can place the exponent outside the unit command, as in \mathrm{cm}^{2}.
    let power_suffix = LengthPower::suffix(s);
    let label = power_suffix.map_or(s, |(stem, _)| stem).trim_end();
    let (before, word) = if let Some(before) = label
        .strip_suffix(r"^{\circ}")
        .or_else(|| label.strip_suffix(r"^\circ"))
        .or_else(|| label.strip_suffix('°'))
    {
        (before, &label[before.len()..])
    } else if let Some(end) = label.strip_suffix('}') {
        let (command, body) = end.rsplit_once('{')?;
        let before = command
            .strip_suffix(r"\text")
            .or_else(|| command.strip_suffix(r"\mathrm"))?;
        (before, body.trim().trim_start_matches('~').trim_start())
    } else if let Some(before) = label
        .strip_suffix(r"\%")
        .or_else(|| label.strip_suffix(['%', '％']))
    {
        (before, &label[before.len()..])
    } else {
        let letter = |c: char| c.is_ascii_alphabetic() || matches!(c, 'µ' | 'μ');
        let prefix = label.trim_end_matches(letter);
        let speed_start = prefix
            .trim_end_matches([' ', '\t'])
            .strip_suffix('/')
            .or_else(|| prefix.strip_suffix(" per "))
            .map(|left| left.trim_end_matches([' ', '\t']).trim_end_matches(letter));
        let before = speed_start
            .or_else(|| {
                prefix
                    .strip_suffix("square ")
                    .or_else(|| prefix.strip_suffix("cubic "))
            })
            .unwrap_or(prefix);
        (before, &label[before.len()..])
    };
    let unit = if let Some((_, power)) = power_suffix {
        power.unit(word)
    } else {
        Unit::parse(word)
    };
    Some((before, unit?, word))
}

// A model can put the number and its unit in separate math spans. Consume the
// trailing span only when its entire content is a single recognized label.
fn separate_label(s: &str) -> Option<(&str, Unit, &str)> {
    let (open, close) = if s.ends_with(r"\)") {
        (r"\(", r"\)")
    } else if s.ends_with(r"\]") {
        (r"\[", r"\]")
    } else if s.ends_with("$$") {
        ("$$", "$$")
    } else if s.ends_with('$') {
        ("$", "$")
    } else {
        return None;
    };
    let (before, body) = s.strip_suffix(close)?.rsplit_once(open)?;
    if !before.is_empty() && !before.ends_with(char::is_whitespace) {
        return None;
    }
    let (remainder, unit, word) = split_label(body.trim())?;
    remainder.trim().is_empty().then_some((before, unit, word))
}

// A symbol such as m is also a free parameter. Only a written unit name
// or an upright TeX unit field gives physical meaning without a rubric.
fn explicit_physical_label(input: &str, word: &str, offset: usize) -> bool {
    let prefix = &input[..offset];
    let tex = prefix.trim_end_matches(|c: char| c.is_whitespace() || c == '~');
    if tex.ends_with(r"\text{") || tex.ends_with(r"\mathrm{") {
        return true;
    }
    prefix.ends_with(char::is_whitespace)
        && word
            .split([' ', '/'])
            .filter(|part| !part.is_empty())
            .all(|part| part.is_ascii() && part.len() >= 3 && part != "min")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Labels {
    Disabled,
    Marked,
    All,
}

pub(crate) struct Suffix<'a> {
    input: &'a str,
    labels: Labels,
    pub(crate) found: Option<(Unit, usize)>,
    // The original operand and the length remaining after peeling it.
    operand: Option<(&'a str, usize)>,
}

impl<'a> Suffix<'a> {
    pub(crate) fn new(input: &'a str, domain: &crate::Domain) -> Self {
        let labels = match domain {
            crate::Domain::Numeric { unit: Some(_), .. } => Labels::All,
            crate::Domain::Math(_, crate::AnswerType::Auto) => Labels::Marked,
            _ => Labels::Disabled,
        };
        Self {
            input,
            labels,
            found: None,
            operand: None,
        }
    }

    // Restore an entire arithmetic operand only if it is the same source
    // slice. A label outside a box cannot complete an atom inside the box.
    pub(crate) fn operand(&self, body: &'a str) -> Option<&'a str> {
        if self.found.is_none() {
            return Some(body);
        }
        let (text, len) = self.operand?;
        std::ptr::eq(&text[..len], body).then_some(text)
    }

    pub(crate) fn attached_degree_mark_len(&self, end: usize) -> Option<usize> {
        let (Unit::Degrees, at) = self.found? else {
            return None;
        };
        if self.labels != Labels::Marked || at != end {
            return None;
        }
        ["°", r"^\circ", r"^{\circ}"]
            .into_iter()
            .find(|mark| self.input[at..].starts_with(mark))
            .map(str::len)
    }

    /// Remove one known suffix while unwrapping a quantity. Keeping the
    /// original slices preserves diagnostics for both the magnitude and unit.
    pub(crate) fn peel(&mut self, text: &'a str) -> Result<&'a str, Fault> {
        if self.labels == Labels::Disabled {
            return Ok(text);
        }
        let s = text.trim_end();
        if matches!(s, "" | r"\]" | r"\)" | "$" | "$$") {
            return Ok(text);
        }
        if self.labels == Labels::Marked && s.as_bytes().last().is_some_and(u8::is_ascii_digit) {
            // Only written length units and upright TeX unit commands can end in
            // an ASCII power. Skip unit parsing for numbers and polynomial powers.
            let [.., b'^', b'2' | b'3'] = s.as_bytes() else {
                return Ok(text);
            };
            let stem = s[..s.len() - 2].trim_end();
            if !stem.ends_with(|c: char| c.is_ascii_alphabetic() || c == '}') {
                return Ok(text);
            }
        }
        let Some((before, unit, word)) = split_label(s).or_else(|| separate_label(s)) else {
            return Ok(text);
        };
        let offset = word.as_ptr() as usize - self.input.as_ptr() as usize;
        if self.labels == Labels::Marked
            && !matches!(unit, Unit::Degrees | Unit::Radians | Unit::PERCENT)
            && (unit.physical_base().is_none()
                || !explicit_physical_label(self.input, word, offset))
        {
            return Ok(text);
        }
        if self.found.is_some() {
            return Err(Fault::parse("a quantity must have one unit").at(offset));
        }
        self.found = Some((unit, offset));
        let core = trim_space(before);
        if self.labels == Labels::All {
            self.operand = Some((s, core.len()));
        }
        Ok(core)
    }
}

fn trim_space(before: &str) -> &str {
    if let Some(prefix) = before.trim_end_matches(' ').strip_suffix('\\')
        && before.ends_with(' ')
    {
        return prefix.trim_end();
    }
    let before = before.trim_end();
    for space in [r"\,", r"\;", r"\:", r"\quad", "~"] {
        if let Some(prefix) = before.strip_suffix(space) {
            return prefix.trim_end();
        }
    }
    before
}
