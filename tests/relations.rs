use verimath::{AnswerType, Config, Extraction, Limits, Rubric, Status, Verifier, verify};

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
fn real_equations_without_explicit_endpoints() {
    let v = interval_verifier();
    let key = "x^3=2";
    for (actual, equivalent) in [
        ("(x^3-2)^2*(x^2+1)=0", true),
        ("(x^3-2)*((x-1)^2+1)=0", true),
        ("3*x + 6 = 3*x^3 + 3*x", true),
        ("(x^3-2)*(x^2-3)^2=0", false),
        ("x^3=3", false),
        ("x^3!=2", false),
    ] {
        let a = v.prepare(key).unwrap();
        let b = v.prepare(actual).unwrap();
        assert_eq!(a.compare(&b).equivalent(), Some(equivalent), "{actual}");
        assert_eq!(b.compare(&a).equivalent(), Some(equivalent), "{actual}");
        let (result, witness) = a.inspect(actual);
        assert_eq!(result.equivalent(), Some(equivalent), "{actual}");
        assert!(witness.is_none());
    }
    let keys = [v.prepare("x^3=3").unwrap(), v.prepare(key).unwrap()];
    let (index, verdict) = v.verify_prepared_any(&keys, "(x^3-2)^2=0").unwrap();
    assert_eq!((index, verdict.equivalent()), (1, Some(true)));
    let rows = [(key, "x^3=3"), (key, "x=1"), (key, "x^3-2=0")];
    let answers = v.verify_batch(&rows).unwrap();
    assert_eq!(answers[0].equivalent(), Some(false));
    assert_eq!(answers[1].status, Status::UnsupportedExpression);
    assert_eq!(answers[2].equivalent(), Some(true));
}

#[test]
fn implicit_equations_check_both_prepared_operands_under_current_limits() {
    let v = Verifier::default();
    let key = "x^3=2";
    for (limits, other) in [
        (
            Limits {
                degree: 3,
                ..Limits::default()
            },
            "x^4!=2",
        ),
        (
            Limits {
                bits: 16,
                ..Limits::default()
            },
            "x^3!=65537",
        ),
    ] {
        let limited = Verifier::new(Config {
            limits,
            ..Config::default()
        })
        .unwrap();
        let reference = limited.prepare(key).unwrap();
        // Opposite relations cannot bypass the receiving verifier's limits.
        let failure = reference.compare(&v.prepare(other).unwrap());
        assert_eq!(failure.status, Status::ResourceLimitExceeded);
        assert_eq!(failure.side, Some("comparison"));
        let direct = reference.verify(other);
        assert_eq!(direct.status, Status::ResourceLimitExceeded);
        assert_eq!(direct.side, Some("actual"));
        assert_eq!(reference.verify(key).equivalent(), Some(true));
    }
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert_eq!(
        v.verify_cancellable(key, key, &cancelled).status,
        Status::Cancelled
    );
}

#[test]
fn algebraic_inequality_zeros_have_independent_point_and_interval_truth() {
    let v = interval_verifier();
    for (left, right, truth) in [
        ("x^3>2", "(x^3-2)*(x-1)^2>0", true),
        ("x^3>2", "(x^3-2)*(x-2)^2>0", false),
        ("x^3>=2", "(x^3-2)*(x-1)^2>=0", false),
        ("x^3>=2", "(x^3-2)*(x-2)^2>=0", true),
        ("x^3>2", "(x^3-2)*(x^2-2)^2>0", false),
        ("x^3>2", "(x^3-2)*(x^4-2)^2>0", true),
        ("x^3>2", "(x^3-2)*(x^3+3)^2>0", true),
        ("x^3>2", "(x^3-2)*(x^3-3)^2>0", false),
        ("x^3>2", "(x^3-2)^3>0", true),
        ("x^3>2", "(x^3-2)^2>0", false),
        ("x^3>2", "x^3>=2", false),
        ("x^3>2", "2-x^3<0", true),
        ("(x^3-2)^2>=0", "(x^3-3)^2>=0", true),
        ("(x^3-2)^2>0", "(x^3-3)^2>0", false),
        ("x^3=2", "(x^3-2)^2<=0", true),
        ("x^3=2", "(x^3-2)^2<0", false),
        ("x^3!=2", "(x^3-2)^2>0", true),
        ("x^3!=2", "(x^3-2)^2>=0", false),
        ("x^3!=2", "x^3>2", false),
    ] {
        let a = v.prepare(left).unwrap();
        let b = v.prepare(right).unwrap();
        assert_eq!(a.compare(&b).equivalent(), Some(truth), "{left} vs {right}");
        assert_eq!(b.compare(&a).equivalent(), Some(truth), "{right} vs {left}");
        assert_eq!(a.verify(right).equivalent(), Some(truth), "{right}");
    }
    let (answer, witness) = v.inspect("x^3>2", "x^3>=2");
    assert_eq!(answer.equivalent(), Some(false));
    assert!(witness.is_none());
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
fn finite_polynomial_filters_need_only_the_listed_values() {
    let v = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Set).unwrap();
    let source = "{x in {-1,0,1,2} | x*(x-2)^2=0}";
    assert_eq!(v.verify("{0,2}", source).equivalent(), Some(true));
    assert_eq!(v.verify("{2}", source).equivalent(), Some(false));
    let cubic = "{x in {0,1,2} | x^3=2}";
    assert_eq!(v.verify("{}", cubic).equivalent(), Some(true));
    assert_eq!(v.verify("{1}", cubic).equivalent(), Some(false));
    let chain = "{x in {-2,-1,0,1,2,3} | -2<x^3<=2}";
    assert_eq!(v.verify("{-1,0,1}", chain).equivalent(), Some(true));
    assert_eq!(v.verify("{}", "{x in {0,1} | 1<0<1/x}").equivalent(), None);
    let global = interval_verifier();
    assert_eq!(global.verify("[1,2]", "x^3=2").equivalent(), None);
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

#[test]
fn higher_polynomial_absolute_relations_preserve_signs_and_endpoints() {
    let v = interval_verifier();
    for (expected, actual, equivalent) in [
        ("[-sqrt(2),sqrt(2)]", "|x^2-1|<=1", Some(true)),
        ("(-sqrt(2),0) ∪ (0,sqrt(2))", "|x^2-1|<1", Some(true)),
        (
            "[-sqrt(2),-sqrt(2)] ∪ [0,0] ∪ [sqrt(2),sqrt(2)]",
            "|x^2-1|=1",
            Some(true),
        ),
        (
            "(-inf,-sqrt(2)) ∪ (-sqrt(2),0) ∪ (0,sqrt(2)) ∪ (sqrt(2),inf)",
            "|x^2-1|!=1",
            Some(true),
        ),
        ("[-sqrt(2),sqrt(2)]", "-1<|x^2-1|<=1", Some(true)),
        ("[-sqrt(2),sqrt(2)]", "1>=|x^2-1|>-1", Some(true)),
        (
            "[-sqrt(2),sqrt(2)]",
            r"\lvert x^2-1\rvert \leq 1",
            Some(true),
        ),
        ("[-sqrt(2),sqrt(2)]", r"\left|x^2-1\right|\le 1", Some(true)),
        ("[-sqrt(2),sqrt(2)]", "abs(abs(x^2-1))<=1", Some(true)),
        ("((sqrt(5)-1)/2,(sqrt(5)+1)/2)", "|x^2-1|<x", Some(true)),
        ("[(sqrt(5)-1)/2,(sqrt(5)+1)/2]", "x>=|x^2-1|", Some(true)),
        ("(-inf,-2] ∪ [1,inf)", "|x-1|<=x^2-1", Some(true)),
        ("(-inf,-2) ∪ (1,inf)", "x^2-1>|x-1|", Some(true)),
        (
            "[(-1-sqrt(5))/2,(1-sqrt(5))/2] ∪ [(sqrt(5)-1)/2,(sqrt(5)+1)/2]",
            "|x^2-1|<=|x|",
            Some(true),
        ),
        (
            "(-inf,-sqrt(5/2)] ∪ [sqrt(5/2),inf)",
            "|x^2-4|<=|x^2-1|",
            Some(true),
        ),
        (
            "[-sqrt(2),-sqrt(2)] ∪ [0,inf)",
            "|(x^2-2)*(x-1)|<=|(x^2-2)*(x+1)|",
            Some(true),
        ),
        (
            "(0,sqrt(2)) ∪ (sqrt(2),inf)",
            "|(x^2-2)*(x-1)|<|(x^2-2)*(x+1)|",
            Some(true),
        ),
        ("[-sqrt(2),sqrt(2)]", "|x^2-1|<1", Some(false)),
        ("(-inf,-2] ∪ [1,inf)", "|x-1|<x^2-1", Some(false)),
        ("x=x", "|x^4-2|=0", None),
        ("x=x", "|x^3-2|<1", None),
        ("x=x", "|x^2|<=sqrt(2)", None),
        ("x=x", "|1/x|>0", Some(false)),
        ("x=x", "|x^2-1|+1>=0", None),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            equivalent,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
    // Whole absolute-value identities are distinct from sums.
    assert_eq!(verify("|x^2-1|", "|x^2-1|").equivalent(), Some(true));
    assert_eq!(verify("|x^2-1|+1", "|x^2-1|+1").equivalent(), None);
    let (verdict, witness) = v.inspect("(-inf,-sqrt(5/2)] ∪ [sqrt(5/2),inf)", "|x^2-4|<|x^2-1|");
    assert_eq!(verdict.equivalent(), Some(false));
    // The only missing endpoints are irrational.
    assert!(witness.is_none());
}

#[test]
fn absolute_sign_identities_do_not_require_irrelevant_roots() {
    let v = interval_verifier();
    for (expected, actual, equivalent) in [
        ("x=x", "|x^3-2|>=0", Some(true)),
        ("x!=x", "|x^3-2|<0", Some(true)),
        ("x=x", "|x^3-2|>0", None),
        ("x=x", "|x^3-2|=|2-x^3|", Some(true)),
        ("x!=x", "|x^3-2|<|x^3-2|", Some(true)),
        ("x=x", "|x^3-2|>=x^3-2", Some(true)),
        ("x!=x", "|x^3-2|<2-x^3", Some(true)),
        ("x=x", "|x^3-2|=x^3-2", None),
        ("x=x", "|x^3-2|>-1", Some(true)),
        ("x!=x", "|x^3-2|<=-1", Some(true)),
        ("x=x", "|x^3-2|>-(x^4+1)", Some(true)),
        ("x!=x", "|x^3-2|=-(x^4+1)", Some(true)),
        ("x=x", "|x^3-2|>-(x^2-x+1)", Some(true)),
        ("x!=x", "|x^3-2|<=-(x^2-x+1)", Some(true)),
        ("x=x", "|x^3-2|>-x^4", Some(true)),
        ("x!=0", "|x*(x^3-2)|>-x^4", Some(true)),
        ("x=0", "|x*(x^3-2)|=-x^4", Some(true)),
        ("x=0", "-x^4>=|x*(x^3-2)|", Some(true)),
        ("x=x", "|x*(x^3-2)|>=-x^4", Some(true)),
        ("x!=x", "|x*(x^3-2)|>-x^4", Some(false)),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            equivalent,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
    assert_eq!(verify("x=x", "|x^3-2|>=0").equivalent(), Some(true));
}

#[test]
fn magnitude_sign_charts_against_independent_rational_cell_oracle() {
    type Comparison = (&'static str, &'static str, fn(i64) -> bool);
    const OPS: [Comparison; 6] = [
        ("=", "=", |s| s == 0),
        ("!=", "!=", |s| s != 0),
        ("<", ">", |s| s < 0),
        ("<=", ">=", |s| s <= 0),
        (">", "<", |s| s > 0),
        (">=", "<=", |s| s >= 0),
    ];
    let v = interval_verifier();
    for i in 0..12 {
        // P and Q share (x-a)*(x-d)^2. Their remaining linear factors
        // differ, so P+-Q only need the common roots and the midpoint
        // of b and c. All cuts are independently known half-integers.
        let a = i % 5 - 2;
        let b = (i / 2) % 7 - 3;
        let c = 2 - i % 4;
        let d = (i / 3) % 5 - 2;
        let scale = if i % 2 == 0 { 1 } else { -1 };
        let p = format!("(x-({a}))*(x-({d}))^2*(x-({b}))");
        let q = format!("{scale}*(x-({a}))*(x-({d}))^2*(x-({c}))");
        let cuts = vec![2 * a, 2 * d, 2 * b, 2 * c, b + c];
        // Evaluate original expressions directly in units of fourths;
        // both sides share a positive denominator 4^4.
        let value = |x: i32, r: i32| {
            let factor = |root| i64::from(x - 4 * root);
            factor(a) * factor(d).pow(2) * factor(r)
        };
        for (op, reverse, holds) in OPS {
            for both_absolute in [false, true] {
                let expected = exact_cells(cuts.clone(), |x| {
                    let lhs = value(x, b).abs();
                    let rhs = i64::from(scale) * value(x, c);
                    holds(lhs - if both_absolute { rhs.abs() } else { rhs })
                });
                let rhs = if both_absolute {
                    format!("|{q}|")
                } else {
                    format!("({q})")
                };
                for relation in [format!("|{p}|{op}{rhs}"), format!("{rhs}{reverse}|{p}|")] {
                    let verdict = v.verify(&expected, &relation);
                    assert_eq!(
                        verdict.equivalent(),
                        Some(true),
                        "{expected} vs {relation}: {verdict:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn higher_magnitudes_respect_budgets_and_finite_filters() {
    let set = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Set).unwrap();
    assert_eq!(
        set.verify("{-1,1}", "{x in {-2,-1,0,1,2}| |x^2-1|<1}")
            .equivalent(),
        Some(true)
    );

    let limited = |limits| {
        Verifier::with_answer_type(
            Config {
                limits,
                ..Config::default()
            },
            'x',
            AnswerType::Interval,
        )
        .unwrap()
    };
    let degree_two = limited(Limits {
        degree: 2,
        ..Limits::default()
    });
    // Squaring either operand would exceed degree 2. The sign chart
    // needs only the original sum/difference polynomials.
    assert_eq!(
        degree_two
            .verify("(-inf,-sqrt(5/2)] ∪ [sqrt(5/2),inf)", "|x^2-4|<=|x^2-1|",)
            .equivalent(),
        Some(true)
    );
    let degree_one = limited(Limits {
        degree: 1,
        ..Limits::default()
    });
    assert_eq!(
        degree_one.verify("x=x", "|x^2-4|<=|x^2-1|").status,
        Status::ResourceLimitExceeded
    );
    let bits = limited(Limits {
        bits: 4,
        ..Limits::default()
    });
    assert_eq!(
        bits.verify("x=x", "|8*x^2|=|-8*x^2|").equivalent(),
        Some(true)
    );
    assert_eq!(
        bits.verify("x=x", "|8*x^2|<=|9*x^2|").status,
        Status::ResourceLimitExceeded
    );
    let work = limited(Limits {
        work: 200,
        ..Limits::default()
    });
    let result = work.verify("x=x", "|(x^2-2)*(x-1)|<=|(x^2-2)*(x+1)|");
    assert_eq!(result.status, Status::ResourceLimitExceeded);
    assert_eq!(work.verify("x=x", "x=x").equivalent(), Some(true));
}

#[test]
fn rational_magnitude_relations_preserve_signs_poles_and_canceled_holes() {
    let v = interval_verifier();
    for (expected, actual, equivalent) in [
        ("(-1,0) ∪ (0,1)", "|1/x|>1", Some(true)),
        ("[-1,0) ∪ (0,1]", "|1/x|>=1", Some(true)),
        ("(-inf,-1] ∪ [1,inf)", "|1/x|<=1", Some(true)),
        ("(-inf,-1] ∪ [1,inf)", "0<|1/x|<=1", Some(true)),
        ("[-3,1)", "|(x^2-1)/(x-1)|<=2", Some(true)),
        ("(-3,1)", "|(x^2-1)/(x-1)|<2", Some(true)),
        ("x!=0", "|x/x|=1", Some(true)),
        ("x!=x", "|x/x|!=1", Some(true)),
        ("x!=1", "|x+1|=|(x^2-1)/(x-1)|", Some(true)),
        (
            "(-inf,-2) ∪ (-2,1) ∪ (1,inf)",
            "|(x^2-1)/(x-1)|=|(x+1)*(x+2)/(x+2)|",
            Some(true),
        ),
        ("x!=0", "|x/x|<=|(x^2+1)/(x^2+1)|", Some(true)),
        ("x!=0", "|0*(1/x)|=0", Some(true)),
        ("x!=0", "|(1/x)^0|=1", Some(true)),
        ("x!=0", "|1/x|>=0", Some(true)),
        ("x!=x", "|1/x|<0", Some(true)),
        ("x!=0", "|1/x|!=0", Some(true)),
        ("x=x", "|1/(x^2+1)|>0", Some(true)),
        ("[-1,0) ∪ (0,1]", "|1/x^2|>=1", Some(true)),
        ("x!=x", "|1/x^2|<=-1/x^2", Some(true)),
        ("x!=1", "|1/(x-1)^2|=1/(x-1)^2", Some(true)),
        ("x!=x", "|1/(x-1)^2|<1/(x-1)^2", Some(true)),
        ("x!=0", "-1<|x/x|<=1", Some(true)),
        ("x=0", "|1/(x-1)|=|1/(x+1)|", Some(true)),
        ("(-inf,-1) ∪ (-1,0)", "|1/(x-1)|<|1/(x+1)|", Some(true)),
        ("(-inf,0] ∪ (1,inf)", "|x/(x-1)|<=x/(x-1)", Some(true)),
        ("(0,1)", "|x/(x-1)|>x/(x-1)", Some(true)),
        ("x!=1", "|x/(x-1)|>=x/(x-1)", Some(true)),
        ("x>0", "|1/x|>-1/x", Some(true)),
        ("x<0", "|1/x|<=-1/x", Some(true)),
        ("x>1", "|1/x|<1/(x-1)", Some(true)),
        ("(0,1]", "|x|<=1/x", Some(true)),
        ("(0,1]", "1/x>=|x|", Some(true)),
        ("[-1,0) ∪ (0,1]", "|x|<=|1/x|", Some(true)),
        (
            "[-sqrt(3),-sqrt(3)] ∪ [-1,-1] ∪ [1,1] ∪ [sqrt(3),sqrt(3)]",
            "|1/(x^2-2)|=1",
            Some(true),
        ),
        (
            "[-sqrt(3),-sqrt(2)) ∪ (-sqrt(2),-1] ∪ [1,sqrt(2)) ∪ (sqrt(2),sqrt(3)]",
            "|1/(x^2-2)|>=1",
            Some(true),
        ),
        ("x!=0", "|x/x|>-(x/x)", Some(true)),
        ("x!=0", "abs(abs(1/x))>0", Some(true)),
        ("x!=0", r"\lvert \frac{1}{x}\rvert>0", Some(true)),
        ("x!=0", r"\left|\frac{1}{x}\right|>0", Some(true)),
        ("x=x", "|1/x|>=0", Some(false)),
        ("[-1,1]", "|1/x|>=1", Some(false)),
        ("x=x", "|1/(x^3-2)|>=0", None),
        ("x!=x", "|1/(x^3-2)|<0", Some(true)),
        ("x!=x", "|1/(x^3-2)|=0", Some(true)),
        ("x!=x", "|0/(x^3-2)|>=|1/(x^3-2)|", Some(true)),
        ("x=x", "|(x^3-2)/(x^3-2)|=1", None),
        ("x!=x", "|(x^3-2)/(x^3-2)|!=1", Some(true)),
        ("x=x", "|1/x|<=sqrt(2)", None),
        ("x=x", "|1/(x-x)|>=0", None),
        ("x=x", "|0/(x-x)|<0", None),
        ("x=x", "|1/x|+1>=0", None),
        ("x=x", "(|1/x|)^2>=0", None),
    ] {
        let verdict = v.verify(expected, actual);
        assert_eq!(
            verdict.equivalent(),
            equivalent,
            "{expected} vs {actual}: {verdict:?}"
        );
    }
    assert_eq!(verify("x!=0", "|1/x|>0").equivalent(), Some(true));
    assert_eq!(verify("|1/x|", "|1/x|").equivalent(), None);
    let (verdict, witness) = v.inspect("x=x", "|x/x|=1");
    assert_eq!(verdict.equivalent(), Some(false));
    assert_eq!(witness.unwrap().value, "0");
    let (verdict, witness) = v.inspect("x=x", "|(x^2-2)/(x^2-2)|=1");
    assert_eq!(verdict.equivalent(), Some(false));
    // No rational number is one of the two removed inputs.
    assert!(witness.is_none());
}

#[test]
fn rational_magnitudes_keep_declared_context_extraction_and_offsets() {
    let v = Verifier::with_answer_type(Config::default(), 't', AnswerType::Interval).unwrap();
    assert_eq!(v.verify("t!=0", "|1/t|>0").equivalent(), Some(true));
    assert_eq!(v.verify("t!=0", "|1/x|>0").equivalent(), None);
    for variable in ['e', 'θ'] {
        let v =
            Verifier::with_answer_type(Config::default(), variable, AnswerType::Interval).unwrap();
        let key = format!("{variable}!=0");
        let relation = format!("|1/{variable}|>0");
        assert_eq!(v.verify(&key, &relation).equivalent(), Some(true));
    }
    let greek = Verifier::with_answer_type(Config::default(), 'θ', AnswerType::Interval).unwrap();
    assert_eq!(
        greek.verify("θ!=0", r"|1/\theta|>0").equivalent(),
        Some(true)
    );
    assert_eq!(verify("x=x", "|1/ⅇ|>0").equivalent(), None);
    assert_eq!(verify("x=x", "|exp(1)|>0").equivalent(), None);

    let set = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Set).unwrap();
    assert_eq!(
        set.verify("{1}", "{x in {0,1} | |1/x|>0}").equivalent(),
        None
    );
    let functions = Verifier::with_rubric(
        Config::default(),
        Rubric {
            answer_type: Some("rational_function"),
            ..Rubric::default()
        },
    )
    .unwrap();
    assert_eq!(functions.verify("1", "|x/x|").equivalent(), None);
    let multivariate = Verifier::with_variables(Config::default(), "x,y").unwrap();
    assert_eq!(multivariate.verify("1", "|x/y|>0").equivalent(), None);

    let completed = Verifier::with_answer_type(
        Config {
            extraction: Extraction::Completion,
            ..Config::default()
        },
        't',
        AnswerType::Interval,
    )
    .unwrap();
    assert_eq!(
        completed
            .verify("t!=0", r"Final answer: \boxed{|1/t|>0}")
            .equivalent(),
        Some(true)
    );
    let restricted = "For t>0,\nFinal answer: \\boxed{|1/t|>0}";
    assert_eq!(completed.verify("t!=0", restricted).equivalent(), None);
    let bad = "Résultat.\nFinal answer: \\boxed{|1/(t^3-2)|>0}";
    let verdict = completed.verify("t!=0", bad);
    assert_eq!(verdict.equivalent(), None);
    assert_eq!(verdict.side, Some("actual"));
    assert_eq!(verdict.offset, bad.find('>'));
    let zero = "|1/(t-t)|>0";
    let verdict = v.verify("t!=0", zero);
    assert_eq!(verdict.status, Status::Inconclusive);
    assert_eq!(verdict.offset, zero.find('/'));
}

#[test]
fn rational_magnitude_degree_work_and_bit_limits_are_bounded() {
    let limited = |limits| {
        Verifier::with_answer_type(
            Config {
                limits,
                ..Config::default()
            },
            'x',
            AnswerType::Interval,
        )
        .unwrap()
    };
    let linear = limited(Limits {
        degree: 1,
        ..Limits::default()
    });
    // Original guard polynomials are solved independently, and the
    // cross numerators are linear. No squared or product guard needed.
    assert_eq!(
        linear
            .verify("(-inf,-1) ∪ (-1,-1/2]", "|1/x|<=|1/(x+1)|")
            .equivalent(),
        Some(true)
    );
    let bits = limited(Limits {
        bits: 4,
        ..Limits::default()
    });
    assert_eq!(bits.verify("x!=0", "|8/x|=|-8/x|").equivalent(), Some(true));
    assert_eq!(
        bits.verify("x!=0", "|8/x|<=|9/x|").status,
        Status::ResourceLimitExceeded
    );
    let work = limited(Limits {
        work: 180,
        ..Limits::default()
    });
    let result = work.verify("x=x", "|1/(x^2-2)|>=1");
    assert_eq!(result.status, Status::ResourceLimitExceeded);
    assert_eq!(work.verify("x=x", "x=x").equivalent(), Some(true));
}

#[test]
fn rational_magnitude_sign_charts_match_direct_rational_cell_oracle() {
    type Comparison = (&'static str, &'static str, fn(i64) -> bool);
    const OPS: [Comparison; 6] = [
        ("=", "=", |s| s == 0),
        ("!=", "!=", |s| s != 0),
        ("<", ">", |s| s < 0),
        ("<=", ">=", |s| s <= 0),
        (">", "<", |s| s > 0),
        (">=", "<=", |s| s >= 0),
    ];
    let v = interval_verifier();
    for i in 0..8 {
        let a = i % 5 - 2;
        let b = (i / 2) % 7 - 3;
        let c = 2 - i % 4;
        let d = (i / 3) % 5 - 2;
        let e = 1 - i % 3;
        let scale = if i % 2 == 0 { 1 } else { -1 };
        for common_denominator in [false, true] {
            // Distinct denominators share a numerator factor; common
            // denominators have quadratic numerators sharing a root.
            // Thus the crossing points (sum/difference and signed zeros)
            // are independently known half-integers, even with canceled holes.
            let (left, right, cuts) = if common_denominator {
                (
                    format!("((x-({a}))*(x-({b})))/(x-({d}))"),
                    format!("({scale}*(x-({a}))*(x-({c})))/(x-({d}))"),
                    vec![2 * a, 2 * b, 2 * c, 2 * d, b + c],
                )
            } else {
                (
                    format!("(x-({a}))/(x-({d}))"),
                    format!("({scale}*(x-({a})))/(x-({e}))"),
                    vec![2 * a, 2 * d, 2 * e, d + e],
                )
            };
            for (op, reverse, holds) in OPS {
                for both_absolute in [false, true] {
                    let expected = exact_cells(cuts.clone(), |x| {
                        let factor = |r| i64::from(x - 4 * r);
                        let (dn, dm) = (factor(d), factor(if common_denominator { d } else { e }));
                        if dn == 0 || dm == 0 {
                            return false;
                        }
                        let mut n = factor(a);
                        let mut m = i64::from(scale) * factor(a);
                        if common_denominator {
                            n *= factor(b);
                            m *= factor(c);
                        }
                        // Normalize denominator signs and compare exact
                        // signed rational values via their positive denominators.
                        let lhs = n.abs() * dm.abs();
                        let rhs = if both_absolute {
                            m.abs()
                        } else {
                            m * dm.signum()
                        } * dn.abs();
                        holds(lhs - rhs)
                    });
                    let rhs = if both_absolute {
                        format!("|{right}|")
                    } else {
                        format!("({right})")
                    };
                    for relation in [
                        format!("|{left}|{op}{rhs}"),
                        format!("{rhs}{reverse}|{left}|"),
                    ] {
                        let verdict = v.verify(&expected, &relation);
                        assert_eq!(
                            verdict.equivalent(),
                            Some(true),
                            "{expected} vs {relation}: {verdict:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn split_quartics_certify_quadratic_endpoints_and_preserve_excluded_roots() {
    let v = interval_verifier();
    // In each row the quartic equals the quadratic times a strictly
    // positive quadratic. Compare all six predicates independently.
    for (part, quartic) in [
        ("2*x^2-16*x+31", "2*x^4-28*x^3+149*x^2-362*x+341"),
        ("9*x^2-12*x-14", "9*x^4+24*x^3+x^2-140*x-98"),
        // The leading and constant terms of the two factors are proportional.
        ("x^2+6*x+7", "x^4+x^3-16*x^2+7*x+49"),
        ("-3*x^2+19*x-21", "-6*x^4+47*x^3-141*x^2+329*x-294"),
    ] {
        for op in ["=", "!=", "<", ">", "<=", ">="] {
            let left = format!("{part}{op}0");
            let right = format!("({quartic})/5{op}0");
            assert_eq!(
                v.verify(&left, &right).status,
                Status::Equivalent,
                "{right}"
            );
        }
        let guarded = format!("({quartic})/({quartic})=1");
        assert_eq!(
            v.verify(&format!("{part}!=0"), &guarded).status,
            Status::Equivalent
        );
        assert_eq!(v.verify("x=x", &guarded).status, Status::NotEquivalent);
        assert_eq!(
            v.verify(&format!("{part}>=0"), &format!("{quartic}>0"))
                .status,
            Status::NotEquivalent
        );
    }
    for irreducible in ["x^4-x-1=0", "x^4-2=0"] {
        assert_eq!(
            v.verify("x=1", irreducible).status,
            Status::UnsupportedExpression
        );
    }
}

#[test]
fn quadratic_factor_search_preserves_rational_scales_and_signs() {
    let v = interval_verifier();
    // A strictly positive quartic cannot add zeros or change signs.
    // The primitive quadratic can have a negative or nonunit leading term.
    for (quadratic, positive) in [
        ("2*x^2+3*x-1", "x^4+1"),
        ("-3*x^2+2", "x^4+2*x+3"),
        ("3*x^2-2", "x^4+1"),
        ("-2*x^2-7*x+3", "x^4+4*x^2+8"),
        ("3*x^2-x-8", "x^4+2*x^2+5"),
    ] {
        let product = format!("(5/7)*({quadratic})*({positive})");
        for op in ["=", "!=", "<", ">", "<=", ">="] {
            let expected = format!("{quadratic}{op}0");
            let actual = format!("{product}{op}0");
            assert_eq!(
                v.verify(&expected, &actual).status,
                Status::Equivalent,
                "{actual}"
            );
        }
        let closed = format!("{quadratic}>=0");
        let strict = format!("{product}>0");
        assert_eq!(v.verify(&closed, &strict).status, Status::NotEquivalent);
    }
    // Reversing the order of evaluations at +1 and -1 can miss the
    // only quadratic with real roots when the candidate budget runs out.
    let long = "(5*x^2+x+5)*(6*x^2-6*x-1)*(5*x^2+6*x+5)*(4*x^2+5*x+6)";
    assert_eq!(
        v.verify("6*x^2-6*x-1>=0", &format!("(7/3)*{long}>=0"))
            .status,
        Status::Equivalent
    );
    // Failure to find a quadratic factor cannot certify an empty real set.
    for unresolved in ["x^6-7=0", "x^5-x-1=0", "x^4-12*x^2+1=0"] {
        assert_eq!(
            v.verify("x!=x", unresolved).status,
            Status::UnsupportedExpression
        );
    }
}

#[test]
fn principal_root_predicates_keep_signs_endpoints_and_holes() {
    let v = interval_verifier();
    for (expected, actual) in [
        ("x=2", "sqrt(x+2)=x"),
        ("x=2", r"x=\sqrt{x+2}"),
        ("x=2", "(x+2)^(1/2)=x"),
        ("x=2", r"(x+2)^{\frac{2}{4}}=x"),
        ("(-inf,-1] ∪ (1,inf)", "sqrt(x/(x-1))>=sqrt(1/2)"),
        ("x=2", "sqrt(x)=sqrt(2)"),
        ("x=3+2*sqrt(2)", "sqrt(x)=1+sqrt(2)"),
        ("[0,3-2*sqrt(2)]", "sqrt(x)<=sqrt(2)-1"),
        ("[-2*sqrt(2),3]", "-sqrt(3-x)>=-1-sqrt(2)"),
        ("x!=x", "sqrt(x^3-2)<-1"),
        ("[0,2) ∪ (2,3+2*sqrt(2)]", "sqrt(x*(x-2)/(x-2))<=1+sqrt(2)"),
        ("x!=x", "sqrt(x)=-sqrt(2)"),
        ("x!=x", "sqrt(x)<-1"),
        ("[0,inf)", "sqrt(x)!=-1"),
        ("[-2,2)", "sqrt(x+2)>x"),
        ("(-2,inf)", "sqrt(x+2)>0"),
        ("x>=0", "sqrt(x^2)=x"),
        ("x=x", "sqrt(x^2)=|x|"),
        ("[0,2]", "sqrt(x)<=sqrt(4-x)"),
        ("[0,2) ∪ (2,4]", "sqrt(x)!=sqrt(4-x)"),
        ("[1,4)", "1<=sqrt(x)<2"),
        ("[0,1) ∪ (1,4]", "sqrt(x*(x-1)/(x-1))<=2"),
        ("(-inf,0] ∪ (1,inf)", "sqrt(x/(x-1))>=0"),
        ("[-1,0) ∪ (0,1]", "sqrt(1/x^2)>=1"),
        ("x!=0", "sqrt(1/x^2)=|1/x|"),
        ("x>0", "sqrt(1/x^2)=1/x"),
        ("x!=0", "sqrt(x/x)=1"),
        ("[0,1) ∪ (1,inf)", "sqrt(x)=sqrt(x*(x-1)/(x-1))"),
        ("[0,2) ∪ (2,inf)", "sqrt(x)>=-(x-2)/(x-2)"),
        ("[0,4)", "-sqrt(x)>-2"),
        ("[0,inf)", "-sqrt(x)<sqrt(2)"),
        ("x=2", "-sqrt(x)=-sqrt(2)"),
        ("x=2", "-sqrt(x+2)=-x"),
        ("[2,4]", "-sqrt(x)<=-sqrt(4-x)"),
        ("x=0", "-sqrt(x)=sqrt(-x)"),
        ("x=0", "-sqrt(x)=|x|"),
        ("x>=0", "|-sqrt(x)|=sqrt(x)"),
        ("(0,inf)", "-sqrt(x)<|x|"),
        ("x!=0", "-sqrt(1/x^2)<=0"),
        ("x<0", "-sqrt(1/x^2)=1/x"),
        ("[0,1]", "sqrt(x/(x+1))<=sqrt(1/(x+1))"),
        ("[0,0]", "sqrt(-x^2)=0"),
    ] {
        for (a, b) in [(expected, actual), (actual, expected)] {
            assert_eq!(v.verify(a, b).status, Status::Equivalent, "{a} and {b}");
        }
    }
    for (key, actual) in [
        ("x^2=x+2", "sqrt(x+2)=x"),
        ("x=x", "sqrt(x^2)=x"),
        ("x=x", "sqrt(x)>=0"),
        ("x>=0", "sqrt(x)>0"),
        ("x=x", "sqrt(x/x)!=2"),
        ("x=x", "sqrt(x^2)=x*(x-1)/(x-1)"),
    ] {
        assert_eq!(
            v.verify(key, actual).status,
            Status::NotEquivalent,
            "{actual}"
        );
    }
    for actual in [
        "sqrt(x)+1=2",
        "0*sqrt(x)=0",
        "sqrt(x)^0=1",
        "sqrt(sqrt(x))=2",
        "sqrt(x^2)=1+sqrt(2)",
        "sqrt(1/x)=1+sqrt(2)",
        "sqrt(x^3-2)>0",
        "sqrt(1/(x-x))>=0",
    ] {
        assert_eq!(v.verify("x=x", actual).equivalent(), None, "{actual}");
    }
}

#[test]
fn signed_roots_prove_identities_only_on_nonempty_real_domains() {
    let v = Verifier::new(Config::default()).unwrap();
    for (reference, actual, expected) in [
        ("sqrt(4*x)", "2*sqrt(x)", Some(true)),
        ("-abs(x-1)", r"\frac{\sqrt{4*(x-1)^2}}{-2}", Some(true)),
        ("|x^3|", "sqrt(x^2)^3", Some(true)),
        ("x^(3/2)", "sqrt(x^3)", Some(true)),
        ("sqrt(-(x^3-2)^2)", "sqrt(-x^6+4*x^3-4)", Some(true)),
        ("sqrt(-x^2-1)", "sqrt(-x^2-1)", None),
        ("sqrt(-x^2)", "-sqrt(-x^2)", None),
        ("sqrt(x)", "sqrt(-x)", None),
        ("-abs(x)", "sqrt(x^2)", None),
        ("sqrt(x^2)", "x", None),
    ] {
        let a = v.prepare(reference).unwrap();
        let b = v.prepare(actual).unwrap();
        assert_eq!(
            a.compare(&b).equivalent(),
            expected,
            "{reference}, {actual}"
        );
        assert_eq!(
            b.compare(&a).equivalent(),
            expected,
            "{actual}, {reference}"
        );
        assert_eq!(a.verify(actual).equivalent(), expected);
    }
}

#[test]
fn inferred_root_comparison_respects_work_and_degree_limits() {
    let v = Verifier::new(Config {
        limits: Limits {
            work: 180,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    let singleton = "sqrt(-(x^3-2)^2)";
    let exhausted = v.verify(singleton, singleton);
    assert_eq!(exhausted.status, Status::ResourceLimitExceeded);
    assert_eq!(exhausted.side, Some("comparison"));
    let v = Verifier::new(Config {
        limits: Limits {
            degree: 16,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    // Neither comparison should construct a degree-32 polynomial.
    assert_eq!(
        v.verify("sqrt(x)", "abs(x^16)").status,
        Status::Inconclusive
    );
    assert_eq!(v.verify("abs(x^16)", "|-x^16|").equivalent(), Some(true));
}

#[test]
fn principal_root_chain_uses_the_shared_denominator_under_a_degree_limit() {
    let grade = Verifier::with_answer_type(
        Config {
            limits: Limits {
                degree: 1,
                ..Limits::default()
            },
            ..Config::default()
        },
        'x',
        AnswerType::Interval,
    )
    .unwrap();
    for (key, answer) in [
        ("[0,1]", "0<=sqrt(x/(x+1))<=sqrt(1/(x+1))"),
        ("x=1", "sqrt(1/x)=1/x"),
        ("x!=x", "sqrt(x/(x+1))=sqrt((x-1)/(x+1))"),
    ] {
        assert_eq!(
            grade.verify(key, answer).equivalent(),
            Some(true),
            "{answer}"
        );
    }
    let review = grade.verify("x>=0", "sqrt(x)=x");
    assert_eq!(review.status, Status::ResourceLimitExceeded);
    assert_eq!(review.side, Some("actual"));
}

#[test]
fn finite_real_exclusions_and_solved_pairs_compare_exactly() {
    let v = interval_verifier();
    for (key, submission, expected) in [
        ("x=x", r"\mathbb R\setminus\emptyset", Some(true)),
        (
            "x^2!=2",
            r"x\in\mathbb{R}\setminus\{-\sqrt{2},\sqrt{2}\}",
            Some(true),
        ),
        ("1/(x^2-4)=1/(x^2-4)", "ℝ∖{2,-2,2}", Some(true)),
        ("x!=1", "ℝ∖{1,3}", Some(false)),
        ("x^2=2", r"x=\pm\sqrt{2}", Some(true)),
        ("x=0", "x=±0", Some(true)),
        ("x^2=9", "x=±(1+2)", Some(true)),
        ("x=-2", "x=±2", Some(false)),
        ("x=3", "x=±1+2", None),
        ("x=x", "x in ℝ∖{x-x}", None),
        ("x=x", "ℝ∖{1/0}", None),
        ("x=x", "ℝ∖{π}", None),
        ("x=1", "ℝ∖{1,000}", None),
        ("x=1", "ℝ∖{2, 001}", None),
        ("x!=1000", "ℝ∖{1000}", Some(true)),
        ("x=x", "ℝ∖{1} + 1", None),
        ("x=1", "x=±(x/x)", None),
        ("x=1", "x=±±1", None),
        ("x=1", "±1", None),
        ("x=1", "x=±1 or x=3", None),
    ] {
        for (a, b) in [(key, submission), (submission, key)] {
            assert_eq!(v.verify(a, b).equivalent(), expected, "{a:?} vs {b:?}");
        }
    }
    assert_eq!(verify("x=±2", "x^2=4").equivalent(), Some(true));
    assert_eq!(verify("2", "x=±2").equivalent(), None);
}

#[test]
fn explicit_points_share_limits_with_their_interval() {
    let v = interval_verifier();
    let bits = Verifier::new(Config {
        limits: Limits {
            bits: 8,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    let answer = "ℝ∖{1,257}";
    let entry = bits.verify("x!=1", answer);
    assert_eq!(entry.status, Status::ResourceLimitExceeded);
    assert_eq!(entry.offset, answer.find("257"));
    assert_eq!(entry.side, Some("actual"));
    let points = |n| format!("ℝ∖{{{}}}", vec!["1"; n].join(","));
    assert_eq!(v.verify("x!=1", &points(64)).equivalent(), Some(true));
    let too_many = v.verify("x!=1", &points(65));
    assert_eq!(too_many.status, Status::ResourceLimitExceeded);
    assert_eq!(too_many.side, Some("actual"));
    let submission =
        "The domain is \\(x∈ℝ∖{1}\\).\nExcluding \\(x=2\\), the solution set is: \\boxed{(1,2)}";
    let grade = |tokens| {
        Verifier::with_answer_type(
            Config {
                extraction: Extraction::Completion,
                limits: Limits {
                    tokens,
                    ..Limits::default()
                },
                ..Config::default()
            },
            'x',
            AnswerType::Interval,
        )
        .unwrap()
        .verify("(1,2)", submission)
    };
    assert_eq!(grade(15).equivalent(), Some(true));
    let limited = grade(14);
    assert_eq!(limited.status, Status::ResourceLimitExceeded);
    assert_eq!(limited.side, Some("actual"));
    assert_eq!(limited.offset, submission.find("x=2"));
}

#[test]
fn explicit_membership_keeps_the_real_subject_and_every_point() {
    let v = interval_verifier();
    for (a, b, result) in [
        (
            "x^2=2",
            r"x\in\left\{-\sqrt{2},\sqrt{8}/2\right\}",
            Some(true),
        ),
        ("x^2!=2", r"x\notin\{-\sqrt{2},\sqrt{2}\}", Some(true)),
        ("x=0", "x in {0,0.0,0/2}", Some(true)),
        ("x!=x", "x∈∅", Some(true)),
        ("x=x", r"x\notin\emptyset", Some(true)),
        ("x^2=2", "x∈{sqrt(2)}", Some(false)),
        ("x!=2", "x∉{2,3}", Some(false)),
        ("x=1", "x∈{x-x+1}", None),
        ("x=1", "x∈{1,1/0}", None),
        ("x=1", "x∉(1,2)", None),
        ("x=1", "x∈{1,000}", None),
        ("x=1", "ℝ∖{1,000}", None),
        ("x=1", "x∈{1,}", None),
        ("x=1", r"x\in\{1\} cm", None),
        ("x=1", "x∈{1} or x=2", None),
    ] {
        assert_eq!(v.verify(a, b).equivalent(), result, "{a} vs {b}");
        assert_eq!(v.verify(b, a).equivalent(), result, "{b} vs {a}");
    }
    for op in ["∈", "∉"] {
        let large = format!("x{op}{{{}}}", vec!["3"; 65].join(","));
        let over = v.verify("x=3", &large);
        assert_eq!(over.status, Status::ResourceLimitExceeded);
        assert_eq!(over.side, Some("actual"));
    }
    // The braces have a declared real-set interpretation. Keep automatic
    // collection and scalar grading distinct from this typed grammar.
    assert_eq!(verify("x^2=4", "x∈{-2,2}").equivalent(), None);
    assert_eq!(verify("x!=2", "x∉{2}").equivalent(), None);
    assert_eq!(verify("2", "x∈{2}").equivalent(), None);
}
