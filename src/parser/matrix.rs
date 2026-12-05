use super::{AnswerType, Budget, Constant, Domain, Fault, Kind, Parser, Value, lex};

const MAX_CELLS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Matrix {
    columns: usize,
    cells: Vec<Constant>,
}

impl Matrix {
    pub(crate) fn size(&self) -> usize {
        self.cells.iter().map(|c| 1 + c.0.len()).sum()
    }

    fn add(mut self, other: Self, subtract: bool, budget: &mut Budget) -> Result<Self, Fault> {
        if self.columns != other.columns || self.cells.len() != other.cells.len() {
            return Err(Fault::unsupported(
                "matrix addition requires equal dimensions",
            ));
        }
        for (left, right) in self.cells.iter_mut().zip(other.cells) {
            budget.charge(1)?;
            *left = std::mem::take(left).add(right, subtract, budget)?;
        }
        Ok(self)
    }

    fn product(&self, other: &Self, budget: &mut Budget) -> Result<Self, Fault> {
        if self.columns != other.cells.len() / other.columns {
            return Err(Fault::unsupported(
                "matrix product has incompatible dimensions",
            ));
        }
        let area = self.cells.len() / self.columns * other.columns;
        if area > MAX_CELLS {
            return Err(Fault::limit("matrix result exceeds 64 entries"));
        }
        let mut cells = Vec::with_capacity(area);
        for row in self.cells.chunks_exact(self.columns) {
            for column in 0..other.columns {
                let mut sum = Constant::default();
                for (i, a) in row.iter().enumerate() {
                    budget.charge(1)?;
                    let term = a.mul(&other.cells[i * other.columns + column], budget)?;
                    sum = sum.add(term, false, budget)?;
                }
                cells.push(sum);
            }
        }
        Ok(Self {
            columns: other.columns,
            cells,
        })
    }
}

pub(super) fn delimiter(s: &str) -> Option<(Kind<'static>, usize)> {
    [
        (r"\\", Kind::MatrixRow),
        (r"\begin{pmatrix}", Kind::MatrixOpen(b'p')),
        (r"\begin{bmatrix}", Kind::MatrixOpen(b'b')),
        (r"\end{pmatrix}", Kind::MatrixClose(b'p')),
        (r"\end{bmatrix}", Kind::MatrixClose(b'b')),
    ]
    .into_iter()
    .find_map(|(text, kind)| s.starts_with(text).then_some((kind, text.len())))
}

pub(super) fn starts(mut s: &str) -> bool {
    while let Some(tail) = s.strip_prefix('(').or_else(|| s.strip_prefix(r"\left(")) {
        s = tail.trim_start();
    }
    s.starts_with(r"\begin{pmatrix}") || s.starts_with(r"\begin{bmatrix}")
}

pub(super) fn parse(
    input: &str,
    s: &str,
    offset: usize,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let tokens = lex(s, offset, None, AnswerType::Auto, &Domain::Matrix, budget)?;
    let mut parser = Parser {
        input,
        domain: &Domain::Matrix,
        tokens,
        cursor: 0,
        variable_in_scope: false,
        budget,
    };
    let mut remaining = MAX_CELLS;
    let result = parser.matrix_sum(0, &mut remaining)?;
    parser.end()?;
    parser.budget.charge(0)?;
    Ok(Value::Matrix(result))
}

impl Parser<'_, '_, '_> {
    fn matrix_sum(&mut self, depth: usize, remaining: &mut usize) -> Result<Matrix, Fault> {
        let mut value = self.matrix_product(depth, remaining)?;
        while matches!(self.peek(), Kind::Plus | Kind::Minus) {
            let at = self.offset();
            let subtract = self.take(Kind::Minus);
            if !subtract {
                self.cursor += 1;
            }
            value = value
                .add(
                    self.matrix_product(depth, remaining)?,
                    subtract,
                    self.budget,
                )
                .map_err(|e| e.at(at))?;
        }
        Ok(value)
    }

    fn matrix_product(&mut self, depth: usize, remaining: &mut usize) -> Result<Matrix, Fault> {
        let mut value = self.matrix_atom(depth, remaining)?;
        loop {
            let at = self.offset();
            let adjacent = (matches!(self.peek(), Kind::MatrixOpen(_)) || self.opens_parenthesis())
                && self.follows_on_same_line();
            if !self.take(Kind::Mul) && !adjacent {
                break;
            }
            value = value
                .product(&self.matrix_atom(depth, remaining)?, self.budget)
                .map_err(|e| e.at(at))?;
        }
        Ok(value)
    }

    fn matrix_atom(&mut self, depth: usize, remaining: &mut usize) -> Result<Matrix, Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("expression nesting limit exceeded").at(self.offset()));
        }
        if self.opens_parenthesis() {
            let sized = self.take(Kind::LeftSize);
            self.cursor += 1;
            let inner = self.matrix_sum(depth + 1, remaining)?;
            if sized {
                self.require(Kind::RightSize, "expected matching TeX sizing delimiter")?;
            }
            self.require(Kind::RParen, "expected closing matrix parenthesis")?;
            return Ok(inner);
        }
        let Kind::MatrixOpen(env) = self.peek() else {
            return Err(Fault::unsupported("expected a pmatrix or bmatrix").at(self.offset()));
        };
        self.cursor += 1;
        let mut cells = Vec::new();
        let mut columns = None;
        let mut row_length = 0;
        loop {
            let at = self.offset();
            *remaining = remaining
                .checked_sub(1)
                .ok_or_else(|| Fault::limit("matrix input exceeds 64 entries").at(at))?;
            cells.push(self.sum(depth + 1)?.into_constant().map_err(|e| e.at(at))?);
            row_length += 1;
            if self.take(Kind::MatrixColumn) {
                continue;
            }
            if *columns.get_or_insert(row_length) != row_length {
                return Err(Fault::parse("matrix rows have different lengths").at(self.offset()));
            }
            if self.take(Kind::MatrixRow) {
                row_length = 0;
                continue;
            }
            self.require(
                Kind::MatrixClose(env),
                "expected matching matrix end or a cell separator",
            )?;
            return Ok(Matrix {
                columns: row_length,
                cells,
            });
        }
    }
}
