use verimath::{AnswerType, Config, Limits, Status, Verifier, verify};

fn interval_verifier() -> Verifier {
    Verifier::with_answer_type(Config::default(), 'x', AnswerType::Interval).unwrap()
}

#[test]
fn high_degree_real_roots_keep_signs_and_multiplicities() {
    let v = interval_verifier();
    for (expected, actual, equivalent) in [
        ("x=0", "x^3=0", Some(true)),
        ("[-2,inf)", "(x-1)^2*(x+2)>=0", Some(true)),
        ("(-2,1) ∪ (1,inf)", "(x-1)^2*(x+2)>0", Some(true)),
        ("[1,1] ∪ [2,2] ∪ [3,3]", "x^3-6*x^2+11*x-6=0", Some(true)),
        (
            "[-2/3,-2/3] ∪ [1/2,1/2] ∪ [4,4]",
            "(2*x-1)*(3*x+2)*(x-4)=0",
            Some(true),
        ),
        ("x=1", "(x^2+1)*(x-1)=0", Some(true)),
        ("x=x", "x^4+x^2+1>0", Some(true)),
        ("x=x", "-(x^2+1)^6<0", Some(true)),
        ("x=x", "(x^2+x+1)^3>0", Some(true)),
        ("x=x", "-(x^2+x+1)^3<0", Some(true)),
        ("x=x", "x^4+x+1>0", Some(true)),
        ("x!=x", "x^4+4=0", Some(true)),
        ("x!=x", "(x^2+1)*(x^2+2*x+2)<0", Some(true)),
        (
            "(-inf,-sqrt(2)) ∪ (-sqrt(2),sqrt(2)) ∪ (sqrt(2),inf)",
            "(x^2-2)^2>0",
            Some(true),
        ),
        (
            "[-sqrt(3),-sqrt(2)] ∪ [sqrt(2),sqrt(3)]",
            "x^4-5*x^2+6<=0",
            Some(true),
        ),
        (
            "[-sqrt(2),-sqrt(2)] ∪ [0,0] ∪ [sqrt(2),sqrt(2)]",
            "x^6-4*x^2=0",
            Some(true),
        ),
        ("[-sqrt(2),sqrt(2)]", "(x^2-2)*(x^2-x+1)<=0", Some(true)),
        (
            "(-inf,-sqrt(2)] ∪ [sqrt(2),inf)",
            "(x^2-2)*(x^2-x+1)>=0",
            Some(true),
        ),
        (
            "[-1-sqrt(2),1-sqrt(2)] ∪ [-1+sqrt(2),1+sqrt(2)]",
            "x^4-6*x^2+1<=0",
            Some(true),
        ),
        (
            "[-2-sqrt(3),-2+sqrt(3)] ∪ [2-sqrt(2),2+sqrt(2)]",
            "x^4-13*x^2+4*x+2<=0",
            Some(true),
        ),
        ("[-2,inf)", "(x-1)^2*(x+2)>0", Some(false)),
        ("[-2,inf)", "(x-1)^3*(x+2)>=0", Some(false)),
        ("x=1", "(x-1)*(x^3-2)=0", None),
        ("x=0", "x^4-2=0", None),
        ("x=0", "x^3=2", None),
        ("x=0", "x^4+x-1=0", None),
        ("x=x", "x^3-x-1>0", None),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            equivalent,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
}

#[test]
fn rational_predicates_exclude_every_undefined_input() {
    let v = interval_verifier();
    for (expected, actual, equivalent) in [
        ("x>0", "1/x>0", Some(true)),
        ("x<0", "1/x<0", Some(true)),
        ("[-1,-1] ∪ [1,1]", "1/x=x", Some(true)),
        ("x!=0", "x/x>=1", Some(true)),
        ("x!=x", "x/x!=1", Some(true)),
        ("x!=x", "x/x!=0", Some(false)),
        ("[-1,1) ∪ (1,inf)", "(x^2-1)/(x-1)>=0", Some(true)),
        ("(-2,1) ∪ (1,inf)", "((x-1)*(x+2))/(x-1)>0", Some(true)),
        ("x!=0", "0*(1/x)=0", Some(true)),
        ("x!=0", "(1/x)^0=1", Some(true)),
        ("x!=0", "(1/x)/(1/x)=1", Some(true)),
        ("x>0", "1/(1/x)>=0", Some(true)),
        ("x!=0", "x^(-2)>0", Some(true)),
        ("x!=x", "x^(-2)<0", Some(true)),
        ("[1,inf)", "0<=1/x<=1", Some(true)),
        ("(-sqrt(2),0] ∪ (sqrt(2),inf)", "x/(x^2-2)>=0", Some(true)),
        ("x=x", "1/(x^4+1)>0", Some(true)),
        ("x>0", r"\frac{1}{x}>0", Some(true)),
        ("(-2,0) ∪ [1,1]", "(x-1)^2/(x*(x+2))<=0", Some(true)),
        ("(-inf,0) ∪ (1,inf)", "1/x<1/(x-1)", Some(true)),
        ("(-inf,-1] ∪ [1,inf)", "-1<=1/x<=1", Some(true)),
        ("x!=1", r"\frac{x^2-1}{x-1}=x+1", Some(true)),
        (
            "(-inf,-2-sqrt(3)] ∪ [-2+sqrt(3),sqrt(2)) ∪ (sqrt(2),inf)",
            "((x^2-2)*(x^2+4*x+1))/(x^2-2)>=0",
            Some(true),
        ),
        ("x=x", "(x^3-2)/(x^3-2)=1", None),
        ("x>0", "1/(x^4-2)>0", None),
        ("x=x", "x/x=1", Some(false)),
        ("x>0", "1/(x^3-2)>0", None),
        ("x=x", "1/(x-x)>0", None),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            equivalent,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
    assert_eq!(verify("x>0", "1/x>0").equivalent(), Some(true));
    assert_eq!(verify("x=0", "x^3=0").equivalent(), Some(true));
    assert_eq!(verify("1", "x/x").equivalent(), None);
    assert_eq!(verify("x=x", "e<3").equivalent(), None);
    assert_eq!(verify("x=x", "exp(1)<3").equivalent(), None);
    assert_eq!(verify("x=x", "1/ⅇ>0").equivalent(), None);
    assert_eq!(verify("x>0", "1/(x*ⅇ)>0").equivalent(), None);
    let e = Verifier::with_answer_type(Config::default(), 'e', AnswerType::Interval).unwrap();
    assert_eq!(e.verify("e>0", "1/e>0").equivalent(), Some(true));
    let theta = Verifier::with_answer_type(Config::default(), 'θ', AnswerType::Interval).unwrap();
    assert_eq!(
        theta.verify("θ=θ", r"1/(\theta^2+1)>0").equivalent(),
        Some(true)
    );
    // A witness can identify a hole that algebraic cancellation erased.
    let (verdict, witness) = v.inspect("x=x", "x/x=1");
    assert_eq!(verdict.equivalent(), Some(false));
    let witness = witness.expect("excluded zero witness");
    assert_eq!(witness.value, "0");
    assert!(witness.in_expected && !witness.in_actual);
    let (verdict, witness) = v.inspect("x^2+4*x+1>=0", "((x^2-2)*(x^2+4*x+1))/(x^2-2)>=0");
    assert_eq!(verdict.equivalent(), Some(false));
    // The only differing input is irrational, so no rational witness exists.
    assert!(witness.is_none());
}

#[test]
fn relation_extensions_respect_limits() {
    for (limits, actual) in [
        (
            Limits {
                degree: 2,
                ..Limits::default()
            },
            "x^3=0",
        ),
        (
            Limits {
                bits: 7,
                ..Limits::default()
            },
            "x^4+128*x=0",
        ),
        (
            Limits {
                work: 40,
                ..Limits::default()
            },
            "(x-1)*(x-2)*(x-3)>=0",
        ),
        (
            Limits {
                work: 40,
                ..Limits::default()
            },
            "(x^2-1)/(x-1)>=0",
        ),
    ] {
        let v = Verifier::with_answer_type(
            Config {
                limits,
                ..Config::default()
            },
            'x',
            AnswerType::Interval,
        )
        .unwrap();
        let verdict = v.verify("x=0", actual);
        assert_eq!(
            verdict.status,
            Status::ResourceLimitExceeded,
            "{actual}: {verdict:?}"
        );
    }

    // These operands fit the syntax and input-coefficient budgets. The exact
    // root proof itself exhausts the configured work or intermediate-bit cap.
    let actual = "x^4-13*x^2+4*x+2<=0";
    for limits in [
        Limits {
            work: 250,
            ..Limits::default()
        },
        Limits {
            bits: 8,
            ..Limits::default()
        },
    ] {
        let v = Verifier::with_answer_type(
            Config {
                limits,
                ..Config::default()
            },
            'x',
            AnswerType::Interval,
        )
        .unwrap();
        let verdict = v.verify("x=0", actual);
        assert_eq!(verdict.status, Status::ResourceLimitExceeded);
        assert_eq!(verdict.side, Some("actual"));
        assert_eq!(verdict.offset, actual.find("<="));
        assert_eq!(v.verify("x=0", "x=0").equivalent(), Some(true));
    }

    let v = Verifier::with_answer_type(
        Config {
            limits: Limits {
                degree: 128,
                ..Limits::default()
            },
            ..Config::default()
        },
        'x',
        AnswerType::Interval,
    )
    .unwrap();
    assert_eq!(v.verify("x=0", "x^128=0").equivalent(), Some(true));
    assert_eq!(v.verify("x=x", "(x^2+1)^64>0").equivalent(), Some(true));
    assert_eq!(
        v.verify("x=0", "x^129=0").status,
        Status::ResourceLimitExceeded
    );
}

#[test]
fn finite_polynomial_filters_share_the_root_proof() {
    let v = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Set).unwrap();
    let source = "{x in {-1,0,1,2} | x*(x-2)^2=0}";
    assert_eq!(v.verify("{0,2}", source).equivalent(), Some(true));
    assert_eq!(v.verify("{2}", source).equivalent(), Some(false));
    assert_eq!(v.verify("{}", "{x in {0,1,2} | x^3=2}").equivalent(), None);
    assert_eq!(
        v.verify("{1,2}", "{x in {0,1,2} | 1/x>0}").equivalent(),
        None
    );
}

fn point(root: i32) -> String {
    if root % 2 == 0 {
        (root / 2).to_string()
    } else {
        format!("{root}/2")
    }
}

fn product(roots: &[i32]) -> String {
    roots
        .iter()
        .map(|r| format!("(2*x-({r}))"))
        .collect::<Vec<_>>()
        .join("*")
}

fn sign_at(roots: &[i32], input: i32) -> i32 {
    // Inputs are represented in quarters and roots in halves. Multiplication
    // is only of signs, so there is no rounding or coefficient growth.
    roots.iter().map(|r| (input - 2 * r).signum()).product()
}

fn exact_cells(mut roots: Vec<i32>, holds: impl Fn(i32) -> bool) -> String {
    roots.sort_unstable();
    roots.dedup();
    let mut pieces = Vec::new();
    if holds(2 * roots[0] - 2) {
        pieces.push(format!("(-inf,{})", point(roots[0])));
    }
    for &root in &roots {
        if holds(2 * root) {
            let endpoint = point(root);
            pieces.push(format!("[{endpoint},{endpoint}]"));
        }
    }
    for pair in roots.windows(2) {
        if holds(pair[0] + pair[1]) {
            pieces.push(format!("({},{})", point(pair[0]), point(pair[1])));
        }
    }
    let end = *roots.last().unwrap();
    if holds(2 * end + 2) {
        pieces.push(format!("({},inf)", point(end)));
    }
    if pieces.is_empty() {
        "x!=x".to_owned()
    } else {
        pieces.join(" ∪ ")
    }
}

#[test]
fn differential_sign_charts_against_rational_cell_oracle() {
    type Comparison = (&'static str, fn(i32) -> bool);
    const OPS: [Comparison; 6] = [
        ("=", |s| s == 0),
        ("!=", |s| s != 0),
        ("<", |s| s < 0),
        ("<=", |s| s <= 0),
        (">", |s| s > 0),
        (">=", |s| s >= 0),
    ];
    let v = interval_verifier();
    for i in 0..24 {
        // Deterministic families with repeated roots, half-integer roots,
        // canceled holes, zero crossings and both signs of the numerator.
        let numerator = [i % 5 - 2, (i / 2) % 7 - 3, 2 - i % 4, (i / 4) % 5 - 2];
        let denominator = [numerator[0], 1 - i % 4, (i / 3) % 5 - 2];
        let scale = if i % 2 == 0 { 1 } else { -1 };
        for (op, holds) in OPS {
            let polynomial = format!("{scale}*{}{}0", product(&numerator), op);
            let expected = exact_cells(numerator.to_vec(), |x| {
                holds(scale * sign_at(&numerator, x))
            });
            assert_eq!(
                v.verify(&expected, &polynomial).equivalent(),
                Some(true),
                "{expected} vs {polynomial}"
            );

            let rational = format!(
                "({scale}*{})/({}){}0",
                product(&numerator),
                product(&denominator),
                op
            );
            let cuts = numerator.into_iter().chain(denominator).collect();
            let expected = exact_cells(cuts, |x| {
                let den = sign_at(&denominator, x);
                den != 0 && holds(scale * sign_at(&numerator, x) * den)
            });
            let verdict = v.verify(&expected, &rational);
            assert_eq!(
                verdict.equivalent(),
                Some(true),
                "{expected} vs {rational}: {verdict:?}"
            );
        }
    }
}
