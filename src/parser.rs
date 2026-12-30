pub(crate) mod affine;
mod base_exp;
pub(crate) mod binary;
mod calculus;
mod collection;
mod conic;
pub(crate) mod definition;
mod dimensional;
mod factorization;
mod grouped_constant;
mod line_claims;
mod linear_system;
mod literal;
mod logarithm;
mod logic;
pub(crate) mod matrix;
mod named_tuple;
mod open_range;
mod parameter_range;
mod percentage;
pub(crate) mod periodic;
mod point;
pub(crate) mod power;
mod real_set;
mod substitution;
pub(crate) mod symbolic;
mod vector;

use crate::algebra::{Poly, Q, binomial, checked, decimal, factorial};
use crate::choice;
use crate::constant::Constant;
use crate::extraction::{AnswerSource, extract};
use crate::relation::{Conjunction, Connective, IntervalUnion, Op, Point, Solution};
use crate::term::{Arithmetic, Term};
use crate::tolerance::Magnitude;
use crate::trig::Function;
use crate::{AnswerType, Budget, Domain, Extraction, Fault, Status, Value};
use num_traits::{One, Zero};

const TEX_INFIX: &[(&str, Kind<'static>)] = &[
    (r"\cdot", Kind::Mul),
    (r"\times", Kind::Mul),
    (r"\le", Kind::Relation(Op::Le)),
    (r"\leq", Kind::Relation(Op::Le)),
    (r"\leqslant", Kind::Relation(Op::Le)),
    (r"\ge", Kind::Relation(Op::Ge)),
    (r"\geq", Kind::Relation(Op::Ge)),
    (r"\geqslant", Kind::Relation(Op::Ge)),
    (r"\ne", Kind::Relation(Op::Ne)),
    (r"\neq", Kind::Relation(Op::Ne)),
    (r"\cup", Kind::Union),
    (r"\in", Kind::In),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind<'a> {
    Number(&'a str),
    Field(usize),
    PointName(char),
    Boxed,
    And,
    InlineOpen,
    InlineClose,
    DollarOpen,
    DollarClose,
    DegreeNumber(&'a str),
    Trig(Function),
    InverseTrig(Function),
    Ln,
    Log,
    Exp,
    Euler,
    Subscript,
    Variable(char),
    Indeterminate(usize),
    Call(Builtin),
    Imaginary,
    MatrixOpen(u8),
    MatrixClose(u8),
    MatrixTranspose,
    MatrixRow,
    MatrixColumn,
    Conjugate,
    TexConjugate,
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    Factorial,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Semicolon,
    Colon,
    EscapedLeftBrace,
    EscapedRightBrace,
    EmptySet,
    LeftSize,
    RightSize,
    In,
    NotIn,
    Union,
    Intersection,
    SuchThat,
    Integers,
    Reals,
    BothSigns,
    Difference,
    Infinity,
    LBrace,
    RBrace,
    Frac,
    Binom,
    Root(u32),
    TexRoot,
    Pi,
    Abs,
    Bar,
    LVert,
    RVert,
    LeftBar,
    RightBar,
    Relation(Op),
    Join(Connective),
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Builtin {
    Differentiate,
    Integrate,
    Substitute,
    Limit,
    Taylor,
    Coefficient,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    kind: Kind<'a>,
    offset: usize,
}

fn field_position(tokens: &[Token<'_>]) -> bool {
    use Kind::*;
    // A complete field can start inside a box. In x=\boxed{...} the
    // preceding '=' instead puts us in the scalar expression grammar.
    let prefix = match tokens {
        [
            before @ ..,
            Token { kind: Boxed, .. },
            Token { kind: LBrace, .. },
        ] => before,
        _ => tokens,
    };
    matches!(
        prefix.last().map(|t| t.kind),
        None | Some(Comma | Semicolon | And | InlineOpen | DollarOpen)
    )
}

fn coordinate_domain(spatial: bool) -> &'static Domain {
    static XY: std::sync::OnceLock<Domain> = std::sync::OnceLock::new();
    static XYZ: std::sync::OnceLock<Domain> = std::sync::OnceLock::new();
    let (cache, names) = if spatial {
        (&XYZ, "x,y,z")
    } else {
        (&XY, "x,y")
    };
    cache.get_or_init(|| {
        Domain::Multivariate(std::sync::Arc::new(
            crate::multivariate::declarations(names).expect("valid coordinate names"),
        ))
    })
}

pub(crate) fn crosses_line(text: &str) -> bool {
    text.contains([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ])
}

fn lex<'a>(
    s: &'a str,
    offset: usize,
    variable: Option<char>,
    answer_type: AnswerType,
    domain: &Domain,
    b: &mut Budget,
) -> Result<Vec<Token<'a>>, Fault> {
    lex_expression(s, offset, variable, answer_type, domain, false, b)
}

fn lex_expression<'a>(
    mut s: &'a str,
    mut offset: usize,
    variable: Option<char>,
    answer_type: AnswerType,
    domain: &Domain,
    exponential: bool,
    b: &mut Budget,
) -> Result<Vec<Token<'a>>, Fault> {
    use Kind::*;
    let fields = if let Domain::Assignments(f) = domain {
        Some(f.as_ref())
    } else {
        None
    };
    let variable = variable.filter(|_| {
        !matches!(
            answer_type,
            AnswerType::Count | AnswerType::Tuple | AnswerType::Ratio | AnswerType::MixedNumber
        )
    });
    let polynomial_names = match domain {
        Domain::Multivariate(names) => Some(names),
        _ => None,
    };
    let complex = matches!(domain, Domain::Complex);
    let real_predicates = matches!(
        domain,
        Domain::Math(_, AnswerType::Auto | AnswerType::Interval)
    );
    let typed_sets = matches!(domain, Domain::Math(_, AnswerType::Interval));
    let periodic = matches!(domain, Domain::Periodic(_));
    let tuple_set = matches!(domain, Domain::TupleSet);
    let inline_members = fields.is_some() || tuple_set;
    let greek = variable.and_then(crate::variable::greek);
    let mut tokens: Vec<Token<'a>> = Vec::new();
    // Keep the constant-only exp(n) grammar (rational functions of e)
    // intact. A free generator or trig call selects the polynomial-phase algebra.
    let mut automatic_exp = None;
    let mut dollar_open = false;
    while !s.is_empty() {
        let trimmed = s.trim_start();
        offset += s.len() - trimmed.len();
        s = trimmed;
        if s.is_empty() {
            break;
        }
        if tokens.len() >= b.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded").at(offset));
        }
        b.charge(1)?;
        let bytes = s.as_bytes();
        let (kind, len) = match bytes[0] {
            b'\\'
                if matches!(domain, Domain::Matrix)
                    && let Some(token) = matrix::delimiter(s) =>
            {
                token
            }
            b'&' if matches!(domain, Domain::Matrix) => (MatrixColumn, 1),
            b'\\'
                if fields.is_some()
                    && tokens.last().is_some_and(|t| t.kind == RBrace)
                    && let Some(rest) = s.strip_prefix(r"\text{")
                    && let Some((word, after)) = rest.split_once('}')
                    && word.trim() == "and" =>
            {
                (And, s.len() - after.len())
            }
            b'\\' if inline_members && s.starts_with(r"\(") => (InlineOpen, 2),
            b'\\' if inline_members && s.starts_with(r"\)") => (InlineClose, 2),
            b'$' if inline_members => {
                dollar_open = !dollar_open;
                (if dollar_open { DollarOpen } else { DollarClose }, 1)
            }
            b'\\'
                if (periodic
                    || tuple_set
                    || fields.is_some() && tokens.last().is_some_and(|t| t.kind == RBrace))
                    && let Some(space) =
                        [r"\quad", r"\qquad", r"\,", r"\;"].into_iter().find(|sp| {
                            s.strip_prefix(sp).is_some_and(|tail| {
                                !sp.ends_with("quad")
                                    || !tail.starts_with(|c: char| c.is_ascii_alphabetic())
                            })
                        }) =>
            {
                s = &s[space.len()..];
                offset += space.len();
                continue;
            }
            _ if fields.is_some() && !s.starts_with(r"\boxed{") && field_position(&tokens) => {
                let c = s.chars().next().expect("nonempty input");
                let len = if c == '\\' {
                    1 + bytes[1..]
                        .iter()
                        .take_while(|b| b.is_ascii_alphabetic())
                        .count()
                } else if c.is_ascii_alphabetic() {
                    bytes
                        .iter()
                        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                        .count()
                } else {
                    c.len_utf8()
                };
                let name = &s[..len];
                if matches!(name, r"\quad" | r"\qquad") {
                    s = &s[len..];
                    offset += len;
                    continue;
                }
                if name == "and"
                    && tokens.last().is_some_and(|t| t.kind == Comma)
                    && !s[len..].trim_start().starts_with('=')
                {
                    (And, len)
                } else {
                    let index = fields.and_then(|f| f.lookup(name)).ok_or_else(|| {
                        Fault::unsupported("expected a declared assignment field").at(offset)
                    })?;
                    (Field(index), len)
                }
            }
            b'0'..=b'9' | b'.' => {
                let whole = bytes.iter().take_while(|c| c.is_ascii_digit()).count();
                let mut len = whole;
                if bytes.get(whole) == Some(&b'.') {
                    let places = bytes[whole + 1..]
                        .iter()
                        .take_while(|c| c.is_ascii_digit())
                        .count();
                    if places == 0 {
                        return Err(
                            Fault::parse("expected digits after decimal point").at(offset + whole)
                        );
                    }
                    len += 1 + places;
                }
                let digits = &s[..len];
                // A marked literal belongs to a function argument. Keep the
                // standalone angle and physical-unit grammars independent.
                let rest = &s[len..];
                let mark = if rest.starts_with('°') {
                    "°"
                } else if rest.starts_with(r"^{\circ}") {
                    r"^{\circ}"
                } else if rest
                    .strip_prefix(r"^\circ")
                    .is_some_and(|s| !s.starts_with(|c: char| c.is_ascii_alphabetic()))
                {
                    r"^\circ"
                } else {
                    ""
                };
                if !mark.is_empty() && starts_angle_literal(&tokens) {
                    (DegreeNumber(digits), len + mark.len())
                } else {
                    (Number(digits), len)
                }
            }
            b'\\'
                if bytes.get(1) == Some(&b'{')
                    && (answer_type == AnswerType::Set
                        || periodic
                        || tuple_set
                        || real_set::universe(&tokens)
                        || typed_sets && real_set::membership(&tokens)) =>
            {
                (EscapedLeftBrace, 2)
            }
            b'\\'
                if bytes.get(1) == Some(&b'}')
                    && (answer_type == AnswerType::Set
                        || periodic
                        || tuple_set
                        || real_set::universe(&tokens)
                        || typed_sets && real_set::membership(&tokens)) =>
            {
                (EscapedRightBrace, 2)
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'\\' => {
                let start = usize::from(bytes[0] == b'\\');
                let mut len = start
                    + bytes[start..]
                        .iter()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .count();
                (
                    match &s[..len] {
                        "Z" if periodic => Integers,
                        r"\mathbb"
                            if real_predicates
                                && real_set::can_start_universe(&tokens)
                                && let Some(n) = real_set::blackboard(&s[len..]) =>
                        {
                            len += n;
                            Reals
                        }
                        r"\notin" if typed_sets && real_set::subject(&tokens) => NotIn,
                        r"\pm" if real_predicates && real_set::can_start_pair(&tokens) => BothSigns,
                        r"\mathbb" if periodic && s[len..].starts_with("{Z}") => {
                            len += 3;
                            Integers
                        }
                        r"\inZ" if periodic => {
                            len = 3;
                            In
                        }
                        name if periodic
                            && name.len() == 1
                            && name.as_bytes()[0].is_ascii_lowercase() =>
                        {
                            Variable(name.as_bytes()[0] as char)
                        }
                        "and" if tuple_set => And,
                        "T" | r"\top"
                            if matches!(domain, Domain::Matrix)
                                && matches!(
                                    tokens.as_slice(),
                                    [.., Token { kind: Pow, .. }]
                                        | [
                                            ..,
                                            Token { kind: Pow, .. },
                                            Token {
                                                kind: LBrace | LParen,
                                                ..
                                            },
                                        ]
                                ) =>
                        {
                            MatrixTranspose
                        }
                        name if answer_type == AnswerType::Tuple
                            && name.len() == 1
                            && bytes[0].is_ascii_uppercase() =>
                        {
                            PointName(bytes[0] as char)
                        }
                        r"\text" if tuple_set => {
                            let body = s[len..].strip_prefix('{').and_then(|v| v.split_once('}'));
                            let Some((_, tail)) = body.filter(|(v, _)| v.trim() == "and") else {
                                return Err(Fault::unsupported(
                                    "only a final and is supported in a tuple list",
                                )
                                .at(offset));
                            };
                            len = s.len() - tail.len();
                            And
                        }
                        "exp" | r"\exp" if exponential || polynomial_names.is_some() => Exp,
                        "exp" | r"\exp" if matches!(domain, Domain::Math(_, AnswerType::Auto)) => {
                            automatic_exp.get_or_insert(offset);
                            Exp
                        }
                        "i" if complex => Imaginary,
                        r"\mathrm" if complex && s[len..].starts_with("{i}") => {
                            len += 3;
                            Imaginary
                        }
                        "conj" if complex => Conjugate,
                        r"\overline" | r"\bar" if complex => TexConjugate,
                        name if let Some(index) =
                            polynomial_names.and_then(|names| names.lookup(name)) =>
                        {
                            Indeterminate(index)
                        }
                        "limit" | "taylor" | "coeff"
                            if matches!(
                                domain,
                                Domain::Math(_, AnswerType::Auto)
                                    | Domain::Multivariate(_)
                                    | Domain::RationalFunction(_)
                            ) =>
                        {
                            Call(match &s[..len] {
                                "limit" => Builtin::Limit,
                                "coeff" => Builtin::Coefficient,
                                _ => Builtin::Taylor,
                            })
                        }
                        "diff" | "integrate" | "subs"
                            if matches!(
                                domain,
                                Domain::Math(_, AnswerType::Auto)
                                    | Domain::Multivariate(_)
                                    | Domain::RationalFunction(_)
                            ) =>
                        {
                            Call(match &s[..len] {
                                "diff" => Builtin::Differentiate,
                                "subs" => Builtin::Substitute,
                                _ => Builtin::Integrate,
                            })
                        }
                        _ if len == 1 && variable == Some(bytes[0] as char) => {
                            Variable(bytes[0] as char)
                        }
                        name if greek.as_ref().is_some_and(|g| name == g.command) => {
                            Variable(variable.expect("declared Greek variable"))
                        }
                        r"\emptyset" | r"\varnothing"
                            if periodic
                                || tuple_set
                                || real_set::universe(&tokens)
                                || matches!(
                                    answer_type,
                                    AnswerType::Set | AnswerType::Interval
                                ) =>
                        {
                            EmptySet
                        }
                        r"\quad" | r"\qquad"
                            if matches!(domain, Domain::RationalFunction(_))
                                && matches!(
                                    tokens.last().map(|t| t.kind),
                                    Some(Comma | Semicolon)
                                ) =>
                        {
                            s = &s[len..];
                            offset += len;
                            continue;
                        }
                        r"\colon" if answer_type == AnswerType::Ratio => Colon,
                        "in" => In,
                        "inf" | r"\infty" => Infinity,
                        "abs" => Abs,
                        r"\boxed" if inline_members && s[len..].starts_with('{') => Boxed,
                        "and" if fields.is_some() => And,
                        "ln" | r"\ln"
                            if matches!(
                                domain,
                                Domain::Math(_, AnswerType::Auto) | Domain::RationalFunction(_)
                            ) =>
                        {
                            Ln
                        }
                        "log" | r"\log" if matches!(domain, Domain::Math(_, AnswerType::Auto)) => {
                            Log
                        }
                        "arcsin" | "asin" | r"\arcsin" => InverseTrig(Function::Sin),
                        "arccos" | "acos" | r"\arccos" => InverseTrig(Function::Cos),
                        "arctan" | "atan" | "arctg" | r"\arctan" | r"\arctg" => {
                            InverseTrig(Function::Tan)
                        }
                        r"\operatorname"
                            if let Some(name) = ["{arctan}", "{arctg}", "{atan}"]
                                .into_iter()
                                .find(|name| s[len..].starts_with(name)) =>
                        {
                            len += name.len();
                            InverseTrig(Function::Tan)
                        }
                        "sin" | r"\sin" => Trig(Function::Sin),
                        "cos" | r"\cos" => Trig(Function::Cos),
                        "tan" | r"\tan" => Trig(Function::Tan),
                        "pi" | r"\pi" => Pi,
                        "sqrt" => Root(2),
                        "cbrt" => Root(3),
                        r"\sqrt" => TexRoot,
                        r"\lvert" => LVert,
                        r"\rvert" => RVert,
                        r"\left" if s[len..].starts_with('|') => {
                            len += 1;
                            LeftBar
                        }
                        r"\right" if s[len..].starts_with('|') => {
                            len += 1;
                            RightBar
                        }
                        r"\mid" if answer_type == AnswerType::Set || periodic => Kind::SuchThat,
                        r"\cap" if answer_type == AnswerType::Set => Intersection,
                        r"\setminus" | r"\smallsetminus" | r"\backslash"
                            if answer_type == AnswerType::Set || real_set::universe(&tokens) =>
                        {
                            Difference
                        }
                        r"\land" | r"\wedge"
                            if real_predicates && logic::after_comparison(&tokens) =>
                        {
                            Join(Connective::All)
                        }
                        r"\lor" | r"\vee"
                            if real_predicates && logic::after_comparison(&tokens) =>
                        {
                            Join(Connective::Any)
                        }
                        r"\left" => LeftSize,
                        r"\right" => RightSize,
                        r"\frac" | r"\dfrac" | r"\tfrac" => Frac,
                        r"\binom" | r"\dbinom" | r"\tbinom" if answer_type == AnswerType::Count => {
                            Binom
                        }
                        _ => TEX_INFIX
                            .iter()
                            .find(|(op, _)| *op == &s[..len])
                            .map(|(_, kind)| *kind)
                            .ok_or_else(|| {
                                Fault::unsupported("unknown variable, function or command")
                                    .at(offset)
                            })?,
                    },
                    len,
                )
            }
            _ => {
                let c = s.chars().next().expect("nonempty input");
                if s.starts_with("<=") {
                    (Relation(Op::Le), 2)
                } else if s.starts_with(">=") {
                    (Relation(Op::Ge), 2)
                } else if s.starts_with("!=") {
                    (Relation(Op::Ne), 2)
                } else {
                    (
                        match c {
                            '+' => Plus,
                            '-' | '−' => Minus,
                            '*' | '×' => Mul,
                            '/' => Div,
                            '^' => Pow,
                            '!' if answer_type == AnswerType::Count => Factorial,
                            '_' if tokens.last().is_some_and(|t| t.kind == Log) => Subscript,
                            '|' => Bar,
                            '(' => LParen,
                            ')' => RParen,
                            '[' => LBracket,
                            ']' => RBracket,
                            ',' => Comma,
                            ';' => Semicolon,
                            ':' | '∶' if answer_type == AnswerType::Ratio => Colon,
                            'ℤ' if periodic => Integers,
                            'ℝ' if real_predicates && real_set::can_start_universe(&tokens) => {
                                Reals
                            }
                            '±' if real_predicates && real_set::can_start_pair(&tokens) => {
                                BothSigns
                            }
                            '∅' if periodic
                                || tuple_set
                                || real_set::universe(&tokens)
                                || matches!(
                                    answer_type,
                                    AnswerType::Set | AnswerType::Interval
                                ) =>
                            {
                                EmptySet
                            }
                            '∉' if typed_sets && real_set::subject(&tokens) => NotIn,
                            '∈' => In,
                            '∪' => Union,
                            '∩' if answer_type == AnswerType::Set => Intersection,
                            '∖' if answer_type == AnswerType::Set
                                || real_set::universe(&tokens) =>
                            {
                                Difference
                            }
                            '∞' => Infinity,
                            _ if let Some(index) = polynomial_names
                                .and_then(|names| names.lookup(&s[..c.len_utf8()])) =>
                            {
                                Indeterminate(index)
                            }
                            c if Some(c) == variable => Variable(c),
                            'ⅈ' if complex => Imaginary,
                            'π' => Pi,
                            'ⅇ' if exponential || polynomial_names.is_some() => Euler,
                            'ⅇ' if matches!(domain, Domain::Math(_, AnswerType::Auto)) => {
                                automatic_exp.get_or_insert(offset);
                                Euler
                            }
                            '{' => LBrace,
                            '}' => RBrace,
                            '=' => Relation(Op::Eq),
                            '<' => Relation(Op::Lt),
                            '>' => Relation(Op::Gt),
                            '≤' | '⩽' => Relation(Op::Le),
                            '≥' | '⩾' => Relation(Op::Ge),
                            '≠' => Relation(Op::Ne),
                            '∧' if real_predicates && logic::after_comparison(&tokens) => {
                                Join(Connective::All)
                            }
                            '∨' if real_predicates && logic::after_comparison(&tokens) => {
                                Join(Connective::Any)
                            }
                            _ => {
                                return Err(Fault::unsupported(
                                    "symbol outside the supported grammar",
                                )
                                .at(offset));
                            }
                        },
                        c.len_utf8(),
                    )
                }
            }
        };
        // An unsupported first token needs no heap storage. For short
        // equations reserve the remaining byte bound and one end token.
        if tokens.is_empty() {
            tokens.reserve_exact((1 + s.len() - len).min(24).min(b.limits.tokens) + 1);
        }
        tokens.push(Token { kind, offset });
        s = &s[len..];
        offset += len;
    }
    if let Some(at) = automatic_exp
        && !tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Variable(_) | Kind::Trig(_)))
    {
        return Err(Fault::unsupported("unknown variable, function or command").at(at));
    }
    let end = Token { kind: End, offset };
    if tokens.is_empty() {
        return Ok(vec![end]);
    }
    tokens.push(end);
    Ok(tokens)
}

fn starts_angle_literal(tokens: &[Token]) -> bool {
    let mut previous = tokens.iter().rev().map(|t| t.kind).peekable();
    previous.next_if(|k| matches!(k, Kind::Plus | Kind::Minus));
    if previous.next_if_eq(&Kind::LParen).is_some() {
        previous.next_if_eq(&Kind::LeftSize);
    } else {
        previous.next_if_eq(&Kind::LBrace);
    }
    matches!(previous.next(), Some(Kind::Trig(_)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RootScope {
    Unchecked,
    Blocked,
    Polynomial,
    Scalar,
}

struct Parser<'a, 'b, 'c> {
    input: &'a str,
    domain: &'a Domain,
    tokens: Vec<Token<'a>>,
    cursor: usize,
    variable_in_scope: bool,
    standalone_symbolic: bool,
    root_scope: RootScope,
    real_fraction: Option<bool>,
    inferred_fraction: Option<usize>,
    in_derivative: bool,
    checking_calculation: bool,
    substitution: Option<&'a Constant>,
    budget: &'b mut Budget<'c>,
}

impl<'a, 'b, 'c> Parser<'a, 'b, 'c> {
    fn new(
        input: &'a str,
        domain: &'a Domain,
        tokens: Vec<Token<'a>>,
        budget: &'b mut Budget<'c>,
    ) -> Self {
        Self {
            input,
            domain,
            tokens,
            cursor: 0,
            variable_in_scope: true,
            standalone_symbolic: false,
            root_scope: RootScope::Unchecked,
            real_fraction: None,
            inferred_fraction: None,
            in_derivative: false,
            checking_calculation: false,
            substitution: None,
            budget,
        }
    }

    fn without_variable(mut self) -> Self {
        self.variable_in_scope = false;
        self
    }

    fn peek(&self) -> Kind<'a> {
        self.tokens[self.cursor].kind
    }
    fn offset(&self) -> usize {
        self.tokens[self.cursor].offset
    }
    fn take(&mut self, kind: Kind) -> bool {
        if self.peek() != kind {
            return false;
        }
        self.cursor += 1;
        true
    }
    fn require(&mut self, kind: Kind, message: &'static str) -> Result<(), Fault> {
        if self.take(kind) {
            Ok(())
        } else {
            Err(Fault::parse(message).at(self.offset()))
        }
    }

    fn restricted_function(
        &mut self,
        body: Term,
        start: usize,
    ) -> Result<Box<crate::rational_function::RationalFunction>, Fault> {
        let mut value = body.into_function().map_err(|e| e.at(start))?;
        while self.take(Kind::Comma) || self.take(Kind::Semicolon) {
            let first = self.cursor;
            let clause = self.offset();
            let left = self.sum(0)?;
            let relation = self.offset();
            self.require(
                Kind::Relation(Op::Ne),
                "expected != in a domain restriction",
            )?;
            let right = self.sum(0)?;
            let difference = left
                .calculate(Arithmetic::Subtract, right, self.budget)
                .map_err(|e| e.at(relation))?;
            // Named function definitions initially represent a bound
            // variable as a polynomial, also when it later cancels.
            if !matches!(difference, Term::Function(_))
                && !self.tokens[first..self.cursor]
                    .iter()
                    .any(|t| matches!(t.kind, Kind::Variable(_)))
            {
                return Err(Fault::unsupported(
                    "a domain restriction must use the declared variable",
                )
                .at(clause));
            }
            let difference = difference.into_function().map_err(|e| e.at(clause))?;
            *value = value
                .restrict_nonzero(*difference, self.budget)
                .map_err(|e| e.at(relation))?;
        }
        self.end()?;
        Ok(value)
    }

    fn answer(&mut self, answer_type: AnswerType) -> Result<Value, Fault> {
        // A nested answer must have explicit endpoints for its caller.
        self.parse_answer(answer_type, None)
    }

    fn parse_answer(
        &mut self,
        answer_type: AnswerType,
        implicit_variable: Option<char>,
    ) -> Result<Value, Fault> {
        if matches!(self.domain, Domain::RationalFunction(_)) {
            let start = self.offset();
            let body = self.sum(0)?;
            return self.restricted_function(body, start).map(Value::Function);
        }
        if answer_type == AnswerType::Count {
            let start = self.offset();
            let value = self.sum(0)?.constant().map_err(|e| e.at(start))?;
            self.end()?;
            if !value.is_integer() || value.is_negative() {
                return Err(Fault::unsupported("a count must be a nonnegative integer").at(start));
            }
            return Ok(Value::Rational(value));
        }
        if answer_type == AnswerType::Ratio {
            return self.ratio();
        }
        if matches!(answer_type, AnswerType::Tuple | AnswerType::Set) {
            return self.collection(answer_type);
        }
        if answer_type == AnswerType::Interval && self.take(Kind::EmptySet) {
            self.end()?;
            return Ok(Value::Predicate(
                IntervalUnion::default().finish(self.budget)?,
                None,
            ));
        }
        if let Kind::Variable(name) = self.peek()
            && self.tokens[1].kind == Kind::In
        {
            // Only the top-level interval rubric accepts explicit point
            // lists. An inferred parameter has no such declaration.
            if real_set::finite(&self.tokens) {
                return Err(Fault::unsupported(
                    "finite membership requires the interval rubric and a declared variable",
                )
                .at(self.tokens[2].offset));
            }
            self.cursor += 2;
            return self
                .interval_union()
                .map(|s| Value::Predicate(s, Some(name)));
        }
        let first = self.tokens[usize::from(self.peek() == Kind::LeftSize)].kind;
        if matches!(first, Kind::LParen | Kind::LBracket)
            && self
                .tokens
                .iter()
                .any(|t| matches!(t.kind, Kind::Comma | Kind::Semicolon))
            && !self.tokens.iter().any(|t| matches!(t.kind, Kind::Call(_)))
        {
            let last = self.tokens[self.tokens.len() - 2].kind;
            let half_open = matches!(
                (first, last),
                (Kind::LParen, Kind::RBracket) | (Kind::LBracket, Kind::RParen)
            );
            if answer_type == AnswerType::Interval
                || half_open
                || self.tokens.iter().any(|t| t.kind == Kind::Union)
            {
                return self.interval_union().map(|s| Value::Predicate(s, None));
            }
            // In auto mode compare only matching ordered endpoints. Do not
            // coerce these into predicates or assume a domain for differences.
            if matches!(self.domain, Domain::Math(_, AnswerType::Auto))
                && first == Kind::LParen
                && last == Kind::RParen
                && self.tokens.iter().any(|t| t.kind == Kind::Infinity)
                && !self
                    .tokens
                    .iter()
                    .any(|t| matches!(t.kind, Kind::Variable(_) | Kind::Semicolon))
            {
                return self.interval_union().map(Value::OpenRange);
            }
            if matches!(self.domain, Domain::Math(_, AnswerType::Auto))
                && first == Kind::LParen
                && last == Kind::RParen
                && self.has_tuple_shape()
            {
                return self.automatic_tuple();
            }
            return Err(Fault::unsupported(
                "ambiguous pair or list; use explicit interval membership",
            )
            .at(self.offset()));
        }
        let lhs = self.sum(0)?;
        if !matches!(self.peek(), Kind::Relation(_)) {
            self.end()?;
            if answer_type == AnswerType::Interval {
                return Err(Fault::unsupported(
                    "expected an interval or a real predicate",
                ));
            }
            if let Some(at) = self.inferred_fraction
                && let Term::Function(f) = lhs
            {
                if f.constant_on_domain() {
                    return Err(Fault::unsupported(
                        "use the rational-function rubric for a constant with possible exclusions",
                    )
                    .at(at));
                }
                return Ok(Value::InferredFunction(f));
            }
            if self.root_scope == RootScope::Scalar
                && let Term::SignedRoot(root) = lhs
            {
                return Ok(Value::SignedRoot(root));
            }
            if self.root_scope == RootScope::Polynomial
                && let Term::InferredRoot(root) = lhs
            {
                return Ok(Value::InferredRoot(root));
            }
            return lhs.scalar();
        }
        self.predicate(lhs, implicit_variable)
    }

    fn predicate(
        &mut self,
        lhs: Term,
        mut implicit_variable: Option<char>,
    ) -> Result<Value, Fault> {
        let at = self.offset();
        let mut solution = Conjunction::default();
        let mut implicit = None;
        self.each_comparison(lhs, 0, |p, lhs, op, rhs| {
            // Only the first link can stand alone, and only at the end of
            // the operand. Preserve the ordinary chart and its full cost.
            if let Some(name) = implicit_variable.take()
                && p.peek() == Kind::End
                && let Term::Polynomial(right) = rhs
                && let Term::Polynomial(left) = lhs
            {
                let diff = left.add(right, true, p.budget)?;
                match solution.intersect_polynomial(&diff, op, p.budget) {
                    Err(e)
                        if e.status == Status::UnsupportedExpression
                            && diff.0.len() > 3
                            && p.plain_polynomial_predicate(name)? =>
                    {
                        implicit = Some(Box::new(crate::relation::ImplicitPredicate::new(
                            name, diff, op, at,
                        )));
                        Ok(())
                    }
                    result => result,
                }
            } else {
                let rational = matches!(&lhs, Term::Function(_) | Term::RationalMagnitude(_))
                    || matches!(rhs, Term::Function(_) | Term::RationalMagnitude(_));
                if rational && p.allows_real_fraction()? {
                    solution.intersect_rational(lhs, op, rhs, p.budget)
                } else {
                    solution.intersect(lhs, op, rhs, p.budget)
                }
            }
        })?;
        self.end()?;
        if let Some(predicate) = implicit {
            return Ok(Value::ImplicitPredicate(predicate));
        }
        let name = match self.domain {
            Domain::Math(name, _) => Some(*name),
            _ => None,
        };
        Ok(Value::Predicate(solution.finish(self.budget)?, name))
    }

    // Both sides have already parsed as rational-coefficient polynomials.
    // A call, root or partial expression that simplified to one is outside
    // this additional proof, even if its surface value is polynomial.
    fn plain_polynomial_predicate(&mut self, name: char) -> Result<bool, Fault> {
        use Kind::*;
        self.budget.charge(self.tokens.len() as u64)?;
        Ok(self.tokens.iter().all(|t| match t.kind {
            Variable(v) => v == name,
            Number(_) | Plus | Minus | Mul | Div | Pow | LParen | RParen | LeftSize | RightSize
            | LBrace | RBrace | Frac | Relation(_) | End => true,
            _ => false,
        }))
    }

    // Parse each operand once per traversal and retain only the shared
    // operand between successive comparisons. Keep original byte offsets.
    fn each_comparison(
        &mut self,
        mut lhs: Term,
        depth: usize,
        mut visit: impl FnMut(&mut Self, Term, Op, &Term) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        while let Kind::Relation(op) = self.peek() {
            let at = self.offset();
            self.cursor += 1;
            let rhs = self.sum(depth)?;
            visit(self, lhs, op, &rhs).map_err(|e| e.at(at))?;
            lhs = rhs;
        }
        Ok(())
    }

    // Recognize only an ordinary, complete univariate expression. In
    // particular, don't extend arithmetic inside a predicate or a call.
    // Cache the syntax gate so a chain of bars needs just one scan.
    fn allows_root_identity(&mut self) -> Result<bool, Fault> {
        self.allows_root(RootScope::Polynomial)
    }

    fn allows_root(&mut self, kind: RootScope) -> Result<bool, Fault> {
        use Kind::*;
        if !self.standalone_symbolic
            || self.in_derivative
            || self.inferred_fraction.is_some()
            || !matches!(self.domain, Domain::Math(_, AnswerType::Auto))
            || kind == RootScope::Scalar
                && (self.checking_calculation
                    || !matches!(self.domain, Domain::Math('x', AnswerType::Auto)))
        {
            return Ok(false);
        }
        if self.root_scope != RootScope::Unchecked {
            return Ok(self.root_scope == kind);
        }
        // Check the *entire* source before using a square as a certificate.
        // Even a variable that cancelled inside the radicand disqualifies a scalar.
        let allowed = self.tokens.iter().all(|t| match t.kind {
            Number(_) | Plus | Minus | Mul | Div | Pow | LParen | RParen | LBrace | RBrace
            | LBracket | RBracket | LeftSize | RightSize | Frac | Root(_) | TexRoot | End => true,
            Pi => kind == RootScope::Scalar,
            Variable(_) | Abs | Bar | LVert | RVert | LeftBar | RightBar => {
                kind == RootScope::Polynomial
            }
            _ => false,
        }) && self
            .tokens
            .first()
            .zip(self.tokens.last())
            .and_then(|(first, last)| self.input.get(first.offset..last.offset))
            .is_some_and(|s| !crosses_line(s));
        if allowed {
            self.budget.charge(self.tokens.len() as u64)?;
        }
        self.root_scope = if allowed { kind } else { RootScope::Blocked };
        Ok(allowed)
    }

    fn allows_real_fraction(&mut self) -> Result<bool, Fault> {
        if !matches!(
            self.domain,
            Domain::Math(_, AnswerType::Auto | AnswerType::Interval)
        ) {
            return Ok(false);
        }
        // The domain and tokens are fixed for a parser's lifetime.
        // Repeated fractions or links in a chain share this scan. A
        // rational expression in Euler's number has no free real variable.
        if let Some(ok) = self.real_fraction {
            return Ok(ok);
        }
        self.budget.charge(self.tokens.len() as u64)?;
        let mut relation = false;
        for token in &self.tokens {
            match token.kind {
                Kind::Euler | Kind::Exp => {
                    relation = false;
                    break;
                }
                Kind::Relation(_) => relation = true,
                _ => {}
            }
        }
        self.real_fraction = Some(relation);
        Ok(relation)
    }

    // Only a division that would otherwise require domain analysis can
    // select the inferred identity grammar. In particular, x/2 and x/(1+x-x)
    // keep their existing polynomial arithmetic and comparison rules.
    fn can_divide_by_polynomial(&mut self, at: usize) -> Result<bool, Fault> {
        if self.allows_real_fraction()? {
            return Ok(true);
        }
        self.infer_fraction(at)
    }

    fn infer_fraction(&mut self, at: usize) -> Result<bool, Fault> {
        if self.inferred_fraction.is_some() {
            return Ok(true);
        }
        if !self.standalone_symbolic || !matches!(self.domain, Domain::Math(_, AnswerType::Auto)) {
            return Ok(false);
        }
        self.budget.charge(self.tokens.len() as u64)?;
        if !symbolic::rational_syntax(self.input, &self.tokens) {
            return Ok(false);
        }
        self.inferred_fraction = Some(at);
        Ok(true)
    }

    fn rational_dividend(&mut self, lhs: Term, rhs: &Term, at: usize) -> Result<Term, Fault> {
        if matches!(&lhs, Term::Polynomial(_))
            && matches!(rhs, Term::Polynomial(p) if p.0.len() > 1)
            && self.can_divide_by_polynomial(at)?
        {
            Ok(Term::Function(lhs.into_function()?))
        } else {
            Ok(lhs)
        }
    }

    fn unsigned_integer(&mut self) -> Result<Q, Fault> {
        let offset = self.offset();
        if let Kind::Number(digits) = self.peek()
            && !digits.contains('.')
        {
            self.cursor += 1;
            return decimal(digits, self.budget).map_err(|e| e.at(offset));
        }
        Err(Fault::unsupported("mixed-number components must be unsigned integers").at(offset))
    }

    fn mixed_literal(
        &mut self,
        text: &str,
        attached_unit: Option<usize>,
    ) -> Result<Option<Q>, Fault> {
        let start = self.offset();
        let sign = self.peek();
        let signed = usize::from(matches!(sign, Kind::Plus | Kind::Minus));
        let begins_mixed = matches!(self.tokens[signed].kind, Kind::Number(_))
            && matches!(self.tokens[signed + 1].kind, Kind::Number(_) | Kind::Frac);
        if !begins_mixed {
            return Ok(None);
        }
        if let Some(pos) = text.find(|c: char| c.is_whitespace() && !matches!(c, ' ' | '\t')) {
            return Err(Fault::unsupported(
                "write the mixed number on one line using spaces or tabs",
            )
            .at(start + pos));
        }

        self.cursor = signed;
        let whole = self.unsigned_integer()?;
        let frac_offset = self.offset();
        let tex = self.take(Kind::Frac);
        if signed + usize::from(tex) > self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(frac_offset));
        }
        if tex {
            self.require(Kind::LBrace, "TeX argument requires braces")?;
        }
        if !tex && let Some(pos) = attached_unit {
            return Err(Fault::unsupported("separate a written fraction from its unit").at(pos));
        }
        let numerator_at = self.offset();
        let numerator = self.unsigned_integer()?;
        if tex {
            self.require(Kind::RBrace, "expected closing argument brace")?;
            self.require(Kind::LBrace, "TeX argument requires braces")?;
        } else {
            self.require(Kind::Div, "expected a slash in the mixed number")?;
        }
        let denominator_at = self.offset();
        let denominator = self.unsigned_integer()?;
        if tex {
            self.require(Kind::RBrace, "expected closing argument brace")?;
        }
        self.end()?;
        if denominator.is_zero() {
            return Err(
                Fault::new(crate::Status::Inconclusive, "division by zero").at(denominator_at)
            );
        }
        if numerator.is_zero() || numerator >= denominator {
            return Err(
                Fault::unsupported("mixed numbers require a positive proper fraction")
                    .at(numerator_at),
            );
        }
        let value =
            checked(whole + numerator / denominator, self.budget).map_err(|e| e.at(start))?;
        Ok(Some(if sign == Kind::Minus { -value } else { value }))
    }

    fn check_marked_quantity_scope(&self) -> Result<(), Fault> {
        let mut nesting = 0usize;
        for token in &self.tokens {
            match token.kind {
                Kind::LParen | Kind::LBrace => nesting += 1,
                Kind::RParen | Kind::RBrace => nesting = nesting.saturating_sub(1),
                Kind::Variable(_) => {
                    return Err(Fault::unsupported(
                        "a marked quantity requires a constant magnitude",
                    )
                    .at(token.offset));
                }
                // The quantity parser checks the placement of signs, products and
                // division. Other operations must be enclosed with their operands.
                Kind::Number(_)
                | Kind::Pi
                | Kind::Frac
                | Kind::Plus
                | Kind::Minus
                | Kind::Mul
                | Kind::Div
                | Kind::LeftSize
                | Kind::RightSize
                | Kind::End => {}
                _ if nesting == 0 => {
                    return Err(
                        Fault::unsupported("group the expression before its unit").at(token.offset)
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn quantity_magnitude(
        &mut self,
        text: &str,
        attached_unit: Option<usize>,
        mixed: bool,
    ) -> Result<Magnitude, Fault> {
        let offset = self.offset();
        if mixed && let Some(value) = self.mixed_literal(text, attached_unit)? {
            return Ok(Magnitude::Rational(value));
        }
        let mut magnitude = self.signed(0)?;
        let sign = usize::from(matches!(self.tokens[0].kind, Kind::Plus | Kind::Minus));
        let coefficient =
            self.cursor == sign + 1 && matches!(self.tokens[sign].kind, Kind::Number(_));
        let mut scientific = false;
        if coefficient {
            // A numerical coefficient can scale π or a literal power of ten.
            let operator = self.offset();
            let pi = match self.peek() {
                Kind::Pi => self.follows_on_same_line(),
                Kind::Mul => {
                    let mut rhs = self.tokens[self.cursor + 1..].iter().map(|t| t.kind);
                    let first = rhs.next();
                    scientific = first == Some(Kind::Number("10")) && rhs.next() == Some(Kind::Pow);
                    first == Some(Kind::Pi)
                }
                _ => false,
            };
            if pi || scientific {
                self.take(Kind::Mul);
                magnitude = magnitude
                    .calculate(Arithmetic::Multiply, self.signed(0)?, self.budget)
                    .map_err(|e| e.at(operator))?;
            }
        }
        let operator = self.offset();
        if !scientific && self.take(Kind::Div) {
            if let Some(position) = attached_unit {
                return Err(
                    Fault::unsupported("separate a written fraction from its unit").at(position),
                );
            }
            if !matches!(self.peek(), Kind::Number(_)) {
                return Err(Fault::unsupported("group the magnitude before its unit").at(operator));
            }
            magnitude = magnitude
                .calculate(Arithmetic::Divide, self.signed(0)?, self.budget)
                .map_err(|e| e.at(operator))?;
        }
        if self.peek() != Kind::End {
            return Err(Fault::unsupported("group the magnitude before its unit").at(self.offset()));
        }
        match magnitude {
            Term::Constant(c) if !mixed => Ok(Magnitude::Irrational(c)),
            other => Ok(Magnitude::Rational(
                other.constant().map_err(|e| e.at(offset))?,
            )),
        }
    }

    fn ratio_parts(&mut self) -> Result<Vec<Q>, Fault> {
        let mut parts = Vec::new();
        loop {
            let pos = self.offset();
            if parts.len() == 64 {
                return Err(Fault::limit("ratio exceeds 64 parts").at(pos));
            }
            let part = self.sum(0)?.constant().map_err(|e| e.at(pos))?;
            if part.is_negative() {
                return Err(Fault::unsupported("ratio parts must be nonnegative").at(pos));
            }
            parts.push(part);
            if !self.take(Kind::Colon) {
                break;
            }
        }
        self.end()?;
        Ok(parts)
    }

    fn ratio(&mut self) -> Result<Value, Fault> {
        let start = self.offset();
        let mut parts = self.ratio_parts()?;
        if parts.len() == 1 {
            // A quotient q denotes the two-part ratio q:1.
            parts.push(Q::one());
        }
        let Some(pivot) = parts.iter().find(|q| !q.is_zero()).cloned() else {
            return Err(Fault::new(
                crate::Status::Inconclusive,
                "an all-zero ratio has no scale",
            )
            .at(start));
        };
        if !pivot.is_one() {
            for part in &mut parts {
                *part =
                    checked(std::mem::take(part) / &pivot, self.budget).map_err(|e| e.at(start))?;
            }
        }
        Ok(Value::Ratio(parts))
    }

    fn multivariate(&mut self) -> Result<Value, Fault> {
        let start = self.offset();
        let term = self.sum(0)?;
        if let Term::Waves(w) = term {
            self.end()?;
            return Ok(Value::Waves(w));
        }
        if let Term::BaseExp(w) = term {
            self.end()?;
            return Ok(Value::BaseExp(w));
        }
        if let Term::Fraction(f) = term {
            self.end()?;
            return Ok(Value::Symbolic(0, f));
        }
        let p = term.into_multivariate().map_err(|e| e.at(start))?;
        if !self.take(Kind::Relation(Op::Eq)) {
            self.end()?;
            return Ok(Value::Multivariate(p));
        }
        let at = self.offset();
        let rhs = self.sum(0)?.into_multivariate().map_err(|e| e.at(at))?;
        self.end()?;
        Ok(Value::MultivariateEquation(
            p.equation(rhs, self.budget).map_err(|e| e.at(start))?,
            None,
        ))
    }

    fn coordinate_equation(&mut self, text: &str) -> Result<Value, Fault> {
        // Only short single-line equations fit this grammar. Tighter bit,
        // degree and nesting limits retain the general parser's diagnostics.
        let limits = self.budget.limits;
        if self.tokens.len() <= 32
            && limits.bits >= 64
            && limits.degree >= 1
            && limits.depth >= 3
            && text
                .bytes()
                .all(|c| c.is_ascii_graphic() || matches!(c, b' ' | b'\t'))
            && let Some(terms) = affine::flat_line(&self.tokens)
        {
            self.budget
                .charge(self.tokens.len() as u64)
                .map_err(|e| e.at(self.offset()))?;
            return Ok(Value::MultivariateEquation(
                crate::multivariate::Equation::flat_line(terms),
                None,
            ));
        }
        self.multivariate()
    }

    // Keep completion-only work out of the common scalar parsing path.
    #[cold]
    fn check_equation_history(
        &mut self,
        visible: &'a str,
        s: &'a str,
        value: &Value,
        mode: Extraction,
        planar: bool,
    ) -> Result<(), Fault> {
        use crate::extraction::LineHistory;
        let Value::MultivariateEquation(equation, _) = value else {
            return Ok(());
        };
        let (input, domain) = (self.input, self.domain);
        let mut used = self.tokens.len() - 1;
        let source = AnswerSource { input, visible };
        let mut history = LineHistory::Worked(s);
        match crate::extraction::check_equation(source, s, domain) {
            Ok(Some(display)) => {
                // A repeated display can occur with automatically detected
                // coordinates or an explicitly declared x,y plane.
                if mode == Extraction::Completion
                    && display.matches('=').nth(1).is_some()
                    && matches!(domain, Domain::Multivariate(fields) if fields.len() == 2
                        && fields.contains_word("x") && fields.contains_word("y"))
                {
                    let mut steps = Vec::new();
                    crate::extraction::append_steps(&mut steps, display).ok_or_else(|| {
                        Fault::new(
                            Status::Inconclusive,
                            "expected complete earlier coordinate equations",
                        )
                        .at(crate::extraction::pos(input, display))
                    })?;
                    self.check_rewrites(s, self.tokens.len() - 1, value, &steps, &mut used)?;
                } else {
                    self.check_repeated_equation(display, value, &mut used)?;
                }
                if mode == Extraction::Completion && !equation.affine {
                    use crate::extraction::PriorEquation;
                    for earlier in crate::extraction::prior_results(source, display, self.budget)? {
                        match earlier {
                            PriorEquation::Rewrite(source) => {
                                self.check_repeated_equation(source, value, &mut used)?
                            }
                            PriorEquation::Parameterized(source, binding) => conic::parameterized(
                                input,
                                source,
                                binding,
                                &mut used,
                                equation,
                                self.budget,
                            )?,
                            PriorEquation::Bisector(source) => {
                                conic::bisector(self, equation, source, &mut used)?
                            }
                        }
                    }
                }
                history = LineHistory::BeforeDisplay(display);
            }
            Ok(None) => {}
            Err(fault) if planar && mode == Extraction::Completion => {
                if let Some(work) =
                    crate::extraction::worked_equations(source, s, equation, self.budget)?
                {
                    if let Some(given) = work.given {
                        history = LineHistory::Construction {
                            anchor: s,
                            perpendicular: given.perpendicular,
                        };
                        let at = crate::extraction::pos(input, given.source);
                        let boxed_tokens = used;
                        let reference = self.earlier_equation(given.source, &mut used)?;
                        let consistent = match &reference {
                            Value::MultivariateEquation(line, _) => equation
                                .verifies_line_through(
                                    line,
                                    given.point,
                                    given.perpendicular,
                                    self.budget,
                                )
                                .map_err(|e| e.at(at))?,
                            _ => false,
                        };
                        if !consistent {
                            return Err(Fault::new(
                                Status::Inconclusive,
                                "boxed line does not confirm the stated point and direction",
                            )
                            .at(at));
                        }
                        self.check_rewrites(
                            given.source,
                            used - boxed_tokens,
                            &reference,
                            &given.rewrites,
                            &mut used,
                        )?;
                        self.check_rewrites(s, boxed_tokens, value, &work.displays, &mut used)?;
                    } else {
                        for display in work.displays {
                            self.check_repeated_equation(display, value, &mut used)?;
                        }
                    }
                } else if equation.affine && fault.status == Status::Inconclusive {
                    history = LineHistory::Statements(s);
                } else {
                    return Err(fault);
                }
            }
            Err(fault) => return Err(fault),
        }
        let mut check_line = planar;
        if mode == Extraction::Completion
            && let Domain::Multivariate(fields) = domain
            && fields.contains_word("x")
            && fields.contains_word("y")
        {
            check_line = fields.len() == 2;
            if check_line || fields.len() == 3 && fields.contains_word("z") {
                conic::check(source, s, equation, used, self.budget)?;
            }
        }
        if check_line && equation.affine {
            line_claims::check(source, history, value, used, self.budget)?;
        }
        Ok(())
    }

    /// In a repeated display, P(x,y) = c = d confirms the equation
    /// only if every value on the right is the same exact rational.
    /// Do not split a submitted answer or solve a system by this rule.
    fn repeated_level(&mut self, equalities: usize) -> Result<Value, Fault> {
        let start = self.offset();
        let lhs = self.sum(0)?.into_multivariate().map_err(|e| e.at(start))?;
        let read_level = |p: &mut Self| {
            p.require(Kind::Relation(Op::Eq), "expected a Cartesian equality")?;
            let at = p.offset();
            p.sum(0)?.constant().map_err(|e| e.at(at))
        };
        let level = read_level(self)?;
        for _ in 1..equalities {
            let at = self.offset();
            if read_level(self)? != level {
                return Err(Fault::new(
                    Status::Inconclusive,
                    "conflicting right-hand sides of a Cartesian equation",
                )
                .at(at));
            }
        }
        self.end()?;
        let rhs = crate::multivariate::Polynomial::constant(level);
        Ok(Value::MultivariateEquation(
            lhs.equation(rhs, self.budget).map_err(|e| e.at(start))?,
            None,
        ))
    }

    fn earlier_equation(&mut self, earlier: &str, used: &mut usize) -> Result<Value, Fault> {
        let at = crate::extraction::pos(self.input, earlier);
        let tokens = lex(
            earlier,
            at,
            None,
            AnswerType::Auto,
            self.domain,
            self.budget,
        )?;
        *used += tokens.len() - 1;
        if *used > self.budget.limits.tokens {
            return Err(
                Fault::limit("syntax token limit exceeded by the repeated equation").at(at),
            );
        }
        let mut prior = Parser::new(self.input, self.domain, tokens, self.budget);
        let other = if matches!(self.domain, Domain::Multivariate(fields) if fields.len()==2) {
            let equalities = earlier.matches('=').count();
            match equalities {
                0 | 1 => prior.coordinate_equation(earlier)?,
                2..=8 => prior.repeated_level(equalities)?,
                _ => {
                    return Err(Fault::new(
                        Status::Inconclusive,
                        "too many values in a repeated Cartesian equation",
                    )
                    .at(at));
                }
            }
        } else {
            prior.multivariate()?
        };
        prior.budget.charge(earlier.len() as u64)?;
        Ok(other)
    }

    fn check_repeated_equation(
        &mut self,
        earlier: &str,
        equation: &Value,
        used: &mut usize,
    ) -> Result<(), Fault> {
        if &self.earlier_equation(earlier, used)? != equation {
            return Err(Fault::new(
                crate::Status::Inconclusive,
                "earlier display does not confirm the final equation",
            )
            .at(crate::extraction::pos(self.input, earlier)));
        }
        Ok(())
    }

    // Reuse only byte-identical equations already proved in this role.
    // Repeated displays still count against the shared token and work limits.
    fn check_rewrites<'s>(
        &mut self,
        original: &'s str,
        token_count: usize,
        equation: &Value,
        rewrites: &[&'s str],
        used: &mut usize,
    ) -> Result<(), Fault> {
        let mut seen = Vec::with_capacity(rewrites.len() + 1);
        seen.push((original, token_count));
        for &text in rewrites {
            if let Some(&(_, count)) = seen.iter().find(|(s, _)| *s == text) {
                let at = crate::extraction::pos(self.input, text);
                *used += count;
                if *used > self.budget.limits.tokens {
                    return Err(Fault::limit(
                        "syntax token limit exceeded by the repeated equation",
                    )
                    .at(at));
                }
                self.budget
                    .charge((text.len() + count) as u64)
                    .map_err(|e| e.at(at))?;
            } else {
                let before = *used;
                self.check_repeated_equation(text, equation, used)?;
                seen.push((text, *used - before));
            }
        }
        Ok(())
    }

    fn assignments(
        &mut self,
        fields: &crate::assignments::Fields,
        written: bool,
    ) -> Result<Value, Fault> {
        let mut values: Vec<Option<Constant>> = (0..fields.len()).map(|_| None).collect();
        let mut boxed_record = None;
        loop {
            let close = if self.take(Kind::InlineOpen) {
                Some(Kind::InlineClose)
            } else if self.take(Kind::DollarOpen) {
                Some(Kind::DollarClose)
            } else {
                None
            };
            let whole = self.take(Kind::Boxed);
            if whole {
                self.require(Kind::LBrace, "expected a braced assignment")?;
            }
            let start = self.offset();
            let Kind::Field(index) = self.peek() else {
                return Err(Fault::parse("expected an assignment field").at(start));
            };
            if values[index].is_some() {
                return Err(Fault::new(
                    crate::Status::Inconclusive,
                    "assignment field appears more than once",
                )
                .at(start));
            }
            self.cursor += 1;
            self.require(
                Kind::Relation(Op::Eq),
                "expected '=' after the assignment field",
            )?;
            let value_start = self.offset();
            let inner = self.take(Kind::Boxed);
            let boxed = whole || inner;
            if (inner && whole)
                || *boxed_record.get_or_insert((whole, inner)) != (whole, inner)
                || (close.is_some() && !boxed)
            {
                return Err(
                    Fault::unsupported("use the same box placement for every named field")
                        .at(value_start),
                );
            }
            let value = if inner {
                self.group(0)?
            } else {
                self.sum(usize::from(whole))?
            };
            if whole {
                self.require(Kind::RBrace, "expected one complete assignment in each box")?;
            }
            values[index] = Some(value.into_constant().map_err(|e| e.at(value_start))?);
            if let Some(end) = close {
                self.require(
                    end,
                    "expected matching math delimiter around the assignment",
                )?;
            }
            if self.take(Kind::Comma) {
                if boxed {
                    self.take(Kind::And);
                }
            } else if !(self.take(Kind::Semicolon) || (boxed && self.take(Kind::And))) {
                break;
            }
        }
        self.end()?;
        // Store values in declaration-independent name order. Domain identity
        // carries the names when comparing these independently prepared vectors.
        let complete = values
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                Fault::new(
                    crate::Status::Inconclusive,
                    "one or more required assignment fields are missing",
                )
                .at(self.offset())
            })?;
        if written {
            // No host schema: preserve the order actually written. A different
            // order, label or value cannot establish an automatic mismatch.
            let mut values = complete;
            let mut pairs = Vec::with_capacity(fields.len());
            for token in &self.tokens {
                if let Kind::Field(i) = token.kind {
                    pairs.push((fields.written_name(i), std::mem::take(&mut values[i])));
                }
            }
            Ok(Value::NamedTuple(pairs))
        } else {
            Ok(Value::Assignments(complete))
        }
    }

    fn interval_union(&mut self) -> Result<Solution, Fault> {
        let mut union = IntervalUnion::default();
        loop {
            let sized = self.take(Kind::LeftSize);
            let lower_closed = self.take(Kind::LBracket);
            if !lower_closed {
                self.require(Kind::LParen, "expected an interval opening delimiter")?;
            }
            let lower = self.endpoint(true)?;
            if !self.take(Kind::Comma) {
                self.require(Kind::Semicolon, "expected an interval endpoint separator")?;
            }
            let upper = self.endpoint(false)?;
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            let upper_closed = self.take(Kind::RBracket);
            if !upper_closed {
                self.require(Kind::RParen, "expected an interval closing delimiter")?;
            }
            if (lower_closed && lower.is_none()) || (upper_closed && upper.is_none()) {
                return Err(Fault::parse("infinite endpoints must be open"));
            }
            union.insert(lower, upper, lower_closed, upper_closed, self.budget)?;
            if !self.take(Kind::Union) {
                break;
            }
        }
        self.end()?;
        union.finish(self.budget)
    }

    fn endpoint(&mut self, lower: bool) -> Result<Option<Point>, Fault> {
        let pos = self.offset();
        let sign = self.peek();
        let signed = matches!(sign, Kind::Plus | Kind::Minus);
        if self
            .tokens
            .get(self.cursor + usize::from(signed))
            .is_some_and(|t| t.kind == Kind::Infinity)
        {
            self.cursor += 1 + usize::from(signed);
            if lower != (sign == Kind::Minus) {
                return Err(Fault::parse("infinity has the wrong sign for this endpoint").at(pos));
            }
            return Ok(None);
        }
        let term = self.sum(1)?;
        if let Term::Constant(value) = term {
            return Point::from_constant(&value, self.budget)
                .map(Some)
                .map_err(|e| e.at(pos));
        }
        let p = term.polynomial().map_err(|e| e.at(pos))?;
        let value = p
            .into_constant()
            .ok_or_else(|| Fault::unsupported("interval endpoints must be constants").at(pos))?;
        Ok(Some(Point::Rational(value)))
    }

    fn end(&self) -> Result<(), Fault> {
        match self.peek() {
            Kind::End => Ok(()),
            Kind::Comma | Kind::Semicolon => {
                Err(Fault::unsupported("a sequence of answers is ambiguous").at(self.offset()))
            }
            kind if matches!(
                kind,
                Kind::Variable(_) | Kind::Number(_) | Kind::Frac | Kind::Binom
            ) || self.opens_parenthesis() =>
            {
                Err(
                    Fault::unsupported("adjacent terms require an explicit operator")
                        .at(self.offset()),
                )
            }
            _ => Err(Fault::parse("unexpected trailing token").at(self.offset())),
        }
    }

    fn sum(&mut self, depth: usize) -> Result<Term, Fault> {
        let mut lhs = self.product(depth)?;
        while matches!(self.peek(), Kind::Plus | Kind::Minus) {
            let offset = self.offset();
            let op = if self.peek() == Kind::Minus {
                Arithmetic::Subtract
            } else {
                Arithmetic::Add
            };
            self.cursor += 1;
            lhs = lhs
                .calculate(op, self.product(depth)?, self.budget)
                .map_err(|e| e.at(offset))?;
        }
        Ok(lhs)
    }

    fn opens_parenthesis(&self) -> bool {
        self.peek() == Kind::LParen
            || (self.peek() == Kind::LeftSize && self.tokens[self.cursor + 1].kind == Kind::LParen)
    }

    fn follows_on_same_line(&self) -> bool {
        // Preserve the space/tab convention immediately before the
        // factor. Thin spaces inside a TeX sizing command are harmless.
        !self.input[..self.offset()]
            .trim_end_matches([' ', '\t'])
            .ends_with(char::is_whitespace)
            && self.continues_line()
    }

    // Existing numeric coefficients can be separated from their
    // symbols by horizontal typesetting spaces, e.g. a thin space.
    fn continues_line(&self) -> bool {
        self.factor_gap()
            .is_some_and(|text| text.len() <= 1 || !crosses_line(text))
    }

    fn factor_gap(&self) -> Option<&str> {
        // Inspect the original source, including skipped TeX spacing
        // and the actual opening delimiter after a sizing command.
        let start = self.tokens[self.cursor.saturating_sub(1)].offset;
        let end = self
            .tokens
            .get(self.cursor + usize::from(self.peek() == Kind::LeftSize))?
            .offset;
        self.input.get(start..end)
    }

    fn trig_power(&mut self, call: usize, depth: usize) -> Result<Option<(u32, usize)>, Fault> {
        // A positive integer between the name and the argument raises
        // the value of the function. Reserve negative powers for explicit
        // grouping to keep inverse functions and reciprocals distinct.
        if self.peek() != Kind::Pow {
            return Ok(None);
        }
        let at = self.offset();
        self.cursor += 1;
        let grouped = self.take(Kind::LBrace);
        if grouped && depth >= self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(at));
        }
        if !grouped && matches!(self.peek(), Kind::Number(d) if d.len() > 1) {
            return Err(Fault::unsupported("brace a multi-digit function exponent").at(at));
        }
        let n = self.unsigned_exponent()?;
        if grouped {
            self.require(Kind::RBrace, "expected closing function exponent brace")?;
        }
        if n == 0
            || !self.continues_line()
            || self.input.get(call..self.offset()).is_none_or(crosses_line)
        {
            return Err(
                Fault::unsupported("expected a positive function power on the same line").at(at),
            );
        }
        Ok(Some((n, at)))
    }

    fn ends_trig_argument(kind: Kind<'_>) -> bool {
        matches!(
            kind,
            Kind::End
                | Kind::Plus
                | Kind::Minus
                | Kind::Relation(_)
                | Kind::Comma
                | Kind::Semicolon
                | Kind::RParen
                | Kind::RBrace
                | Kind::RightSize
                | Kind::RBracket
        )
    }

    fn trig_argument(&mut self, function: Function, depth: usize) -> Result<Term, Fault> {
        let call = self.offset();
        let inverse = matches!(self.peek(), Kind::InverseTrig(_));
        self.cursor += 1;
        if !self.follows_on_same_line() {
            return Err(
                Fault::unsupported("expected a trigonometric argument on the same line").at(call),
            );
        }
        let waves = !inverse
            && function != Function::Tan
            && matches!(
                self.domain,
                Domain::Math(_, AnswerType::Auto) | Domain::Multivariate(_)
            );
        let exponent = if waves {
            self.trig_power(call, depth)?
        } else {
            None
        };
        let sized = self.take(Kind::LeftSize);
        let closing = if sized || self.peek() == Kind::LParen {
            self.require(
                Kind::LParen,
                "expected a trigonometric argument in parentheses",
            )?;
            Some(Kind::RParen)
        } else if self.take(Kind::LBrace) {
            Some(Kind::RBrace)
        } else {
            None
        };
        let start = self.cursor;
        let signed = matches!(self.peek(), Kind::Plus | Kind::Minus);
        let number = self.tokens[start + usize::from(signed)];
        let result = if let Kind::DegreeNumber(digits) = number.kind {
            self.cursor += 1 + usize::from(signed);
            let q = decimal(digits, self.budget).map_err(|e| e.at(number.offset))?;
            let q = if self.tokens[start].kind == Kind::Minus {
                -q
            } else {
                q
            };
            function.degrees(q, self.budget).map(Term::from_constant)
        } else {
            let angle = if closing.is_some() {
                self.sum(depth + 1)?
            } else if self.take(Kind::Frac) {
                let a = self.group(depth)?;
                let b = self.group(depth)?;
                a.calculate(Arithmetic::Divide, b, self.budget)
                    .map_err(|e| e.at(number.offset))?
            } else if waves
                && matches!(number.kind, Kind::Variable(_) | Kind::Indeterminate(_))
                && (!signed
                    || (exponent.is_none()
                        && matches!(
                            self.input.get(self.offset()..number.offset),
                            Some("-" | "−" | "+")
                        )))
                && Self::ends_trig_argument(self.tokens[start + usize::from(signed) + 1].kind)
            {
                // Only one declared symbol. Check its boundary before
                // signed() can capture a power or suffix as part of it.
                self.signed(depth + 1)?
            } else if inverse && let Kind::Number(digits) = number.kind {
                self.cursor += 1 + usize::from(signed);
                let q = decimal(digits, self.budget).map_err(|e| e.at(number.offset))?;
                let q = if self.tokens[start].kind == Kind::Minus {
                    -q
                } else {
                    q
                };
                Term::from_constant(Constant::rational(q))
            } else if self.take(Kind::Pi) {
                Term::Constant(Constant::pi(self.budget).map_err(|e| e.at(number.offset))?)
            } else {
                return Err(Fault::unsupported(
                    "group the trigonometric argument or supply a marked degree literal",
                )
                .at(call));
            };
            if inverse
                && function == Function::Tan
                && closing.is_some()
                && self.in_derivative
                && (matches!(&angle, Term::Function(_))
                    || matches!(&angle, Term::Polynomial(p) if p.0.len() > 1))
                && (matches!(self.domain, Domain::RationalFunction(_))
                    || self.infer_fraction(call).map_err(|e| e.at(call))?)
            {
                angle
                    .into_function()?
                    .arctangent_derivative(self.budget)
                    .map(|slope| Term::KnownDerivative(Box::new(slope)))
            } else if inverse {
                function.inverse(angle.into_constant().map_err(|e| e.at(call))?, self.budget)
            } else if let Term::Angle(a) = angle {
                a.apply(function, self.budget)
            } else if function != Function::Tan
                && match (&self.domain, &angle) {
                    // In automatic mode a bare numeral like sin(30) may
                    // denote a degree angle with its marker omitted.
                    (Domain::Math(_, AnswerType::Auto), Term::Polynomial(p)) => p.0.len() > 1,
                    (Domain::Multivariate(_), Term::Polynomial(p)) => !p.0.is_empty(),
                    (Domain::Multivariate(_), Term::Multivariate(_) | Term::Fraction(_)) => true,
                    _ => false,
                }
            {
                let kind = match function {
                    Function::Sin => crate::multivariate::WaveKind::Sin,
                    Function::Cos => crate::multivariate::WaveKind::Cos,
                    Function::Tan => unreachable!(),
                };
                angle.apply_wave(kind, self.budget)
            } else {
                function
                    .radians(angle.into_constant().map_err(|e| e.at(call))?, self.budget)
                    .map(Term::from_constant)
            }
        };
        if let Some(end) = closing {
            if sized {
                self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
            }
            self.require(end, "expected a matching trigonometric argument delimiter")?;
        } else if !Self::ends_trig_argument(self.peek()) {
            return Err(Fault::unsupported(
                "group the trigonometric argument to clarify its extent",
            )
            .at(self.offset()));
        }
        let value = result.map_err(|e| e.at(call))?;
        if let Some((n, at)) = exponent {
            if !matches!(value, Term::Waves(_)) || self.peek() == Kind::Pow {
                return Err(
                    Fault::unsupported("use a single power of a symbolic sine or cosine").at(at),
                );
            }
            value.pow(n, false, self.budget).map_err(|e| e.at(at))
        } else {
            Ok(value)
        }
    }

    fn may_follow_with_group(&self, start: usize) -> bool {
        if !self.follows_on_same_line() {
            return false;
        }
        let mut primary = self.tokens[start..self.cursor]
            .iter()
            .map(|t| t.kind)
            .skip_while(|kind| matches!(kind, Kind::Plus | Kind::Minus));
        match primary.next() {
            Some(Kind::LParen | Kind::LeftSize) => true,
            Some(Kind::Imaginary) => primary.next().is_none(),
            // Only in the working for a declared choice. The label is
            // parsed separately. Never read a decimal such as 0.1(6)
            // as the product of two numbers.
            Some(Kind::Number(n)) if matches!(self.domain, Domain::Choices(_)) => {
                !n.contains('.') && primary.next().is_none()
            }
            Some(Kind::Pi | Kind::TexRoot) if matches!(self.domain, Domain::Choices(_)) => true,
            Some(Kind::Frac)
                if matches!(
                    self.domain,
                    Domain::Multivariate(_)
                        | Domain::Complex
                        | Domain::Periodic(_)
                        | Domain::Choices(_)
                ) =>
            {
                self.tokens[self.cursor - 1].kind == Kind::RBrace
            }
            Some(Kind::Variable(_))
                if self.substitution.is_some()
                    || matches!(
                        self.domain,
                        Domain::RationalFunction(_) | Domain::LinearFactorization(_)
                    ) =>
            {
                primary.next().is_none()
            }
            Some(Kind::Number(_)) => primary.next().is_none(),
            _ => false,
        }
    }

    // Multivariate equations do not admit rational operands. Preserve the
    // original operator location instead of reporting a trailing "=" after
    // a fraction has already been promoted to a symbolic value.
    fn check_divisor(&self, rhs: &Term, at: usize) -> Result<(), Fault> {
        if matches!(rhs, Term::Multivariate(p) if p.nonconstant())
            && self
                .tokens
                .iter()
                .any(|t| matches!(t.kind, Kind::Relation(_)))
        {
            return Err(Fault::unsupported(
                "polynomial division requires a nonzero constant denominator",
            )
            .at(at));
        }
        Ok(())
    }

    // Only the arithmetic supporting an explicit choice may use this
    // notation. Require one whole product, such as 3[5 + 25], and an
    // integer subtotal so reading the brackets as a floor agrees.
    fn choice_reduction(&mut self) -> Result<Term, Fault> {
        if !self.tokens.iter().any(|t| t.kind == Kind::LBracket) {
            return self.sum(0);
        }
        let factor = self.signed(0)?;
        let at = self.offset();
        let ambiguous = || Fault::unsupported("ambiguous bracketed product").at(at);
        let integer = |k| matches!(k, Kind::Number(n) if !n.contains('.'));
        let prefix = &self.tokens[..self.cursor];
        if !(matches!(prefix, [x] if integer(x.kind))
            || matches!(prefix, [f, _, n, _, _, d, _]
                if f.kind == Kind::Frac && integer(n.kind) && integer(d.kind)))
            || !self.follows_on_same_line()
        {
            return Err(ambiguous());
        }
        if self.take(Kind::Mul) && !self.follows_on_same_line() {
            return Err(ambiguous());
        }
        let sized = self.take(Kind::LeftSize);
        self.require(Kind::LBracket, "expected an opening bracket")?;
        let subtotal = self.sum(1)?;
        if !matches!(&subtotal, Term::Polynomial(p) if p.0.is_empty()
                || matches!(&p.0[..], [n] if n.is_integer()))
        {
            return Err(ambiguous());
        }
        if sized {
            self.require(Kind::RightSize, "missing right delimiter")?;
        }
        self.require(Kind::RBracket, "expected a closing bracket")?;
        factor
            .calculate(Arithmetic::Multiply, subtotal, self.budget)
            .map_err(|e| e.at(at))
    }

    fn product(&mut self, depth: usize) -> Result<Term, Fault> {
        let mut start = self.cursor;
        let mut saw_slash = false;
        let mut lhs = self.signed(depth)?;
        loop {
            let offset = self.offset();
            let grouped = self.opens_parenthesis();
            let op = if self.take(Kind::Mul) {
                Arithmetic::Multiply
            } else if self.take(Kind::Div) {
                saw_slash = true;
                Arithmetic::Divide
            } else if self.peek() == Kind::Frac
                && !saw_slash
                && matches!(self.domain, Domain::Choices(_))
                && self.follows_on_same_line()
                && matches!(&self.tokens[start..self.cursor], [t] if matches!(t.kind, Kind::Number(n) if !n.contains('.')))
            {
                // A substituted formula such as 2 \frac{8-1}{2-1} can
                // corroborate 14. Never use a literal or proper fraction
                // here, since the juxtaposition can denote a mixed number.
                start = self.cursor;
                let rhs = self.signed(depth)?;
                let numerator = self.tokens.get(start + 2..start + 4);
                if matches!(numerator, Some([n, end]) if matches!(n.kind, Kind::Number(_)) && end.kind == Kind::RBrace)
                    || !matches!(&rhs, Term::Polynomial(p) if matches!(&p.0[..], [n] if n >= &Q::one()))
                {
                    return Err(
                        Fault::unsupported("ambiguous fraction after an integer").at(offset)
                    );
                }
                lhs = lhs
                    .calculate(Arithmetic::Multiply, rhs, self.budget)
                    .map_err(|e| e.at(offset))?;
                continue;
            } else if !saw_slash
                && (grouped && self.may_follow_with_group(start)
                    || matches!(self.domain, Domain::Periodic(_))
                        && self.peek() == Kind::Frac
                        && self.tokens[self.cursor - 1].kind == Kind::RParen
                        && self.follows_on_same_line())
            {
                Arithmetic::Multiply
            } else if matches!(
                self.peek(),
                Kind::Indeterminate(_) | Kind::Imaginary | Kind::Euler
            ) || self.substitution.is_some()
                && matches!(self.peek(), Kind::Variable(_))
                && matches!(
                    self.tokens[self.cursor - 1].kind,
                    Kind::RParen | Kind::RBrace
                )
            {
                // Digits, an explicitly delimited fraction and adjacent named factors
                // may precede a generator. A slash leaves the grouping ambiguous.
                if saw_slash || !self.follows_on_same_line() {
                    return Err(Fault::unsupported(
                        "use explicit multiplication or group the denominator",
                    )
                    .at(offset));
                }
                Arithmetic::Multiply
            } else if matches!(
                self.peek(),
                Kind::Trig(_) | Kind::InverseTrig(_) | Kind::Ln | Kind::Log | Kind::Exp
            ) {
                // A function name starts a new factor, as in x cos(0).
                if saw_slash || !self.follows_on_same_line() {
                    return Err(Fault::unsupported(
                        "use explicit multiplication before the function",
                    )
                    .at(offset));
                }
                Arithmetic::Multiply
            } else if matches!(
                self.peek(),
                Kind::Variable(_) | Kind::Root(_) | Kind::TexRoot | Kind::Pi | Kind::Binom
            ) {
                if matches!(self.domain, Domain::Complex) && !self.follows_on_same_line() {
                    return Err(Fault::unsupported(
                        "implicit complex factors must be on the same line",
                    )
                    .at(offset));
                }
                if !self.continues_line() {
                    return Err(
                        Fault::unsupported("implicit factors must be on the same line").at(offset),
                    );
                }
                let factor = &self.tokens[start..self.cursor];
                let mut primary = factor
                    .iter()
                    .map(|t| t.kind)
                    .skip_while(|k| matches!(k, Kind::Plus | Kind::Minus));
                let first = primary.next();
                let literal_number =
                    matches!(first, Some(Kind::Number(_))) && primary.next().is_none();
                if self.peek() == Kind::Binom && (!literal_number || !self.follows_on_same_line()) {
                    break;
                }
                // Keep scientific notation ambiguous even when e is the declared variable.
                if let Kind::Variable(name) = self.peek()
                    && (name == 'e' || !literal_number)
                {
                    break;
                }
                let pi_product = first == Some(Kind::Pi)
                    || (first == Some(Kind::Imaginary) && self.follows_on_same_line())
                    || (self.peek() == Kind::Pi
                        && matches!(
                            first,
                            Some(
                                Kind::Number(_)
                                    | Kind::Frac
                                    | Kind::Root(_)
                                    | Kind::TexRoot
                                    | Kind::LParen
                                    | Kind::LeftSize
                            )
                        ));
                // A braced fraction delimits its denominator. A following root
                // on the same line is a factor, as in (3/4) * sqrt(2).
                let fraction_root = (first == Some(Kind::Frac)
                    || self.substitution.is_some()
                        && matches!(first, Some(Kind::Variable(_)))
                        && primary.next().is_none())
                    && matches!(self.peek(), Kind::Root(_) | Kind::TexRoot)
                    && self.follows_on_same_line();
                if saw_slash || !(literal_number || pi_product || fraction_root) {
                    return Err(Fault::unsupported(
                        "use explicit multiplication or group the denominator",
                    )
                    .at(self.offset()));
                }
                Arithmetic::Multiply
            } else {
                break;
            };
            let previous = start;
            start = self.cursor;
            let rhs = self.signed(depth)?;
            if matches!(op, Arithmetic::Divide) {
                self.check_divisor(&rhs, offset)?;
                lhs = self
                    .rational_dividend(lhs, &rhs, offset)
                    .map_err(|e| e.at(offset))?;
            }
            if grouped && !matches!(self.domain, Domain::Choices(_)) {
                // A declared variable establishes polynomial notation even if it
                // cancels. Leave numeric spellings such as 0.1(6) undecided.
                let factors = &self.tokens[previous..self.cursor];
                self.budget.charge(factors.len() as u64)?;
                if !factors.iter().any(|t| {
                    matches!(
                        t.kind,
                        Kind::Variable(_) | Kind::Indeterminate(_) | Kind::Imaginary
                    )
                }) && !grouped_constant::scaled_product(
                    self.input,
                    &self.tokens[previous..start],
                    &self.tokens[start..self.cursor],
                ) {
                    return Err(Fault::unsupported(
                        "use explicit multiplication between numeric factors",
                    )
                    .at(offset));
                }
            }
            lhs = lhs
                .calculate(op, rhs, self.budget)
                .map_err(|e| e.at(offset))?;
        }
        Ok(lhs)
    }

    // The same bounded substitution applies to an atom in the base
    // and a single variable used as an unbraced exponent.
    fn substituted_atom(&mut self) -> Result<Constant, Fault> {
        let at = self.offset();
        let Some(x) = self.substitution else {
            return Err(Fault::unsupported("missing calculation value").at(at));
        };
        self.budget
            .charge(x.0.len() as u64 + 1)
            .map_err(|e| e.at(at))?;
        self.cursor += 1;
        Ok(x.clone())
    }

    fn charge_operand(&mut self, depth: usize) -> Result<(), Fault> {
        if depth > self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        self.budget.charge(1)
    }

    fn signed(&mut self, depth: usize) -> Result<Term, Fault> {
        self.charge_operand(depth)?;
        if self.take(Kind::Minus) {
            return self.signed(depth + 1)?.neg(self.budget);
        }
        if self.take(Kind::Plus) {
            return self.signed(depth + 1);
        }
        let offset = self.offset();
        let mut base = match self.peek() {
            Kind::Call(op) => self.call(op, depth).map_err(|mut e| {
                e.offset.get_or_insert(offset);
                e
            })?,
            Kind::Euler => {
                self.cursor += 1;
                self.exponential_base().map_err(|e| e.at(offset))?
            }
            Kind::Exp => self.exponential(depth)?,
            Kind::Ln | Kind::Log => self.logarithm(depth)?,
            Kind::Trig(function) | Kind::InverseTrig(function) => {
                self.trig_argument(function, depth)?
            }
            Kind::Number(s) => {
                self.cursor += 1;
                Term::Polynomial(Poly::constant(
                    decimal(s, self.budget).map_err(|e| e.at(offset))?,
                ))
            }
            Kind::Pi => {
                self.cursor += 1;
                Term::Constant(Constant::pi(self.budget).map_err(|e| e.at(offset))?)
            }
            Kind::Imaginary => {
                self.cursor += 1;
                let one = checked(Q::one(), self.budget).map_err(|e| e.at(offset))?;
                Term::from_complex(crate::complex::Complex::imaginary(Constant::rational(one)))
            }
            kind @ (Kind::Conjugate | Kind::TexConjugate) => {
                self.cursor += 1;
                let z = if kind == Kind::TexConjugate {
                    self.group(depth)?
                } else {
                    self.require(Kind::LParen, "conjugation requires parentheses")?;
                    let arg = self.sum(depth + 1)?;
                    self.require(Kind::RParen, "expected closing conjugation parenthesis")?;
                    arg
                };
                Term::from_complex(z.into_complex()?.conjugate())
            }
            Kind::Indeterminate(index) => {
                self.cursor += 1;
                Term::Multivariate(
                    crate::multivariate::Polynomial::variable(index, self.budget)
                        .map_err(|e| e.at(offset))?,
                )
            }
            Kind::Variable(_) if self.substitution.is_some() => {
                Term::from_constant(self.substituted_atom()?)
            }
            Kind::Variable(_) => {
                if !self.variable_in_scope {
                    return Err(
                        Fault::unsupported("a finite-set member must be a constant").at(offset)
                    );
                }
                self.cursor += 1;
                let term = Term::Polynomial(Poly::variable(self.budget).map_err(|e| e.at(offset))?);
                if matches!(self.domain, Domain::RationalFunction(_)) {
                    Term::Function(term.into_function()?)
                } else {
                    term
                }
            }
            Kind::LParen | Kind::LeftSize if self.opens_parenthesis() => {
                let sized = self.take(Kind::LeftSize);
                self.cursor += 1;
                let value = self.sum(depth + 1)?;
                if sized {
                    self.require(Kind::RightSize, "expected a matching TeX right delimiter")?;
                }
                self.require(Kind::RParen, "expected closing parenthesis")?;
                value
            }
            Kind::Frac => {
                self.cursor += 1;
                let a = self.group(depth)?;
                let b = self.group(depth)?;
                self.check_divisor(&b, offset)?;
                let a = self
                    .rational_dividend(a, &b, offset)
                    .map_err(|e| e.at(offset))?;
                a.calculate(Arithmetic::Divide, b, self.budget)
                    .map_err(|e| e.at(offset))?
            }
            Kind::Binom => {
                self.cursor += 1;
                let n = self.group(depth)?.constant().map_err(|e| e.at(offset))?;
                let k = self.group(depth)?.constant().map_err(|e| e.at(offset))?;
                Term::Polynomial(Poly::constant(
                    binomial(n, k, self.budget).map_err(|e| e.at(offset))?,
                ))
            }
            kind @ (Kind::Root(_) | Kind::TexRoot) => {
                let offset = self.offset();
                self.cursor += 1;
                let index = match kind {
                    Kind::Root(n) => n,
                    _ if self.take(Kind::LBracket) => {
                        let n = self.unsigned_exponent()?;
                        self.require(Kind::RBracket, "expected closing root index bracket")?;
                        n
                    }
                    _ => 2,
                };
                let start = self.cursor;
                let arg = if kind == Kind::TexRoot {
                    self.group(depth)?
                } else {
                    self.require(Kind::LParen, "root requires a parenthesized argument")?;
                    let arg = self.sum(depth + 1)?;
                    self.require(Kind::RParen, "expected closing root parenthesis")?;
                    arg
                };
                if index == 2
                    && !matches!(self.domain, Domain::Complex)
                    && let Term::Polynomial(p) = &arg
                    && let [q] = p.0.as_slice()
                    && q.bits() > 32
                    && q.is_positive()
                    && let Some(root) = grouped_constant::square_root(
                        q,
                        &self.tokens[start + 1..self.cursor - 1],
                        self.budget,
                    )
                    .map_err(|e| e.at(offset))?
                {
                    root
                } else {
                    self.root(arg, index).map_err(|e| e.at(offset))?
                }
            }
            open @ (Kind::Bar | Kind::Abs | Kind::LVert | Kind::LeftBar) => {
                self.cursor += 1;
                let close = match open {
                    Kind::Abs => {
                        self.require(Kind::LParen, "abs requires a parenthesized argument")?;
                        Kind::RParen
                    }
                    Kind::LVert => Kind::RVert,
                    Kind::LeftBar => Kind::RightBar,
                    _ => Kind::Bar,
                };
                let inner = self.sum(depth + 1)?;
                self.require(close, "expected matching absolute-value delimiter")?;
                if matches!(self.domain, Domain::Complex) {
                    Term::from_constant(
                        inner
                            .into_complex()?
                            .modulus(self.budget)
                            .map_err(|e| e.at(offset))?,
                    )
                } else {
                    let real_fraction = matches!(&inner, Term::Function(_))
                        && (self.declared_derivative()
                            || self.allows_real_fraction().map_err(|e| e.at(offset))?);
                    match inner.absolute(real_fraction).map_err(|e| e.at(offset))? {
                        Term::Magnitude(p)
                            if self.allows_root_identity().map_err(|e| e.at(offset))? =>
                        {
                            Term::InferredRoot(Box::new(crate::polynomial_root::Root::absolute(p)))
                        }
                        other => other,
                    }
                }
            }
            Kind::LBrace => {
                return Err(
                    Fault::unsupported("standalone brace groups are ambiguous").at(self.offset())
                );
            }
            _ => {
                return Err(
                    Fault::parse("expected a number, variable or grouped expression")
                        .at(self.offset()),
                );
            }
        };
        if self.peek() == Kind::Factorial {
            let at = self.offset();
            if !self.follows_on_same_line() {
                return Err(Fault::unsupported(
                    "factorial must follow its operand on the same line",
                )
                .at(at));
            }
            self.cursor += 1;
            if self.peek() == Kind::Factorial {
                return Err(Fault::unsupported("multiple factorial signs are unsupported").at(at));
            }
            let n = base.constant().map_err(|e| e.at(at))?;
            base = Term::Polynomial(Poly::constant(
                factorial(n, self.budget).map_err(|e| e.at(at))?,
            ));
        }
        let power_offset = self.offset();
        if !self.take(Kind::Pow) {
            return Ok(base);
        }

        let closing = if self.take(Kind::LBrace) {
            Some((Kind::RBrace, "expected closing exponent brace"))
        } else if self.take(Kind::LParen) {
            Some((Kind::RParen, "expected closing exponent parenthesis"))
        } else {
            None
        };
        // A literal exponent skips recursive expression parsing, but its
        // delimiters still add syntax depth just as in a calculated power.
        if closing.is_some() && depth >= self.budget.limits.depth {
            return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
        }
        if let Some(scanned) = self.positive_base_exponent_ahead(&base, closing.is_some()) {
            self.budget
                .charge(scanned as u64)
                .map_err(|e| e.at(power_offset))?;
            return self.positive_base_power(
                base,
                closing.map(|(end, _)| end),
                depth,
                power_offset,
            );
        }
        // A worked choice can show a substitution before reducing an
        // exponent, e.g. 2^{(5+3)/4}. Evaluate that group with the same
        // limits and feed the result to the usual power checks below.
        // In earlier symbolic working only, the domain screen has
        // limited grouped powers to sums of unsigned integer literals.
        let calculated = closing.is_some()
            && (matches!(self.domain, Domain::Choices(_))
                || self.checking_calculation
                    && matches!(
                        self.domain,
                        Domain::Multivariate(_) | Domain::RationalFunction(_)
                    ));
        let mut negative = !calculated && self.negative_sign();
        let single = closing.is_none()
            && self.substitution.is_some()
            && matches!(self.peek(), Kind::Variable(_));
        let (mut n, mut d) = if calculated || single {
            let q = if single {
                self.substituted_atom()?.into_rational().map_err(|_| {
                    Fault::unsupported("nonrational calculation exponent").at(power_offset)
                })?
            } else {
                self.sum(depth + 1)?.constant()?
            };
            negative ^= q.is_negative();
            let q = q.ratio();
            let limit = |_| Fault::limit("calculation exponent exceeds 32 bits").at(power_offset);
            (
                u32::try_from(q.numer().magnitude()).map_err(limit)?,
                u32::try_from(q.denom()).map_err(limit)?,
            )
        } else if closing.is_some() && self.take(Kind::Frac) {
            if depth + 1 >= self.budget.limits.depth {
                return Err(Fault::limit("syntax depth exceeded").at(self.offset()));
            }
            self.require(Kind::LBrace, "expected a braced exponent numerator")?;
            negative ^= self.negative_sign();
            let n = self.unsigned_exponent()?;
            self.require(Kind::RBrace, "expected closing exponent numerator brace")?;
            (n, self.braced_exponent()?)
        } else {
            let n = self.unsigned_exponent()?;
            let d = if closing.is_some() && self.take(Kind::Div) {
                self.unsigned_exponent()?
            } else {
                1
            };
            (n, d)
        };
        if let Some((end, message)) = closing {
            if matches!(
                self.peek(),
                Kind::Plus | Kind::Minus | Kind::Mul | Kind::Div | Kind::Pow | Kind::Variable(_)
            ) {
                return Err(Fault::unsupported(
                    "expected an integer or a grouped fraction exponent",
                )
                .at(self.offset()));
            }
            self.require(end, message)?;
        }
        if d == 0 {
            return Err(
                Fault::new(Status::Inconclusive, "zero denominator in exponent").at(power_offset),
            );
        }
        if d != 1 {
            let common = num_integer::gcd(n, d);
            n /= common;
            d /= common;
            if d != 1 {
                base = self.root(base, d).map_err(|e| e.at(power_offset))?;
            }
        }
        // A formal polynomial zeroth power is always one. Don't use
        // that convention to infer a root identity if 0^0 may occur,
        // even when the potential zero appears after the root.
        if n == 0 && matches!(&base, Term::Polynomial(p) if p.0.len() != 1) {
            self.root_scope = RootScope::Blocked;
        }
        if n == 0
            && self.checking_calculation
            && matches!(&base, Term::Polynomial(p) if p.0.is_empty())
        {
            return Err(
                Fault::unsupported("zero to the zeroth power in a calculation").at(power_offset),
            );
        }
        if n == 0 && matches!(self.domain, Domain::Complex) {
            return base
                .into_complex()?
                .power_zero(self.budget)
                .map_err(|e| e.at(power_offset));
        }
        if negative
            && n != 0
            && matches!(&base, Term::Polynomial(p) if p.0.len() > 1)
            && self
                .can_divide_by_polynomial(power_offset)
                .map_err(|e| e.at(power_offset))?
        {
            base = Term::Function(base.into_function()?);
        }
        base.pow(n, negative, self.budget)
            .map_err(|e| e.at(power_offset))
    }

    fn root(&mut self, arg: Term, index: u32) -> Result<Term, Fault> {
        if matches!(self.domain, Domain::Complex) {
            arg.into_complex()?.root(index, self.budget)
        } else if index == 2
            && (matches!(&arg, Term::Polynomial(p) if p.0.len() > 1)
                || matches!(&arg, Term::Function(_)))
            && self.allows_real_fraction()?
        {
            Ok(Term::PrincipalRoot {
                radicand: arg.into_function()?,
                negative: false,
            })
        } else if index == 2
            && let Term::Polynomial(p) = &arg
            && p.0.len() > 1
            && self.allows_root_identity()?
        {
            Ok(Term::InferredRoot(Box::new(
                crate::polynomial_root::Root::principal(arg.polynomial()?),
            )))
        } else if index == 2
            && let Term::Constant(c) = arg
        {
            use crate::constant::{Denesting, SignedRoot};
            match c.reduce_square_root(self.budget)? {
                Denesting::Exact(value) => Ok(Term::from_constant(value)),
                Denesting::Outside(square, _) if self.allows_root(RootScope::Scalar)? => Ok(
                    Term::SignedRoot(Box::new(SignedRoot::principal(square, self.budget)?)),
                ),
                Denesting::Outside(_, why) => Err(Fault::unsupported(why)),
            }
        } else {
            arg.indexed_root(index, self.budget)
        }
    }

    fn unsigned_exponent(&mut self) -> Result<u32, Fault> {
        let Kind::Number(s) = self.peek() else {
            return Err(
                Fault::unsupported("expected unsigned integer in root index or exponent")
                    .at(self.offset()),
            );
        };
        if s.contains('.') {
            return Err(Fault::unsupported("decimal root index or exponent").at(self.offset()));
        }
        let n = s.parse().map_err(|_| {
            Fault::limit("root index or exponent exceeds 32 bits").at(self.offset())
        })?;
        self.cursor += 1;
        Ok(n)
    }

    fn negative_sign(&mut self) -> bool {
        if self.take(Kind::Minus) {
            return true;
        }
        self.take(Kind::Plus);
        false
    }

    fn braced_exponent(&mut self) -> Result<u32, Fault> {
        self.require(
            Kind::LBrace,
            "expected a braced integer in the exponent fraction",
        )?;
        let n = self.unsigned_exponent()?;
        self.require(Kind::RBrace, "expected closing exponent fraction brace")?;
        Ok(n)
    }

    fn group(&mut self, depth: usize) -> Result<Term, Fault> {
        self.require(Kind::LBrace, "TeX argument requires braces")?;
        let value = self.sum(depth + 1)?;
        self.require(Kind::RBrace, "expected closing argument brace")?;
        Ok(value)
    }
}

// Evaluate a deduction at the exact value already supplied in this
// calculation. Keep the original tokens and grouping, including every
// denominator, and evaluate at the atom before any cancellation.
pub(crate) fn check_deduction(
    input: &str,
    equation: &str,
    domain: &Domain,
    name: char,
    x: &Constant,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<(), Fault> {
    let at = crate::extraction::pos(input, equation);
    let syntax = Domain::Math(name, AnswerType::Auto);
    let tokens = lex(equation, at, Some(name), AnswerType::Auto, &syntax, budget)?;
    *used += tokens.len() - 1;
    if *used > budget.limits.tokens {
        return Err(Fault::limit("choice calculation exceeds syntax limits").at(at));
    }
    let mut involved = false;
    for t in &tokens {
        if let Kind::Variable(c) = t.kind {
            if c != name {
                return Err(Fault::unsupported("different symbol in calculation").at(at));
            }
            involved = true;
        }
    }
    if !involved {
        return Err(
            Fault::unsupported("calculation does not involve the submitted quantity").at(at),
        );
    }
    let mut parser = Parser::new(input, domain, tokens, budget);
    parser.substitution = Some(x);
    parser.checking_calculation = true;
    #[derive(PartialEq)]
    enum Number {
        Exact(Constant),
        Log(Box<crate::logarithm::Logarithm>),
    }
    let normalize = |term: Term| -> Result<_, Fault> {
        match term {
            Term::Log(value) => Ok(Number::Log(value)),
            term => Ok(Number::Exact(term.into_constant()?)),
        }
    };
    let left = normalize(parser.sum(0)?)?;
    parser.require(
        Kind::Relation(Op::Eq),
        "expected an equality in a calculation",
    )?;
    loop {
        if normalize(parser.sum(0)?)? != left {
            return Err(Fault::unsupported("inconsistent choice calculation").at(at));
        }
        if !parser.take(Kind::Relation(Op::Eq)) {
            break;
        }
    }
    parser.end()?;
    Ok(())
}

// Check a numeric link in a worked calculation. Operate directly
// on the original span, never recursively invoke answer extraction.
pub(crate) fn calculation_constant(
    input: &str,
    s: &str,
    domain: &Domain,
    point: Option<(char, &Constant)>,
    used: &mut usize,
    budget: &mut Budget,
) -> Result<Constant, Fault> {
    let syntax = match domain {
        Domain::Math('x', AnswerType::Count) => AnswerType::Count,
        _ => AnswerType::Auto,
    };
    let at = crate::extraction::pos(input, s);
    // Even a signed TeX fraction fits in eight tokens. Near the shared
    // limit leave the order of lexical and arithmetic errors to the lexer.
    if point.is_none()
        && budget.limits.tokens.saturating_sub(*used) >= 8
        && let Some((q, count)) = literal::short_number(s, at, budget)?
    {
        *used += count;
        return Term::Polynomial(q).into_constant();
    }
    let tokens = lex(s, at, point.map(|(v, _)| v), syntax, domain, budget)?;
    *used += tokens.len() - 1;
    if *used > budget.limits.tokens {
        return Err(Fault::limit(if matches!(domain, Domain::Choices(_)) {
            "choice calculation exceeds syntax limits"
        } else {
            "calculation exceeds syntax limits"
        })
        .at(at));
    }
    let mut parser = Parser::new(input, domain, tokens, budget);
    // A numeric claim must stand on its own, even where formal
    // polynomial syntax would interpret an empty product as one.
    parser.checking_calculation = true;
    let Some((_, x)) = point else {
        let mut parser = parser.without_variable();
        let value = parser.choice_reduction()?.into_constant()?;
        parser.end()?;
        return Ok(value);
    };
    // Accept a polynomial or its absolute value. Neither can introduce
    // or hide an excluded point when evaluated at the proposed number.
    let (poly, absolute) = match parser.sum(0)? {
        Term::Magnitude(p) => (p, true),
        t => (t.polynomial()?, false),
    };
    parser.end()?;
    // Horner evaluation over the exact constants, including roots.
    let mut acc = Constant::default();
    for c in poly.0.iter().rev() {
        acc = Constant::rational(c.clone()).add_product(&acc, x, false, budget)?;
    }
    if absolute && acc.sign(budget)?.is_lt() {
        acc = acc.neg();
    }
    Ok(acc)
}

pub(crate) fn must_propagate(fault: &Fault) -> bool {
    matches!(
        fault.status,
        Status::ResourceLimitExceeded
            | Status::Timeout
            | Status::Cancelled
            | Status::InternalExecutionFailure
    )
}

// Established from the submission before comparison to any reference.
// A surrounding calculation may hide a cancelled factor's exclusions
// even if the final polynomial is defined everywhere.
#[derive(Clone, Copy)]
pub(super) struct CandidateContext<'a> {
    pub(super) label: Option<char>,
    pub(super) scalar: Option<crate::extraction::ScalarLabel<'a>>,
    pub(super) standalone_math: bool,
}

impl CandidateContext<'_> {
    pub(super) fn confirm_label(
        &mut self,
        domain: &Domain,
        budget: &mut Budget,
    ) -> Result<Option<char>, Fault> {
        if let Some(scalar) = self.scalar.take() {
            budget.charge(0)?;
            self.label = scalar.confirmed(domain);
            budget.charge(0)?;
        }
        Ok(self.label)
    }
}

pub(crate) enum Operand<'a, 'input> {
    Reference(Extraction),
    Candidate(Extraction, &'a mut CandidateContext<'input>),
}

fn listed_set_text(s: &str) -> bool {
    // Ordinary ASCII scalar expressions never contain a leading set marker.
    if s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii() && !c.is_ascii_whitespace() && *c != b'\\')
    {
        return false;
    }
    matches!(s, "∅" | r"\emptyset" | r"\varnothing")
        || s.strip_prefix(r"\left")
            .unwrap_or(s)
            .trim_start()
            .starts_with(r"\{")
}

pub(super) fn parse<'input>(
    input: &'input str,
    operand: Operand<'_, 'input>,
    domain: &Domain,
    budget: &mut Budget,
) -> Result<crate::Parsed, Fault> {
    let plain_value = |value| crate::Parsed {
        value,
        formal: false,
    };
    if input.len() > budget.limits.input_bytes {
        return Err(Fault::limit("input byte limit exceeded"));
    }
    budget.charge(1 + input.len() as u64)?;
    let mode = match operand {
        Operand::Reference(Extraction::Gsm8k) => Extraction::Gsm8k,
        Operand::Reference(_) => Extraction::Strict,
        Operand::Candidate(mode, _) => mode,
    };
    // A bare strict literal has no wrappers, assignments or unit suffix.
    let plain = mode == Extraction::Strict && matches!(domain, Domain::Math('x', AnswerType::Auto));
    if plain && let Some((q, _)) = literal::short_number(input, 0, budget)? {
        budget.charge(0)?;
        return Ok(plain_value(Value::Scalar(q)));
    }
    // Locate the complete response before examining its final line.
    // Keep the original input for field inference and diagnostic offsets.
    let visible = if matches!(mode, Extraction::Completion | Extraction::FinalLine) {
        crate::extraction::without_reasoning(input)?
    } else {
        input
    };
    let written =
        if matches!(domain, Domain::Math('x', AnswerType::Auto)) && mode != Extraction::Gsm8k {
            crate::extraction::written_fields(input, mode, domain)
                .map(|fields| Domain::Assignments(std::sync::Arc::new(fields)))
        } else {
            None
        };
    let domain = written.as_ref().unwrap_or(domain);
    let mut suffix = crate::units::Suffix::new(input, domain);
    let (s, text) = if mode == Extraction::Gsm8k {
        crate::extraction::gsm8k(input, matches!(operand, Operand::Reference(_)))?
    } else {
        let s = extract(input, visible, mode, domain, &mut suffix, budget)?;
        if matches!(domain, Domain::Math('x', AnswerType::Auto)) {
            if mode == Extraction::Completion && suffix.found.is_none() && s.starts_with(r"\boxed{")
            {
                return collection::ordered_integers(input, s, true, budget).map(plain_value);
            }
            if matches!(
                operand,
                Operand::Reference(Extraction::Completion)
                    | Operand::Candidate(Extraction::Completion, _)
            ) && matches!(s.as_bytes().first(), Some(b'-' | b'0'..=b'9'))
                && suffix.found.is_none()
                && collection::integer_key(s)
                && (mode == Extraction::Completion || s == input.trim())
            {
                if mode == Extraction::Completion {
                    crate::extraction::check_integer_list(
                        AnswerSource { input, visible },
                        s,
                        domain,
                    )?;
                }
                return collection::ordered_integers(input, s, false, budget).map(plain_value);
            }
        }
        let s = suffix.peel(s)?;
        (s, std::borrow::Cow::Borrowed(s))
    };
    let offset = s.as_ptr() as usize - input.as_ptr() as usize;
    // In other modes the visible answer and any units must be checked
    // first. Keep room for the end sentinel when binding a completion.
    if (!plain || input.len() != s.len())
        && matches!(domain, Domain::Math('x', AnswerType::Auto))
        && suffix.found.is_none()
        && mode != Extraction::Gsm8k
        && let Some((q, tokens)) = literal::short_number(s, offset, budget)?
    {
        let value = Value::Scalar(q);
        if mode != Extraction::Strict {
            let prior = crate::extraction::visible_prefix(visible, s);
            let history = crate::extraction::ScalarHistory::check(prior, 'x', s, offset)?;
            let confirmed = crate::extraction::may_repeat_fraction(prior, 'x')
                && symbolic::confirm_rational_display(
                    input, visible, s, domain, &value, tokens, budget,
                )?;
            if !confirmed && let Operand::Candidate(Extraction::Completion, context) = operand {
                context.scalar = crate::extraction::check_scalar(
                    input, history, s, domain, &value, tokens, budget,
                )?;
            }
        }
        budget.charge(0)?;
        return Ok(plain_value(value));
    }
    let mut formal = false;
    let value = parse_expression(
        Expression {
            source: AnswerSource { input, visible },
            s,
            text,
            suffix,
            mode,
            written: written.is_some(),
        },
        operand,
        domain,
        budget,
        &mut formal,
    )?;
    Ok(crate::Parsed { value, formal })
}

// Keep the complete expression parser and its state off the literal path.
struct Expression<'input> {
    source: AnswerSource<'input>,
    s: &'input str,
    text: std::borrow::Cow<'input, str>,
    suffix: crate::units::Suffix<'input>,
    mode: Extraction,
    written: bool,
}

fn parse_expression<'input>(
    expression: Expression<'input>,
    operand: Operand<'_, 'input>,
    domain: &Domain,
    budget: &mut Budget,
    formal: &mut bool,
) -> Result<Value, Fault> {
    let Expression {
        source,
        s,
        text,
        mut suffix,
        mode,
        written,
    } = expression;
    let AnswerSource { input, visible } = source;
    let external_index = if matches!(domain, Domain::Periodic(_)) && mode == Extraction::Completion
    {
        crate::extraction::periodic_index(input)
    } else {
        None
    };
    let (variable, answer_type) = match domain {
        Domain::Choices(labels) => return choice::parse(input, s, *labels, budget),
        Domain::Math(variable, answer_type) => (Some(*variable), *answer_type),
        Domain::RationalFunction(variable)
        | Domain::LinearFactorization(variable)
        | Domain::Periodic(variable) => (Some(*variable), AnswerType::Auto),
        Domain::Matrix
        | Domain::Complex
        | Domain::TupleSet
        | Domain::Assignments(_)
        | Domain::Multivariate(_) => (None, AnswerType::Auto),
        Domain::Numeric {
            mixed_numbers: true,
            ..
        } => (None, AnswerType::MixedNumber),
        Domain::Numeric { .. } => (None, AnswerType::Auto),
    };
    let offset = s.as_ptr() as usize - input.as_ptr() as usize;
    if mode == Extraction::Completion
        && matches!(answer_type, AnswerType::Tuple | AnswerType::Interval)
    {
        crate::extraction::check_shape(input, visible, s, domain)?;
    }
    // Recognize a possible spatial relation before treating z=... as
    // a scalar assignment or y=... as a two-dimensional graph. The
    // multivariate parser below checks that all three axes survive.
    let coordinates = matches!(domain, Domain::Math('x', AnswerType::Auto))
        && suffix.found.is_none()
        && s.contains('=')
        && s.contains('y')
        && s.contains('x');
    let spatial = coordinates && s.contains('z');
    // Single solved parameters use the same closed-value grammar as
    // multi-field assignments. Extract first so an intermediate equation
    // cannot set the schema of a later scalar answer.
    let single = if matches!(domain, Domain::Math('x', AnswerType::Auto))
        && mode != Extraction::Gsm8k
        && suffix.found.is_none()
        && !spatial
        && s.starts_with(crate::assignments::parameter)
        && let Some(rhs) = s[1..].trim_start().strip_prefix('=')
        && !rhs.contains('=')
        && !symbolic::self_referential(s, rhs)
    {
        let name = s.as_bytes()[0] as char;
        if mode != Extraction::Strict {
            crate::extraction::check_single(source, s, name, rhs.trim(), domain)?;
        }
        Some(Domain::Assignments(std::sync::Arc::new(
            crate::assignments::Fields::parse(&s[..1]).map_err(Fault::unsupported)?,
        )))
    } else {
        None
    };
    let domain = single.as_ref().unwrap_or(domain);
    if suffix.found.is_none() {
        if answer_type == AnswerType::Tuple
            && let Some(point) = point::point(input, s, domain, mode, budget)?
        {
            return Ok(point);
        }
        if let Domain::Assignments(fields) = domain
            && !written
            && single.is_none()
            && linear_system::starts(s, fields)
        {
            return linear_system::read(
                input,
                s,
                fields,
                matches!(operand, Operand::Candidate(..)),
                budget,
            );
        }
        if matches!(
            domain,
            Domain::Math('x', AnswerType::Auto) | Domain::Assignments(_)
        ) {
            if let Some(header) = named_tuple::header(s) {
                return named_tuple::parse(source, s, header, domain, mode, budget);
            }
            if mode == Extraction::Completion
                && (s.starts_with('(') || s.starts_with(r"\left("))
                && s.contains(',')
                && let Some(names) = crate::extraction::tuple_heading_names(source, s)
            {
                return named_tuple::parse(
                    source,
                    s,
                    named_tuple::Binding::in_heading(names, s),
                    domain,
                    mode,
                    budget,
                );
            }
        }
    }
    if let Domain::LinearFactorization(name) = domain {
        if let Some((_, at)) = suffix.found {
            return Err(
                Fault::unsupported("a polynomial factorization cannot carry a unit").at(at),
            );
        }
        return factorization::parse(source, s, *name, domain, mode, budget);
    }
    if matches!(domain, Domain::Math(_, AnswerType::Auto))
        && suffix.found.is_none()
        && let Some((op, argument)) = matrix::ScalarOp::read(s)
    {
        if mode != Extraction::Strict {
            crate::extraction::check_linear_operation(
                source,
                s,
                domain,
                op.heading(),
                "expected a standalone determinant or trace",
            )?;
        }
        return op.parse(input, argument, offset, budget);
    }
    if matches!(
        domain,
        Domain::Matrix | Domain::Math(_, AnswerType::Auto | AnswerType::Tuple)
    ) && let Some((op, argument)) = vector::Op::read(s)
    {
        if let Some((_, at)) = suffix.found {
            return Err(Fault::unsupported("units on vector operations are unsupported").at(at));
        }
        if mode != Extraction::Strict {
            crate::extraction::check_linear_operation(
                source,
                s,
                domain,
                op.heading(),
                "expected a standalone vector operation",
            )?;
        }
        return op.parse(input, argument, offset, domain, budget);
    }
    if matches!(domain, Domain::Matrix)
        || (matches!(domain, Domain::Math(_, AnswerType::Auto)) && matrix::starts(s))
    {
        if let Some((_, at)) = suffix.found {
            return Err(Fault::unsupported("units on matrices are unsupported").at(at));
        }
        if mode != Extraction::Strict {
            crate::extraction::check_matrix(source, s, domain)?;
        }
        return matrix::parse(input, s, offset, budget);
    }
    if matches!(domain, Domain::Math(_, AnswerType::Auto))
        && suffix.found.is_none()
        && let Some(literal) = binary::literal(s, offset, budget)?
    {
        if mode != Extraction::Strict {
            let truth = matches!(literal, Value::Binary(binary::Family::TrueFalse, _));
            crate::extraction::check_binary(source, s, domain, truth)?;
        }
        budget.charge(0)?;
        return Ok(literal);
    }
    if let Domain::Math(ambient, AnswerType::Auto) = domain
        && *ambient == 'x'
        && suffix.found.is_none()
        && s.contains('n')
        && let Some(((name, count), body)) = s
            .split_once('=')
            .and_then(|(lhs, rhs)| {
                definition::sequence_name(lhs.trim()).map(|label| (label, rhs.trim()))
            })
            .or_else(|| {
                if mode != Extraction::Completion || s.contains('=') {
                    return None;
                }
                crate::extraction::sequence_heading(source, s).map(|label| (label, s))
            })
    {
        let at = body.as_ptr() as usize - input.as_ptr() as usize;
        if count == 6 && budget.limits.depth == 0 {
            return Err(Fault::limit("syntax depth exceeded by sequence index").at(at));
        }
        if mode != Extraction::Strict {
            crate::extraction::check_sequence(source, s, name, domain)?;
        }
        if let Some((_, exponent)) = body.split_once('^')
            && exponent
                .trim_start()
                .strip_prefix(['{', '('])
                .unwrap_or(exponent.trim_start())
                .trim_start()
                .starts_with('n')
        {
            return power::indexed_power(input, body, at, Some((name, count)), budget);
        }
        let (value, _) = definition::Signature::sequence(name, count, body).parse(input, budget)?;
        return Ok(value);
    }
    if let Domain::Math(ambient, AnswerType::Auto) = domain
        && suffix.found.is_none()
        && !spatial
        && let Some(signature) = definition::Signature::read(s, *ambient)
    {
        let (value, used) = signature.parse(input, budget)?;
        if mode != Extraction::Strict {
            match &value {
                Value::Definition(definition::Output::Function(_), _)
                | Value::RationalDefinition(..) => crate::extraction::check_definition(
                    source,
                    s,
                    domain,
                    matches!(value, Value::Definition(..)),
                )?,
                Value::Definition(definition::Output::CartesianLine, _) => {
                    if let Some(prior) =
                        crate::extraction::check_cartesian_line(source, s, domain, budget)?
                    {
                        line_claims::check(
                            source,
                            crate::extraction::LineHistory::Explicit(prior),
                            &value,
                            used,
                            budget,
                        )?;
                    }
                }
                Value::Definition(definition::Output::PolynomialGraph, polynomial) => {
                    let mut graph_tokens = used;
                    if let Some(earlier) =
                        crate::extraction::check_graph(source, s, domain, polynomial.0.len() - 1)?
                    {
                        let at = earlier.as_ptr() as usize - input.as_ptr() as usize;
                        let conflict = || {
                            Fault::new(
                                crate::Status::Inconclusive,
                                "expected the same polynomial graph",
                            )
                            .at(at)
                        };
                        let (previous, count) = definition::Signature::read(earlier, 'x')
                            .ok_or_else(conflict)?
                            .parse(input, budget)?;
                        if used + count > budget.limits.tokens {
                            return Err(Fault::limit(
                                "syntax token limit exceeded by repeated graph",
                            )
                            .at(at));
                        }
                        if previous != value {
                            return Err(conflict());
                        }
                        graph_tokens += count;
                    }
                    if mode == Extraction::Completion
                        && let Ok(quadratic) = polynomial.0.as_slice().try_into()
                    {
                        conic::graph(source, s, quadratic, graph_tokens, budget)?;
                    }
                }
                _ => unreachable!("expected a function or graph signature"),
            }
        }
        return Ok(value);
    }
    // Equality up to nonzero rational scale is independent of any restriction
    // on the coordinates. An automatic comparison can only confirm this identity.
    // Keep the existing y=... output grammar above and the original comparison
    // domain in the verifier. Only the local parser uses the generators.
    let coordinates = coordinates && single.is_none();
    let (domain, variable) = if coordinates {
        (coordinate_domain(spatial), None)
    } else {
        (domain, variable)
    };
    let listed_set = matches!(domain, Domain::Math(_, AnswerType::Auto)) && listed_set_text(s);
    let written_parts = matches!(domain, Domain::Math('x', AnswerType::Auto))
        && suffix.found.is_none()
        && matches!(
            operand,
            Operand::Reference(Extraction::Completion)
                | Operand::Candidate(Extraction::Completion, _)
        )
        && s.contains(':')
        && s.split(':').all(|term| {
            let term = term.trim();
            !term.is_empty() && !term.starts_with('0') && term.bytes().all(|b| b.is_ascii_digit())
        });
    let syntax = if written_parts {
        AnswerType::Ratio
    } else if listed_set {
        AnswerType::Set
    } else {
        answer_type
    };
    let mut tokens = match lex(&text, offset, variable, syntax, domain, budget) {
        Ok(tokens) => tokens,
        Err(fault)
            if fault.status == Status::UnsupportedExpression
                && matches!(domain, Domain::Math('x', AnswerType::Auto))
                && suffix.found.is_none()
                && !listed_set
                && mode != Extraction::Gsm8k
                && let Some(surface) = symbolic::infer(s) =>
        {
            let name = match surface {
                symbolic::Surface::Expression(names) => {
                    return symbolic::parse(source, s, names, mode, domain, budget);
                }
                symbolic::Surface::Comparison(name) => name,
            };
            if mode != Extraction::Strict {
                crate::extraction::standalone_constraint(source, s, domain)?;
            }
            let legacy_bound = fault
                .offset
                .and_then(|p| p.checked_sub(offset))
                .and_then(|at| parameter_range::subject(s, at))
                == Some(name);
            return parameter_range::inferred_relation(input, s, name, legacy_bound, budget);
        }
        Err(fault)
            if fault.status == Status::UnsupportedExpression
                && matches!(domain, Domain::Math('x', AnswerType::Auto))
                && suffix.found.is_none()
                && !listed_set
                && mode != Extraction::Gsm8k
                && let Some(at) = fault.offset.and_then(|p| p.checked_sub(offset))
                && let Some(name) = parameter_range::subject(s, at) =>
        {
            if mode != Extraction::Strict {
                crate::extraction::standalone_constraint(source, s, domain)?;
            }
            let (solution, _) = parameter_range::constraint(input, s, name, budget)?;
            return Ok(Value::ParameterRange(name, solution));
        }
        Err(fault)
            if fault.status == Status::UnsupportedExpression
                && matches!(domain, Domain::Math('x', AnswerType::Auto))
                && !listed_set
                && suffix.found.is_none()
                && let Some(at) = fault.offset.and_then(|p| p.checked_sub(offset))
                && let Some(name) = affine::parameter(s, at) =>
        {
            let display = if mode != Extraction::Strict {
                crate::extraction::check_affine_expression(source, s, domain, name, budget)?
            } else {
                None
            };
            return affine::parse(input, s, offset, name, display, budget);
        }
        Err(fault)
            if fault.status == Status::UnsupportedExpression
                && matches!(domain, Domain::Math(_, AnswerType::Auto))
                && !listed_set
                && suffix.found.is_none()
                && let Some(at) = fault.offset.and_then(|p| p.checked_sub(offset))
                && let Some(notation) = power::notation(s, at)
                && (notation == power::Notation::Exp || variable == Some('x')) =>
        {
            if notation == power::Notation::Named('n') && power::indexed(s) {
                if mode != Extraction::Strict {
                    crate::extraction::check_indexed_power(source, s, domain)?;
                }
                return power::indexed_power(input, s, offset, None, budget);
            }
            let (value, used) = power::parse(input, s, offset, notation, budget)?;
            if mode != Extraction::Strict {
                if notation == power::Notation::Named('e') {
                    crate::extraction::check_exponential(source, s, domain)?;
                } else if let Value::NamedPolynomial(name, coefficients) = &value {
                    factorization::check_completion(
                        source,
                        s,
                        domain,
                        *name,
                        coefficients,
                        used,
                        budget,
                    )?;
                }
            }
            return Ok(value);
        }
        Err(fault)
            if fault.status == Status::UnsupportedExpression
                && let Domain::Numeric {
                    unit: Some(target),
                    mixed_numbers: false,
                    ..
                } = domain
                && target.physical_base().is_some()
                && mode != Extraction::Gsm8k
                && let Some(body) = suffix.operand(s)
                && (mode == Extraction::Strict
                    || crate::extraction::standalone_answer(visible, body, domain)) =>
        {
            return dimensional::parse(input, body, *target, fault, budget);
        }
        Err(fault) => return Err(fault),
    };
    // In an ungrouped trigonometric call the final degree mark belongs to
    // its numeric argument, even when it is also the end of the answer.
    if let Some(len) = suffix.attached_degree_mark_len(offset + s.len())
        && let [prior @ .., literal, end] = tokens.as_mut_slice()
        && let Kind::Number(number) = literal.kind
        && starts_angle_literal(prior)
    {
        literal.kind = Kind::DegreeNumber(number);
        end.offset += len;
        suffix.found = None;
    }
    if external_index.is_some() && tokens.len().saturating_sub(1) + 3 > budget.limits.tokens {
        return Err(
            Fault::limit("syntax token limit exceeded by integer declaration").at(offset + s.len()),
        );
    }
    // Group separators are the only removed bytes. All non-end tokens start
    // before them (a sign and a decimal), so only the sentinel needs remapping.
    if s.len() != text.len() {
        tokens.last_mut().expect("lexer emits an end token").offset = offset + s.len();
    }
    let mut parser = Parser::new(input, domain, tokens, budget);
    parser.variable_in_scope = syntax != AnswerType::Set;
    // Only the ordinary standalone real-expression path can establish this
    // function domain. Local inferred rings and definition/choice parsers
    // keep their existing arithmetic grammars.
    parser.standalone_symbolic = !coordinates
        && syntax == AnswerType::Auto
        && suffix.found.is_none()
        && mode != Extraction::Gsm8k
        && matches!(
            domain,
            Domain::Math(_, AnswerType::Auto) | Domain::Multivariate(_)
        );
    // A call usually needs a standalone conclusion. An automatic rational
    // derivative can also be repeated in a display if every link is proved
    // below. Only the ordinary expression path can defer this check.
    let mut call_context = None;
    if mode == Extraction::Completion
        && s.contains(',')
        && parser
            .tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Call(_)))
        && let Err(reason) = crate::extraction::standalone_constraint(source, s, domain)
    {
        if !parser.standalone_symbolic || !matches!(domain, Domain::Math(_, AnswerType::Auto)) {
            return Err(reason);
        }
        call_context = Some(reason);
    }
    if written_parts {
        let parts = parser.ratio_parts()?;
        if mode == Extraction::Completion {
            crate::extraction::check_ratio_heading(source, s, domain)?;
        }
        parser.budget.charge(0)?;
        return Ok(Value::WrittenParts(parts));
    }
    if let Some((source, position)) = suffix.found {
        // The sentinel occupies one slot. Count the suffix as a syntax token.
        if parser.tokens.len() > parser.budget.limits.tokens {
            return Err(Fault::limit("syntax token limit exceeded").at(position));
        }
        let automatic = matches!(domain, Domain::Math(_, AnswerType::Auto));
        if automatic {
            parser.check_marked_quantity_scope()?;
        }
        let attached_unit = (position == offset + s.len()).then_some(position);
        let number = parser.quantity_magnitude(
            text.trim(),
            attached_unit,
            answer_type == AnswerType::MixedNumber,
        )?;
        if automatic && source == crate::units::Unit::PERCENT {
            if mode != Extraction::Strict {
                percentage::check(
                    &mut parser,
                    visible,
                    s,
                    &number,
                    crate::units::Unit::PERCENT,
                    true,
                )?;
            }
            parser.budget.charge(0)?;
            return Ok(Value::Percentage(number));
        }
        let physical = if automatic {
            source.physical_base()
        } else {
            None
        };
        let target = match domain {
            Domain::Numeric {
                unit: Some(target), ..
            } => *target,
            _ => physical.unwrap_or(crate::units::Unit::Radians),
        };
        if matches!(mode, Extraction::Completion | Extraction::FinalLine)
            && let Some(base) = source.physical_base()
            && (automatic || target.physical_base() == Some(base))
        {
            crate::extraction::check_measurement(
                input,
                visible,
                s,
                domain,
                source,
                &number,
                parser.budget,
            )?;
        }
        let converted = source
            .convert(
                number,
                target,
                matches!(operand, Operand::Reference(_)),
                parser.budget,
            )
            .map_err(|e| e.at(position))?;
        if matches!(mode, Extraction::Completion | Extraction::FinalLine)
            && matches!(
                target,
                crate::units::Unit::Scaled(crate::units::Dimension::Dimensionless, _)
            )
        {
            percentage::check(&mut parser, visible, s, &converted, target, true)?;
        }
        parser.budget.charge(0)?;
        if let Some(base) = physical {
            return Ok(Value::Measurement(base, converted));
        }
        return Ok(Value::Quantity {
            magnitude: converted,
            missing_unit_at: None,
        });
    }
    if matches!(domain, Domain::Math('x', AnswerType::Auto))
        && mode == Extraction::Completion
        && (s.starts_with(['(', '[']) || s.starts_with(r"\left"))
        && s.contains([',', ';'])
        && let Some((name, prior)) = crate::extraction::parameter_heading(input, visible, s, domain)
        && let Operand::Candidate(_, context) = operand
    {
        if let Some(reason) = call_context {
            return Err(reason);
        }
        let range = parser.boxed_range(s, name, prior)?;
        context.label = Some(name);
        return Ok(range);
    }
    if real_set::starts(&parser.tokens)
        || matches!(domain, Domain::Math(_, AnswerType::Interval))
            && real_set::finite(&parser.tokens)
    {
        if let Some(reason) = call_context {
            return Err(reason);
        }
        if suffix.found.is_some()
            || mode == Extraction::Gsm8k
            || crosses_line(s)
            || mode != Extraction::Strict
                && !crate::extraction::standalone_real_set(visible, s, domain)
        {
            return Err(Fault::new(
                Status::Inconclusive,
                "expected one standalone real solution set",
            )
            .at(offset));
        }
        let value = parser.real_set()?;
        parser.budget.charge(0)?;
        return Ok(value);
    }
    let value = if listed_set {
        parser.automatic_listed_set(s, mode)?
    } else if matches!(domain, Domain::TupleSet) {
        parser.tuple_set()?
    } else if let Domain::Periodic(target) = domain {
        Value::Periodic(parser.periodic(*target, external_index)?)
    } else if matches!(domain, Domain::Complex) {
        let z = parser.sum(0)?.into_complex().map_err(|e| e.at(offset))?;
        parser.end()?;
        Value::Complex(Box::new(z))
    } else if matches!(domain, Domain::Multivariate(_)) {
        let mut value = if coordinates && !spatial {
            parser.coordinate_equation(s)?
        } else {
            parser.multivariate()?
        };
        if !coordinates && mode == Extraction::Completion && matches!(value, Value::Symbolic(..)) {
            crate::extraction::standalone_constraint(source, s, domain)?;
        }
        if spatial
            && !matches!(&value, Value::MultivariateEquation(e, _) if e.affine && e.uses_coordinates(3))
        {
            return Err(
                Fault::unsupported("expected an affine plane involving x, y and z").at(offset),
            );
        }
        if coordinates
            && !spatial
            && !matches!(&value, Value::MultivariateEquation(e, _) if e.uses_coordinates(2))
        {
            return Err(
                Fault::unsupported("expected an equation involving both x and y").at(offset),
            );
        }
        if mode != Extraction::Strict {
            parser.check_equation_history(visible, s, &value, mode, coordinates && !spatial)?;
        }
        if spatial && let Value::MultivariateEquation(_, third) = &mut value {
            *third = s.find('z').map(|i| offset + i);
        }
        value
    } else if let Domain::Assignments(fields) = domain {
        parser.assignments(fields, written || single.is_some())?
    } else if answer_type == AnswerType::MixedNumber {
        let q = if let Some(value) = parser.mixed_literal(text.trim(), None)? {
            value
        } else {
            let start = parser.offset();
            let value = parser.sum(0)?.constant().map_err(|e| e.at(start))?;
            parser.end()?;
            value
        };
        Value::Rational(q)
    } else if matches!(
        domain,
        Domain::Math(_, AnswerType::Auto | AnswerType::Interval)
    ) && parser
        .tokens
        .iter()
        .any(|t| matches!(t.kind, Kind::Join(_)))
    {
        if mode == Extraction::Gsm8k
            || crosses_line(s)
            || (mode != Extraction::Strict
                && !crate::extraction::standalone_answer(visible, s, domain))
        {
            return Err(Fault::new(
                Status::Inconclusive,
                "expected a standalone logical formula",
            )
            .at(offset));
        }
        Value::Predicate(parser.formula()?, variable)
    } else {
        let implicit_variable = match domain {
            Domain::Math(name, AnswerType::Auto | AnswerType::Interval)
                if mode != Extraction::Gsm8k && suffix.found.is_none() =>
            {
                Some(*name)
            }
            _ => None,
        };
        let v = parser.parse_answer(answer_type, implicit_variable)?;
        if let Value::ImplicitPredicate(predicate) = &v
            && (crosses_line(s)
                || (mode != Extraction::Strict
                    && !crate::extraction::standalone_answer(visible, s, domain)))
        {
            return Err(Fault::new(
                Status::Inconclusive,
                if predicate.is_equation() {
                    "expected a standalone real polynomial equation"
                } else {
                    "expected a standalone real polynomial inequality"
                },
            )
            .at(offset));
        }
        v
    };
    if let Some(reason) = call_context
        && !matches!(value, Value::InferredFunction(_))
    {
        return Err(reason);
    }
    if mode != Extraction::Strict
        && matches!(value, Value::InferredRoot(_))
        && !crate::extraction::standalone_answer(visible, s, domain)
    {
        return Err(Fault::new(
            Status::Inconclusive,
            "expected a standalone root or absolute value",
        )
        .at(offset));
    }
    if mode != Extraction::Strict && matches!(value, Value::Waves(_) | Value::BaseExp(_)) {
        crate::extraction::check_elementary(input, visible, s, domain)?;
    }
    if mode != Extraction::Strict
        && answer_type == AnswerType::Auto
        && let Value::Tuple(entries) = &value
    {
        crate::extraction::check_automatic_tuple(source, s, domain, entries.len())?;
    }
    if mode == Extraction::Completion
        && answer_type == AnswerType::Auto
        && matches!(value, Value::Predicate(..) | Value::OpenRange(_))
        && s.contains([',', ';'])
    {
        crate::extraction::check_shape(input, visible, s, domain)?;
    }
    if let Value::OpenRange(range) = &value
        && mode != Extraction::Strict
    {
        let used = parser.tokens.len() - 1;
        if crate::extraction::standalone_open_range(input, s, domain)? {
            open_range::check_prior_bounds(input, s, domain, range, used, parser.budget)?;
        } else if !open_range::confirm_history(input, s, domain, range, used, parser.budget)? {
            return Err(Fault::new(
                Status::Inconclusive,
                "expected a standalone unbounded answer",
            )
            .at(crate::extraction::pos(input, s)));
        }
    }
    let scalar_history = if matches!(mode, Extraction::Completion | Extraction::FinalLine)
        && let Domain::Math(name, AnswerType::Auto) = domain
        && (matches!(&value, Value::Scalar(p) if p.0.len() <= 1)
            || matches!(&value, Value::Constant(_) | Value::SignedRoot(_)))
    {
        Some(crate::extraction::ScalarHistory::check(
            crate::extraction::visible_prefix(visible, s),
            *name,
            s,
            offset,
        )?)
    } else {
        None
    };
    // A simplified polynomial may have lost a real exclusion. Check
    // the preceding calculation independently of the reference.
    let repeated = if matches!(mode, Extraction::Completion | Extraction::FinalLine) {
        let confirm = match (domain, &value) {
            (_, Value::InferredFunction(_) | Value::Function(_)) => true,
            (Domain::Math(var, AnswerType::Auto), Value::Scalar(p)) => {
                p.0.len() > 1
                    || crate::extraction::may_repeat_fraction(
                        crate::extraction::visible_prefix(visible, s),
                        *var,
                    )
            }
            _ => false,
        };
        confirm
            && symbolic::confirm_rational_display(
                input,
                visible,
                s,
                domain,
                &value,
                parser.tokens.len() - 1,
                parser.budget,
            )?
    } else {
        false
    };
    if matches!(mode, Extraction::Completion | Extraction::FinalLine)
        && matches!(
            domain,
            Domain::Math(_, AnswerType::Auto | AnswerType::Interval)
        )
        && matches!(
            value,
            Value::Scalar(_)
                | Value::Predicate(..)
                | Value::ImplicitPredicate(_)
                | Value::Waves(_)
                | Value::BaseExp(_)
                | Value::InferredFunction(_)
                | Value::InferredRoot(_)
        )
        && parser
            .tokens
            .iter()
            .any(|t| matches!(t.kind, Kind::Variable(_)))
    {
        crate::extraction::check_domain_history(visible, s, domain, offset)?;
    }
    if matches!(mode, Extraction::Completion | Extraction::FinalLine)
        && let Domain::Math(name, AnswerType::Auto | AnswerType::Interval) = domain
        && let Some(name) = (match &value {
            Value::Predicate(_, Some(bound)) => Some(bound),
            Value::Predicate(_, None) | Value::OpenRange(_) => Some(name),
            _ => None,
        })
        && let Some(premise) = crate::extraction::interval_premise(
            visible,
            s,
            *name,
            matches!(value, Value::OpenRange(_)),
            offset,
        )?
        && let Value::Predicate(solution, _) = &value
    {
        real_set::check_premises(
            input,
            premise,
            *name,
            solution,
            parser.tokens.len() - 1,
            parser.budget,
        )?;
    }
    if let Operand::Candidate(_, context) = operand {
        if mode != Extraction::Strict && single.is_some() {
            context.standalone_math = crate::extraction::standalone_constraint(
                source,
                s,
                &Domain::Math('x', AnswerType::Auto),
            )
            .is_ok();
        }
        if mode != Extraction::Strict
            && matches!(domain, Domain::Math(_, AnswerType::Auto))
            && matches!(&value, Value::Scalar(p) if p.0.len() > 1)
        {
            context.standalone_math = crate::extraction::standalone_answer(visible, s, domain);
        }
        // For a literal after a confirmed repetition, the entire
        // prefix has already been proved. The scalar checker only
        // accepts closed arithmetic and cannot reparse that formula.
        let confirmed_literal = repeated
            && s.strip_prefix(['+', '-'])
                .unwrap_or(s)
                .bytes()
                .all(|c| c.is_ascii_digit() || c == b'.');
        if mode == Extraction::Completion
            && !confirmed_literal
            && matches!(domain, Domain::Math('x', AnswerType::Auto))
            && matches!(
                value,
                Value::Scalar(_) | Value::Constant(_) | Value::SignedRoot(_)
            )
        {
            context.scalar = crate::extraction::check_scalar(
                input,
                scalar_history.unwrap_or_else(|| {
                    crate::extraction::ScalarHistory::new(crate::extraction::visible_prefix(
                        visible, s,
                    ))
                }),
                s,
                domain,
                &value,
                parser.tokens.len() - 1,
                parser.budget,
            )?;
        }
    }
    if (matches!(&value, Value::Scalar(p) if p.0.len() <= 1)
        || matches!(&value, Value::Constant(_)))
        && matches!(domain, Domain::Math('x', AnswerType::Auto))
    {
        // Even a variable that cancelled is outside the closed grammar.
        *formal = parser.root_scope == RootScope::Blocked
            || parser
                .tokens
                .iter()
                .any(|t| matches!(t.kind, Kind::Variable(_)));
    }
    parser.budget.charge(0)?;
    if let Domain::Numeric { unit, .. } = domain {
        let non_numeric =
            || Fault::unsupported("a numerical rubric requires a real constant").at(offset);
        let magnitude = match value {
            Value::Rational(q) => Magnitude::Rational(q),
            Value::Scalar(p) => Magnitude::Rational(p.into_constant().ok_or_else(non_numeric)?),
            Value::Constant(c) => Magnitude::Irrational(c),
            _ => return Err(non_numeric()),
        };
        if matches!(mode, Extraction::Completion | Extraction::FinalLine)
            && let Some(
                target @ crate::units::Unit::Scaled(crate::units::Dimension::Dimensionless, _),
            ) = unit
        {
            percentage::check(&mut parser, visible, s, &magnitude, *target, false)?;
        } else if matches!(mode, Extraction::Completion | Extraction::FinalLine)
            && let Some(base) = unit.and_then(crate::units::Unit::physical_base)
        {
            crate::extraction::check_measurement(
                input,
                visible,
                s,
                domain,
                base,
                &magnitude,
                parser.budget,
            )?;
        }
        return Ok(Value::Quantity {
            magnitude,
            missing_unit_at: unit.map(|_| offset + s.len()),
        });
    }
    Ok(value)
}
