#![doc = include_str!("../docs/rust.md")]
#![forbid(unsafe_code)]
mod algebra;
mod assignments;
mod budget;
mod choice;
#[cfg(feature = "cli")]
mod cli;
mod complex;
mod constant;
mod diagnostic;
mod extraction;
mod logarithm;
mod multivariate;
mod parser;
mod periodic;
mod polynomial_root;
mod rational;
mod rational_function;
mod relation;
mod term;
mod tolerance;
mod trig;
mod units;
mod variable;
use units::Unit;

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock, atomic::AtomicBool};

use rayon::{ThreadPool, ThreadPoolBuilder, prelude::*};

use algebra::Poly;
use budget::Budget;
pub use budget::{Limits, MAX_INPUT_BYTES};
#[doc(hidden)]
#[cfg(feature = "cli")]
pub use cli::run_cli;
pub use relation::MembershipWitness;
use relation::Solution;

/// The mathematical decision or the reason verification could not decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Status {
    Equivalent,
    NotEquivalent,
    Inconclusive,
    ParseFailure,
    UnsupportedExpression,
    ResourceLimitExceeded,
    Timeout,
    Cancelled,
    InternalExecutionFailure,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Equivalent => "equivalent",
            Self::NotEquivalent => "not_equivalent",
            Self::Inconclusive => "inconclusive",
            Self::ParseFailure => "parse_failure",
            Self::UnsupportedExpression => "unsupported_expression",
            Self::ResourceLimitExceeded => "resource_limit_exceeded",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::InternalExecutionFailure => "internal_execution_failure",
        }
    }
}

/// A grading outcome with a diagnostic and optional location in the original input.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Verdict {
    pub status: Status,
    pub message: &'static str,
    pub side: Option<&'static str>,
    pub offset: Option<usize>,
    /// A real assignment that distinguishes the inputs, when cheaply available.
    pub witness: Option<&'static str>,
}

impl Verdict {
    fn new(status: Status, message: &'static str) -> Self {
        Self {
            status,
            message,
            side: None,
            offset: None,
            witness: None,
        }
    }
    /// Return the mathematical decision, or `None` if verification was ungraded.
    pub fn equivalent(&self) -> Option<bool> {
        match self.status {
            Status::Equivalent => Some(true),
            Status::NotEquivalent => Some(false),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct Fault {
    status: Status,
    detail: &'static str,
    offset: Option<usize>,
}
impl Fault {
    fn new(status: Status, detail: &'static str) -> Self {
        Self {
            status,
            detail,
            offset: None,
        }
    }
    fn parse(detail: &'static str) -> Self {
        Self::new(Status::ParseFailure, detail)
    }
    fn limit(detail: &'static str) -> Self {
        Self::new(Status::ResourceLimitExceeded, detail)
    }
    fn unsupported(detail: &'static str) -> Self {
        Self::new(Status::UnsupportedExpression, detail)
    }
    fn at(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }
    fn on(self, side: &'static str) -> Verdict {
        Verdict {
            status: self.status,
            message: self.detail,
            side: Some(side),
            offset: self.offset,
            witness: None,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Extraction {
    #[default]
    Strict,
    Completion,
    /// Require one final line starting with "Final answer:" and a complete answer.
    FinalLine,
    /// Compare a plain or GSM8K reference with one marked numeric submission.
    Gsm8k,
}

impl std::str::FromStr for Extraction {
    type Err = &'static str;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "strict" => Ok(Self::Strict),
            "completion" => Ok(Self::Completion),
            "final_line" => Ok(Self::FinalLine),
            "gsm8k" => Ok(Self::Gsm8k),
            _ => Err("extraction must be strict, completion, final_line or gsm8k"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub limits: Limits,
    /// Candidate extraction policy. GSM8K also accepts a marked numeric reference.
    pub extraction: Extraction,
    /// Maximum FIFO entries for prepared references and deterministic
    /// syntax or unsupported-expression diagnostics. Zero disables the cache.
    pub cache_size: usize,
    /// Maximum threads in this verifier's lazy batch pool.
    pub workers: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            extraction: Extraction::Strict,
            cache_size: 32,
            workers: std::thread::available_parallelism().map_or(1, |n| n.get().min(4)),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NamedRelationKind {
    Equation,
    Order,
}

#[derive(Debug, PartialEq, Eq)]
enum Value {
    Scalar(Poly),
    NamedPolynomial(char, Poly),
    LinearFactorization(Poly, Option<usize>),
    PowerBase(Poly),
    // (base, scale, offset) for scale * base^n + offset.
    IndexedPower(Option<char>, Box<(algebra::Q, algebra::Q, algebra::Q)>),
    Exponential(Box<rational_function::RationalFunction>),
    Percentage(tolerance::Magnitude),
    Measurement(Unit, tolerance::Magnitude),
    Binary(parser::binary::Family, bool),
    Definition(parser::definition::Output, Poly),
    RationalDefinition(char, Box<rational_function::RationalFunction>),
    Log(Box<logarithm::Logarithm>),
    Angle(Box<trig::Angle>),
    Periodic(periodic::Periodic),
    Complex(Box<complex::Complex>),
    Multivariate(multivariate::Polynomial),
    Waves(Box<multivariate::Waves>),
    BaseExp(Box<multivariate::BaseExp>),
    // Zero denotes the explicit variable schema in the verifier. Automatic
    // operands carry their own set of letters in alphabetic generator order.
    Symbolic(u64, Box<multivariate::Fraction>),
    // An inferred third coordinate carries its byte position for comparisons
    // with a planar graph. It is not part of the normalized equation.
    MultivariateEquation(multivariate::Equation, Option<usize>),
    Function(Box<rational_function::RationalFunction>),
    InferredFunction(Box<rational_function::RationalFunction>),
    InferredRoot(Box<polynomial_root::Root>),
    Rational(algebra::Q),
    Quantity {
        magnitude: tolerance::Magnitude,
        missing_unit_at: Option<usize>,
    },
    Constant(constant::Constant),
    SignedRoot(Box<constant::SignedRoot>),
    // Bare intervals can answer a predicate without naming its variable.
    // Two explicitly named predicates must agree on the subject.
    Predicate(Solution, Option<char>),
    ImplicitPredicate(Box<relation::ImplicitPredicate>),
    // A single open pair containing infinity has no declared solution-set domain.
    OpenRange(Solution),
    ParameterRange(char, Solution),
    // The inferred variable and relation family cannot be erased when
    // comparing to a declared predicate or an untyped interval.
    NamedPredicate(char, NamedRelationKind, Solution),
    NamedImplicitPredicate(Box<relation::ImplicitPredicate>),
    Choice(u8),
    Ratio(Vec<algebra::Q>),
    // Unscaled colon-separated terms. Only a completion explicitly naming
    // a ratio can confirm them. A bare key alone could be a clock reading.
    WrittenParts(Vec<algebra::Q>),
    OrderedIntegers(Vec<algebra::Q>),
    Tuple(Vec<constant::Constant>),
    NamedPoint(char, Vec<constant::Constant>),
    Matrix(parser::matrix::Matrix),
    TupleSet(BTreeSet<Vec<constant::Constant>>),
    Assignments(Vec<constant::Constant>),
    NamedTuple(Vec<(char, constant::Constant)>),
    SystemSolution(Vec<constant::Constant>, usize),
    Set(BTreeSet<constant::Constant>),
}

/// Interpretation supplied by the question. Auto leaves ambiguous pairs ungraded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnswerType {
    #[default]
    Auto,
    /// Nonnegative integer answers, including factorials and TeX binomials.
    Count,
    Interval,
    /// Exact rational answers with optional schoolbook mixed-number notation.
    MixedNumber,
    /// Ordered nonnegative rational parts, up to a common positive scale.
    Ratio,
    Tuple,
    Set,
}

impl std::str::FromStr for AnswerType {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "auto" => Ok(Self::Auto),
            "count" => Ok(Self::Count),
            "interval" => Ok(Self::Interval),
            "mixed_number" => Ok(Self::MixedNumber),
            "ratio" => Ok(Self::Ratio),
            "tuple" => Ok(Self::Tuple),
            "set" => Ok(Self::Set),
            _ => {
                Err("answer_type must be auto, count, interval, mixed_number, ratio, tuple or set")
            }
        }
    }
}

/// Question metadata using the same declarations as a JSON Lines record.
/// Omitted fields select the default mathematical domain.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rubric<'a> {
    pub variable: Option<char>,
    pub choices: Option<&'a str>,
    pub answer_type: Option<&'a str>,
    pub abs_tol: Option<&'a str>,
    pub unit: Option<&'a str>,
    pub require_unit: Option<bool>,
}

#[derive(Clone, PartialEq, Eq)]
enum Domain {
    Complex,
    Matrix,
    Math(char, AnswerType),
    RationalFunction(char),
    LinearFactorization(char),
    Periodic(char),
    TupleSet,
    Assignments(Arc<assignments::Fields>),
    Multivariate(Arc<assignments::Fields>),
    Choices(u32),
    Numeric {
        unit: Option<Unit>,
        require_unit: bool,
        mixed_numbers: bool,
        tolerance: Option<Arc<algebra::Q>>,
    },
}

impl Domain {
    const DEFAULT: Self = Self::Math('x', AnswerType::Auto);

    fn validate_variable(letter: char) -> Result<char, &'static str> {
        if letter.is_ascii_lowercase() || variable::greek(letter).is_some() {
            Ok(letter)
        } else {
            Err(
                "variable must be a lowercase ASCII letter or a supported Greek letter; pi is reserved",
            )
        }
    }

    fn with_options(
        &self,
        rubric: Rubric<'_>,
        assignments: Option<&str>,
        variables: Option<&str>,
    ) -> Result<Self, &'static str> {
        let Rubric {
            variable,
            choices,
            answer_type,
            abs_tol,
            unit,
            require_unit,
        } = rubric;
        if let Some(fields) = assignments.or(variables) {
            if (assignments.is_some() && variables.is_some())
                || variable.is_some()
                || choices.is_some()
                || answer_type.is_some()
                || abs_tol.is_some()
                || unit.is_some()
                || require_unit == Some(true)
            {
                return Err(if variables.is_some() {
                    "polynomial variables require their own grading domain"
                } else {
                    "assignments require their own grading domain"
                });
            }
            if variables.is_some() {
                return Ok(Self::Multivariate(Arc::new(multivariate::declarations(
                    fields,
                )?)));
            }
            return Ok(Self::Assignments(Arc::new(assignments::Fields::parse(
                fields,
            )?)));
        }
        let override_requirement = require_unit.is_some()
            && matches!(self, Self::Numeric { unit: Some(_), .. })
            && variable.is_none()
            && choices.is_none()
            && answer_type.is_none();
        let mixed = answer_type == Some("mixed_number");
        if abs_tol.is_some()
            || unit.is_some()
            || require_unit == Some(true)
            || override_requirement
            || (mixed && matches!(self, Self::Numeric { .. }))
        {
            if choices.is_some()
                || variable.is_some()
                || !matches!(answer_type, None | Some("auto" | "mixed_number"))
            {
                return Err(
                    "numeric settings accept auto or mixed_number without variables or choices",
                );
            }
            let inherited = matches!(
                self,
                Self::Math(_, AnswerType::MixedNumber)
                    | Self::Numeric {
                        mixed_numbers: true,
                        ..
                    }
            );
            return self.numeric(
                unit,
                abs_tol,
                require_unit,
                mixed || (answer_type.is_none() && inherited),
            );
        }
        if let Some(labels) = choices {
            if variable.is_some() || answer_type.is_some() {
                return Err("choose either choices or a mathematical answer type and variable");
            }
            return Self::choices(labels);
        }
        if variable.is_none() && answer_type.is_none() {
            return Ok(self.clone());
        }
        if answer_type == Some("complex") {
            return if variable.is_none() {
                Ok(Self::Complex)
            } else {
                Err("complex values cannot declare a free variable")
            };
        }
        if answer_type == Some("tuple_set") {
            return if variable.is_none() {
                Ok(Self::TupleSet)
            } else {
                Err("a finite set of constant tuples cannot declare a free variable")
            };
        }
        if answer_type == Some("matrix") {
            return if variable.is_none() {
                Ok(Self::Matrix)
            } else {
                Err("constant matrices cannot declare a free variable")
            };
        }
        let (letter, format) = match self {
            Self::Math(letter, format) => (*letter, *format),
            Self::RationalFunction(letter)
            | Self::LinearFactorization(letter)
            | Self::Periodic(letter) => (*letter, AnswerType::Auto),
            Self::Complex
            | Self::Matrix
            | Self::TupleSet
            | Self::Choices(_)
            | Self::Numeric { .. }
            | Self::Assignments(_)
            | Self::Multivariate(_) => ('x', AnswerType::Auto),
        };
        let letter = Self::validate_variable(variable.unwrap_or(letter))?;
        if answer_type == Some("periodic")
            || (answer_type.is_none() && matches!(self, Self::Periodic(_)))
        {
            return Ok(Self::Periodic(letter));
        }
        if answer_type == Some("linear_factorization")
            || (answer_type.is_none() && matches!(self, Self::LinearFactorization(_)))
        {
            return Ok(Self::LinearFactorization(letter));
        }
        if answer_type == Some("rational_function")
            || (answer_type.is_none() && matches!(self, Self::RationalFunction(_)))
        {
            return Ok(Self::RationalFunction(letter));
        }
        let format = answer_type
            .map(str::parse)
            .transpose()
            .map_err(|_| "answer_type must be auto, complex, count, interval, linear_factorization, matrix, mixed_number, periodic, ratio, rational_function, tuple, tuple_set or set")?
            .unwrap_or(format);
        Ok(Self::Math(letter, format))
    }

    fn numeric(
        &self,
        unit: Option<&str>,
        tolerance: Option<&str>,
        require_unit: Option<bool>,
        mixed_numbers: bool,
    ) -> Result<Self, &'static str> {
        let unit = unit
            .map(|s| Unit::parse(s).ok_or("unknown declared unit"))
            .transpose()?;
        let tolerance = tolerance.map(Self::tolerance).transpose()?;
        let (unit, tolerance, required) = match self {
            Self::Numeric {
                unit: old_unit,
                tolerance: old_tolerance,
                require_unit: old_required,
                ..
            } => (
                unit.or(*old_unit),
                tolerance.or_else(|| old_tolerance.clone()),
                require_unit.unwrap_or(*old_required),
            ),
            _ => (unit, tolerance, require_unit.unwrap_or(false)),
        };
        if unit.is_none() && (required || tolerance.is_none()) {
            return Err("require_unit needs a declared unit");
        }
        Ok(Self::Numeric {
            unit,
            tolerance,
            require_unit: required,
            mixed_numbers,
        })
    }

    fn tolerance(text: &str) -> Result<Arc<algebra::Q>, &'static str> {
        const INVALID: &str = "abs_tol must be a nonnegative decimal string of at most 256 bytes";
        if text.is_empty() || text.len() > 256 {
            return Err(INVALID);
        }
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        if text.ends_with('.')
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(INVALID);
        }
        let limits = Limits::default();
        let value = algebra::decimal(text, &mut Budget::new(&limits, None)).map_err(|_| INVALID)?;
        Ok(Arc::new(value))
    }

    fn choices(labels: &str) -> Result<Self, &'static str> {
        const INVALID: &str = "choices must contain 2 to 26 distinct uppercase ASCII letters";
        if !(2..=26).contains(&labels.len()) {
            return Err(INVALID);
        }
        let mut mask = 0;
        for label in labels.bytes() {
            if !label.is_ascii_uppercase() {
                return Err(INVALID);
            }
            let bit = 1 << (label - b'A');
            if mask & bit != 0 {
                return Err(INVALID);
            }
            mask |= bit;
        }
        Ok(Self::Choices(mask))
    }
}

// Automatic rules can have an unstated input restriction. Failure to
// match as functions on the entire real domain need not refute them on
// that restriction. Preserve proof failures and discard negative witnesses.
fn confirm_identity(result: Result<Verdict, Fault>) -> Verdict {
    match result {
        Ok(v) if v.status == Status::NotEquivalent => Verdict::new(
            Status::Inconclusive,
            "the automatic rules may agree on a restricted input domain",
        ),
        Ok(v) => v,
        Err(fault) => fault.on("comparison"),
    }
}

fn compare_named_ranges(p: &Solution, q: &Solution, budget: &mut Budget) -> Verdict {
    if let Err(fault) = budget.charge(1 + p.size().min(q.size()) as u64) {
        return fault.on("comparison");
    }
    if p == q {
        Verdict::new(
            Status::Equivalent,
            "the same parameter has the same real solution set",
        )
    } else {
        Verdict::new(
            Status::Inconclusive,
            "expected the same explicit parameter and real relation",
        )
    }
}

// A normalized constant can come from a formal polynomial operation
// such as 0^0. Preserve that distinction across caching and preparation
// before using it as a real number in a square-root proof.
struct Parsed {
    value: Value,
    formal: bool,
}

fn compare(left: &Parsed, right: &Parsed, domain: &Domain, budget: &mut Budget) -> Verdict {
    let (a, b) = (&left.value, &right.value);
    match (a, b) {
        (Value::NamedPredicate(a, kind, p), Value::NamedPredicate(b, other_kind, q))
            if a == b && kind == other_kind =>
        {
            compare_named_ranges(p, q, budget)
        }
        (Value::NamedPredicate(a, NamedRelationKind::Order, p), Value::ParameterRange(b, q))
        | (Value::ParameterRange(b, q), Value::NamedPredicate(a, NamedRelationKind::Order, p))
            if a == b =>
        {
            compare_named_ranges(p, q, budget)
        }
        (
            Value::NamedPredicate(name, NamedRelationKind::Equation, solution),
            Value::NamedTuple(values),
        )
        | (
            Value::NamedTuple(values),
            Value::NamedPredicate(name, NamedRelationKind::Equation, solution),
        ) if let [(field, constant)] = values.as_slice()
            && name == field
            && let Some(point) = solution.singleton() =>
        {
            if let Err(error) = budget.charge(1 + constant.0.len() as u64) {
                return error.on("comparison");
            }
            match relation::Point::from_constant(constant, budget) {
                Ok(value) if *point == value => Verdict::new(
                    Status::Equivalent,
                    "the same parameter has exactly the assigned value",
                ),
                Err(fault) if parser::must_propagate(&fault) => fault.on("comparison"),
                _ => Verdict::new(
                    Status::Inconclusive,
                    "expected a single matching real solution for the parameter",
                ),
            }
        }
        (Value::NamedImplicitPredicate(p), Value::NamedImplicitPredicate(q)) => {
            confirm_identity(Ok(p.compare(q, false, budget)))
        }
        (Value::NamedPredicate(..) | Value::NamedImplicitPredicate(_), _)
        | (_, Value::NamedPredicate(..) | Value::NamedImplicitPredicate(_)) => Verdict::new(
            Status::Inconclusive,
            "expected the same explicit parameter and real relation",
        ),
        (Value::ImplicitPredicate(p), Value::ImplicitPredicate(q)) => p.compare(
            q,
            matches!(domain, Domain::Math(_, AnswerType::Interval)),
            budget,
        ),
        (Value::ImplicitPredicate(p), _) => p.unresolved().on("expected"),
        (_, Value::ImplicitPredicate(q)) => q.unresolved().on("actual"),
        (Value::Measurement(u, p), Value::Measurement(v, q)) if u == v && p == q => Verdict::new(
            Status::Equivalent,
            "equal explicitly labelled physical quantities",
        ),
        (Value::Measurement(_, _), _) | (_, Value::Measurement(_, _)) => Verdict::new(
            Status::Inconclusive,
            "declare the requested unit and precision to reject a different measurement",
        ),
        (Value::Percentage(p), Value::Percentage(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "equal explicitly marked percentages")
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "explicitly marked percentages differ",
                )
            }
        }
        (Value::Percentage(_), _) | (_, Value::Percentage(_)) => Verdict::new(
            Status::Inconclusive,
            "state the percent unit on both answers or declare a scale",
        ),
        (Value::Quantity { magnitude: p, .. }, Value::Quantity { magnitude: q, .. })
            if matches!(domain, Domain::Math(_, AnswerType::Auto)) =>
        {
            if p == q {
                Verdict::new(Status::Equivalent, "equal marked angle measures")
            } else {
                Verdict::new(Status::NotEquivalent, "marked angle measures differ")
            }
        }
        (Value::Quantity { .. }, _) | (_, Value::Quantity { .. })
            if matches!(domain, Domain::Math(_, AnswerType::Auto)) =>
        {
            Verdict::new(
                Status::Inconclusive,
                "state the angle unit on both answers or declare a unit",
            )
        }
        (Value::Periodic(p), Value::Periodic(q)) => {
            p.compare(q, budget).unwrap_or_else(|e| e.on("comparison"))
        }
        (Value::Complex(p), Value::Complex(q)) => {
            if p.re != q.re {
                Verdict::new(Status::NotEquivalent, "real components differ")
            } else if p.im != q.im {
                Verdict::new(Status::NotEquivalent, "imaginary components differ")
            } else {
                Verdict::new(Status::Equivalent, "equal real and imaginary components")
            }
        }
        (Value::Angle(p), Value::Angle(q)) => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "same quadrant and exact angular displacement",
                )
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "angles have different quadrants or angular displacements",
                )
            }
        }
        (Value::Angle(_), Value::Constant(c)) | (Value::Constant(c), Value::Angle(_))
            if trig::on_angle_grid(c) =>
        {
            Verdict::new(
                Status::NotEquivalent,
                "the inverse angle is outside the pi/12 grid",
            )
        }
        (Value::Angle(_), Value::Scalar(p)) | (Value::Scalar(p), Value::Angle(_))
            if p.0.is_empty() =>
        {
            Verdict::new(Status::NotEquivalent, "the inverse angle is nonzero")
        }
        (Value::Angle(_), _) | (_, Value::Angle(_)) => Verdict::new(
            Status::Inconclusive,
            "no exact comparison is available for these angle forms",
        ),
        (Value::Log(p), Value::Log(q)) => p
            .compare(q, budget)
            .unwrap_or_else(|fault| fault.on("comparison")),
        (Value::Log(_), Value::Constant(_)) | (Value::Constant(_), Value::Log(_)) => Verdict::new(
            Status::Inconclusive,
            "comparison of logarithms with other exact constants is unsupported",
        ),
        (Value::Log(_), Value::Scalar(_)) | (Value::Scalar(_), Value::Log(_)) => Verdict::new(
            Status::NotEquivalent,
            "a nonrational logarithmic value differs from a rational polynomial",
        ),
        (Value::Binary(f, p), Value::Binary(g, q)) if f == g => {
            if p == q {
                Verdict::new(Status::Equivalent, "same explicit binary answer")
            } else {
                Verdict::new(Status::NotEquivalent, "opposite explicit binary answers")
            }
        }
        (Value::Binary(..), _) | (_, Value::Binary(..)) => Verdict::new(
            Status::Inconclusive,
            "expected two yes/no answers or two truth values",
        ),
        (Value::PowerBase(p), Value::PowerBase(q)) if p == q => Verdict::new(
            Status::Equivalent,
            "equal polynomial expressions for every value of the same base",
        ),
        (Value::PowerBase(_), _) | (_, Value::PowerBase(_)) => Verdict::new(
            Status::Inconclusive,
            "the value of the base e is unspecified",
        ),
        (Value::BaseExp(p), Value::BaseExp(q)) => p
            .compare(q, matches!(domain, Domain::Multivariate(_)), budget)
            .unwrap_or_else(|e| e.on("comparison")),
        (Value::BaseExp(p), Value::Multivariate(q))
        | (Value::Multivariate(q), Value::BaseExp(p))
            if matches!(domain, Domain::Multivariate(_)) =>
        {
            p.compare_polynomial(q, true, budget)
                .unwrap_or_else(|e| e.on("comparison"))
        }
        (Value::BaseExp(p), Value::Scalar(q)) | (Value::Scalar(q), Value::BaseExp(p))
            if matches!(domain, Domain::Math(_, AnswerType::Auto)) =>
        {
            p.compare_dense(q, budget)
                .unwrap_or_else(|e| e.on("comparison"))
        }
        (Value::BaseExp(_), _) | (_, Value::BaseExp(_)) => Verdict::new(
            Status::Inconclusive,
            "expected compatible positive-base exponential or polynomial expressions",
        ),
        (Value::Waves(p), Value::Waves(q)) => {
            p.compare(q, budget).unwrap_or_else(|e| e.on("comparison"))
        }
        (Value::Waves(p), Value::Multivariate(q)) | (Value::Multivariate(q), Value::Waves(p)) => p
            .compare_polynomial(q, budget)
            .unwrap_or_else(|e| e.on("comparison")),
        (Value::Waves(p), Value::Scalar(q)) | (Value::Scalar(q), Value::Waves(p)) => p
            .compare_dense(q, budget)
            .unwrap_or_else(|e| e.on("comparison")),
        (Value::Waves(p), Value::Exponential(q)) | (Value::Exponential(q), Value::Waves(p)) => p
            .compare_at_e(q, budget)
            .unwrap_or_else(|e| e.on("comparison")),
        (Value::Waves(_), _) | (_, Value::Waves(_)) => Verdict::new(
            Status::Inconclusive,
            "expected expressions in the same real elementary function domain",
        ),
        (Value::Exponential(p), Value::Exponential(q)) => {
            if p.same_at_e(q) {
                Verdict::new(Status::Equivalent, "equal exact exponential values")
            } else {
                Verdict::new(Status::NotEquivalent, "exact exponential values differ")
            }
        }
        (Value::Exponential(_), Value::Scalar(p)) | (Value::Scalar(p), Value::Exponential(_))
            if p.0.len() <= 1 =>
        {
            Verdict::new(
                Status::NotEquivalent,
                "the exponential value is not rational",
            )
        }
        (Value::Exponential(_), _) | (_, Value::Exponential(_)) => Verdict::new(
            Status::Inconclusive,
            "comparison requires an exact supported exponential value",
        ),
        (Value::LinearFactorization(_, _), Value::LinearFactorization(_, Some(at))) => Fault::new(
            Status::Inconclusive,
            "the submission needs primitive integer linear factors",
        )
        .at(*at)
        .on("actual"),
        (Value::LinearFactorization(p, _), Value::LinearFactorization(q, None)) => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "the submitted linear factors expand to the reference polynomial",
                )
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "the submitted linear factors expand to a different polynomial",
                )
            }
        }
        (Value::IndexedPower(a, p), Value::IndexedPower(b, q)) if a == b && p == q => {
            Verdict::new(Status::Equivalent, "identical exponential expressions in n")
        }
        (Value::IndexedPower(..), _) | (_, Value::IndexedPower(..)) => Verdict::new(
            Status::Inconclusive,
            "no identical exponential expression in n",
        ),
        (Value::NamedPolynomial(a, p), Value::NamedPolynomial(b, q)) if a == b && p == q => {
            Verdict::new(
                Status::Equivalent,
                if p.0.len() <= 2 {
                    "identical affine expressions in the same symbol"
                } else {
                    "identical polynomial coefficients in the same symbol"
                },
            )
        }
        (Value::Symbolic(names, p), Value::NamedPolynomial(name, q))
        | (Value::NamedPolynomial(name, q), Value::Symbolic(names, p))
            if parser::symbolic::generator(*name) == Some(*names) =>
        {
            confirm_identity(
                multivariate::Polynomial::from_dense(q, budget)
                    .and_then(|q| p.compare_polynomial(&q, budget)),
            )
        }
        (Value::NamedPolynomial(..), _) | (_, Value::NamedPolynomial(..)) => Verdict::new(
            Status::Inconclusive,
            "no identical polynomial in the same named parameter",
        ),
        (Value::Definition(f, p), Value::Definition(g, q)) if f == g => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    match f {
                        parser::definition::Output::CartesianLine => {
                            "identical Cartesian line coefficients"
                        }
                        parser::definition::Output::PolynomialGraph => {
                            "identical polynomial graphs in x"
                        }
                        parser::definition::Output::Function(_) => {
                            "identical polynomial rules for the same function"
                        }
                        parser::definition::Output::Sequence(_) => {
                            "identical polynomial rules for the same sequence"
                        }
                    },
                )
            } else if p.0.get(1..).unwrap_or_default() == q.0.get(1..).unwrap_or_default() {
                Verdict::new(
                    Status::NotEquivalent,
                    match f {
                        parser::definition::Output::CartesianLine => {
                            "parallel Cartesian lines with different intercepts"
                        }
                        parser::definition::Output::PolynomialGraph => {
                            "polynomial graphs differ by a nonzero vertical shift"
                        }
                        parser::definition::Output::Function(_) => {
                            "function values differ by a nonzero constant at every input"
                        }
                        parser::definition::Output::Sequence(_) => {
                            "sequence terms differ by a nonzero constant at every index"
                        }
                    },
                )
            } else {
                Verdict::new(
                    Status::Inconclusive,
                    "different polynomial rules may agree on the question's input domain",
                )
            }
        }
        (
            Value::Definition(
                parser::definition::Output::CartesianLine
                | parser::definition::Output::PolynomialGraph,
                _,
            ),
            Value::MultivariateEquation(_, Some(at)),
        ) => Fault::unsupported("unexpected third coordinate in a planar graph")
            .at(*at)
            .on("actual"),
        (
            Value::Definition(
                parser::definition::Output::CartesianLine
                | parser::definition::Output::PolynomialGraph,
                graph,
            ),
            Value::MultivariateEquation(equation, None),
        )
        | (
            Value::MultivariateEquation(equation, None),
            Value::Definition(
                parser::definition::Output::CartesianLine
                | parser::definition::Output::PolynomialGraph,
                graph,
            ),
        ) if matches!(domain, Domain::Math('x', AnswerType::Auto)) => {
            match equation.matches_graph(graph, budget) {
                Ok(true) => Verdict::new(
                    Status::Equivalent,
                    "identical polynomial graph and normalized Cartesian equation",
                ),
                Ok(false) => Verdict::new(
                    Status::Inconclusive,
                    "expected polynomial rules for the same output",
                ),
                Err(fault) => fault.on("comparison"),
            }
        }
        (Value::RationalDefinition(f, p), Value::RationalDefinition(g, q)) if f == g => {
            confirm_identity(p.compare(q, 'x', budget))
        }
        (
            Value::RationalDefinition(f, p),
            Value::Definition(parser::definition::Output::Function(g), q),
        )
        | (
            Value::Definition(parser::definition::Output::Function(g), q),
            Value::RationalDefinition(f, p),
        ) if f == g => {
            let polynomial = rational_function::RationalFunction::polynomial(q.clone());
            confirm_identity(p.compare(&polynomial, 'x', budget))
        }
        (Value::RationalDefinition(..), _) | (_, Value::RationalDefinition(..)) => Verdict::new(
            Status::Inconclusive,
            "expected two rules for the same named function",
        ),
        (Value::Definition(..), _) | (_, Value::Definition(..)) => Verdict::new(
            Status::Inconclusive,
            "expected polynomial rules for the same output",
        ),
        (Value::MultivariateEquation(p, _), Value::MultivariateEquation(q, _)) => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "identical normalized polynomial equations",
                )
            } else if matches!(domain, Domain::Multivariate(_)) && p.affine && q.affine {
                // Two proper affine hyperplanes coincide iff their rows are
                // proportional. Zero and nonzero constants normalize separately.
                Verdict::new(
                    Status::NotEquivalent,
                    "affine equations have different solution sets",
                )
            } else {
                let result = match domain {
                    Domain::Multivariate(fields) if fields.len() == 2 => {
                        p.same_plane_set(q, budget)
                    }
                    _ => Ok(None),
                };
                match result {
                    Ok(Some(true)) => Verdict::new(
                        Status::Equivalent,
                        "same real solution set in the declared coordinate plane",
                    ),
                    Ok(Some(false)) => Verdict::new(
                        Status::NotEquivalent,
                        "different real solution sets in the declared coordinate plane",
                    ),
                    Ok(None) => Verdict::new(
                        Status::Inconclusive,
                        "distinct residuals need a declared domain and a proof of different zero sets",
                    ),
                    Err(fault) => fault.on("comparison"),
                }
            }
        }
        (Value::MultivariateEquation(..), _) | (_, Value::MultivariateEquation(..)) => {
            Verdict::new(Status::Inconclusive, "expected two polynomial equations")
        }
        (Value::Symbolic(names, p), Value::Symbolic(other, q)) if names == other => p
            .compare(q, *names == 0, budget)
            .unwrap_or_else(|fault| fault.on("comparison")),
        (Value::Symbolic(0, p), Value::Multivariate(q))
        | (Value::Multivariate(q), Value::Symbolic(0, p))
            if matches!(domain, Domain::Multivariate(_)) =>
        {
            p.compare_polynomial(q, budget)
                .unwrap_or_else(|fault| fault.on("comparison"))
        }
        (Value::Symbolic(..), _) | (_, Value::Symbolic(..)) => Verdict::new(
            Status::Inconclusive,
            "expected symbolic expressions in the same parameters with matching domains",
        ),
        (Value::Multivariate(p), Value::Multivariate(q)) => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "identical multivariate polynomial coefficients",
                )
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "multivariate polynomial coefficients differ",
                )
            }
        }
        (Value::InferredRoot(p), Value::InferredRoot(q)) => match p.same(q, budget) {
            Ok(true) => Verdict::new(
                Status::Equivalent,
                "equal signed roots on a nonempty real domain",
            ),
            Ok(false) => Verdict::new(
                Status::Inconclusive,
                "could not certify a shared root identity on a nonempty real domain",
            ),
            Err(fault) => fault.on("comparison"),
        },
        (Value::InferredRoot(_), _) | (_, Value::InferredRoot(_)) => {
            let side = if matches!(a, Value::InferredRoot(_)) {
                "expected"
            } else {
                "actual"
            };
            Fault::unsupported("expected two polynomial roots or absolute values").on(side)
        }
        (Value::InferredFunction(p), Value::InferredFunction(q)) => {
            let Domain::Math(variable, _) = domain else {
                unreachable!()
            };
            confirm_identity(p.compare(q, *variable, budget))
        }
        (Value::InferredFunction(p), Value::Scalar(q))
        | (Value::Scalar(q), Value::InferredFunction(p))
            if q.0.len() > 1 =>
        {
            confirm_identity(p.compare_polynomial(q, budget))
        }
        (Value::InferredFunction(_), _) | (_, Value::InferredFunction(_)) => Verdict::new(
            Status::Inconclusive,
            "expected two nonconstant rational expressions on the same domain",
        ),
        (Value::Function(p), Value::Function(q)) => {
            let Domain::RationalFunction(variable) = domain else {
                unreachable!()
            };
            p.compare(q, *variable, budget)
                .unwrap_or_else(|fault| fault.on("comparison"))
        }
        (
            Value::Quantity { magnitude: p, .. },
            Value::Quantity {
                magnitude: q,
                missing_unit_at,
            },
        ) => {
            let Domain::Numeric {
                tolerance,
                require_unit,
                ..
            } = domain
            else {
                unreachable!()
            };
            if *require_unit && let Some(position) = missing_unit_at {
                return Fault::new(
                    Status::Inconclusive,
                    "the submitted answer must state its unit",
                )
                .at(*position)
                .on("actual");
            }
            let Some(limit) = tolerance else {
                return if p == q {
                    Verdict::new(Status::Equivalent, "equal quantities in the declared unit")
                } else {
                    Verdict::new(
                        Status::NotEquivalent,
                        "quantities differ in the declared unit",
                    )
                };
            };
            match p.within(q, limit, budget) {
                Ok(true) => Verdict::new(Status::Equivalent, "within absolute tolerance"),
                Ok(false) => Verdict::new(Status::NotEquivalent, "outside absolute tolerance"),
                Err(fault) => fault.on("comparison"),
            }
        }
        (Value::SignedRoot(root), other) | (other, Value::SignedRoot(root)) => {
            if left.formal || right.formal {
                return Verdict::new(
                    Status::Inconclusive,
                    "a square-root proof requires closed real scalars",
                );
            }
            let proof = match other {
                Value::SignedRoot(q) => root.same_root(q, budget),
                Value::Constant(q) => root.matches_constant(q, budget),
                Value::Scalar(p) if p.0.len() <= 1 => {
                    let q = constant::Constant::rational(p.0.first().cloned().unwrap_or_default());
                    root.matches_constant(&q, budget)
                }
                _ => {
                    return Verdict::new(
                        Status::Inconclusive,
                        "expected a closed real scalar for a square root",
                    );
                }
            };
            match proof {
                Ok(true) => Verdict::new(Status::Equivalent, "same real sign and exact square"),
                Ok(false) => {
                    Verdict::new(Status::NotEquivalent, "real signs or exact squares differ")
                }
                Err(fault) => fault.on("comparison"),
            }
        }
        (Value::Constant(p), Value::Constant(q)) if p == q => Verdict::new(
            Status::Equivalent,
            if p.has_cube_root() {
                "identical real radical coefficients"
            } else if p.has_fourth_root() {
                "identical fourth-root coefficients"
            } else if p.has_pi() {
                "identical coefficients of powers of pi"
            } else {
                "identical square-root coefficients"
            },
        ),
        (Value::Constant(_), Value::Constant(_) | Value::Scalar(_))
        | (Value::Scalar(_), Value::Constant(_)) => {
            Verdict::new(Status::NotEquivalent, "exact scalar values differ")
        }
        (Value::Scalar(p), Value::Scalar(q)) if p != q => {
            let mut result = Verdict::new(Status::NotEquivalent, "polynomial coefficients differ");
            use num_traits::Zero;
            if let Domain::Math(variable, _) = domain
                && p.0.first().filter(|v| !v.is_zero()) != q.0.first().filter(|v| !v.is_zero())
            {
                result.witness = variable::at_zero(*variable);
            }
            result
        }
        (Value::ParameterRange(a, p), Value::ParameterRange(b, q)) if a == b && p == q => {
            Verdict::new(
                Status::Equivalent,
                "the same parameter has the same real solution set",
            )
        }
        (Value::ParameterRange(..), _) | (_, Value::ParameterRange(..)) => Verdict::new(
            Status::Inconclusive,
            "expected the same explicit parameter and range",
        ),
        (Value::OpenRange(p), Value::OpenRange(q)) if p == q => Verdict::new(
            Status::Equivalent,
            "identical open endpoints including infinity",
        ),
        (Value::OpenRange(_), _) | (_, Value::OpenRange(_)) => Verdict::new(
            Status::Inconclusive,
            "declare interval semantics to compare different unbounded forms",
        ),
        (Value::Predicate(_, Some(a)), Value::Predicate(_, Some(b))) if a != b => Verdict::new(
            Status::Inconclusive,
            "the ranges describe different variables",
        ),
        (Value::Predicate(p, _), Value::Predicate(q, _)) if p != q => {
            Verdict::new(Status::NotEquivalent, "real solution sets differ")
        }
        (Value::Scalar(_), Value::Scalar(_)) => {
            Verdict::new(Status::Equivalent, "identical polynomial coefficients")
        }
        (Value::Predicate(..), Value::Predicate(..)) => {
            Verdict::new(Status::Equivalent, "identical real solution sets")
        }
        (Value::Rational(p), Value::Rational(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "equal rational values")
            } else {
                Verdict::new(Status::NotEquivalent, "rational values differ")
            }
        }
        (Value::Ratio(p), Value::Ratio(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "same ordered proportions")
            } else {
                Verdict::new(Status::NotEquivalent, "ratio lengths or proportions differ")
            }
        }
        (Value::OrderedIntegers(_), _) | (_, Value::OrderedIntegers(_)) => Verdict::new(
            Status::Inconclusive,
            "expected a complete boxed integer list in the same order",
        ),
        (Value::WrittenParts(_), _) | (_, Value::WrittenParts(_)) => Verdict::new(
            Status::Inconclusive,
            "colon-separated terms require a ratio heading or a declared ratio type",
        ),
        (_, Value::SystemSolution(_, at)) => Fault::new(
            Status::Inconclusive,
            "submit a solved assignment for each field",
        )
        .at(*at)
        .on("actual"),
        (Value::NamedTuple(p), Value::NamedTuple(q)) if p == q => Verdict::new(
            Status::Equivalent,
            "the ordered field names and their exact values agree",
        ),
        (Value::NamedTuple(_), _) | (_, Value::NamedTuple(_)) => Verdict::new(
            Status::Inconclusive,
            "expected the same explicit binding of names to values",
        ),
        (Value::Assignments(p) | Value::SystemSolution(p, _), Value::Assignments(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "all declared fields have equal values")
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "at least one declared field has a different value",
                )
            }
        }
        (Value::NamedPoint(a, p), Value::NamedPoint(b, q)) if a == b && p.len() == q.len() => {
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "same point label and ordered coordinates",
                )
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "coordinates of the named point differ",
                )
            }
        }
        (Value::NamedPoint(..), _) | (_, Value::NamedPoint(..)) => Verdict::new(
            Status::Inconclusive,
            "expected the same point label and dimension",
        ),
        (Value::Tuple(p), Value::Tuple(q)) => {
            let automatic = matches!(domain, Domain::Math(_, AnswerType::Auto));
            if automatic {
                let cost: usize = p
                    .iter()
                    .zip(q)
                    .map(|(a, b)| 1 + a.0.len().min(b.0.len()))
                    .sum();
                if let Err(fault) = budget.charge(cost as u64) {
                    return fault.on("comparison");
                }
            }
            if p == q {
                Verdict::new(Status::Equivalent, "same ordered tuple")
            } else if automatic {
                Verdict::new(
                    Status::Inconclusive,
                    "declare tuple semantics to compare different ordered tuples",
                )
            } else {
                Verdict::new(Status::NotEquivalent, "tuple lengths or entries differ")
            }
        }
        (Value::Matrix(p), Value::Matrix(q)) => {
            if let Err(fault) = budget.charge(p.size().min(q.size()) as u64) {
                return fault.on("comparison");
            }
            if p == q {
                Verdict::new(
                    Status::Equivalent,
                    "same matrix dimensions and exact entries",
                )
            } else if matches!(domain, Domain::Matrix) {
                Verdict::new(Status::NotEquivalent, "matrix dimensions or entries differ")
            } else {
                Verdict::new(
                    Status::Inconclusive,
                    "declare matrix entrywise equality to reject a different matrix",
                )
            }
        }
        (Value::Matrix(_), _) | (_, Value::Matrix(_)) => {
            Verdict::new(Status::Inconclusive, "expected a matrix on both sides")
        }
        (Value::TupleSet(p), Value::TupleSet(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "same set of ordered tuples")
            } else {
                Verdict::new(
                    Status::NotEquivalent,
                    "sets contain different ordered tuples",
                )
            }
        }
        (Value::Set(p), Value::Set(q)) => {
            if p == q {
                Verdict::new(Status::Equivalent, "same finite set")
            } else {
                Verdict::new(Status::NotEquivalent, "finite sets have different members")
            }
        }
        (Value::Choice(a), Value::Choice(b)) if a == b => {
            Verdict::new(Status::Equivalent, "same option label")
        }
        (Value::Choice(_), Value::Choice(_)) => {
            Verdict::new(Status::NotEquivalent, "different option labels")
        }
        _ => Verdict::new(
            Status::Inconclusive,
            "a predicate and a scalar have different answer types",
        ),
    }
}

type CachedParse = Result<Arc<Parsed>, Arc<Verdict>>;

const MAX_CACHE_SIZE: usize = 64;

// Use the space of a string header for short keys. Each key owns
// its exact bytes, independently of the length of the evicted entry.
const INLINE_KEY_BYTES: usize = std::mem::size_of::<String>() - 2;
enum ReferenceKey {
    Inline {
        len: u8,
        bytes: [u8; INLINE_KEY_BYTES],
    },
    Long(Box<str>),
}
impl ReferenceKey {
    fn new(key: &str) -> Self {
        if key.len() > INLINE_KEY_BYTES {
            return Self::Long(key.into());
        }
        let mut bytes = [0; INLINE_KEY_BYTES];
        bytes[..key.len()].copy_from_slice(key.as_bytes());
        Self::Inline {
            len: key.len() as u8,
            bytes,
        }
    }

    fn matches(&self, key: &str) -> bool {
        match self {
            Self::Inline { len, bytes } => &bytes[..usize::from(*len)] == key.as_bytes(),
            Self::Long(text) => text.as_ref() == key,
        }
    }
}

// Keep a one-byte fingerprint beside each FIFO entry. These bytes
// can disprove a match, never establish one. Every hit still checks
// the complete original text, including case, whitespace and Unicode.
struct ReferenceCache {
    entries: VecDeque<(ReferenceKey, CachedParse)>,
    marks: [u8; MAX_CACHE_SIZE],
    revision: u64,
}

impl Default for ReferenceCache {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            marks: [0; MAX_CACHE_SIZE],
            revision: 0,
        }
    }
}

impl ReferenceCache {
    fn mark(key: &str) -> u8 {
        let bytes = key.as_bytes();
        let first = bytes.first().copied().unwrap_or(0);
        let last = bytes.last().copied().unwrap_or(0);
        let middle = bytes.get(bytes.len() / 2).copied().unwrap_or(0);
        first.rotate_left(4) ^ middle.rotate_left(2) ^ last ^ (bytes.len() as u8).wrapping_mul(37)
    }

    fn get(&self, key: &str) -> Option<&CachedParse> {
        let (newest, value) = self.entries.back()?;
        if newest.matches(key) {
            return Some(value);
        }
        let marks = &self.marks[..self.entries.len() - 1];
        let upper = memchr::memrchr(Self::mark(key), marks)?;
        let (text, value) = &self.entries[upper];
        if text.matches(key) {
            return Some(value);
        }
        // A collision falls back to at most one linear pass over earlier
        // entries, even if the entire cache shares the same mark.
        self.entries
            .range(..upper)
            .rev()
            .find(|(text, _)| text.matches(key))
            .map(|(_, v)| v)
    }

    fn insert(&mut self, key: &str, value: &CachedParse, revision: u64, capacity: usize) {
        // Only insertions since the miss can have added this key.
        // Once the counter saturates, fall back to a complete lookup.
        let recent = if self.revision == u64::MAX {
            self.entries.len()
        } else {
            (self.revision - revision).min(self.entries.len() as u64) as usize
        };
        if self
            .entries
            .iter()
            .rev()
            .take(recent)
            .any(|(text, _)| text.matches(key))
        {
            return;
        }
        self.revision = self.revision.saturating_add(1);
        if self.entries.len() == capacity {
            self.entries.pop_front();
            self.marks.copy_within(1..capacity, 0);
        }
        self.marks[self.entries.len()] = Self::mark(key);
        self.entries
            .push_back((ReferenceKey::new(key), value.clone()));
    }
}

struct Engine {
    config: Config,
    domain: Domain,
    references: Mutex<ReferenceCache>,
    pool: OnceLock<Result<ThreadPool, rayon::ThreadPoolBuildError>>,
    batch_slot: Mutex<()>,
}

#[derive(Clone)]
pub struct Verifier(Arc<Engine>);

#[derive(Clone)]
pub struct Prepared {
    verifier: Verifier,
    reference: Arc<Parsed>,
}

/// Maximum number of pairs submitted to a single batch.
pub const MAX_BATCH: usize = 4096;
/// Maximum number of alternative keys accepted for a Python or JSON Lines question.
pub const MAX_REFERENCES: usize = 64;
pub const MAX_BATCH_BYTES: usize = 8 * 1024 * 1024;
const MAX_WORKERS: usize = 16;

impl Default for Verifier {
    fn default() -> Self {
        Self::new(Config::default()).expect("valid defaults")
    }
}

impl Verifier {
    /// Construct a reusable grader from the declarations supplied by a question.
    pub fn with_rubric(config: Config, rubric: Rubric<'_>) -> Result<Self, &'static str> {
        Self::build(config, Domain::DEFAULT.with_options(rubric, None, None)?)
    }

    /// Require exactly the declared fields, each assigned an exact real scalar.
    /// Both operands may present the named values in any order.
    pub fn with_assignments(config: Config, fields: &str) -> Result<Self, &'static str> {
        Self::build(
            config,
            Domain::DEFAULT.with_options(Rubric::default(), Some(fields), None)?,
        )
    }

    /// Compare rational-coefficient polynomials in the declared independent real variables.
    pub fn with_variables(config: Config, names: &str) -> Result<Self, &'static str> {
        Self::build(
            config,
            Domain::Multivariate(Arc::new(multivariate::declarations(names)?)),
        )
    }

    pub fn new(config: Config) -> Result<Self, &'static str> {
        Self::with_variable(config, 'x')
    }

    /// Declare the single real variable shared by references and candidates.
    pub fn with_variable(config: Config, variable: char) -> Result<Self, &'static str> {
        Self::with_answer_type(config, variable, AnswerType::Auto)
    }

    /// Grade both operands under the declared mathematical type.
    ///
    /// `variable` names the real indeterminate used in interval predicates.
    /// Finite-set members and tuple entries must be constants.
    ///
    /// ```
    /// use verimath::{AnswerType, Config, Verifier};
    ///
    /// let point = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Tuple)?;
    /// assert_eq!(point.verify("(1,2)", "(2,1)").equivalent(), Some(false));
    /// let range = Verifier::with_answer_type(Config::default(), 't', AnswerType::Interval)?;
    /// assert_eq!(range.verify("(1,2)", "1<t<2").equivalent(), Some(true));
    /// let mix = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Ratio)?;
    /// assert_eq!(mix.verify("1:3:5", "2:6:10").equivalent(), Some(true));
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn with_answer_type(
        config: Config,
        variable: char,
        answer_type: AnswerType,
    ) -> Result<Self, &'static str> {
        Self::build(
            config,
            Domain::Math(Domain::validate_variable(variable)?, answer_type),
        )
    }

    /// Accept supported real constants whose absolute difference is at most the
    /// given nonnegative decimal. The reference, candidate and bound are exact.
    ///
    /// ```
    /// use verimath::{Config, Verifier};
    /// let grader = Verifier::with_absolute_tolerance(Config::default(), "0.01")?;
    /// assert_eq!(grader.verify("0.6956", "0.70").equivalent(), Some(true));
    /// assert_eq!(grader.verify("1", "1.01001").equivalent(), Some(false));
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn with_absolute_tolerance(config: Config, abs_tol: &str) -> Result<Self, &'static str> {
        Self::build(
            config,
            Domain::DEFAULT.numeric(None, Some(abs_tol), None, false)?,
        )
    }

    /// Grade quantities in the unit supplied by the question. Bare values and
    /// any absolute tolerance use that unit. Explicit units convert exactly.
    ///
    /// ```
    /// use verimath::{Config, Verifier};
    /// let duration = Verifier::with_unit(Config::default(), "min", None, true)?;
    /// assert_eq!(duration.verify("45", "3/4 h").equivalent(), Some(true));
    /// assert_eq!(duration.verify("45", "3/4").equivalent(), None);
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn with_unit(
        config: Config,
        unit: &str,
        abs_tol: Option<&str>,
        require_unit: bool,
    ) -> Result<Self, &'static str> {
        Self::build(
            config,
            Domain::DEFAULT.numeric(Some(unit), abs_tol, Some(require_unit), false)?,
        )
    }

    /// Accept exact mixed-number notation with an optional declared unit and absolute tolerance.
    ///
    /// ```
    /// use verimath::{Config, Verifier};
    /// let time = Verifier::with_mixed_number(Config::default(), Some("h"), None, true)?;
    /// assert_eq!(time.verify("1 3/4", "105 min").equivalent(), Some(true));
    /// # Ok::<(), &'static str>(())
    /// ```
    pub fn with_mixed_number(
        config: Config,
        unit: Option<&str>,
        abs_tol: Option<&str>,
        require_unit: bool,
    ) -> Result<Self, &'static str> {
        if unit.is_none() && abs_tol.is_none() && !require_unit {
            return Self::with_answer_type(config, 'x', AnswerType::MixedNumber);
        }
        Self::build(
            config,
            Domain::DEFAULT.numeric(unit, abs_tol, Some(require_unit), true)?,
        )
    }

    /// Grade one selection from the question's distinct uppercase ASCII labels.
    pub fn with_choices(config: Config, labels: &str) -> Result<Self, &'static str> {
        Self::build(config, Domain::choices(labels)?)
    }

    fn build(config: Config, domain: Domain) -> Result<Self, &'static str> {
        config.limits.validate()?;
        if let Domain::Numeric {
            tolerance: Some(t), ..
        } = &domain
            && t.bits() > config.limits.bits
        {
            return Err("abs_tol exceeds the configured coefficient bit limit");
        }
        if config.cache_size > MAX_CACHE_SIZE || !(1..=MAX_WORKERS).contains(&config.workers) {
            return Err("cache_size must be at most 64 and workers must be in 1..=16");
        }
        Ok(Self(Arc::new(Engine {
            config,
            domain,
            references: Mutex::default(),
            pool: OnceLock::new(),
            batch_slot: Mutex::new(()),
        })))
    }

    pub fn limits(&self) -> &Limits {
        &self.0.config.limits
    }

    /// Parse and retain a strict reference for repeated grading.
    /// An invalid reference returns its diagnostic as an error.
    pub fn prepare(&self, expected: &str) -> Result<Prepared, Verdict> {
        let reference = self.resolve_reference(expected, None)?;
        Ok(Prepared {
            verifier: self.clone(),
            reference,
        })
    }

    // A one-shot comparison borrows this verifier. Only a public
    // Prepared handle needs independent ownership of the engine.
    fn resolve_reference(
        &self,
        expected: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Arc<Parsed>, Verdict> {
        let config = &self.0.config;
        let mut b = Budget::new(&config.limits, cancel);
        if expected.len() > config.limits.input_bytes {
            return Err(Fault::limit("input byte limit exceeded").on("expected"));
        }
        let cache = || self.0.references.lock().unwrap_or_else(|e| e.into_inner());
        let mut revision = 0;
        let cached = if config.cache_size == 0 {
            None
        } else {
            let state = cache();
            revision = state.revision;
            state.get(expected).cloned()
        };
        let reference = match cached {
            Some(v) => v,
            None => {
                let value = parser::parse(
                    expected,
                    parser::Operand::Reference(config.extraction),
                    &self.0.domain,
                    &mut b,
                )
                .map(Arc::new)
                .map_err(|e| e.on("expected"));
                // Repeated generations share a reference. Only retain
                // deterministic syntax diagnostics. In particular never
                // cache cancellations, deadlines or resource failures.
                let value = match value {
                    Ok(v) => Ok(v),
                    Err(e)
                        if config.cache_size != 0
                            && matches!(
                                e.status,
                                Status::ParseFailure | Status::UnsupportedExpression
                            ) =>
                    {
                        Err(Arc::new(e))
                    }
                    Err(e) => return Err(e),
                };
                if config.cache_size != 0 {
                    cache().insert(expected, &value, revision, config.cache_size);
                }
                value
            }
        };
        b.charge(0).map_err(|e| e.on("expected"))?;
        reference.map_err(|e| (*e).clone())
    }

    pub fn verify(&self, expected: &str, actual: &str) -> Verdict {
        self.verify_inner(expected, actual, None)
    }

    pub fn verify_cancellable(&self, expected: &str, actual: &str, cancel: &AtomicBool) -> Verdict {
        self.verify_inner(expected, actual, Some(cancel))
    }

    fn verify_inner(&self, expected: &str, actual: &str, cancel: Option<&AtomicBool>) -> Verdict {
        match self.resolve_reference(expected, cancel) {
            Ok(p) => self.verify_value(&p, actual, cancel, None),
            Err(e) => e,
        }
    }

    /// Grade a pair and look for an exact distinguishing point on a solution-set mismatch.
    /// Optional evidence uses the remaining candidate budget after the decision.
    ///
    /// ```
    /// let (result, point) = verimath::Verifier::default().inspect("x < 2", "x <= 2");
    /// assert_eq!(result.equivalent(), Some(false));
    /// let point = point.unwrap();
    /// assert_eq!(point.value, "2");
    /// assert!(!point.in_expected && point.in_actual);
    /// ```
    pub fn inspect(&self, expected: &str, actual: &str) -> (Verdict, Option<MembershipWitness>) {
        match self.prepare(expected) {
            Ok(prepared) => prepared.inspect(actual),
            Err(verdict) => (verdict, None),
        }
    }

    fn parse_candidate<'a>(
        &self,
        actual: &'a str,
        budget: &mut Budget<'_>,
    ) -> Result<(Parsed, parser::CandidateContext<'a>), Fault> {
        let mut context = parser::CandidateContext {
            label: None,
            scalar: None,
            standalone_math: self.0.config.extraction == Extraction::Strict,
        };
        let value = parser::parse(
            actual,
            parser::Operand::Candidate(self.0.config.extraction, &mut context),
            &self.0.domain,
            budget,
        )?;
        Ok((value, context))
    }

    /// Grade one submission against prepared alternatives from this verifier.
    /// Returns the zero-based index of the first match or operational failure.
    /// Otherwise the first undecided verdict takes precedence over a mismatch.
    /// Each comparison has the same remaining work allowance after parsing.
    ///
    /// ~~~
    /// let grader = verimath::Verifier::default();
    /// let keys = [grader.prepare("22")?, grader.prepare("94")?];
    /// let (index, verdict) = grader.verify_prepared_any(&keys, "47 * 2")?;
    /// assert_eq!((index, verdict.equivalent()), (1, Some(true)));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ~~~
    pub fn verify_prepared_any(
        &self,
        references: &[Prepared],
        actual: &str,
    ) -> Result<(usize, Verdict), &'static str> {
        if references.is_empty() {
            return Err("VeriMath requires at least one reference answer");
        }
        if references
            .iter()
            .any(|r| !Arc::ptr_eq(&self.0, &r.verifier.0))
        {
            return Err("all references must have been prepared by this verifier");
        }
        let mut budget = Budget::new(self.limits(), None);
        let (value, mut context) = match self.parse_candidate(actual, &mut budget) {
            Ok(value) => value,
            Err(fault) => return Ok((0, fault.on("actual"))),
        };
        // Alternatives share one candidate. Confirm its optional binding
        // once and debit the same elapsed time to every comparison.
        if let Err(e) = context.confirm_label(&self.0.domain, &mut budget) {
            return Ok((0, e.on("actual")));
        }
        let comparison_budget = budget.comparison_budgets();
        let mut fallback: Option<(usize, Verdict)> = None;
        for (index, reference) in references.iter().enumerate() {
            let result = self
                .compare_candidate(
                    &reference.reference,
                    &value,
                    context,
                    &mut comparison_budget(),
                )
                .unwrap_or_else(|e| e.on("actual"));
            match result.status {
                Status::NotEquivalent => {
                    fallback.get_or_insert((index, result));
                }
                Status::Inconclusive | Status::ParseFailure | Status::UnsupportedExpression => {
                    if fallback
                        .as_ref()
                        .is_none_or(|(_, r)| r.equivalent() == Some(false))
                    {
                        fallback = Some((index, result));
                    }
                }
                _ => return Ok((index, result)),
            }
        }
        Ok(fallback.expect("nonempty reference list"))
    }

    /// Grade a batch in input order. Each admitted pair receives its own verdict.
    /// A batch that exceeds the input limits or cannot be admitted returns an error.
    pub fn verify_batch(&self, pairs: &[(&str, &str)]) -> Result<Vec<Verdict>, Verdict> {
        if pairs.len() > MAX_BATCH {
            return Err(Fault::limit("batch exceeds 4096 pairs").on("batch"));
        }
        let mut bytes = 0usize;
        for (expected, actual) in pairs {
            bytes = bytes
                .saturating_add(expected.len())
                .saturating_add(actual.len());
            if bytes > MAX_BATCH_BYTES {
                return Err(Fault::limit("batch exceeds 8 MiB of input").on("batch"));
            }
        }
        let _slot =
            self.0.batch_slot.try_lock().map_err(|_| {
                Fault::limit("another batch is active on this verifier").on("batch")
            })?;
        if self.0.config.workers == 1 || pairs.len() < 2 {
            return Ok(pairs.iter().map(|&(a, b)| self.verify(a, b)).collect());
        }
        let pool = self
            .0
            .pool
            .get_or_init(|| {
                ThreadPoolBuilder::new()
                    .num_threads(self.0.config.workers)
                    .build()
            })
            .as_ref()
            .map_err(|_| {
                Verdict::new(
                    Status::InternalExecutionFailure,
                    "could not initialize batch worker pool",
                )
            })?;
        Ok(pool.install(|| pairs.par_iter().map(|&(a, b)| self.verify(a, b)).collect()))
    }
}

impl Prepared {
    pub fn limits(&self) -> &Limits {
        self.verifier.limits()
    }

    /// Compare independently prepared answers under the same exact semantics.
    pub fn compare(&self, actual: &Prepared) -> Verdict {
        let domain = &self.verifier.0.domain;
        if domain != &actual.verifier.0.domain {
            return Verdict::new(
                Status::Inconclusive,
                "prepared answers use different grading domains",
            );
        }
        let mut b = Budget::new(self.limits(), None);
        let cost = |value: &Value| match value {
            Value::Constant(r) => r.0.len(),
            Value::SignedRoot(r) => r.size(),
            Value::Choice(_) | Value::Binary(..) | Value::Rational(_) => 1,
            Value::IndexedPower(..) => 3,
            Value::Ratio(parts) | Value::WrittenParts(parts) | Value::OrderedIntegers(parts) => {
                parts.len()
            }
            Value::Quantity { magnitude, .. }
            | Value::Percentage(magnitude)
            | Value::Measurement(_, magnitude) => magnitude.size(),
            Value::Scalar(p)
            | Value::NamedPolynomial(_, p)
            | Value::LinearFactorization(p, _)
            | Value::PowerBase(p)
            | Value::Definition(_, p) => p.0.len(),
            Value::Log(p) => p.size(),
            Value::InferredRoot(p) => p.size(),
            Value::Angle(a) => a.size(),
            Value::Periodic(p) => p.size(),
            Value::Matrix(m) => m.size(),
            Value::Complex(z) => z.re.0.len() + z.im.0.len(),
            Value::Multivariate(p) => p.len(),
            Value::Waves(w) => w.size(),
            Value::BaseExp(w) => w.size(),
            Value::Symbolic(_, p) => p.size(),
            Value::MultivariateEquation(e, _) => e.residual.len(),
            Value::Function(f)
            | Value::InferredFunction(f)
            | Value::Exponential(f)
            | Value::RationalDefinition(_, f) => f.size(),
            Value::ImplicitPredicate(p) | Value::NamedImplicitPredicate(p) => p.size(),
            Value::Predicate(s, _)
            | Value::OpenRange(s)
            | Value::ParameterRange(_, s)
            | Value::NamedPredicate(_, _, s) => s.size(),
            Value::NamedTuple(v) => v.iter().map(|(_, r)| 1 + r.0.len()).sum(),
            Value::NamedPoint(_, v)
            | Value::Tuple(v)
            | Value::Assignments(v)
            | Value::SystemSolution(v, _) => v.iter().map(|r| 1 + r.0.len()).sum(),
            Value::Set(v) => v.iter().map(|r| 1 + r.0.len()).sum(),
            Value::TupleSet(v) => v
                .iter()
                .map(|t| 1 + t.iter().map(|c| 1 + c.0.len()).sum::<usize>())
                .sum(),
        };
        let result = b
            .charge(1 + cost(&self.reference.value).min(cost(&actual.reference.value)) as u64)
            .and_then(|()| {
                let verdict = compare(&self.reference, &actual.reference, domain, &mut b);
                b.charge(0)?;
                Ok(verdict)
            });
        result.unwrap_or_else(|e| e.on("comparison"))
    }
    pub fn verify(&self, actual: &str) -> Verdict {
        self.verifier
            .verify_value(&self.reference, actual, None, None)
    }
    /// Inspect a candidate with this prepared reference and extraction policy.
    pub fn inspect(&self, actual: &str) -> (Verdict, Option<MembershipWitness>) {
        let mut witness = None;
        let verdict = self
            .verifier
            .verify_value(&self.reference, actual, None, Some(&mut witness));
        (verdict, witness)
    }
}

impl Verifier {
    fn verify_value(
        &self,
        expected: &Parsed,
        actual: &str,
        cancel: Option<&AtomicBool>,
        witness: Option<&mut Option<MembershipWitness>>,
    ) -> Verdict {
        let mut b = Budget::new(self.limits(), cancel);
        let domain = &self.0.domain;
        let result = self
            .parse_candidate(actual, &mut b)
            .and_then(|(value, context)| {
                let verdict = self.compare_candidate(expected, &value, context, &mut b)?;
                if verdict.status == Status::NotEquivalent
                    && let Some(slot) = witness
                    && let (
                        Value::Predicate(reference, _),
                        Value::Predicate(candidate, _),
                        Domain::Math(variable, _),
                    ) = (&expected.value, &value.value, domain)
                    && let Ok(point) = reference.distinguish(candidate, *variable, &mut b)
                    && b.charge(0).is_ok()
                {
                    *slot = point;
                }
                Ok(verdict)
            });
        result.unwrap_or_else(|e| e.on("actual"))
    }

    fn compare_candidate(
        &self,
        expected: &Parsed,
        actual: &Parsed,
        mut context: parser::CandidateContext<'_>,
        budget: &mut Budget<'_>,
    ) -> Result<Verdict, Fault> {
        let (reference, value) = (&expected.value, &actual.value);
        let label = context.label;
        if !context.standalone_math
            && matches!(reference, Value::NamedPredicate(..))
            && matches!(value, Value::NamedTuple(_))
        {
            budget.charge(0)?;
            return Ok(Verdict::new(
                Status::Inconclusive,
                "expected a standalone parameter assignment",
            ));
        }
        if !context.standalone_math
            && matches!(reference, Value::InferredFunction(_))
            && matches!(value, Value::Scalar(q) if q.0.len() > 1)
        {
            budget.charge(0)?;
            return Ok(Verdict::new(
                Status::Inconclusive,
                "expected a standalone polynomial without hidden domain restrictions",
            ));
        }
        if let (Value::OrderedIntegers(expected), Value::OrderedIntegers(actual)) =
            (reference, value)
            && expected == actual
        {
            budget.charge(actual.len() as u64)?;
            return Ok(Verdict::new(
                Status::Equivalent,
                "every boxed integer agrees in order",
            ));
        }
        if let (Value::WrittenParts(expected), Value::WrittenParts(actual)) = (reference, value) {
            budget.charge(0)?;
            return Ok(if expected == actual {
                Verdict::new(
                    Status::Equivalent,
                    "identical ordered terms in an explicit ratio",
                )
            } else {
                Verdict::new(
                    Status::Inconclusive,
                    "declare the ratio type to compare proportions",
                )
            });
        }
        if let Value::ParameterRange(name, expected) = reference
            && Some(*name) == label
            && let Value::Predicate(actual, _) | Value::OpenRange(actual) = value
            && expected == actual
        {
            budget.charge(0)?;
            return Ok(Verdict::new(
                Status::Equivalent,
                "the parameter and its boxed range agree",
            ));
        }
        // A submitted name can establish an assignment only after
        // confirming its independent history. A numeric comparison
        // makes no assertion about that optional name.
        if let Value::NamedTuple(fields) = reference
            && let [(name, expected)] = fields.as_slice()
            && let Some(label) = context.confirm_label(&self.0.domain, budget)?
            && *name == label
        {
            budget.charge(1)?;
            let equal = match value {
                Value::Scalar(p) if p.0.len() <= 1 => expected
                    .clone()
                    .into_rational()
                    .is_ok_and(|q| q == p.0.first().cloned().unwrap_or_default()),
                Value::Constant(c) => c == expected,
                _ => false,
            };
            if equal {
                budget.charge(0)?;
                return Ok(Verdict::new(
                    Status::Equivalent,
                    "the parameter and its exact value agree",
                ));
            }
        }
        let verdict = compare(expected, actual, &self.0.domain, budget);
        budget.charge(0)?;
        Ok(verdict)
    }
}

pub fn default_verifier() -> &'static Verifier {
    static DEFAULT: OnceLock<Verifier> = OnceLock::new();
    DEFAULT.get_or_init(Verifier::default)
}

pub fn verify(expected: &str, actual: &str) -> Verdict {
    default_verifier().verify(expected, actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_reaches_cached_references() {
        let v = Verifier::default();
        v.prepare("1").unwrap();
        assert_eq!(
            v.verify_cancellable("1", "1", &AtomicBool::new(true))
                .status,
            Status::Cancelled
        );
    }

    #[test]
    fn direct_and_retained_answers_share_diagnostics_after_eviction() {
        for cache_size in [0, 1, MAX_CACHE_SIZE] {
            let engine = Verifier::new(Config {
                cache_size,
                extraction: Extraction::Completion,
                ..Config::default()
            })
            .unwrap();
            let key = "1/2";
            let saved = engine.prepare(key).unwrap();
            let inputs = [
                r"\boxed{0.5}",
                r"\boxed{1}",
                "π\nFinal answer: 1/0",
                r"\boxed{",
            ];
            let decisions = inputs.map(|text| engine.verify(key, text));
            assert_eq!(decisions[0].equivalent(), Some(true));
            assert_eq!(decisions[1].equivalent(), Some(false));
            assert_eq!(decisions[2].side, Some("actual"));
            for n in 0..=MAX_CACHE_SIZE {
                engine.verify(&n.to_string(), "Final answer: 0");
            }
            drop(engine);
            for (text, decision) in inputs.into_iter().zip(decisions) {
                assert_eq!(saved.verify(text), decision);
                assert_eq!(saved.inspect(text).0, decision);
            }
        }
    }

    #[test]
    fn cached_diagnostics_respect_cancellation_and_capacity() {
        let v = Verifier::new(Config {
            cache_size: 1,
            ..Config::default()
        })
        .unwrap();
        let unsupported = v.verify("x/x", "1");
        assert_eq!(unsupported.status, Status::UnsupportedExpression);
        assert_eq!(v.verify("x/x", "2"), unsupported);
        assert_eq!(
            v.verify_cancellable("x/x", "1", &AtomicBool::new(true))
                .status,
            Status::Cancelled
        );
        assert_eq!(v.verify("x/x", "1"), unsupported);
        let too_large = "9".repeat(4096);
        assert_eq!(
            v.verify(&too_large, "1").status,
            Status::ResourceLimitExceeded
        );
        let entries = &v.0.references.lock().unwrap().entries;
        assert_eq!(entries.len(), 1);
        assert!(entries[0].0.matches("x/x"));
        assert!(entries[0].1.is_err());
    }

    #[test]
    fn reference_keys_preserve_utf8_and_embedded_zeros_at_the_inline_boundary() {
        let edge = " ".repeat(INLINE_KEY_BYTES - 'π'.len_utf8()) + "π";
        let cases = [
            "",
            "\0",
            "π",
            "π\0",
            "∅",
            &edge,
            &format!("{edge}\0"),
            &format!("{edge}π"),
        ];
        for input in cases {
            let saved = ReferenceKey::new(input);
            assert_eq!(
                matches!(saved, ReferenceKey::Inline { .. }),
                input.len() <= INLINE_KEY_BYTES
            );
            for query in cases {
                assert_eq!(saved.matches(query), input == query);
            }
        }
    }

    #[test]
    fn cache_collisions_preserve_the_complete_key_and_fifo_order() {
        let v = Verifier::new(Config {
            cache_size: 3,
            ..Config::default()
        })
        .unwrap();
        // The sampled bytes match even though the complete inputs differ.
        let keys = ["10000", "12000", "1+000", "13000"];
        for key in keys {
            assert_eq!(ReferenceCache::mark(key), ReferenceCache::mark(keys[0]));
        }
        for key in &keys[..3] {
            v.prepare(key).unwrap();
        }
        assert_eq!(v.verify(keys[0], "10000").equivalent(), Some(true));
        assert_eq!(v.verify(keys[1], "10000").equivalent(), Some(false));
        assert_eq!(v.verify(keys[2], "1").equivalent(), Some(true));
        v.prepare(keys[3]).unwrap();
        let state = v.0.references.lock().unwrap();
        assert!(state.get(keys[0]).is_none());
        for (i, key) in keys[1..].iter().enumerate() {
            assert!(state.entries[i].0.matches(key));
            assert!(state.get(key).is_some());
        }
    }

    #[test]
    fn delayed_reference_insert_rechecks_races_and_saturation() {
        let v = Verifier::default();
        let a = Ok(v.prepare("1").unwrap().reference);
        let b = Ok(v.prepare("2").unwrap().reference);
        let mut state = ReferenceCache::default();
        for revision in [0, u64::MAX - 1] {
            state.revision = revision;
            state.entries.clear();
            state.insert("1", &a, revision, 2);
            state.insert("2", &b, state.revision, 2);
            state.insert("1", &a, revision, 2);
            assert_eq!(state.entries.len(), 2);
            assert!(state.entries[0].0.matches("1"));
            assert!(state.entries[1].0.matches("2"));
        }
    }

    #[test]
    fn alternatives_require_keys_from_the_same_verifier() {
        let verifier = Verifier::default();
        let cloned = verifier.clone();
        let key = cloned.prepare("1").unwrap();
        let other = Verifier::default().prepare("2").unwrap();
        assert!(verifier.verify_prepared_any(&[], "1").is_err());
        assert_eq!(
            verifier.verify_prepared_any(std::slice::from_ref(&key), "1"),
            Ok((0, key.verify("1")))
        );
        assert!(verifier.verify_prepared_any(&[key, other], "1").is_err());
    }

    #[test]
    fn cache_evicts_only_its_own_reference() {
        let v = Verifier::new(Config {
            cache_size: 1,
            ..Config::default()
        })
        .unwrap();
        let first = v.prepare("x").unwrap();
        v.prepare("3").unwrap();
        assert_eq!(v.0.references.lock().unwrap().entries.len(), 1);
        assert_eq!(first.verify("x+0").status, Status::Equivalent);
    }
}
