use num_traits::One;

use crate::algebra::{Poly, Q};
use crate::complex::Complex;
use crate::constant::Constant;
use crate::logarithm::Logarithm;
use crate::multivariate::{BaseExp, WaveKind, Waves};
use crate::rational_function::RationalFunction;
use crate::{Budget, Fault, Value};

pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
}

pub(crate) enum Term {
    Polynomial(Poly),
    Log(Box<Logarithm>),
    Angle(Box<crate::trig::Angle>),
    Complex(Box<Complex>),
    Multivariate(crate::multivariate::Polynomial),
    Fraction(Box<crate::multivariate::Fraction>),
    Function(Box<RationalFunction>),
    // Inside diff only. This stores dF/dx with the domain of F.
    // It must never be coerced to the value of F.
    KnownDerivative(Box<RationalFunction>),
    Waves(Box<Waves>),
    BaseExp(Box<BaseExp>),
    Magnitude(Poly),
    SignedRoot(Box<crate::constant::SignedRoot>),
    InferredRoot(Box<crate::polynomial_root::Root>),
    RationalMagnitude(Box<RationalFunction>),
    /// A signed principal root with the real domain of its radicand.
    PrincipalRoot {
        radicand: Box<RationalFunction>,
        negative: bool,
    },
    Constant(Constant),
}

impl Term {
    pub fn polynomial(self) -> Result<Poly, Fault> {
        match self {
            Self::Polynomial(p) => Ok(p),
            Self::Angle(_) => Err(Fault::unsupported(
                "this operation requires an explicit angle identity",
            )),
            Self::Log(_) => Err(Fault::unsupported(
                "this operation requires a rational polynomial",
            )),
            Self::Complex(_) => Err(Fault::unsupported("this operation requires a real operand")),
            Self::Multivariate(_) | Self::Fraction(_) => Err(Fault::unsupported(
                "this operation requires a rational constant",
            )),
            Self::Function(_) => Err(Fault::unsupported(
                "this operation requires a polynomial without domain restrictions",
            )),
            Self::KnownDerivative(_) => Err(Fault::unsupported(
                "a derivative cannot stand for the original function",
            )),
            Self::Waves(_) | Self::BaseExp(_) => Err(Fault::unsupported(
                "an elementary function is not a polynomial operand",
            )),
            Self::SignedRoot(_) => Err(Fault::unsupported(
                "this operation requires a root reducible in the constant basis",
            )),
            Self::InferredRoot(_) => Err(Fault::unsupported(
                "a root identity requires a whole expression",
            )),
            Self::PrincipalRoot { .. } => Err(Fault::unsupported(
                "variable square root requires a whole relation operand",
            )),
            Self::Magnitude(_) | Self::RationalMagnitude(_) => Err(Fault::unsupported(
                "variable absolute value requires a whole relation operand",
            )),
            Self::Constant(_) => Err(Fault::unsupported("a rational polynomial is required here")),
        }
    }

    pub fn into_multivariate(self) -> Result<crate::multivariate::Polynomial, Fault> {
        match self {
            Self::Multivariate(p) => Ok(p),
            other => other
                .constant()
                .map(crate::multivariate::Polynomial::constant),
        }
    }

    pub(crate) fn into_fraction(self) -> Result<crate::multivariate::Fraction, Fault> {
        match self {
            Self::Fraction(f) => Ok(*f),
            other => other
                .into_multivariate()
                .map(crate::multivariate::Fraction::polynomial),
        }
    }

    // Only total real polynomials can supply a new analytic argument.
    // Closed values and the default univariate polynomial first enter
    // the common sparse ring. No partial function loses its exclusions.
    pub(crate) fn argument(self, b: &mut Budget) -> Result<crate::multivariate::Polynomial, Fault> {
        match self {
            Self::Multivariate(p) => Ok(p),
            Self::Polynomial(p) => crate::multivariate::Polynomial::from_dense(&p, b),
            Self::Fraction(f) => f.into_full_polynomial(b),
            _ => Err(Fault::unsupported(
                "expected a rational polynomial on the full real domain",
            )),
        }
    }

    pub(crate) fn into_waves(self, b: &mut Budget) -> Result<Waves, Fault> {
        match self {
            Self::Waves(w) => Ok(*w),
            other => other.argument(b).map(Waves::polynomial),
        }
    }

    fn into_base_exp(self, b: &mut Budget) -> Result<BaseExp, Fault> {
        match self {
            Self::BaseExp(w) => Ok(*w),
            other => other.argument(b).map(BaseExp::polynomial),
        }
    }

    pub(crate) fn apply_wave(self, kind: WaveKind, b: &mut Budget) -> Result<Self, Fault> {
        let p = self.argument(b)?;
        Ok(Self::Waves(Box::new(Waves::apply(kind, p, b)?)))
    }

    pub fn into_complex(self) -> Result<Complex, Fault> {
        match self {
            Self::Complex(z) => Ok(*z),
            other => other.into_constant().map(Complex::real),
        }
    }

    pub fn from_complex(z: Complex) -> Self {
        if z.im.0.is_empty() {
            Self::from_constant(z.re)
        } else {
            Self::Complex(Box::new(z))
        }
    }

    fn into_logarithm(self) -> Result<Logarithm, Fault> {
        match self {
            Self::Log(value) => Ok(*value),
            other => other.constant().map(Logarithm::rational),
        }
    }

    pub fn into_function(self) -> Result<Box<RationalFunction>, Fault> {
        match self {
            Self::Function(f) => Ok(f),
            Self::Polynomial(p) => Ok(Box::new(RationalFunction::polynomial(p))),
            _ => Err(Fault::unsupported(
                "rational functions require rational polynomial operands",
            )),
        }
    }

    pub fn scalar(self) -> Result<Value, Fault> {
        match self {
            Self::Log(p) => Ok(Value::Log(p)),
            Self::Angle(a) => Ok(Value::Angle(a)),
            Self::Waves(w) => Ok(Value::Waves(w)),
            Self::BaseExp(w) => Ok(Value::BaseExp(w)),
            Self::Constant(r) => Ok(Value::Constant(r)),
            other => other.polynomial().map(Value::Scalar),
        }
    }

    pub fn constant(self) -> Result<Q, Fault> {
        let p = self.polynomial()?;
        p.into_constant()
            .ok_or_else(|| Fault::unsupported("a rational constant is required here"))
    }

    pub(crate) fn into_constant(self) -> Result<Constant, Fault> {
        match self {
            Self::Constant(r) => Ok(r),
            other => other.constant().map(Constant::rational),
        }
    }

    pub fn from_constant(r: Constant) -> Self {
        match r.into_rational() {
            Ok(q) => Self::Polynomial(Poly::constant(q)),
            Err(c) => Self::Constant(c),
        }
    }

    pub fn indexed_root(self, index: u32, b: &mut Budget) -> Result<Self, Fault> {
        match index {
            2 => self.square_root(b),
            3 => Constant::cube_root(self.constant()?, b).map(Self::from_constant),
            4 => self.square_root(b)?.square_root(b),
            5..=128 => Constant::higher_root(self.constant()?, index, b).map(Self::from_constant),
            _ => Err(Fault::unsupported(
                "real root index outside the supported range",
            )),
        }
    }

    fn square_root(self, b: &mut Budget) -> Result<Self, Fault> {
        match self {
            Self::Constant(c) => c.nested_root(b),
            other => Constant::root(other.constant()?, b),
        }
        .map(Self::from_constant)
    }

    /// Only linear operations are determined by derivatives alone.
    /// A constant scale can have holes, so keep its original guard.
    fn derivative_arithmetic(
        self,
        op: Arithmetic,
        rhs: Self,
        b: &mut Budget,
    ) -> Result<Self, Fault> {
        use Arithmetic::*;
        let derivative = |term: Self, b: &mut Budget| -> Result<_, Fault> {
            Ok(match term {
                Self::KnownDerivative(slope) => slope,
                value => Box::new(value.into_function()?.nth_derivative(1, b)?),
            })
        };
        let scale = |term: Self| {
            let f = term.into_function()?;
            if !f.constant_on_domain() {
                return Err(Fault::unsupported(
                    "an expression with only a known slope requires a constant scale",
                ));
            }
            Ok(f)
        };
        let (p, q) = match op {
            Add | Subtract => (derivative(self, b)?, derivative(rhs, b)?),
            Multiply | Divide => match (self, rhs) {
                (Self::KnownDerivative(slope), value) => (slope, scale(value)?),
                (value, Self::KnownDerivative(slope)) if matches!(op, Multiply) => {
                    (slope, scale(value)?)
                }
                _ => {
                    return Err(Fault::unsupported(
                        "cannot divide by an expression with only a known slope",
                    ));
                }
            },
        };
        Ok(Self::KnownDerivative(Box::new(p.calculate(op, *q, b)?)))
    }

    pub fn calculate(self, op: Arithmetic, rhs: Self, b: &mut Budget) -> Result<Self, Fault> {
        use Arithmetic::*;
        match (self, rhs) {
            (Self::Polynomial(p), Self::Polynomial(q)) => Ok(Self::Polynomial(match op {
                Add | Subtract => p.add(&q, matches!(op, Subtract), b)?,
                Multiply => p.mul_owned(q, b)?,
                Divide => p.div(q, b)?,
            })),
            (Self::SignedRoot(root), Self::SignedRoot(rhs)) if matches!(op, Multiply | Divide) => {
                Ok(Self::SignedRoot(Box::new(root.product(
                    *rhs,
                    matches!(op, Divide),
                    b,
                )?)))
            }
            (Self::SignedRoot(root), factor) if matches!(op, Multiply | Divide) => {
                Ok(Self::SignedRoot(Box::new(root.scale(
                    factor.into_constant()?,
                    matches!(op, Divide),
                    b,
                )?)))
            }
            (factor, Self::SignedRoot(root)) if matches!(op, Multiply | Divide) => {
                let mut root = *root;
                if matches!(op, Divide) {
                    root.reciprocate(b)?;
                }
                Ok(Self::SignedRoot(Box::new(root.scale(
                    factor.into_constant()?,
                    false,
                    b,
                )?)))
            }
            (Self::SignedRoot(_), _) | (_, Self::SignedRoot(_)) => Err(Fault::unsupported(
                "sum of unreduced square roots requires another representation",
            )),
            (Self::InferredRoot(mut root), factor) if matches!(op, Multiply | Divide) => {
                root.scale(factor.constant()?, matches!(op, Divide), b)?;
                Ok(Self::InferredRoot(root))
            }
            (factor, Self::InferredRoot(mut root)) if matches!(op, Multiply) => {
                root.scale(factor.constant()?, false, b)?;
                Ok(Self::InferredRoot(root))
            }
            (Self::InferredRoot(_), _) | (_, Self::InferredRoot(_)) => Err(Fault::unsupported(
                "a root only supports a nonzero rational scale",
            )),
            (a @ Self::KnownDerivative(_), z) | (a, z @ Self::KnownDerivative(_)) => {
                a.derivative_arithmetic(op, z, b)
            }
            (Self::Angle(a), Self::Angle(c)) => a.combine(op, *c, b),
            (Self::Angle(a), rhs) if matches!(op, Add | Subtract) => {
                a.shift(rhs, matches!(op, Subtract), b)
            }
            (lhs, Self::Angle(a)) if matches!(op, Add | Subtract) => {
                let a = if matches!(op, Subtract) {
                    a.neg(b)?
                } else {
                    *a
                };
                a.shift(lhs, false, b)
            }
            (Self::Angle(_), _) | (_, Self::Angle(_)) => Err(Fault::unsupported(
                "multiplication or division with an inverse angle is unsupported",
            )),
            (lhs @ Self::Log(_), rhs) | (lhs, rhs @ Self::Log(_)) => lhs
                .into_logarithm()?
                .calculate(op, rhs.into_logarithm()?, b),
            (a @ Self::Complex(_), z) | (a, z @ Self::Complex(_)) => Ok(Self::from_complex(
                a.into_complex()?.calculate(op, z.into_complex()?, b)?,
            )),
            (a @ Self::Waves(_), z) | (a, z @ Self::Waves(_)) => Ok(Self::Waves(Box::new(
                a.into_waves(b)?.calculate(op, z.into_waves(b)?, b)?,
            ))),
            (a @ Self::BaseExp(_), z) | (a, z @ Self::BaseExp(_)) => Ok(Self::BaseExp(Box::new(
                a.into_base_exp(b)?.calculate(op, z.into_base_exp(b)?, b)?,
            ))),
            (a @ Self::Fraction(_), z) | (a, z @ Self::Fraction(_)) => Ok(Self::Fraction(
                Box::new(a.into_fraction()?.calculate(op, z.into_fraction()?, b)?),
            )),
            (Self::Multivariate(p), factor @ Self::Polynomial(_)) => Ok(Self::Multivariate(
                p.with_scalar(op, factor.constant()?, b)?,
            )),
            (factor @ Self::Polynomial(_), Self::Multivariate(p)) if matches!(op, Multiply) => Ok(
                Self::Multivariate(p.with_scalar(op, factor.constant()?, b)?),
            ),
            (a @ Self::Multivariate(_), z) | (a, z @ Self::Multivariate(_)) => {
                let (left, right) = (a.into_multivariate()?, z.into_multivariate()?);
                if matches!(op, Divide) && right.nonconstant() {
                    use crate::multivariate::Fraction;
                    return Ok(Self::Fraction(Box::new(
                        Fraction::polynomial(left).calculate(op, Fraction::polynomial(right), b)?,
                    )));
                }
                Ok(Self::Multivariate(left.calculate(op, right, b)?))
            }
            (a @ Self::Function(_), z) | (a, z @ Self::Function(_)) => Ok(Self::Function(
                Box::new(a.into_function()?.calculate(op, *z.into_function()?, b)?),
            )),
            (Self::Constant(p), rhs @ Self::Polynomial(_)) if matches!(op, Multiply | Divide) => {
                Ok(Self::from_constant(p.scale_rational(
                    rhs.constant()?,
                    matches!(op, Divide),
                    b,
                )?))
            }
            (lhs @ Self::Polynomial(_), Self::Constant(p)) if matches!(op, Multiply | Divide) => {
                let q = lhs.constant()?;
                let p = if matches!(op, Divide) {
                    p.inverse(b)?
                } else {
                    p
                };
                Ok(Self::from_constant(p.scale_rational(q, false, b)?))
            }
            (left, right) => {
                let (p, q) = (left.into_constant()?, right.into_constant()?);
                Ok(Self::from_constant(match op {
                    Add | Subtract => p.add(q, matches!(op, Subtract), b)?,
                    Multiply => p.mul(&q, b)?,
                    Divide => p.mul(&q.inverse(b)?, b)?,
                }))
            }
        }
    }

    pub fn neg(self, b: &mut Budget) -> Result<Self, Fault> {
        match self {
            Self::Angle(a) => Ok(Self::Angle(Box::new(a.neg(b)?))),
            Self::Log(p) => Ok(Self::Log(Box::new(p.neg()))),
            Self::KnownDerivative(p) => Ok(Self::KnownDerivative(Box::new(p.neg()))),
            Self::Complex(z) => Ok(Self::from_complex(z.neg())),
            Self::Multivariate(p) => Ok(Self::Multivariate(p.neg())),
            Self::Waves(w) => {
                b.charge(w.size() as u64)?;
                Ok(Self::Waves(Box::new(w.neg())))
            }
            Self::BaseExp(w) => {
                b.charge(w.size() as u64)?;
                Ok(Self::BaseExp(Box::new(w.neg())))
            }
            Self::Fraction(f) => Ok(Self::Fraction(Box::new(f.neg()))),
            Self::Constant(r) => Ok(Self::Constant(r.neg())),
            Self::SignedRoot(mut root) => {
                root.negate();
                Ok(Self::SignedRoot(root))
            }
            Self::InferredRoot(mut root) => {
                root.negate();
                Ok(Self::InferredRoot(root))
            }
            Self::PrincipalRoot { radicand, negative } => Ok(Self::PrincipalRoot {
                radicand,
                negative: !negative,
            }),
            Self::Function(f) => Ok(Self::Function(Box::new(f.neg()))),
            other => Ok(Self::Polynomial(other.polynomial()?.neg())),
        }
    }

    pub fn pow(self, n: u32, negative: bool, b: &mut Budget) -> Result<Self, Fault> {
        let base = if negative && n != 0 {
            Self::Polynomial(Poly::constant(Q::one())).calculate(Arithmetic::Divide, self, b)?
        } else {
            self
        };
        match base {
            Self::Log(_) | Self::Angle(_) if n == 0 => Ok(Self::Polynomial(Poly::constant(
                crate::algebra::checked(Q::one(), b)?,
            ))),
            Self::Log(_) | Self::Angle(_) | Self::PrincipalRoot { .. } | Self::InferredRoot(_)
                if n == 1 =>
            {
                Ok(base)
            }
            Self::SignedRoot(root) if n == 1 => Ok(Self::SignedRoot(root)),
            Self::SignedRoot(root) => Ok(Self::SignedRoot(Box::new(root.pow(n, b)?))),
            Self::InferredRoot(root) if n % 2 == 1 => {
                Ok(Self::InferredRoot(Box::new(root.odd_power(n, b)?)))
            }
            Self::Angle(_) => Err(Fault::unsupported(
                "this operation requires an explicit angle identity",
            )),
            Self::Log(_) => Err(Fault::unsupported(
                "nonlinear powers of logarithms are unsupported",
            )),
            Self::Complex(z) => Ok(Self::from_complex(z.pow(n, b)?)),
            Self::Multivariate(p) => Ok(Self::Multivariate(p.pow(n, b)?)),
            Self::Waves(w) => Ok(Self::Waves(Box::new(w.pow(n, b)?))),
            Self::BaseExp(w) => Ok(Self::BaseExp(Box::new(w.pow(n, b)?))),
            Self::Fraction(f) => Ok(Self::Fraction(Box::new(f.pow(n, b)?))),
            Self::Constant(r) => Ok(Self::from_constant(r.pow(n, b)?)),
            Self::Function(f) => Ok(Self::Function(Box::new(f.pow(n, b)?))),
            other => Ok(Self::Polynomial(other.polynomial()?.pow(n, b)?)),
        }
    }

    pub fn absolute(self, real_fraction: bool) -> Result<Self, Fault> {
        let p = match self {
            Self::PrincipalRoot { radicand, .. } => {
                return Ok(Self::PrincipalRoot {
                    radicand,
                    negative: false,
                });
            }
            Self::Magnitude(_) | Self::RationalMagnitude(_) => return Ok(self),
            // Function is also the internal representation of scalar
            // Euler powers. The parser certifies the real predicate route.
            Self::Function(f) if real_fraction => return Ok(Self::RationalMagnitude(f)),
            other => other.polynomial()?,
        };
        match p.0.as_slice() {
            [] => Ok(Self::Polynomial(p)),
            [constant] => Ok(Self::Polynomial(Poly::constant(constant.abs()))),
            _ => Ok(Self::Magnitude(p)),
        }
    }
}
