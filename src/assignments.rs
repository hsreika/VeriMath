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
}
