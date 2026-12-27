use super::{
    AnswerType, Budget, Constant, Domain, Fault, Kind, Parser, Term, Value, lex, linear_system,
};
use crate::algebra::{Q, checked};
use num_traits::One;

pub(super) const MAX_CELLS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum VectorOrientation {
    Row,
    Column,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Matrix {
    columns: usize,
    cells: Vec<Constant>,
}

impl Matrix {
    pub(super) fn into_vector(self) -> Result<(Vec<Constant>, VectorOrientation), Fault> {
        let orientation = if self.columns == self.cells.len() {
            VectorOrientation::Row
        } else if self.columns == 1 {
            VectorOrientation::Column
        } else {
            return Err(Fault::unsupported("expected a row or column vector"));
        };
        Ok((self.cells, orientation))
    }

    pub(super) fn from_vector(cells: Vec<Constant>, orientation: VectorOrientation) -> Self {
        debug_assert!(!cells.is_empty() && cells.len() <= MAX_CELLS);
        let columns = match orientation {
            VectorOrientation::Row => cells.len(),
            VectorOrientation::Column => 1,
        };
        Self { columns, cells }
    }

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

    fn transpose(self, budget: &mut Budget) -> Result<Self, Fault> {
        let rows = self.cells.len() / self.columns;
        let mut cells = vec![Constant::default(); self.cells.len()];
        for (index, cell) in self.cells.into_iter().enumerate() {
            budget.charge(1)?;
            let row = index / self.columns;
            let column = index % self.columns;
            cells[column * rows + row] = cell;
        }
        Ok(Self {
            columns: rows,
            cells,
        })
    }

    fn identity(size: usize, budget: &mut Budget) -> Result<Self, Fault> {
        // Only a square matrix with the existing entry bound supplies size.
        let area = size * size;
        budget.charge(area as u64)?;
        let one = Constant::rational(checked(Q::one(), budget)?);
        let mut cells = vec![Constant::default(); area];
        for i in 0..size {
            cells[i * size + i] = one.clone();
        }
        Ok(Self {
            columns: size,
            cells,
        })
    }

    fn inverse(self, budget: &mut Budget) -> Result<Self, Fault> {
        let size = self.columns;
        debug_assert_eq!(self.cells.len(), size * size);
        // Reduce [A | I]. Each half has at most MAX_CELLS coefficients.
        // Only rational evaluated entries support the full elimination.
        let mut source = self.cells.into_iter();
        let mut augmented = Vec::with_capacity(size);
        for i in 0..size {
            let mut row = Vec::with_capacity(2 * size);
            for cell in source.by_ref().take(size) {
                budget.charge(1 + cell.0.len() as u64)?;
                row.push(cell.into_rational().map_err(|_| {
                    Fault::unsupported("matrix inversion requires rational entries")
                })?);
            }
            for j in 0..size {
                row.push(checked(Q::from_unsigned(u64::from(i == j), 1), budget)?);
            }
            augmented.push(row);
        }
        linear_system::reduce_augmented(&mut augmented, size, "matrix is singular", budget)?;
        let mut cells = Vec::with_capacity(size * size);
        for row in augmented {
            for entry in row.into_iter().skip(size) {
                budget.charge(1)?;
                cells.push(Constant::rational(entry));
            }
        }
        Ok(Self {
            columns: size,
            cells,
        })
    }

    fn pow(mut self, exponent: u32, negative: bool, budget: &mut Budget) -> Result<Self, Fault> {
        if self.cells.len() != self.columns * self.columns {
            return Err(Fault::unsupported("matrix powers require a square matrix"));
        }
        if exponent == 0 {
            return Self::identity(self.columns, budget);
        }
        if negative {
            self = self.inverse(budget)?;
        }
        if exponent == 1 {
            return Ok(self);
        }
        // Binary exponentiation over exact matrix multiplication. The input
        // exponent has the ordinary 32-bit ceiling, and every product retains
        // the existing constant arithmetic and matrix work limits.
        // Start from the highest set bit to avoid an extra product
        // with the identity (and a full copy for a power of two).
        let mut result = self;
        let base = if exponent.is_power_of_two() {
            None
        } else {
            budget.charge(result.size() as u64)?;
            Some(result.clone())
        };
        for bit in (0..exponent.ilog2()).rev() {
            budget.charge(1)?;
            result = result.product(&result, budget)?;
            if exponent & (1 << bit) != 0 {
                result = result.product(base.as_ref().expect("another set bit"), budget)?;
            }
        }
        Ok(result)
    }

    /// For a set of k columns, store the minor of the first k rows
    /// and those columns in their original order. Expand along the last
    /// row from right to left, so signs alternate starting at positive.
    /// The 64-cell bound gives at most 8 columns, 256 minors and 1,024
    /// products. This needs no division or approximate zero test.
    fn determinant(&self, budget: &mut Budget) -> Result<Constant, Fault> {
        let n = self.columns;
        debug_assert!(n <= 8 && n * n == self.cells.len());
        let total = 1usize << n;
        budget.charge(total as u64)?;
        let mut minors = Vec::with_capacity(total);
        minors.push(Constant::rational(checked(Q::one(), budget)?));
        for mask in 1..total {
            let row = mask.count_ones() as usize - 1;
            let mut columns = mask;
            let mut subtract = false;
            let mut value = Constant::default();
            while columns != 0 {
                budget.charge(1)?;
                let column = columns.ilog2() as usize;
                columns ^= 1 << column;
                let entry = &self.cells[row * n + column];
                let minor = &minors[mask ^ (1 << column)];
                value = value.add_product(entry, minor, subtract, budget)?;
                subtract = !subtract;
            }
            minors.push(value);
        }
        Ok(minors.pop().expect("full determinant"))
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
                    let right = &other.cells[i * other.columns + column];
                    sum = sum.add_product(a, right, false, budget)?;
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

// Both matrix and vector operators consume one token before the
// grouped arguments. The lexer already includes its end sentinel.
pub(super) fn operator_tokens<'a>(
    input: &str,
    argument: &'a str,
    at: usize,
    limit_message: &'static str,
    budget: &mut Budget,
) -> Result<Vec<super::Token<'a>>, Fault> {
    budget.charge(1)?;
    let offset = crate::extraction::pos(input, argument);
    let tokens = lex(
        argument,
        offset,
        None,
        AnswerType::Auto,
        &Domain::Matrix,
        budget,
    )?;
    if tokens.len() > budget.limits.tokens {
        return Err(Fault::limit(limit_message).at(at));
    }
    Ok(tokens)
}

#[derive(Clone, Copy)]
pub(super) enum ScalarOp {
    Determinant,
    Trace,
}

impl ScalarOp {
    /// A scalar operator must enclose a complete matrix expression. It
    /// cannot consume an adjacent factor or be inferred from an answer.
    pub(super) fn read(s: &str) -> Option<(Self, &str)> {
        let (op, arg) =
            if let Some(tail) = s.strip_prefix("det").or_else(|| s.strip_prefix(r"\det")) {
                (Self::Determinant, tail)
            } else {
                (
                    Self::Trace,
                    s.strip_prefix("trace").or_else(|| s.strip_prefix("tr"))?,
                )
            };
        let arg = arg.trim_start();
        ((arg.starts_with('(') || arg.starts_with(r"\left(")) && starts(arg)).then_some((op, arg))
    }

    pub(super) fn heading(self) -> &'static str {
        match self {
            Self::Determinant => "the determinant is",
            Self::Trace => "the trace is",
        }
    }

    pub(super) fn parse(
        self,
        input: &str,
        argument: &str,
        at: usize,
        budget: &mut Budget,
    ) -> Result<Value, Fault> {
        let tokens = operator_tokens(
            input,
            argument,
            at,
            "syntax token limit exceeded by matrix operator",
            budget,
        )?;
        let mut parser = Parser::new(input, &Domain::Matrix, tokens, budget).without_variable();
        let mut remaining = MAX_CELLS;
        let matrix = parser.matrix_atom(0, &mut remaining)?;
        parser.end()?;
        let n = matrix.columns;
        if matrix.cells.len() != n * n {
            return Err(Fault::unsupported("expected a square matrix").at(at));
        }
        let value = match self {
            Self::Determinant => matrix.determinant(budget),
            Self::Trace => matrix
                .cells
                .into_iter()
                .step_by(n + 1)
                .try_fold(Constant::default(), |sum, entry| {
                    sum.add(entry, false, budget)
                }),
        }
        .map_err(|e| e.at(at))?;
        budget.charge(0)?;
        Term::from_constant(value).scalar()
    }
}

pub(super) fn parse(
    input: &str,
    s: &str,
    offset: usize,
    budget: &mut Budget,
) -> Result<Value, Fault> {
    let tokens = lex(s, offset, None, AnswerType::Auto, &Domain::Matrix, budget)?;
    let mut parser = Parser::new(input, &Domain::Matrix, tokens, budget).without_variable();
    let mut remaining = MAX_CELLS;
    let result = parser.matrix_sum(0, &mut remaining)?;
    parser.end()?;
    parser.budget.charge(0)?;
    Ok(Value::Matrix(result))
}

impl Parser<'_, '_, '_> {
    pub(super) fn matrix_sum(
        &mut self,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Matrix, Fault> {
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
        let mut value = self.matrix_power(depth, remaining)?;
        loop {
            let at = self.offset();
            let adjacent = (matches!(self.peek(), Kind::MatrixOpen(_)) || self.opens_parenthesis())
                && self.follows_on_same_line();
            if !self.take(Kind::Mul) && !adjacent {
                break;
            }
            value = value
                .product(&self.matrix_power(depth, remaining)?, self.budget)
                .map_err(|e| e.at(at))?;
        }
        Ok(value)
    }

    // A postfix applies to exactly one matrix atom, including a grouped sum
    // or product. A second ungrouped postfix remains outside this grammar.
    fn matrix_power(&mut self, depth: usize, remaining: &mut usize) -> Result<Matrix, Fault> {
        let value = self.matrix_atom(depth, remaining)?;
        if !matches!(self.peek(), Kind::Pow) {
            return Ok(value);
        }
        let at = self.offset();
        self.cursor += 1;
        let closing = if self.take(Kind::LBrace) {
            Some(Kind::RBrace)
        } else if self.take(Kind::LParen) {
            Some(Kind::RParen)
        } else {
            None
        };
        if closing.is_some() && depth >= self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        if self.take(Kind::MatrixTranspose) {
            if let Some(end) = closing {
                self.require(end, "expected closing transpose delimiter")?;
            }
            return value.transpose(self.budget).map_err(|e| e.at(at));
        }
        let negative = self.negative_sign();
        let exponent = self.unsigned_exponent()?;
        if let Some(end) = closing {
            self.require(end, "expected closing matrix exponent delimiter")?;
        }
        value
            .pow(exponent, negative, self.budget)
            .map_err(|e| e.at(at))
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
