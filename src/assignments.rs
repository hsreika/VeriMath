use crate::variable;

#[derive(Debug, PartialEq, Eq)]
struct Field {
    name: String,
    tex: Option<&'static str>,
}

/// Kept in name order so independently prepared graders can compare schemas.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Fields(Vec<Field>);

impl Fields {
    /// Already validated, distinct scalar symbols in generator order.
    pub(crate) fn inferred(letters: &[char]) -> Self {
        debug_assert!((1..=8).contains(&letters.len()));
        debug_assert!(letters.windows(2).all(|pair| pair[0] < pair[1]));
        Self(
            letters
                .iter()
                .map(|c| Field {
                    name: c.to_string(),
                    tex: variable::greek(*c).map(|g| g.command),
                })
                .collect(),
        )
    }

    pub fn parse(names: &str) -> Result<Self, &'static str> {
        if names.len() > 256 {
            return Err("assignment field declaration exceeds 256 bytes");
        }
        let mut fields = Vec::new();
        for name in names.split(',').map(str::trim) {
            if fields.len() == 16 {
                return Err("declare at most 16 assignment fields");
            }
            let greek = name.parse::<char>().ok().and_then(variable::greek);
            let identifier = name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if name.len() > 32 || !(identifier || greek.is_some()) {
                return Err("assignment fields must be ASCII identifiers or single Greek letters");
            }
            if matches!(
                name,
                "in" | "inf" | "pi" | "abs" | "sqrt" | "sin" | "cos" | "tan"
            ) {
                return Err("assignment field collides with a reserved mathematical name");
            }
            fields.push(Field {
                name: name.to_owned(),
                tex: greek.map(|g| g.command),
            });
        }
        fields.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        if fields.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("assignment field names must be distinct");
        }
        Ok(Self(fields))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn lookup(&self, name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|f| f.name == name || f.tex == Some(name))
    }

    pub fn contains_word(&self, word: &str) -> bool {
        self.0
            .iter()
            .any(|f| f.name == word || f.tex.is_some_and(|tex| &tex[1..] == word))
    }

    /// Collect candidate labels for the lexer only. The assignment parser
    /// still has to consume every byte and bind each label exactly once.
    pub fn written(text: &str) -> Option<Self> {
        let (first, rest) = text.split_once('=')?;
        if !rest.contains('=') {
            return None;
        }
        let start = Self::field_start(first);
        let label = start.strip_prefix(r"\boxed{").unwrap_or(start).trim();
        if label.len() != 1 || !label.as_bytes()[0].is_ascii_lowercase() {
            return None;
        }
        // A sentence can list intermediate assignments before giving one
        // boxed scalar. Only claim boxed records that start at the first field.
        if text.contains(r"\boxed{")
            && !start.starts_with(r"\boxed{")
            && !rest.trim_start().starts_with(r"\boxed{")
        {
            return None;
        }
        let mut names = String::new();
        let mut remaining = text;
        while let Some((prefix, tail)) = remaining.split_once('=') {
            let name = prefix.trim_end().chars().next_back()?;
            if !name.is_ascii_lowercase() || matches!(name, 'e' | 'i' | 'j') || names.len() >= 31 {
                return None;
            }
            if !names.is_empty() {
                names.push(',');
            }
            names.push(name);
            remaining = tail;
        }
        Self::parse(&names).ok()
    }

    pub fn written_name(&self, index: usize) -> char {
        self.0[index].name.as_bytes()[0] as char
    }

    fn field_start(text: &str) -> &str {
        let text = text.trim_start();
        text.strip_prefix(r"\(")
            .or_else(|| text.strip_prefix(r"\["))
            .or_else(|| text.strip_prefix("$$"))
            .or_else(|| text.strip_prefix('$'))
            .unwrap_or(text)
            .trim_start()
    }

    fn first_value<'a>(&self, text: &'a str) -> Option<&'a str> {
        let text = Self::field_start(text);
        let (name, value) = text.split_once('=')?;
        self.lookup(name.trim()).map(|_| value.trim_start())
    }

    pub fn starts_boxed_field(&self, text: &str) -> bool {
        self.first_value(text)
            .is_some_and(|v| v.starts_with(r"\boxed{"))
            || Self::field_start(text)
                .strip_prefix(r"\boxed{")
                .is_some_and(|inner| self.first_value(inner).is_some())
    }

    pub fn looks_like_record(&self, line: &str) -> bool {
        self.first_value(line).is_some_and(|value| {
            self.len() == 1
                || value.split([',', ';']).skip(1).any(|field| {
                    self.first_value(field.trim_start().strip_prefix("and ").unwrap_or(field))
                        .is_some()
                })
                || value
                    .split(" and ")
                    .skip(1)
                    .any(|field| self.first_value(field).is_some())
        })
    }
}
/// Avoid taking over the default variable, the Cartesian output
/// coordinate or symbols commonly used for mathematical constants.
pub(crate) fn parameter(name: char) -> bool {
    name.is_ascii_lowercase() && !matches!(name, 'e' | 'i' | 'j' | 'x' | 'y')
}
