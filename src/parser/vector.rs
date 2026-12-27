use super::{
    AnswerType, Budget, Constant, Domain, Fault, Kind, Parser, Term, Value,
    collection::check_tuple_separators,
    matrix::{self, MAX_CELLS, Matrix, VectorOrientation},
};

#[derive(Clone, Copy)]
pub(super) enum Op {
    Dot,
    Norm,
    SquaredNorm,
    Cross,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Tuple,
    Matrix(VectorOrientation),
}

struct Vector {
    shape: Shape,
    entries: Vec<Constant>,
}

impl Op {
    pub(super) fn read(text: &str) -> Option<(Self, &str)> {
        let (name, op) = match text.as_bytes().first()? {
            b'd' => ("dot", Self::Dot),
            b'n' => ("norm", Self::Norm),
            b's' => ("squared_norm", Self::SquaredNorm),
            b'c' => ("cross", Self::Cross),
            _ => return None,
        };
        let argument = text.strip_prefix(name)?.trim_start();
        (argument.starts_with('(') || argument.starts_with(r"\left(")).then_some((op, argument))
    }

    pub(super) fn heading(self) -> &'static str {
        match self {
            Self::Dot => "the dot product is",
            Self::Norm => "the norm is",
            Self::SquaredNorm => "the squared norm is",
            Self::Cross => "the cross product is",
        }
    }

    pub(super) fn parse(
        self,
        input: &str,
        argument: &str,
        at: usize,
        domain: &Domain,
        budget: &mut Budget,
    ) -> Result<Value, Fault> {
        if !matches!(self, Self::Cross) && !matches!(domain, Domain::Math(_, AnswerType::Auto)) {
            return Err(Fault::unsupported("a dot product or norm is a scalar answer").at(at));
        }
        let tokens = matrix::operator_tokens(
            input,
            argument,
            at,
            "syntax token limit exceeded by vector operator",
            budget,
        )?;
        check_tuple_separators(&tokens, budget)?;
        let mut parser = Parser::new(input, &Domain::Matrix, tokens, budget).without_variable();
        let sized = parser.take(Kind::LeftSize);
        parser.require(
            Kind::LParen,
            "expected vector operation arguments in parentheses",
        )?;
        let mut remaining = MAX_CELLS;
        let left = parser.vector_operand(&mut remaining)?;
        let right = if matches!(self, Self::Dot | Self::Cross) {
            parser.require(
                Kind::Comma,
                "expected two vector operands separated by a comma",
            )?;
            Some(parser.vector_operand(&mut remaining)?)
        } else {
            None
        };
        if sized {
            parser.require(Kind::RightSize, "expected matching TeX sizing delimiter")?;
        }
        parser.require(
            Kind::RParen,
            "expected closing vector operation parenthesis",
        )?;
        parser.end()?;
        let result = self
            .evaluate(left, right, domain, parser.budget)
            .map_err(|e| e.at(at))?;
        parser.budget.charge(0)?;
        Ok(result)
    }

    fn evaluate(
        self,
        left: Vector,
        right: Option<Vector>,
        domain: &Domain,
        budget: &mut Budget,
    ) -> Result<Value, Fault> {
        match (self, right) {
            (Self::Dot, Some(right)) => {
                Term::from_constant(dot(&left.entries, &right.entries, budget)?).scalar()
            }
            (Self::Norm | Self::SquaredNorm, None) => {
                let squared = dot(&left.entries, &left.entries, budget)?;
                let value = if matches!(self, Self::Norm) {
                    squared.nested_root(budget)?
                } else {
                    squared
                };
                Term::from_constant(value).scalar()
            }
            (Self::Cross, Some(right)) => left.cross(right, domain, budget),
            _ => unreachable!(),
        }
    }
}

impl Parser<'_, '_, '_> {
    fn vector_operand(&mut self, remaining: &mut usize) -> Result<Vector, Fault> {
        // Distinguish a grouped matrix expression from a literal tuple by
        // looking through only the opening parentheses and TeX sizing
        // delimiters. The selected parser still validates every delimiter.
        let at = self.offset();
        let mut i = self.cursor;
        loop {
            match self.tokens[i].kind {
                Kind::LParen => i += 1,
                Kind::LeftSize if self.tokens[i + 1].kind == Kind::LParen => i += 2,
                _ => break,
            }
            self.budget.charge(1)?;
        }
        if matches!(self.tokens[i].kind, Kind::MatrixOpen(_)) {
            let matrix_at = self.offset();
            let (entries, orientation) = self
                .matrix_sum(1, remaining)?
                .into_vector()
                .map_err(|e| e.at(matrix_at))?;
            return Ok(Vector {
                shape: Shape::Matrix(orientation),
                entries,
            });
        }

        let entries = self.tuple(1, remaining)?;
        if entries.is_empty() {
            return Err(Fault::unsupported("a vector must have at least one entry").at(at));
        }
        Ok(Vector {
            shape: Shape::Tuple,
            entries,
        })
    }
}

fn dot(left: &[Constant], right: &[Constant], budget: &mut Budget) -> Result<Constant, Fault> {
    if left.len() != right.len() {
        return Err(Fault::unsupported(
            "dot product requires equal vector dimensions",
        ));
    }
    let mut value = Constant::default();
    for (a, b) in left.iter().zip(right) {
        budget.charge(1)?;
        value = value.add_product(a, b, false, budget)?;
    }
    Ok(value)
}

impl Vector {
    fn cross(self, other: Self, domain: &Domain, budget: &mut Budget) -> Result<Value, Fault> {
        if self.entries.len() != 3 || other.entries.len() != 3 {
            return Err(Fault::unsupported(
                "cross product requires two three-dimensional vectors",
            ));
        }
        if self.shape != other.shape {
            return Err(Fault::unsupported(
                "cross product requires the same vector orientation and notation",
            ));
        }
        match (domain, self.shape) {
            (Domain::Math(_, AnswerType::Auto), _)
            | (Domain::Math(_, AnswerType::Tuple), Shape::Tuple)
            | (Domain::Matrix, Shape::Matrix(_)) => {}
            _ => {
                return Err(Fault::unsupported(
                    "cross product output does not match the requested answer type",
                ));
            }
        }
        let mut entries = Vec::with_capacity(3);
        // Components are the signed 2x2 minors in the usual right-handed
        // coordinate order: (a_y b_z - a_z b_y, a_z b_x - a_x b_z,
        // a_x b_y - a_y b_x).
        for (j, k) in [(1, 2), (2, 0), (0, 1)] {
            budget.charge(2)?;
            let entry = Constant::default()
                .add_product(&self.entries[j], &other.entries[k], false, budget)?
                .add_product(&self.entries[k], &other.entries[j], true, budget)?;
            entries.push(entry);
        }
        match self.shape {
            Shape::Tuple => Ok(Value::Tuple(entries)),
            Shape::Matrix(orientation) => {
                Ok(Value::Matrix(Matrix::from_vector(entries, orientation)))
            }
        }
    }
}
