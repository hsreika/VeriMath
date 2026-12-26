use verimath::{Config, Extraction, Limits, Rubric, Status, Verifier};

fn verifier(config: Config, variable: char) -> Verifier {
    Verifier::with_rubric(
        config,
        Rubric {
            answer_type: Some("rational_function"),
            variable: Some(variable),
            ..Rubric::default()
        },
    )
    .unwrap()
}

#[test]
fn logarithmic_derivatives_preserve_the_exact_domain_and_formula() {
    let v = verifier(Config::default(), 'x');
    for (expected, actual, result) in [
        ("2/x", "diff(ln(x^2),x)", Some(true)),
        ("0, x!=0", "diff(ln(x^2)-ln(x^2),x)", Some(true)),
        ("0", "diff(0*ln(x^2),x)", Some(false)),
        ("0, x!=0", "diff(0*ln(x^2),x)", Some(true)),
        ("1", "diff(ln(1)+x,x)", Some(true)),
        ("2*x-2/x", "diff(x^2-ln(x^2),x)", Some(true)),
        ("-2/x^2", "diff((ln(x^2)+2*ln(abs(x)))/2,x,2)", Some(true)),
        ("-2/x", "diff(-ln(x^2),x)", Some(true)),
        ("2/x, x!=1", "diff(ln(x^2)*((x-1)/(x-1)),x)", Some(true)),
        ("2/x", "diff(ln(x^2)*((x-1)/(x-1)),x)", Some(false)),
        (
            "6/x-2/(x-1)+3*x^2",
            "diff(3*ln(x^2)-2*ln(abs(x-1))+x^3,x)",
            Some(true),
        ),
        ("-2/x^2", "diff(ln(x^2),x,2)", Some(true)),
        ("4/x^3", "diff(diff(ln(x^2),x),x,2)", Some(true)),
        ("-24/(x-1)^4", "diff(ln((x-1)^4),x,4)", Some(true)),
        ("4*x/(x^2-2)", "diff(ln((x^2-2)^2),x)", Some(true)),
        ("6*x^2/(x^3-2)", "diff(ln((x^3-2)^2),x)", Some(true)),
        ("(2*x+1)/(x^2+x+1)", "diff(ln(x^2+x+1),x)", Some(true)),
        (
            "2/(x-1)+3*(2*x+1)/(x^2+x+1)",
            "diff(ln((x-1)^2*(x^2+x+1)^3),x)",
            Some(true),
        ),
        (
            "2/(x-1)+4/(x-2)",
            "diff((ln((x-1)^2*(x-2)^4)),x)",
            Some(true),
        ),
        ("-2/(x-1)", "diff(ln(1/(x-1)^2),x)", Some(true)),
        (
            "2/(x-1)-2/(x+1)",
            "diff(ln((-(x-1)^2)/(-(x+1)^2)),x)",
            Some(true),
        ),
        (
            "2/(x-1)-6*x^2/(x^3-2)",
            "diff(ln((x-1)^2/(x^3-2)^2),x)",
            Some(true),
        ),
        (
            "2*x/(x^2+1)-4/(x-2)",
            "diff(ln((x^2+1)/(x-2)^4),x)",
            Some(true),
        ),
        ("0", "diff(ln(-(x^2+1)/(-x^2-1)),x)", Some(true)),
        ("0", "diff(ln((x^2+1)/(x^2+1)),x)", Some(true)),
        ("0", "diff(ln(2),x)", Some(true)),
        ("0", "diff(ln(10^100),x,128)", Some(true)),
        ("0", "diff(ln(1),x)", Some(true)),
        ("2/x", "diff(ln(diff(x^3,x)),x)", Some(true)),
        ("2/(x-1)", "diff(ln(subs(x^2,x,x-1)),x)", Some(true)),
        ("2/(x-1)", "subs(diff(ln(x^2),x),x,x-1)", Some(true)),
        ("0, x!=0", "diff(ln(x/x),x)", Some(true)),
        ("0", "diff(ln(x/x),x)", Some(false)),
        ("0, x!=0", "0*diff(ln(x^2),x)", Some(true)),
        ("0", "0*diff(ln(x^2),x)", Some(false)),
        ("1, x!=0", "diff(ln(x/x),x)^0", Some(true)),
        ("0, x^2!=1", "diff(ln((x^2-1)/(x^2-1)),x,3)", Some(true)),
        ("2/x, x!=1", "diff(ln(x^2*(x-1)^2/(x-1)^2),x)", Some(true)),
        ("2/x", "diff(ln(x^2*(x-1)^2/(x-1)^2),x)", Some(false)),
        ("2", "diff(ln(x^2),x)", Some(false)),
        ("1/x", "diff(ln(x^2),x)", Some(false)),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            result,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
    let missing_zero = v.verify("0", "diff(ln(x/x),x)");
    assert_eq!(missing_zero.witness, Some("x = 0"));
}

#[test]
fn logarithmic_magnitudes_accept_both_signs_without_losing_holes() {
    let v = verifier(Config::default(), 'x');
    for (expected, actual, result) in [
        ("1/x", "diff(ln(abs(x)),x)", Some(true)),
        ("1/x", "diff(ln(|x|),x)", Some(true)),
        ("-1/x^2", "diff(ln(abs(abs(x))),x,2)", Some(true)),
        ("-1/x", "diff(ln(abs(diff(ln(x^2),x))),x)", Some(true)),
        ("2/x", "diff(ln(abs(-x^2)),x)", Some(true)),
        ("-3*x^2/(x^3-2)", "diff(ln(abs(1/(x^3-2))),x)", Some(true)),
        (
            "1/(x-1)-1/(x+2)",
            "diff(ln(abs((x-1)/(x+2))),x)",
            Some(true),
        ),
        ("0, x!=1", "diff(ln(abs((x-1)/(x-1))),x)", Some(true)),
        ("0", "diff(ln(abs((x-1)/(x-1))),x)", Some(false)),
        ("0", "diff(ln(abs(-7)),x,7)", Some(true)),
        ("1/x", r"diff(\ln\left(\left|x\right|\right),x)", Some(true)),
        ("1/x", r"diff(\ln{\lvert x\rvert},x)", Some(true)),
        ("0", "diff(ln(abs(x-x)),x)", None),
        ("0", "diff(ln(abs(0/(x-x))),x)", None),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            result,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
}

#[test]
fn logarithmic_derivatives_abstain_on_interval_domains_and_arithmetic() {
    let v = verifier(Config::default(), 'x');
    for actual in [
        "diff(ln(x),x)",
        "diff(ln(-x^2),x)",
        "diff(ln(x^2-2),x)",
        "diff(ln((x-1)^3*(x+1)^3),x)",
        "diff(ln((x^3-2)^3*(x-1)),x)",
        "diff(ln(1/(x^2-1)),x)",
        "diff(ln((x+1)/(x-1)),x)",
        "diff(ln(x*x/x),x)",
        "diff(ln((x+1)*(x-1)/(x-1)),x)",
        "diff(ln(x-x),x)",
        "diff(ln(1/(x-x)),x)",
        "diff(ln(-2),x)",
        "diff(0*ln(x),x)",
        "diff(ln(x^2)^0,x)",
        "diff(ln(x)-ln(x),x)",
        "diff(x*ln(x^2),x)",
        "diff(ln(x^2)/x,x)",
        "diff(ln(x^2)*ln(x^2),x)",
        "diff(ln(x^2)/0,x)",
        "diff(1/ln(x^2),x)",
        "diff(ln(x^2),x,0)",
        "diff(ln(1),x,0)",
        "diff(ln(x^2)+x,x,0)",
        "diff(ln(abs(x)),x,0)",
        "diff(ln(x^2),x,-1)",
        "diff(ln(x^2),x,1.5)",
        "diff(ln(x^2),y)",
        "diff(ln x^2,x)",
        "diff(ln 2,x)",
        "diff(log_2(x^2),x)",
        "diff(abs(x),x)",
        "diff(abs(ln(x^2)),x)",
        "diff(ln(abs(x)+1),x)",
        "diff(ln(ln(x^2)),x)",
        "diff(ln(diff(ln(x^2),x)),x)",
        "0*diff(ln(x),x)",
        "subs(ln(x^2),x,x+1)",
        "diff(subs(ln(x^2),x,x+1),x)",
        "ln(x^2)",
        "ln(1)",
        "0*ln(x^2)",
        "ln(x^2)^0",
        "integrate(ln(x^2),x,0,1)",
        "limit(ln(x^2),x,1)",
        "diff(ln(ⅇ),x)",
    ] {
        let verdict = v.verify("1/x", actual);
        assert_eq!(verdict.equivalent(), None, "{actual}: {verdict:?}");
    }
    for actual in ["diff(ln(x^2),x)", "diff(ln(abs(x)),x)"] {
        assert_eq!(Verifier::default().verify("0", actual).equivalent(), None);
        assert_eq!(
            Verifier::with_variables(Config::default(), "x,y")
                .unwrap()
                .verify("0", actual)
                .equivalent(),
            None
        );
    }
    // Ordinary scalar logarithms retain their previous exact grammar.
    assert_eq!(
        Verifier::default()
            .verify("ln(6)", "ln(2)+ln(3)")
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        Verifier::default().verify("2", "log_2(4)").equivalent(),
        Some(true)
    );
}

#[test]
fn logarithmic_derivative_multiplicity_certificate_matches_known_factors() {
    let v = verifier(Config::default(), 'x');
    // The first two distinct real factors and the denominator each have
    // independently known multiplicity. The positive quadratic has no
    // real roots even when it occurs an odd number of times.
    for a in 1..=4 {
        for c in 1..=4 {
            for d in 1..=3 {
                let k = 1 + (a + c + d) % 3;
                let argument = format!("((x-1)^{a}*(x+2)^{c}*(x^2+x+1)^{k})/(x-3)^{d}");
                let exact = format!("{a}/(x-1)+{c}/(x+2)+{k}*(2*x+1)/(x^2+x+1)-{d}/(x-3)");
                let direct = format!("diff(ln({argument}),x)");
                let magnitude = format!("diff(ln(abs({argument})),x)");
                let nonnegative = a % 2 == 0 && c % 2 == 0 && d % 2 == 0;
                for (actual, result) in [
                    (direct, nonnegative.then_some(true)),
                    (magnitude, Some(true)),
                ] {
                    let verdict = v.verify(&exact, &actual);
                    assert_eq!(
                        verdict.equivalent(),
                        result,
                        "{exact} vs {actual}: {verdict:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn logarithmic_derivative_variable_offsets_and_limits() {
    for variable in ['t', 'e', 'θ'] {
        let v = verifier(Config::default(), variable);
        let expected = format!("2/{variable}");
        let actual = format!("diff(ln({variable}^2),{variable})");
        assert_eq!(v.verify(&expected, &actual).equivalent(), Some(true));
    }
    let v = verifier(
        Config {
            extraction: Extraction::Completion,
            ..Config::default()
        },
        't',
    );
    let actual = "Résultat.\nFinal answer: \\boxed{diff(ln(t^2),t)}";
    let verdict = v.verify("2/t", actual);
    let existing = v.verify("2*t", "Résultat.\nFinal answer: \\boxed{diff(t^2,t)}");
    // The completion extractor requires a standalone calculus result,
    // even if the preceding prose looks like a neutral introduction.
    assert_eq!(
        v.verify("2/t", r"Final answer: \boxed{diff(ln(t^2),t)}")
            .equivalent(),
        Some(true)
    );
    assert_eq!(existing.equivalent(), None);
    assert_eq!(verdict.status, existing.status);
    assert_eq!(verdict.message, existing.message);
    let restricted = "For t>0,\nFinal answer: \\boxed{diff(ln(t^2),t)}";
    assert_eq!(v.verify("2/t", restricted).equivalent(), None);
    let strict = verifier(Config::default(), 'θ');
    let invalid = r"\boxed{diff(ln(θ),θ)}";
    let verdict = strict.verify("1/θ", invalid);
    assert_eq!(verdict.equivalent(), None);
    assert_eq!(verdict.side, Some("actual"));
    assert_eq!(verdict.offset, invalid.find("ln"));
    let zero_divisor = "diff(ln(θ/(θ-θ)),θ)";
    let verdict = strict.verify("1/θ", zero_divisor);
    assert_eq!(verdict.equivalent(), None);
    assert_eq!(verdict.offset, zero_divisor.find('/'));

    let limited = |limits| {
        verifier(
            Config {
                limits,
                ..Config::default()
            },
            'x',
        )
    };
    let degree = limited(Limits {
        degree: 2,
        ..Limits::default()
    });
    // Reduced square-free slope avoids needless high-degree cross-products.
    assert_eq!(
        degree
            .verify("2/(x-1)-2/(x+1)", "diff(ln((x-1)^2/(x+1)^2),x)")
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        degree
            .verify("-2/(x-1)^2", "diff(ln((x-1)^2),x,2)")
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        degree.verify("0", "diff(ln((x-1)^2),x,3)").status,
        Status::ResourceLimitExceeded
    );
    let bits = limited(Limits {
        bits: 4,
        ..Limits::default()
    });
    assert_eq!(
        bits.verify("0", "diff(ln(x^2),x,5)").status,
        Status::ResourceLimitExceeded
    );
    let work = limited(Limits {
        work: 60,
        ..Limits::default()
    });
    assert_eq!(
        work.verify("0", "diff(ln((x-1)^2*(x^2+1)^3),x)").status,
        Status::ResourceLimitExceeded
    );
    assert_eq!(work.verify("1", "1").equivalent(), Some(true));
    let v = verifier(Config::default(), 'x');
    assert_eq!(
        v.verify("0", "diff(ln(x^2),x,129)").status,
        Status::ResourceLimitExceeded
    );
}
