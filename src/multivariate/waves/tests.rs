use super::*;
use crate::Limits;

fn constant(value: i64) -> Polynomial {
    Polynomial::constant(Q::from_integer(value.into()))
}

fn coefficient(n: i64, d: u64) -> Waves {
    Waves::polynomial(Polynomial::constant(Q::new(n.into(), d.into())))
}

fn wave(kind: WaveKind, p: &Polynomial, b: &mut Budget) -> Waves {
    Waves::apply(kind, p.clone(), b).unwrap()
}

fn apply(op: Arithmetic, left: Waves, right: Waves, b: &mut Budget) -> Waves {
    left.calculate(op, right, b).unwrap()
}

fn add(left: Waves, right: Waves, b: &mut Budget) -> Waves {
    apply(Arithmetic::Add, left, right, b)
}

fn mul(left: Waves, right: Waves, b: &mut Budget) -> Waves {
    apply(Arithmetic::Multiply, left, right, b)
}

fn cos(p: &Polynomial, b: &mut Budget) -> Waves {
    wave(WaveKind::Cos, p, b)
}

fn sin(p: &Polynomial, b: &mut Budget) -> Waves {
    wave(WaveKind::Sin, p, b)
}

fn exp(p: &Polynomial, b: &mut Budget) -> Waves {
    wave(WaveKind::Exp, p, b)
}

fn assert_invariants(value: &Waves) {
    assert_eq!(
        value.size(),
        value.terms.iter().map(WaveTerm::size).sum::<usize>()
    );
    assert!(value.terms.len() <= PHASE_LIMIT);
    assert!(value.size() <= WAVE_SIZE_LIMIT);
    for term in &value.terms {
        assert!(!term.coefficient.is_zero());
    }
}

fn assert_equal(left: Waves, right: Waves, b: &mut Budget) {
    assert_invariants(&left);
    assert_invariants(&right);
    let verdict = left.compare(&right, b).unwrap();
    assert_eq!(verdict.equivalent(), Some(true), "{left:?} != {right:?}");
}

#[test]
fn trig_identities_and_distinct_arguments() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let x_plus_y = x
        .clone()
        .calculate(Arithmetic::Add, y.clone(), &mut b)
        .unwrap();

    let lhs = sin(&x_plus_y, &mut b);
    let rhs = add(
        mul(sin(&x, &mut b), cos(&y, &mut b), &mut b),
        mul(cos(&x, &mut b), sin(&y, &mut b), &mut b),
        &mut b,
    );
    assert_equal(lhs, rhs, &mut b);
    let lhs = cos(&x_plus_y, &mut b);
    let rhs = add(
        mul(cos(&x, &mut b), cos(&y, &mut b), &mut b),
        mul(sin(&x, &mut b), sin(&y, &mut b), &mut b).neg(),
        &mut b,
    );
    assert_equal(lhs, rhs, &mut b);

    let sum = add(
        sin(&x, &mut b).pow(2, &mut b).unwrap(),
        cos(&x, &mut b).pow(2, &mut b).unwrap(),
        &mut b,
    );
    assert_equal(sum, coefficient(1, 1), &mut b);
    let different = add(
        sin(&x, &mut b).pow(2, &mut b).unwrap(),
        cos(&y, &mut b).pow(2, &mut b).unwrap(),
        &mut b,
    );
    assert_eq!(
        different
            .compare(&coefficient(1, 1), &mut b)
            .unwrap()
            .equivalent(),
        Some(false)
    );
    assert_equal(sin(&x.clone().neg(), &mut b), sin(&x, &mut b).neg(), &mut b);
    assert_equal(cos(&x.clone().neg(), &mut b), cos(&x, &mut b), &mut b);
}

#[test]
fn constant_phases_and_exponential_products() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let x_plus_one = x
        .clone()
        .calculate(Arithmetic::Add, constant(1), &mut b)
        .unwrap();
    let x_plus_two = x
        .clone()
        .calculate(Arithmetic::Add, constant(2), &mut b)
        .unwrap();
    let rhs = mul(exp(&x, &mut b), exp(&constant(1), &mut b), &mut b);
    assert_equal(exp(&x_plus_one, &mut b), rhs, &mut b);
    assert_eq!(
        exp(&x_plus_one, &mut b)
            .compare(&exp(&x_plus_two, &mut b), &mut b)
            .unwrap()
            .equivalent(),
        Some(false)
    );
    assert_eq!(
        sin(&constant(1), &mut b)
            .compare(&coefficient(0, 1), &mut b)
            .unwrap()
            .equivalent(),
        Some(false)
    );
    assert_equal(sin(&constant(0), &mut b), coefficient(0, 1), &mut b);
    assert_equal(cos(&constant(0), &mut b), coefficient(1, 1), &mut b);
    assert_equal(exp(&constant(0), &mut b), coefficient(1, 1), &mut b);
    let five_x = x.mul(&constant(5), &mut b).unwrap();
    assert_equal(
        exp(&x, &mut b).pow(5, &mut b).unwrap(),
        exp(&five_x, &mut b),
        &mut b,
    );
    assert_equal(
        exp(&x, &mut b).pow(0, &mut b).unwrap(),
        coefficient(1, 1),
        &mut b,
    );
    let canceled = add(exp(&x, &mut b), exp(&x, &mut b).neg(), &mut b);
    assert_eq!(canceled.size(), 0);
}

#[test]
fn only_certified_total_divisors_are_admitted() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let x_minus_y = x
        .clone()
        .calculate(Arithmetic::Subtract, y.clone(), &mut b)
        .unwrap();
    let numerator = mul(coefficient(2, 1), exp(&x, &mut b), &mut b);
    let denominator = mul(coefficient(-3, 1), exp(&y, &mut b), &mut b);
    let lhs = apply(Arithmetic::Divide, numerator, denominator, &mut b);
    let rhs = mul(coefficient(-2, 3), exp(&x_minus_y, &mut b), &mut b);
    assert_equal(lhs, rhs, &mut b);
    let lhs = apply(
        Arithmetic::Divide,
        sin(&x, &mut b),
        coefficient(2, 1),
        &mut b,
    );
    assert_equal(lhs, mul(coefficient(1, 2), sin(&x, &mut b), &mut b), &mut b);
    for denominator in [
        sin(&constant(0), &mut b),
        sin(&x, &mut b),
        Waves::polynomial(x.clone()),
        add(exp(&x, &mut b), coefficient(1, 1), &mut b),
    ] {
        // Even a zero numerator cannot erase an unproved divisor.
        let fault = coefficient(0, 1)
            .calculate(Arithmetic::Divide, denominator, &mut b)
            .unwrap_err();
        assert!(matches!(
            fault.status,
            Status::Inconclusive | Status::UnsupportedExpression
        ));
    }
    assert_equal(
        apply(
            Arithmetic::Divide,
            coefficient(0, 1),
            exp(&x, &mut b),
            &mut b,
        ),
        coefficient(0, 1),
        &mut b,
    );
}

#[test]
fn exact_higher_and_mixed_derivatives() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let x2 = x.mul(&x, &mut b).unwrap();
    let xy = x.mul(&y, &mut b).unwrap();

    let rhs = add(
        mul(coefficient(2, 1), cos(&x2, &mut b), &mut b),
        mul(
            mul(coefficient(-4, 1), Waves::polynomial(x2.clone()), &mut b),
            sin(&x2, &mut b),
            &mut b,
        ),
        &mut b,
    );
    assert_equal(
        sin(&x2, &mut b).nth_derivative(0, 2, &mut b).unwrap(),
        rhs,
        &mut b,
    );
    let rhs = mul(
        Waves::polynomial(
            xy.clone()
                .calculate(Arithmetic::Add, constant(1), &mut b)
                .unwrap(),
        ),
        exp(&xy, &mut b),
        &mut b,
    );
    assert_equal(
        exp(&xy, &mut b)
            .nth_derivative(0, 1, &mut b)
            .unwrap()
            .nth_derivative(1, 1, &mut b)
            .unwrap(),
        rhs,
        &mut b,
    );
    let y3 = y.clone().pow(3, &mut b).unwrap();
    assert_equal(
        exp(&xy, &mut b).nth_derivative(0, 3, &mut b).unwrap(),
        mul(Waves::polynomial(y3), exp(&xy, &mut b), &mut b),
        &mut b,
    );
    // A polynomial coefficient activates several binomial terms.
    let x2_times_exp = mul(Waves::polynomial(x2.clone()), exp(&x, &mut b), &mut b);
    let expected_coefficient = x2
        .calculate(
            Arithmetic::Add,
            x.mul(&constant(6), &mut b).unwrap(),
            &mut b,
        )
        .unwrap()
        .calculate(Arithmetic::Add, constant(6), &mut b)
        .unwrap();
    assert_equal(
        x2_times_exp.nth_derivative(0, 3, &mut b).unwrap(),
        mul(
            Waves::polynomial(expected_coefficient),
            exp(&x, &mut b),
            &mut b,
        ),
        &mut b,
    );
    assert_equal(
        sin(&x, &mut b).nth_derivative(1, 3, &mut b).unwrap(),
        coefficient(0, 1),
        &mut b,
    );
    assert_equal(
        exp(&x, &mut b).nth_derivative(0, 0, &mut b).unwrap(),
        exp(&x, &mut b),
        &mut b,
    );
    // Maximal order of sin(x) has residue 3 modulo 4. No order-many
    // traversal is needed for independent phase derivatives.
    assert_equal(
        sin(&x, &mut b)
            .nth_derivative(0, usize::MAX, &mut b)
            .unwrap(),
        cos(&x, &mut b).neg(),
        &mut b,
    );
    assert_equal(
        exp(&x, &mut b)
            .nth_derivative(0, usize::MAX, &mut b)
            .unwrap(),
        exp(&x, &mut b),
        &mut b,
    );
}

fn q(n: i64, d: u64) -> Q {
    Q::new(n.into(), d.into())
}

fn shifted(p: &Polynomial, n: i64, d: u64, b: &mut Budget) -> Polynomial {
    p.clone()
        .calculate(Arithmetic::Add, Polynomial::constant(q(n, d)), b)
        .unwrap()
}

fn integral(value: Waves, axis: usize, lower: i64, upper: i64, b: &mut Budget) -> Waves {
    value.integral(axis, q(lower, 1), q(upper, 1), b).unwrap()
}

#[test]
fn exact_affine_wave_integrals() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let two_x = x.mul(&constant(2), &mut b).unwrap();
    let three_x = x.mul(&constant(3), &mut b).unwrap();

    // Integral_0^1 exp(2*x) = (exp(2)-1)/2.
    let expected = mul(
        coefficient(1, 2),
        add(exp(&constant(2), &mut b), coefficient(-1, 1), &mut b),
        &mut b,
    );
    assert_equal(
        integral(exp(&two_x, &mut b), 0, 0, 1, &mut b),
        expected,
        &mut b,
    );

    // Integral_0^2 sin(3*x) = (1-cos(6))/3.
    let expected = mul(
        coefficient(1, 3),
        add(coefficient(1, 1), cos(&constant(6), &mut b).neg(), &mut b),
        &mut b,
    );
    assert_equal(
        integral(sin(&three_x, &mut b), 0, 0, 2, &mut b),
        expected,
        &mut b,
    );

    // Integral_1^3 cos(2*x+1) = (sin(7)-sin(3))/2.
    let two_x_plus_one = shifted(&two_x, 1, 1, &mut b);
    let expected = mul(
        coefficient(1, 2),
        add(
            sin(&constant(7), &mut b),
            sin(&constant(3), &mut b).neg(),
            &mut b,
        ),
        &mut b,
    );
    assert_equal(
        integral(cos(&two_x_plus_one, &mut b), 0, 1, 3, &mut b),
        expected,
        &mut b,
    );

    let x_exp = mul(Waves::polynomial(x.clone()), exp(&x, &mut b), &mut b);
    assert_equal(integral(x_exp, 0, 0, 1, &mut b), coefficient(1, 1), &mut b);

    let x2 = x.mul(&x, &mut b).unwrap();
    let x2_exp = mul(Waves::polynomial(x2.clone()), exp(&x, &mut b), &mut b);
    // The coefficient of the exponential primitive is x²-2x+2.
    let expected = add(exp(&constant(1), &mut b), coefficient(-2, 1), &mut b);
    let evaluated = integral(x2_exp, 0, 0, 1, &mut b);
    let wrong = add(exp(&constant(1), &mut b), coefficient(-1, 1), &mut b);
    assert_eq!(
        evaluated.compare(&wrong, &mut b).unwrap().equivalent(),
        Some(false)
    );
    assert_equal(evaluated, expected, &mut b);

    let x_sin = mul(Waves::polynomial(x.clone()), sin(&x, &mut b), &mut b);
    let expected = add(
        sin(&constant(1), &mut b),
        cos(&constant(1), &mut b).neg(),
        &mut b,
    );
    assert_equal(integral(x_sin, 0, 0, 1, &mut b), expected, &mut b);

    let x2_cos = mul(Waves::polynomial(x2), cos(&x, &mut b), &mut b);
    let expected = add(
        mul(coefficient(2, 1), cos(&constant(1), &mut b), &mut b),
        sin(&constant(1), &mut b).neg(),
        &mut b,
    );
    assert_equal(integral(x2_cos, 0, 0, 1, &mut b), expected, &mut b);

    let rational_bounds = exp(&two_x, &mut b)
        .integral(0, q(-1, 2), q(1, 3), &mut b)
        .unwrap();
    let expected = mul(
        coefficient(1, 2),
        add(
            exp(&Polynomial::constant(q(2, 3)), &mut b),
            exp(&constant(-1), &mut b).neg(),
            &mut b,
        ),
        &mut b,
    );
    assert_equal(rational_bounds, expected, &mut b);
}

#[test]
fn complex_phase_slope_and_rational_endpoints() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let z = Polynomial::variable(2, &mut b).unwrap();

    // e^(2x+y) cos(3x+z): the two conjugate slopes are 2±3i.
    let real_phase = x
        .mul(&constant(2), &mut b)
        .unwrap()
        .calculate(Arithmetic::Add, y.clone(), &mut b)
        .unwrap();
    let angle = x
        .mul(&constant(3), &mut b)
        .unwrap()
        .calculate(Arithmetic::Add, z.clone(), &mut b)
        .unwrap();
    let integrand = mul(exp(&real_phase, &mut b), cos(&angle, &mut b), &mut b);

    // Independent real primitive:
    // e^(2x+y) (2 cos(3x+z) + 3 sin(3x+z)) / 13.
    let endpoint = |phase: Polynomial, angle: Polynomial, b: &mut Budget| {
        let combined = add(
            mul(coefficient(2, 1), cos(&angle, b), b),
            mul(coefficient(3, 1), sin(&angle, b), b),
            b,
        );
        mul(coefficient(1, 13), mul(exp(&phase, b), combined, b), b)
    };
    let upper = endpoint(shifted(&y, 2, 3, &mut b), shifted(&z, 1, 1, &mut b), &mut b);
    let lower = endpoint(
        shifted(&y, -1, 1, &mut b),
        shifted(&z, -3, 2, &mut b),
        &mut b,
    );
    let expected = add(upper, lower.neg(), &mut b);
    let result = integrand.integral(0, q(-1, 2), q(1, 3), &mut b).unwrap();
    assert_equal(result, expected, &mut b);
}

#[test]
fn partial_integrals_preserve_independent_variables() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let z = Polynomial::variable(2, &mut b).unwrap();
    let x2 = x.mul(&x, &mut b).unwrap();
    let z2 = z.mul(&z, &mut b).unwrap();

    // Integrate x*y*e^(2y+x²) over y, retaining the nonlinear x phase.
    let xy = x.mul(&y, &mut b).unwrap();
    let real_phase = y
        .mul(&constant(2), &mut b)
        .unwrap()
        .calculate(Arithmetic::Add, x2.clone(), &mut b)
        .unwrap();
    let integrand = mul(Waves::polynomial(xy), exp(&real_phase, &mut b), &mut b);
    let expected = mul(
        mul(coefficient(1, 4), Waves::polynomial(x.clone()), &mut b),
        add(
            exp(&shifted(&x2, 2, 1, &mut b), &mut b),
            exp(&x2, &mut b),
            &mut b,
        ),
        &mut b,
    );
    assert_equal(integral(integrand, 1, 0, 1, &mut b), expected, &mut b);

    // When H is independent of y, only the polynomial moments enter.
    // Integral_-1^2 x²*y³*cos(z²+x) dy = (15/4)x²*cos(z²+x).
    let phase = z2.calculate(Arithmetic::Add, x.clone(), &mut b).unwrap();
    let amplitude = x2.mul(&y.clone().pow(3, &mut b).unwrap(), &mut b).unwrap();
    let integrand = mul(Waves::polynomial(amplitude), cos(&phase, &mut b), &mut b);
    let expected = mul(
        mul(coefficient(15, 4), Waves::polynomial(x2), &mut b),
        cos(&phase, &mut b),
        &mut b,
    );
    assert_equal(integral(integrand, 1, -1, 2, &mut b), expected, &mut b);

    // A mixed phase is fine in a different axis if it has no dependence
    // on that axis.
    let xy = x.mul(&y, &mut b).unwrap();
    let expected = mul(coefficient(5, 1), exp(&xy, &mut b), &mut b);
    assert_equal(
        integral(exp(&xy, &mut b), 2, -2, 3, &mut b),
        expected,
        &mut b,
    );
}

#[test]
fn integration_of_an_explicit_wave_derivative_recovers_its_endpoints() {
    let limits = Limits::default();
    for degree in 0..=5 {
        let mut b = Budget::new(&limits, None);
        let x = Polynomial::variable(0, &mut b).unwrap();
        let y = Polynomial::variable(1, &mut b).unwrap();
        let z = Polynomial::variable(2, &mut b).unwrap();
        let amplitude = x
            .clone()
            .pow(degree, &mut b)
            .unwrap()
            .mul(&y, &mut b)
            .unwrap();
        let phase = x
            .mul(&constant(2), &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, z.clone(), &mut b)
            .unwrap();
        let angle = x
            .mul(&constant(3), &mut b)
            .unwrap()
            .calculate(Arithmetic::Add, y.clone(), &mut b)
            .unwrap();
        let f = mul(
            Waves::polynomial(amplitude),
            mul(exp(&phase, &mut b), sin(&angle, &mut b), &mut b),
            &mut b,
        );
        let derivative = f.nth_derivative(0, 1, &mut b).unwrap();

        // Evaluate x^degree*y*exp(2x+z)*sin(3x+y) independently at -1 and 2.
        let upper = mul(
            mul(
                coefficient(2_i64.pow(degree), 1),
                Waves::polynomial(y.clone()),
                &mut b,
            ),
            mul(
                exp(&shifted(&z, 4, 1, &mut b), &mut b),
                sin(&shifted(&y, 6, 1, &mut b), &mut b),
                &mut b,
            ),
            &mut b,
        );
        let lower = mul(
            mul(
                coefficient((-1_i64).pow(degree), 1),
                Waves::polynomial(y.clone()),
                &mut b,
            ),
            mul(
                exp(&shifted(&z, -2, 1, &mut b), &mut b),
                sin(&shifted(&y, -3, 1, &mut b), &mut b),
                &mut b,
            ),
            &mut b,
        );
        let expected = add(upper, lower.neg(), &mut b);
        assert_equal(integral(derivative, 0, -1, 2, &mut b), expected, &mut b);
    }
}

#[test]
fn explicit_antiderivative_checks_and_unsupported_slopes() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let y = Polynomial::variable(1, &mut b).unwrap();
    let x2 = x.mul(&x, &mut b).unwrap();
    let two_x = x.mul(&constant(2), &mut b).unwrap();

    // The explicit derivative verifies an antiderivative even with a
    // term independent of the integration variable. The same integrand
    // has a certified nonlinear-phase primitive.
    let proposed = add(exp(&x2, &mut b), cos(&y, &mut b), &mut b);
    let expected = mul(Waves::polynomial(two_x.clone()), exp(&x2, &mut b), &mut b);
    assert_equal(
        proposed.nth_derivative(0, 1, &mut b).unwrap(),
        expected,
        &mut b,
    );
    let supported = mul(Waves::polynomial(two_x), exp(&x2, &mut b), &mut b);
    let result = add(exp(&constant(1), &mut b), coefficient(-1, 1), &mut b);
    assert_equal(integral(supported, 0, 0, 1, &mut b), result, &mut b);
    let unsupported = exp(&x2, &mut b);
    assert_eq!(
        unsupported
            .integral(0, q(0, 1), q(1, 1), &mut b)
            .unwrap_err()
            .status,
        Status::UnsupportedExpression
    );
    assert_equal(
        integral(exp(&x2, &mut b), 0, 1, 1, &mut b),
        coefficient(0, 1),
        &mut b,
    );

    // The slope y can be zero. A general division by y would change
    // the entire domain. Match the exact polynomial factor instead.
    let xy = x.mul(&y, &mut b).unwrap();
    let proposed = exp(&xy, &mut b);
    let expected = mul(Waves::polynomial(y.clone()), exp(&xy, &mut b), &mut b);
    assert_equal(
        proposed.nth_derivative(0, 1, &mut b).unwrap(),
        expected,
        &mut b,
    );
    let supported = mul(Waves::polynomial(y.clone()), exp(&xy, &mut b), &mut b);
    let result = add(exp(&y, &mut b), coefficient(-1, 1), &mut b);
    assert_equal(integral(supported, 0, 0, 1, &mut b), result, &mut b);
    let unsupported = exp(&xy, &mut b);
    assert_eq!(
        unsupported
            .integral(0, q(0, 1), q(1, 1), &mut b)
            .unwrap_err()
            .status,
        Status::UnsupportedExpression
    );

    // Reversing an interval reverses its integral, and an unknown
    // variable is still invalid even for equal bounds.
    let direct = integral(exp(&x, &mut b), 0, 0, 1, &mut b);
    let reverse = integral(exp(&x, &mut b), 0, 1, 0, &mut b);
    assert_equal(direct, reverse.neg(), &mut b);
    assert_eq!(
        exp(&x, &mut b)
            .integral(VARIABLES, q(1, 1), q(1, 1), &mut b)
            .unwrap_err()
            .status,
        Status::UnsupportedExpression
    );
}

#[test]
fn integration_obeys_work_bit_and_phase_limits() {
    let limits = Limits {
        bits: 8,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let large_slope = x.mul(&constant(255), &mut b).unwrap();
    // A purely real inverse slope needs no unnecessary squaring.
    let expected = mul(
        coefficient(1, 255),
        add(exp(&constant(255), &mut b), coefficient(-1, 1), &mut b),
        &mut b,
    );
    assert_equal(
        integral(exp(&large_slope, &mut b), 0, 0, 1, &mut b),
        expected,
        &mut b,
    );
    // A complex slope 32±32i has an exact reciprocal with small
    // coefficients. Squaring the slope would exceed eight bits.
    let phase = x.mul(&constant(32), &mut b).unwrap();
    let value = mul(exp(&phase, &mut b), cos(&phase, &mut b), &mut b);
    let mixed_endpoint = mul(
        exp(&constant(32), &mut b),
        add(
            cos(&constant(32), &mut b),
            sin(&constant(32), &mut b),
            &mut b,
        ),
        &mut b,
    );
    let expected = mul(
        coefficient(1, 64),
        add(mixed_endpoint, coefficient(-1, 1), &mut b),
        &mut b,
    );
    assert_equal(integral(value, 0, 0, 1, &mut b), expected, &mut b);

    // Integration by parts itself can exceed the coefficient cap.
    let x6 = x.clone().pow(6, &mut b).unwrap();
    let value = mul(Waves::polynomial(x6), exp(&x, &mut b), &mut b);
    assert_eq!(
        value
            .integral(0, q(0, 1), q(1, 1), &mut b)
            .unwrap_err()
            .status,
        Status::ResourceLimitExceeded
    );

    let too_large = exp(&x, &mut b)
        .integral(0, q(256, 1), q(256, 1), &mut b)
        .unwrap_err();
    assert_eq!(too_large.status, Status::ResourceLimitExceeded);

    let normal = Limits::default();
    let mut b = Budget::new(&normal, None);
    let value = exp(&x, &mut b);
    let tiny = Limits {
        work: 1,
        ..Limits::default()
    };
    let mut tiny_budget = Budget::new(&tiny, None);
    assert_eq!(
        value
            .integral(0, q(0, 1), q(1, 1), &mut tiny_budget)
            .unwrap_err()
            .status,
        Status::ResourceLimitExceeded
    );
    let value = exp(&x, &mut b);
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let mut cancelled = Budget::new(&normal, Some(&cancel));
    assert_eq!(
        value
            .integral(0, q(0, 1), q(1, 1), &mut cancelled)
            .unwrap_err()
            .status,
        Status::Cancelled
    );
    let value = exp(&x, &mut b);
    let zero_timeout = Limits {
        timeout: std::time::Duration::ZERO,
        ..Limits::default()
    };
    let mut expired = Budget::new(&zero_timeout, None);
    assert_eq!(
        value
            .integral(0, q(0, 1), q(1, 1), &mut expired)
            .unwrap_err()
            .status,
        Status::Timeout
    );

    // Distinct phases x+2k give two distinct endpoint phases per term.
    let mut waves = Waves::default();
    for k in 0..=PHASE_LIMIT / 2 {
        let phase = shifted(&x, 2 * k as i64, 1, &mut b);
        waves = add(waves, exp(&phase, &mut b), &mut b);
    }
    assert_invariants(&waves);
    let fault = waves.integral(0, q(0, 1), q(1, 1), &mut b).unwrap_err();
    assert_eq!(fault.status, Status::ResourceLimitExceeded);
    assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
}

#[test]
fn integration_obeys_aggregate_storage_after_endpoint_expansion() {
    let limits = Limits {
        work: 500_000,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let large = Polynomial(
        (0..1024usize)
            .map(|mut index| {
                let mut powers = CONSTANT;
                for power in &mut powers[1..6] {
                    *power = (index % 4) as u8;
                    index /= 4;
                }
                (powers, Q::one())
            })
            .collect(),
    );
    let shifted_phase = shifted(&x, 2, 1, &mut b);
    let value = add(
        mul(Waves::polynomial(large.clone()), exp(&x, &mut b), &mut b),
        mul(
            Waves::polynomial(large),
            exp(&shifted_phase, &mut b),
            &mut b,
        ),
        &mut b,
    );
    assert_invariants(&value);
    // The four endpoint phases are distinct and each has 1024
    // monomials, exceeding the aggregate 4096 storage cap.
    let fault = value.integral(0, q(0, 1), q(1, 1), &mut b).unwrap_err();
    assert_eq!(fault.status, Status::ResourceLimitExceeded);
    assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
}

#[test]
fn limits_apply_to_proof_arithmetic() {
    let limits = Limits {
        degree: 4,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let x2 = x.mul(&x, &mut b).unwrap();
    assert_eq!(
        exp(&x2, &mut b)
            .nth_derivative(0, 5, &mut b)
            .unwrap_err()
            .status,
        Status::ResourceLimitExceeded
    );
    assert_eq!(
        exp(&x, &mut b)
            .nth_derivative(VARIABLES, 1, &mut b)
            .unwrap_err()
            .status,
        Status::UnsupportedExpression
    );

    let limits = Limits {
        bits: 8,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let two_x = x.mul(&constant(2), &mut b).unwrap();
    assert_eq!(
        exp(&two_x, &mut b)
            .nth_derivative(0, 8, &mut b)
            .unwrap_err()
            .status,
        Status::ResourceLimitExceeded
    );

    let value = sin(&x, &mut b);
    let same = sin(&x, &mut b);
    let small = Limits {
        work: 1,
        ..Limits::default()
    };
    let mut b = Budget::new(&small, None);
    assert_eq!(
        value.compare(&same, &mut b).unwrap_err().status,
        Status::ResourceLimitExceeded
    );
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let mut b = Budget::new(&limits, Some(&cancel));
    assert_eq!(
        value.compare(&same, &mut b).unwrap_err().status,
        Status::Cancelled
    );
}

#[test]
fn distinct_phase_limit_is_hard() {
    let limits = Limits::default();
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let mut sum = Waves::default();
    for k in 1..=PHASE_LIMIT {
        let phase = x.mul(&constant(k as i64), &mut b).unwrap();
        sum = add(sum, exp(&phase, &mut b), &mut b);
    }
    assert_invariants(&sum);
    assert_eq!(sum.terms.len(), PHASE_LIMIT);
    let phase = x.mul(&constant(PHASE_LIMIT as i64 + 1), &mut b).unwrap();
    let fault = sum
        .calculate(Arithmetic::Add, exp(&phase, &mut b), &mut b)
        .unwrap_err();
    assert_eq!(fault.status, Status::ResourceLimitExceeded);
    assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
}

#[test]
fn aggregate_phase_and_coefficient_storage_is_bounded() {
    let limits = Limits {
        work: 500_000,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    // 1024 distinct ordinary polynomial monomials, each degree <=15.
    let large = Polynomial(
        (0..1024usize)
            .map(|mut index| {
                let mut powers = [0; VARIABLES];
                for power in &mut powers[..5] {
                    *power = (index % 4) as u8;
                    index /= 4;
                }
                (powers, Q::one())
            })
            .collect(),
    );
    let mut sum = Waves::default();
    for k in 1..=3 {
        let phase = x.mul(&constant(k), &mut b).unwrap();
        let term = mul(
            Waves::polynomial(large.clone()),
            exp(&phase, &mut b),
            &mut b,
        );
        sum = add(sum, term, &mut b);
    }
    assert_invariants(&sum);
    assert_eq!(sum.size(), 3 * 1026);
    let phase = x.mul(&constant(4), &mut b).unwrap();
    let extra = mul(Waves::polynomial(large), exp(&phase, &mut b), &mut b);
    let fault = sum.calculate(Arithmetic::Add, extra, &mut b).unwrap_err();
    assert_eq!(fault.status, Status::ResourceLimitExceeded);
    assert_eq!(fault.detail, "wave polynomial term or phase limit exceeded");
}

#[test]
fn merging_one_phase_cannot_exceed_aggregate_storage() {
    let limits = Limits {
        work: 500_000,
        ..Limits::default()
    };
    let mut b = Budget::new(&limits, None);
    let x = Polynomial::variable(0, &mut b).unwrap();
    let dense = |from: usize, to: usize| {
        Polynomial(
            (from..to)
                .map(|mut index| {
                    let mut powers = [0; VARIABLES];
                    for power in &mut powers[..5] {
                        *power = (index % 4) as u8;
                        index /= 4;
                    }
                    (powers, Q::one())
                })
                .collect(),
        )
    };
    let mut sum = Waves::default();
    for k in 1..=3 {
        let phase = x.mul(&constant(k), &mut b).unwrap();
        let term = mul(
            Waves::polynomial(dense(0, 1024)),
            exp(&phase, &mut b),
            &mut b,
        );
        sum = add(sum, term, &mut b);
    }
    let phase = x.mul(&constant(4), &mut b).unwrap();
    let part = mul(
        Waves::polynomial(dense(0, 1010)),
        exp(&phase, &mut b),
        &mut b,
    );
    sum = add(sum, part, &mut b);
    assert_invariants(&sum);
    assert_eq!(sum.size(), 4090);

    // The shared phase's coefficient remains below the ordinary
    // polynomial term limit, but total storage would exceed 4096.
    let extra = mul(
        Waves::polynomial(dense(1010, 1020)),
        exp(&phase, &mut b),
        &mut b,
    );
    let fault = sum.calculate(Arithmetic::Add, extra, &mut b).unwrap_err();
    assert_eq!(fault.status, Status::ResourceLimitExceeded);
    assert_eq!(fault.detail, "wave polynomial term limit exceeded");
}
