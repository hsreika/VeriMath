use serde::Deserialize;
use verimath::{AnswerType, Config, Extraction, Limits, Status, Verifier, verify};

#[derive(Deserialize)]
struct Case {
    expected: String,
    actual: String,
    status: String,
    completion: bool,
}

#[test]
fn named_parameter_and_scalar_alternatives_share_one_submission() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    let keys = ["b=3", "a=3", "3"].map(|s| v.prepare(s).unwrap());
    let answer = r"The value of \(a\) is \boxed{3}.";
    let (index, result) = v.verify_prepared_any(&keys, answer).unwrap();
    assert_eq!((index, result.equivalent()), (1, Some(true)));
    let (index, result) = v.verify_prepared_any(&keys, r"\boxed{3}").unwrap();
    assert_eq!((index, result.equivalent()), (2, Some(true)));
    assert_eq!(
        keys[1].compare(&v.prepare("a=6/2").unwrap()).equivalent(),
        Some(true)
    );
    assert_eq!(keys[1].compare(&keys[0]).equivalent(), None);

    // A contradiction about a name prevents credit for that binding.
    // The submitted number is still comparable as a scalar in either order.
    let disputed = format!("a: 4.\n{answer}");
    assert_eq!(keys[1].verify(&disputed).equivalent(), None);
    for (alternatives, expected) in [
        ([keys[1].clone(), keys[2].clone()], 1),
        ([keys[2].clone(), keys[1].clone()], 0),
    ] {
        let (index, result) = v.verify_prepared_any(&alternatives, &disputed).unwrap();
        assert_eq!(index, expected);
        assert_eq!(result, keys[2].verify(&disputed));
    }
    assert_eq!(v.verify("4", &disputed).equivalent(), Some(false));
    assert_eq!(
        keys[1]
            .verify(&format!("Solving for \\(a\\):\n\\[a=3\\]\n{answer}"))
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        keys[1].verify(&format!("a: 4.\n{answer}")).equivalent(),
        None
    );
}

#[test]
fn tuple_set_prepared_and_diagnostics() {
    let grade = Verifier::with_rubric(
        Config::default(),
        verimath::Rubric {
            answer_type: Some("tuple_set"),
            ..Default::default()
        },
    )
    .unwrap();
    let key = grade.prepare("{(1,2),(3,4)}").unwrap();
    assert_eq!(
        key.compare(&grade.prepare("(3,4),(1,2),(1,2)").unwrap())
            .equivalent(),
        Some(true)
    );
    assert_eq!(key.verify("(2,1),(3,4)").equivalent(), Some(false));
    let bad = r"(\sqrt{2},1), (3,λ)";
    let result = key.verify(bad);
    assert_eq!(result.equivalent(), None);
    assert_eq!(result.side, Some("actual"));
    assert_eq!(result.offset, bad.find('λ'));
}

#[test]
fn automatic_parenthesized_tuples_compare_complete_ordered_constants() {
    let auto = Verifier::default();
    let key = auto.prepare("(1/2,sqrt(8),-3,pi)").unwrap();
    let same = auto
        .prepare(r"\left(0.5,2\sqrt{2},-6/2,\pi\right)")
        .unwrap();
    assert_eq!(key.compare(&same).equivalent(), Some(true));
    assert_eq!(same.compare(&key).equivalent(), Some(true));
    assert_eq!(
        key.verify("(.5, sqrt(8), -3, pi,)").equivalent(),
        Some(true)
    );
    for other in [
        "(sqrt(8),1/2,-3,pi)",
        "(1/2,sqrt(8),-3)",
        "(1/2,sqrt(8),-3,pi,0)",
        "(1/2,sqrt(8),-3,pi+1/1000)",
    ] {
        assert_eq!(key.verify(other).status, Status::Inconclusive, "{other}");
    }
    let first = auto.prepare("(2,1,3)").unwrap();
    let second = auto.prepare("(1,2,3)").unwrap();
    assert_eq!(
        auto.verify_prepared_any(&[first, second], "(1,2,3)")
            .map(|(i, result)| (i, result.equivalent())),
        Ok((1, Some(true)))
    );

    // Without a tuple rubric, preserve both interval ambiguity and the
    // distinction between an ordered tuple, a named record and a set.
    for text in [
        "(1,2)",
        "(1,2,)",
        "(1,)",
        "()",
        "[1,2,3]",
        "(1;2;3)",
        "(1,234,567)",
        "(10,000, 20,000, 30,000)",
        "(1, 000, 000)",
        "(10, 000, 20, 000, 30, 000)",
        "(1,234.5,6)",
        "(-1,234,5)",
        "(1 ,234+5,6)",
        r"(1{,}234,2,3)",
        "(1,2,(3,4))",
        "(1,2,1/(2-2))",
        "(x-x+1,2,3)",
        "(1,2,x^0)",
        "(1,2,3,∞)",
        r"(1,2,3]\cup[4,5)",
    ] {
        assert_eq!(auto.verify(text, text).equivalent(), None, "{text}");
    }
    assert_eq!(
        auto.verify("(100, 200, 300)", "(100, 200, 3*100)")
            .equivalent(),
        Some(true)
    );
    for actual in [
        r"\{1,2,3\}",
        "[1,2,3]",
        "1,2,3",
        "P=(1,2,3)",
        "(x,y,z)=(1,2,3)",
        "x in (1,3)",
        "(1,3)",
        "(1,3]",
        "(1,2,3) cm",
    ] {
        assert_eq!(
            auto.verify("(1,2,3)", actual).equivalent(),
            None,
            "{actual}"
        );
    }
    let tuple = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Tuple).unwrap();
    assert_eq!(tuple.verify("(1,2)", "(1,3)").equivalent(), Some(false));
    assert_eq!(tuple.verify("(1,2,3)", "(1,3,2)").equivalent(), Some(false));
    assert_eq!(tuple.verify("(1,2,3)", "(1,2)").equivalent(), Some(false));
    assert_eq!(
        tuple.verify("(1,234,567)", "(1, 234, 567)").equivalent(),
        Some(true)
    );
}

#[test]
fn automatic_parenthesized_tuples_require_neutral_completion_scope() {
    let completion = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    let key = completion.prepare("(1,2,3)").unwrap();
    for answer in [
        r"\boxed{(1,2,3)}",
        r"Final answer: \boxed{(1,2,3)}.",
        r"**Final answer:** \(\boxed{\left(1,2,3\right)}\).",
        "### Final answer\n\\[\n\\boxed{(1,2,3)}\n\\]",
        r"Thus, the ordered triple is \boxed{(1,2,3)}.",
        "<think>Maybe (1,2,4).</think>\nAnswer: \\boxed{(1,2,3)}",
        r"Answer: \((1,2,3)\).",
    ] {
        assert_eq!(key.verify(answer).equivalent(), Some(true), "{answer}");
    }
    for answer in [
        "All quantities are given in metres.\nFinal answer: \\boxed{(1,2,3)}",
        "I refuse to submit these numbers.\nFinal answer: \\boxed{(1,2,3)}",
        "The result was 2.\nFinal answer: \\boxed{(1,2,3)}",
        r"Part (b): \boxed{(1,2,3)}",
        r"The interval is \boxed{(1,2,3)}",
        r"The coordinates of point P are \boxed{(1,2,3)}",
        r"The vector is \boxed{(1,2,3)}",
        r"The ordered pair is \boxed{(1,2,3)}",
        r"The ordered triple \( (z,y,x) \) is \boxed{(1,2,3)}",
        r"The solution set is \boxed{(1,2,3)}",
        r"An example is \boxed{(1,2,3)}",
        r"\boxed{(1,2,3)} or \boxed{(1,2,3)}",
        r"\boxed{(1,2,3)} + 0",
        r"\boxed{(1,2,3)} if x>0",
        r"\boxed{(1,2,3)} cm",
        "(1,2,4).\nFinal answer: \\boxed{(1,2,3)}",
        "\\[(1,2,4)\\]\nFinal answer: \\boxed{(1,2,3)}",
        "1,2,4.\nFinal answer: \\boxed{(1,2,3)}",
        "The order of the values is reversed.\nFinal answer: \\boxed{(1,2,3)}",
        "We reversed the preceding values.\nFinal answer: \\boxed{(1,2,3)}",
        "We assume first a partial result.\nWe evaluate 1+1=2.\nFinal answer: \\boxed{(1,2,3)}",
        "x=4.\ny=2.\nz=3.\nFinal answer: \\boxed{(1,2,3)}",
        "a_1=4.\nWe evaluate 1+1=2.\nFinal answer: \\boxed{(1,2,3)}",
        "x is 4. y is 2. z is 3.\nFinal answer: \\boxed{(1,2,3)}",
        "$x$ = 4.\nWe evaluate 1+1=2.\nFinal answer: \\boxed{(1,2,3)}",
        "x \\; =4.\nWe evaluate 1+1=2.\nFinal answer: \\boxed{(1,2,3)}",
        "We present measurements in inches.\nFinal answer: \\boxed{(1,2,3)}",
        "We evaluate (unfinished.\nFinal answer: \\boxed{(1,2,3)}",
        r": \boxed{(1,2,3)}",
        "The coordinates are cylindrical.\nFinal answer: \\boxed{(1,2,3)}",
        "The interval of interest has been changed.\nFinal answer: \\boxed{(1,2,3)}",
        "Suppose these are the values.\nFinal answer: \\boxed{(1,2,3)}",
        "We give a partial result.\nFinal answer: \\boxed{(1,2,3)}",
        "The answer is (1,2,4).\n**Final answer:** \\boxed{(1,2,3)}",
        "An alternative is \\boxed{(1,2,4)}.\nFinal answer: \\boxed{(1,2,3)}",
    ] {
        assert_eq!(key.verify(answer).equivalent(), None, "{answer}");
    }
    assert_eq!(
        completion
            .verify("(1,2)", r"Final answer: \boxed{(1,2)}")
            .equivalent(),
        None
    );
    let final_line = Verifier::new(Config {
        extraction: Extraction::FinalLine,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        final_line
            .verify("(1,2,3)", "Final answer: (1,2,3)")
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        final_line
            .verify("(1,2,3)", "(1,2,4).\nFinal answer: (1,2,3)")
            .equivalent(),
        None
    );
}

#[test]
fn automatic_parenthesized_tuples_respect_resource_and_diagnostic_boundaries() {
    let auto = Verifier::default();
    let entries = |n| format!("({})", vec!["1"; n].join(","));
    assert_eq!(
        auto.verify(&entries(64), &entries(64)).equivalent(),
        Some(true)
    );
    let limit = auto.verify("(1,2,3)", &entries(65));
    assert_eq!(limit.status, Status::ResourceLimitExceeded);
    assert_eq!(limit.side, Some("actual"));
    let bad = "(1,2,☃)";
    let unsupported = auto.verify("(1,2,3)", bad);
    assert_eq!(unsupported.equivalent(), None);
    assert_eq!(unsupported.side, Some("actual"));
    assert_eq!(unsupported.offset, bad.find('☃'));
    let group = "(1,234,3)";
    let grouped = auto.verify("(1,2,3)", group);
    assert_eq!(grouped.equivalent(), None);
    assert_eq!(grouped.side, Some("actual"));
    assert_eq!(grouped.offset, group.find(','));

    for limits in [
        Limits {
            tokens: 6,
            ..Limits::default()
        },
        Limits {
            depth: 0,
            ..Limits::default()
        },
        Limits {
            bits: 1,
            ..Limits::default()
        },
        Limits {
            input_bytes: 6,
            ..Limits::default()
        },
        Limits {
            work: 1,
            ..Limits::default()
        },
    ] {
        let limited = Verifier::new(Config {
            limits,
            ..Config::default()
        })
        .unwrap();
        assert_eq!(
            limited.verify("(1,2,3)", "(1,2,3)").status,
            Status::ResourceLimitExceeded
        );
    }
    let exact_tokens = Verifier::new(Config {
        limits: Limits {
            tokens: 7,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        exact_tokens.verify("(1,2,3)", "(1,2,3)").equivalent(),
        Some(true)
    );
    assert_eq!(
        auto.verify_cancellable(
            "(1,2,3)",
            "(1,2,3)",
            &std::sync::atomic::AtomicBool::new(true)
        )
        .status,
        Status::Cancelled
    );
}

#[test]
fn automatic_parenthesized_tuples_preserve_order_under_exact_rewrites() {
    let auto = Verifier::default();
    let typed = Verifier::with_answer_type(Config::default(), 'x', AnswerType::Tuple).unwrap();
    for arity in 3..=8 {
        for seed in -5..=5 {
            let entries: Vec<i32> = (0..arity).map(|i| seed + 3 * i).collect();
            let render = |numbers: &[i32]| {
                let parts: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                format!("({})", parts.join(","))
            };
            let key = render(&entries);
            let scaled: Vec<_> = entries.iter().map(|v| format!("{}/2", v * 2)).collect();
            let rewritten = format!("({})", scaled.join(", "));
            assert_eq!(
                auto.verify(&key, &rewritten).equivalent(),
                Some(true),
                "{key}"
            );
            let mut permutation = entries.clone();
            permutation.swap(0, arity as usize - 1);
            let permuted = render(&permutation);
            assert_eq!(auto.verify(&key, &permuted).equivalent(), None, "{key}");
            assert_eq!(
                typed.verify(&key, &permuted).equivalent(),
                Some(false),
                "{key}"
            );
            let mut shifted = entries.clone();
            shifted[arity as usize / 2] += 1;
            assert_eq!(
                auto.verify(&key, &render(&shifted)).equivalent(),
                None,
                "{key}"
            );
            assert_eq!(
                typed.verify(&key, &render(&shifted)).equivalent(),
                Some(false),
                "{key}"
            );
        }
    }
}

#[test]
fn marked_angles_require_units_on_both_operands() {
    assert_eq!(verify("90°", r"\frac{\pi}{2} rad").equivalent(), Some(true));
    assert_eq!(verify("90°", "450 degrees").equivalent(), Some(false));
    assert_eq!(verify("0°", "0").equivalent(), None);
    assert_eq!(verify("0", "0 rad").equivalent(), None);
    assert_eq!(verify("1/2", r"\sin 30^\circ").equivalent(), Some(true));
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    let text = r"角度: supplementary to \boxed{30}°.";
    let result = v.verify("30°", text);
    assert_eq!(result.status, Status::Inconclusive);
    assert_eq!(result.offset, text.find(r"\boxed"));
}

#[test]
fn prose_operand_points_to_the_original_box() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for text in [
        r"The square root of the number \boxed{4}.",
        r"π times the number \(\boxed{4}\).",
        r"\(\log_{2}\) \(\boxed{4}\)",
    ] {
        let verdict = v.verify("4", text);
        assert_eq!(verdict.status, Status::Inconclusive);
        assert_eq!(verdict.offset, text.find(r"\boxed"));
        assert_eq!(verdict.side, Some("actual"));
    }
    assert_eq!(
        v.verify("4", r"The square root of 16 is \boxed{4}.")
            .equivalent(),
        Some(true)
    );
}

#[test]
fn a_box_around_an_operand_does_not_earn_credit() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for op in [
        "+",
        "-",
        "−",
        "*",
        "×",
        r"\cdot",
        r"\times",
        "/",
        "^",
        "=",
        "<",
        ">",
        "<=",
        ">=",
        "!=",
        "≤",
        "≥",
        "⩽",
        "⩾",
        r"\leqslant",
        r"\geqslant",
        "≠",
        r"\le",
        r"\leq",
        r"\ge",
        r"\geq",
        r"\ne",
        r"\neq",
    ] {
        for actual in [
            format!(r"Final: 2 {op} \boxed{{3}}."),
            format!(r"Final: $2 {op} \boxed{{3}}$."),
        ] {
            assert_eq!(
                v.verify("3", &actual).status,
                Status::Inconclusive,
                "{actual}"
            );
        }
    }
    for actual in [r"Final: \(2\boxed{3}\).", r"Final: \[2\,\boxed{3}\]."] {
        assert_eq!(v.verify("3", actual).status, Status::Inconclusive);
    }
    for actual in [
        r"Final: 2\boxed{3}.",
        r"Final: 2 \boxed{3}.",
        r"Final: $2\boxed{3}.",
        r"Final: x\boxed{3}.",
        r"Final: x \boxed{3}.",
        r"Final: (1+1)\boxed{3}.",
    ] {
        assert_eq!(v.verify("3", actual).status, Status::Inconclusive);
    }
    assert_eq!(
        v.verify("3", r"Final: $\boxed{3}.").status,
        Status::ParseFailure
    );
    assert_eq!(
        v.verify("3", r"Final: $$\boxed{3}$.").status,
        Status::ParseFailure
    );
    for actual in [
        r"Final: \boxed{3}.",
        r"Final: \(\boxed{3}\).",
        r"After $1+2$, the total is $$ \boxed{3} $$.",
        r"Final: \[ \boxed{3} \].",
    ] {
        assert_eq!(v.verify("3", actual).status, Status::Equivalent, "{actual}");
    }
}

#[test]
fn labelled_corpus() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("../fixtures/contract.json")).unwrap();
    let strict = Verifier::default();
    let completion = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for case in cases {
        let v = if case.completion {
            &completion
        } else {
            &strict
        };
        let got = v.verify(&case.expected, &case.actual);
        assert_eq!(
            got.status.as_str(),
            case.status,
            "{:?} vs {:?}: {got:?}",
            case.expected,
            case.actual
        );
    }
}

#[test]
fn configured_variable_is_shared_by_both_operands() {
    for variable in ('a'..='z').chain("αθϑφϕμΛΩ".chars()) {
        let v = Verifier::with_variable(Config::default(), variable).unwrap();
        let name = variable.to_string();
        let reference = v.prepare(&format!("|{name}|<=2")).unwrap();
        assert_eq!(
            reference.verify(&format!("{name} in [-2,2]")).equivalent(),
            Some(true)
        );
        assert_eq!(reference.verify("[-2,2)").equivalent(), Some(false));
        assert_eq!(
            v.verify(&name, &format!("{name}+1")).witness,
            Some(format!("{name} = 0").as_str())
        );
        let other = if variable == 'x' { 'a' } else { 'x' };
        let other_ref = Verifier::with_variable(Config::default(), other)
            .unwrap()
            .prepare(&format!("{other} in [-2,2]"))
            .unwrap();
        assert_eq!(reference.compare(&other_ref).status, Status::Inconclusive);
        let r = v.verify(&name, &format!("−{name}+{other}"));
        // The default x grammar can now parse −x+a as a separate
        // two-parameter expression. It cannot assign a to x, or
        // establish a difference on an unspecified domain.
        let r = if variable == 'x' {
            assert_eq!(
                (r.status, r.side, r.offset),
                (Status::Inconclusive, None, None)
            );
            v.verify(&name, "−x+width")
        } else {
            r
        };
        assert_eq!(
            (r.status, r.side, r.offset),
            (
                Status::UnsupportedExpression,
                Some("actual"),
                Some("−".len() + name.len() + 1)
            )
        );
    }
    assert!(Verifier::with_variable(Config::default(), 'π').is_err());
}

#[test]
fn named_fields_are_required_on_both_operands() {
    let grader = Verifier::with_assignments(Config::default(), "width,θ").unwrap();
    let key = grader.prepare("width=1/2,θ=30").unwrap();
    let other = Verifier::with_assignments(Config::default(), "θ,width").unwrap();
    assert_eq!(
        key.compare(&other.prepare(r"\theta=30; width=2/4").unwrap())
            .equivalent(),
        Some(true)
    );
    assert_eq!(key.verify("width=30,θ=1/2").equivalent(), Some(false));
    let missing = key.verify("width=1/2");
    assert_eq!(
        (missing.status, missing.side, missing.offset),
        (Status::Inconclusive, Some("actual"), Some(9))
    );
    assert_eq!(grader.verify("θ=30", "θ=30").side, Some("expected"));
    assert!(Verifier::with_assignments(Config::default(), "x,x").is_err());
}

#[test]
fn boxed_fields_consume_the_entire_named_record() {
    let grader = Verifier::with_assignments(Config::default(), "x,and").unwrap();
    let key = grader.prepare("and=1/2,x=3").unwrap();
    for value in [
        r"x=3,and=1/2",
        r"$x=\boxed{3}$ and $and=\boxed{\frac{1}{2}}$",
    ] {
        assert_eq!(key.verify(value).equivalent(), Some(true));
    }
    for value in [
        r"x=\boxed{3}*2,and=\boxed{1/2}",
        r"x=\boxed{3},and=1/2",
        r"x=\boxed{3},z=\boxed{1/2}",
        r"x=\boxed{3},and=\boxed{1/2},",
        r"x=\boxed{3},and=\boxed{1/2} or x=2",
    ] {
        assert_eq!(key.verify(value).equivalent(), None, "{value}");
    }
}

#[test]
fn greek_commands_respect_declared_symbol_and_rubric() {
    for (symbol, command, different) in [
        ('θ', r"\theta", r"\vartheta"),
        ('ϑ', r"\vartheta", r"\theta"),
        ('φ', r"\varphi", r"\phi"),
        ('ϕ', r"\phi", r"\varphi"),
        ('ε', r"\varepsilon", r"\epsilon"),
        ('ϵ', r"\epsilon", r"\varepsilon"),
        ('Ω', r"\Omega", r"\omega"),
        ('ο', r"\omicron", "o"),
        ('μ', r"\mu", "µ"),
    ] {
        let v = Verifier::with_variable(Config::default(), symbol).unwrap();
        assert_eq!(
            v.verify(
                &format!("({symbol}+1)^2"),
                &format!("{command}^2+2{command}+1")
            )
            .equivalent(),
            Some(true)
        );
        assert_eq!(
            v.verify("1", different).status,
            Status::UnsupportedExpression
        );
        assert_eq!(
            v.verify("0", &format!("{command}x")).status,
            Status::UnsupportedExpression
        );
    }
    let v = Verifier::with_variable(Config::default(), 'θ').unwrap();
    assert_eq!(v.verify(r"\theta/\theta", "1").equivalent(), None);
    assert_eq!(v.verify("θ+1", r"\theta+π/\pi").equivalent(), Some(true));
    assert_eq!(v.verify("x", "θ").equivalent(), None);
    let scalar_set = Verifier::with_answer_type(Config::default(), 'θ', AnswerType::Set).unwrap();
    assert_eq!(
        scalar_set.verify(r"\{\theta\}", r"\{\theta\}").equivalent(),
        None
    );
}

#[test]
fn local_limits_stop_one_candidate_and_allow_the_next() {
    for (limits, actual) in [
        (
            Limits {
                degree: 3,
                ..Limits::default()
            },
            "x^4",
        ),
        (
            Limits {
                bits: 5,
                ..Limits::default()
            },
            "16*2",
        ),
        (
            Limits {
                work: 12,
                ..Limits::default()
            },
            "1+1+1+1+1+1+1",
        ),
        (
            Limits {
                depth: 1,
                ..Limits::default()
            },
            "((1))",
        ),
        (
            Limits {
                tokens: 2,
                ..Limits::default()
            },
            "1+1",
        ),
        (
            Limits {
                input_bytes: 3,
                ..Limits::default()
            },
            "1 + 1",
        ),
    ] {
        let v = Verifier::new(Config {
            limits,
            ..Config::default()
        })
        .unwrap();
        let results = v.verify_batch(&[("1", actual), ("1", "1")]).unwrap();
        assert_eq!(results[0].status, Status::ResourceLimitExceeded);
        assert_eq!(results[0].side, Some("actual"));
        assert_eq!(results[1].equivalent(), Some(true));
    }
}

#[test]
fn failures_have_locations_in_original_utf8_input() {
    let r = verify("1", "  $1+)$");
    assert_eq!((r.side, r.offset), (Some("actual"), Some(5)));
    assert_eq!(verify("1", "  $−1+)$").offset, Some(8));
    assert_eq!(verify("1/0", "1").side, Some("expected"));
    assert_eq!(verify("1/3", "1/4").witness, Some("x = 0"));
}

#[test]
fn deadline_is_operational() {
    let limits = Limits {
        timeout: std::time::Duration::ZERO,
        ..Limits::default()
    };
    let v = Verifier::new(Config {
        limits,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(v.verify("1", "1").status, Status::Timeout);
}

#[test]
fn depth_ceiling_and_batch_order_hold_on_worker_stacks() {
    let v = Verifier::new(Config {
        limits: Limits {
            depth: 32,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    let deep = format!("{}x{}", "(".repeat(32), ")".repeat(32));
    let pairs = [("x", deep.as_str()), ("0", "1"), ("1", "sin(1)")].repeat(20);
    let result = v.verify_batch(&pairs).unwrap();
    for group in result.chunks(3) {
        assert_eq!(group[0].status, Status::Equivalent);
        assert_eq!(group[1].status, Status::NotEquivalent);
        assert_eq!(group[2].status, Status::UnsupportedExpression);
    }
}

#[cfg(feature = "cli")]
#[test]
fn native_cli_batch_keeps_processing_after_a_record_error() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_verimath"))
        .args(["batch", "--completion"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(
        b"{\"expected\":\"1/2\",\"actual\":\"0.5\"}\n[\n{\"id\":\"q3\",\"choices\":\"AB\",\"expected\":\"A\",\"actual\":\"Final answer: B\"}",
    ).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let rows: Vec<serde_json::Value> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["result"]["status"], "equivalent");
    assert_eq!(rows[1]["error"]["code"], "invalid_record");
    assert_eq!(rows[2]["line"], 3);
    assert_eq!(rows[2]["id"], "q3");
    assert_eq!(rows[2]["result"]["status"], "not_equivalent");
    let summary: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(
        summary,
        serde_json::json!({"rows":3, "invalid_records":1,
        "statuses":{"equivalent":1, "not_equivalent":1}})
    );
}

#[cfg(feature = "cli")]
#[test]
fn cli_distinguishes_mismatch_from_undecided() {
    for (actual, code) in [("0", 0), ("x", 1), ("1/0", 2)] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_verimath"))
            .args(["0", actual])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(json["status"].is_string());
    }
}

#[test]
fn choice_domains_and_preparations_keep_label_identity() {
    let labels = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let v = Verifier::with_choices(Config::default(), labels).unwrap();
    for a in labels.chars() {
        let p = v.prepare(&a.to_string()).unwrap();
        for b in labels.chars() {
            assert_eq!(p.verify(&format!("({b})")).equivalent(), Some(a == b));
        }
    }
    let reference = v.prepare("B").unwrap();
    let reversed = labels.chars().rev().collect::<String>();
    for (other, expected) in [(reversed.as_str(), Some(true)), ("ABC", None)] {
        let o = Verifier::with_choices(Config::default(), other)
            .unwrap()
            .prepare("B")
            .unwrap();
        assert_eq!(reference.compare(&o).equivalent(), expected);
    }
    assert_eq!(
        reference
            .compare(&Verifier::default().prepare("1").unwrap())
            .equivalent(),
        None
    );
    for invalid in ["", "A", "ABA", "aB", "AＢ", "A,B"] {
        assert!(Verifier::with_choices(Config::default(), invalid).is_err());
    }
    assert_eq!(
        v.verify_cancellable("B", "B", &std::sync::atomic::AtomicBool::new(true))
            .status,
        Status::Cancelled
    );
}

#[test]
fn inspection_preserves_a_decision_when_optional_work_runs_out() {
    let mut saw_limited = false;
    let mut saw_witness = false;
    for work in 1..=64 {
        let mut config = verimath::Config::default();
        config.limits.work = work;
        let verifier = verimath::Verifier::new(config).unwrap();
        let plain = verifier.verify("x<2", "x<=2");
        let (inspected, point) = verifier.inspect("x<2", "x<=2");
        assert_eq!(inspected, plain);
        if inspected.equivalent() == Some(false) {
            saw_limited |= point.is_none();
            saw_witness |= point.is_some();
        }
    }
    assert!(saw_limited && saw_witness);
}

#[test]
fn propagated_preparation_error_keeps_its_structured_verdict() {
    fn prepare() -> Result<verimath::Prepared, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Verifier::default().prepare("1/0")?)
    }
    let error = prepare().err().expect("undefined reference");
    let verdict = error.downcast_ref::<verimath::Verdict>().unwrap();
    assert_eq!(verdict.status, Status::Inconclusive);
    assert_eq!(verdict.side, Some("expected"));
    assert_eq!(verdict.offset, Some(1));
    assert_eq!(error.to_string(), "[inconclusive] division by zero");
}

#[cfg(feature = "serde")]
#[test]
fn serde_preserves_verdict_and_membership_fields() {
    let (verdict, point) = Verifier::default().inspect("x<2", "x<=2");
    let value = serde_json::to_value(&verdict).unwrap();
    assert_eq!(value["status"], "not_equivalent");
    assert_eq!(value["message"], verdict.message);
    assert!(value["offset"].is_null());
    assert_eq!(
        serde_json::to_value(point.unwrap()).unwrap(),
        serde_json::json!({"variable":"x", "value":"2", "in_expected":false, "in_actual":true})
    );
}

#[test]
fn rational_function_rubric_preserves_excluded_inputs() {
    let rubric = verimath::Rubric {
        answer_type: Some("rational_function"),
        variable: Some('t'),
        ..Default::default()
    };
    let grade = Verifier::with_rubric(Config::default(), rubric).unwrap();
    let partial_one = grade.prepare("t/t").unwrap();
    assert_eq!(partial_one.verify("(1/t)^0").equivalent(), Some(true));
    let result = partial_one.verify("1");
    assert_eq!(result.status, Status::NotEquivalent);
    assert_eq!(result.witness, Some("t = 0"));
    assert_eq!(grade.verify("1", "1/(t-t)").equivalent(), None);
    assert_eq!(Verifier::default().verify("x/x", "1").equivalent(), None);
}

#[test]
fn written_equations_and_records_need_an_identity_or_a_rubric() {
    let auto = Verifier::default();
    for (key, actual, expected) in [
        ("x+y=3", "6=2y+2x", Some(true)),
        ("x+y=3", "x+y=4", None),
        ("x+y=3", "x/y=3", None),
        ("x+y=3", "(x+y-3)^2=0", None),
        ("x+y-y=1", "x+y-y=1", None),
        ("x=1,y=2", r"\boxed{x=1};\boxed{y=2}", Some(true)),
        ("x=1;y=2", "a=1;b=2", None),
        ("x=1;y=2", "x=1;y=3", None),
        ("x=1;y=2", "y=2;x=1", None),
    ] {
        assert_eq!(
            auto.verify(key, actual).equivalent(),
            expected,
            "{key} vs {actual}"
        );
    }
    let fields = Verifier::with_assignments(Config::default(), "x,y").unwrap();
    let key = fields.prepare("x=1,y=2").unwrap();
    assert_eq!(
        key.verify(r"\boxed{y=2};\boxed{x=1}").equivalent(),
        Some(true)
    );
    assert_eq!(
        key.verify(r"\boxed{y=1};\boxed{x=2}").equivalent(),
        Some(false)
    );
    assert_eq!(key.verify(r"\boxed{y=2};\boxed{y=2}").equivalent(), None);
}

#[test]
fn named_points_preserve_labels_and_dimensions() {
    let grade = Verifier::with_rubric(
        Config::default(),
        verimath::Rubric {
            answer_type: Some("tuple"),
            ..Default::default()
        },
    )
    .unwrap();
    let key = grade.prepare("B=(1/2,2)").unwrap();
    assert_eq!(key.verify("B(0.5,2)").equivalent(), Some(true));
    assert_eq!(key.verify("B(2,0.5)").equivalent(), Some(false));
    for other in ["A(0.5,2)", "(0.5,2)", "B(0.5,2,0)"] {
        assert_eq!(key.verify(other).equivalent(), None);
    }
}

#[test]
fn multivariate_equations_preserve_zero_sets_and_budgets() {
    let v = Verifier::with_variables(Config::default(), "x,y").unwrap();
    let circle = v.prepare("(x-1)^2+y^2=4").unwrap();
    let reversed = Verifier::with_variables(Config::default(), "y,x").unwrap();
    let other = reversed.prepare("6=2x^2+2y^2-4x").unwrap();
    assert_eq!(circle.compare(&other).equivalent(), Some(true));
    for (a, b, result) in [
        ("0=0", "0=1", Some(false)),
        ("x=x+1", "y=y-2", Some(true)),
        ("x+y=1", "y=2-x", Some(false)),
        ("x=y", "x-y", None),
        ("x=y", "x=y=1", None),
        ("x=y", "x^2=y^2", Some(false)), // (1,-1) lies only on the pair
        ("x=y", "(x-y)^2=0", Some(true)),
        ("x=y", "(x-y)^3=0", None),
        ("x=y", "x/y=1", None),
    ] {
        assert_eq!(v.verify(a, b).equivalent(), result);
    }
    let limited = Verifier::with_variables(
        Config {
            limits: Limits {
                bits: 12,
                ..Limits::default()
            },
            ..Config::default()
        },
        "x,y",
    )
    .unwrap();
    // Each input fits in 12 bits, but normalization needs 127 * 129.
    assert_eq!(
        limited.verify("x=y", "127x+1/129=0").status,
        Status::ResourceLimitExceeded
    );
}

#[test]
fn multivariate_domains_and_limits() {
    let grade = |vars| Verifier::with_variables(Config::default(), vars).unwrap();
    let key = grade("x,y").prepare("x+y").unwrap();
    assert_eq!(
        key.compare(&grade("y,x").prepare("y+x").unwrap())
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        key.compare(&grade("x,z").prepare("x+z").unwrap())
            .equivalent(),
        None
    );
    let inferred = Verifier::default();
    assert_eq!(inferred.verify("x+y", "y+x").equivalent(), Some(true));
    assert_eq!(inferred.verify("x+y", "y+z").equivalent(), None);
    assert_eq!(inferred.verify("x+y", "x+y+z-z").equivalent(), None);
    assert_eq!(inferred.verify("x+y", "x-y").equivalent(), None);
    assert_eq!(grade("x,y").verify("x+y", "x-y").equivalent(), Some(false));
    for invalid in ["", "x,x", "x,", "x,pi", "e,x", "a,b,c,d,f,g,h,j,k"] {
        assert!(Verifier::with_variables(Config::default(), invalid).is_err());
    }
    for (limits, expression) in [
        (
            Limits {
                degree: 2,
                ..Limits::default()
            },
            "x*y^2",
        ),
        (
            Limits {
                bits: 3,
                ..Limits::default()
            },
            "4x+4x",
        ),
        (
            Limits {
                work: 50,
                ..Limits::default()
            },
            "(x+y+z)^8",
        ),
        (
            Limits {
                work: 1_000_000,
                timeout: std::time::Duration::from_secs(5),
                ..Limits::default()
            },
            "(v+w+x+y+z)^11",
        ),
    ] {
        let v = Verifier::with_variables(
            Config {
                limits,
                ..Config::default()
            },
            "v,w,x,y,z",
        )
        .unwrap();
        assert_eq!(
            v.verify("1", expression).status,
            Status::ResourceLimitExceeded,
            "{expression}"
        );
    }
}

#[test]
fn complex_scalars_use_the_declared_domain() {
    use std::sync::atomic::AtomicBool;
    let grade = Verifier::with_rubric(
        Config::default(),
        verimath::Rubric {
            answer_type: Some("complex"),
            ..Default::default()
        },
    )
    .unwrap();
    let key = grade.prepare("2-i").unwrap();
    assert_eq!(key.verify("sqrt(3-4i)").equivalent(), Some(true));
    assert_eq!(key.verify("sqrt(3+4i)").equivalent(), Some(false));
    assert_eq!(key.verify("1/(i^2+1)").equivalent(), None);
    assert_eq!(
        grade
            .verify_cancellable("2-i", "sqrt(3-4i)", &AtomicBool::new(true))
            .status,
        Status::Cancelled
    );
}

#[test]
fn logarithms_preserve_domain_and_exactness() {
    let grade = Verifier::default();
    let key = grade.prepare("1+ln(6/5)").unwrap();
    assert_eq!(key.verify("1+ln(6)-ln(5)").equivalent(), Some(true));
    assert_eq!(
        key.verify("1+ln(6)-ln(5)+1/10^30").equivalent(),
        Some(false)
    );
    assert_eq!(key.verify("1+ln(0)").equivalent(), None);
    assert_eq!(
        grade.verify("0", "ln(4294967297)").status,
        Status::ResourceLimitExceeded
    );
    assert_eq!(grade.verify("log_2(3)", "log_5(7)").equivalent(), None);
}

#[test]
fn finite_set_operations_preserve_members_and_scope() {
    use std::sync::atomic::AtomicBool;
    let v = Verifier::with_answer_type(Config::default(), 't', AnswerType::Set).unwrap();
    let key = v.prepare("{t in ({-2,2} ∪ {0,3}) | t^2=4}").unwrap();
    assert_eq!(key.verify("{-2,2}").equivalent(), Some(true));
    assert_eq!(key.verify("{-2,0,2}").equivalent(), Some(false));
    assert_eq!(key.verify("{t-t}").equivalent(), None);
    assert_eq!(key.verify("{} ∩ {1/0}").equivalent(), None);
    assert_eq!(
        v.verify_cancellable("{}", "{} ∪ {}", &AtomicBool::new(true))
            .status,
        Status::Cancelled
    );
}

#[test]
fn inverse_angles_preserve_quadrants_and_whole_turns() {
    use std::sync::atomic::AtomicBool;
    let v = Verifier::default();
    let key = v.prepare("arcsin(1/sqrt(10))").unwrap();
    let same = v.prepare("arctan(1/3)").unwrap();
    assert_eq!(key.compare(&same).equivalent(), Some(true));
    assert_eq!(key.verify("2pi+arctan(1/3)").equivalent(), Some(false));
    assert_eq!(key.verify("pi/10").equivalent(), None);
    assert_eq!(
        v.verify_cancellable("0", "atan(1/3)", &AtomicBool::new(true))
            .status,
        Status::Cancelled
    );
}

#[test]
fn periodic_solution_sets_compare_complete_periods() {
    use std::sync::atomic::AtomicBool;
    let v = Verifier::with_rubric(
        Config::default(),
        verimath::Rubric {
            answer_type: Some("periodic"),
            ..Default::default()
        },
    )
    .unwrap();
    let family = v.prepare("pi/4+pi*k, k in Z").unwrap();
    let union = v
        .prepare("{pi/4+2pi*n|n in Z} ∪ {5pi/4+2pi*m|m in Z}")
        .unwrap();
    assert_eq!(family.compare(&union).equivalent(), Some(true));
    assert_eq!(
        family.verify("pi/4+2pi*k, k in Z").equivalent(),
        Some(false)
    );
    assert_eq!(family.verify("pi/4+pi*k, k in Z, k>0").equivalent(), None);
    assert_eq!(
        v.verify_cancellable("k,k in Z", "m,m in Z", &AtomicBool::new(true))
            .status,
        Status::Cancelled
    );
}

#[test]
fn exact_coefficients_cross_the_inline_boundary_in_both_directions() {
    for (key, answer) in [
        ("-9223372036854775808", "-(2^63)"),
        ("9223372036854775808", "0-(-2^63)"),
        ("1/18446744073709551615", "1/(2^64-1)"),
        ("1", "(2^64-1)*(1/18446744073709551615)"),
        ("0.0000000000000000001", "1/10^19"),
        ("000.00000000000000000001000", "1/10^20"),
        ("1/2", "((2^100+3)/2)/(2^100+3)"),
    ] {
        assert_eq!(
            verify(key, answer).equivalent(),
            Some(true),
            "{key} vs {answer}"
        );
    }
    assert_eq!(
        verify("9223372036854775808", "9223372036854775809").equivalent(),
        Some(false)
    );
    let undefined = verify("0", "1/(2^64-18446744073709551616)");
    assert_eq!(undefined.status, Status::Inconclusive);
    assert_eq!(undefined.message, "division by zero");
    let v = Verifier::new(Config {
        limits: Limits {
            bits: 64,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        v.verify("1", "2^64/2^64").status,
        Status::ResourceLimitExceeded
    );
}

#[test]
fn normalization_keeps_constant_and_zero_polynomials_canonical() {
    for (key, actual) in [
        ("0", "(x^2 - x^2) * (x+3)"),
        ("1", "(x+1)-x"),
        ("1/2", "((x+1)-x)/2"),
        ("0", "((x+1)-x)^3 - 1"),
        ("x^2+3", "(x+1)-x + x^2 + 2"),
    ] {
        assert_eq!(
            verify(key, actual).equivalent(),
            Some(true),
            "{key} vs {actual}"
        );
    }
    assert_eq!(verify("0", "(x+1)-x").equivalent(), Some(false));
    assert_eq!(verify("1", "1/(x-x)").status, Status::Inconclusive);
    let functions = Verifier::with_rubric(
        Config::default(),
        verimath::Rubric {
            answer_type: Some("rational_function"),
            ..verimath::Rubric::default()
        },
    )
    .unwrap();
    for (key, answer, same) in [
        ("1", "(x+1-x)/(x+1-x)", true),
        ("x+1", "(x^2-1)/(x-1)", false),
        ("x+1, x!=1", "(x^2-1)/(x-1)", true),
    ] {
        assert_eq!(functions.verify(key, answer).equivalent(), Some(same));
    }
}

#[test]
fn box_boundaries_still_reject_operators_and_qualified_claims() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        v.verify("2", r"**Answer:** \boxed{2}").equivalent(),
        Some(true)
    );
    let fields = "Final answer:\n\\[\n\\boxed{a=1},\\boxed{b=2}\u{2002}\n\\]\u{2002}";
    assert_eq!(v.verify("a=1,b=2", fields).equivalent(), Some(true));
    for prefix in [
        "2−",
        "2±",
        "x ⩾ ",
        "x ∀ ",
        "x ⋿ ",
        "x ∈ ",
        "\\macro ",
        "sin ",
        "π ",
        "x in ",
        "My GUESS is ",
        "Do NOT submit ",
    ] {
        let actual = format!("{prefix}\\boxed{{2}}");
        assert_eq!(v.verify("2", &actual).equivalent(), None, "{actual}");
    }
    assert_eq!(
        v.verify("3", r"The answer is \boxed{2}").equivalent(),
        Some(false)
    );
}

#[test]
fn declared_plane_comparison_preserves_exceptional_real_zero_sets() {
    let v = Verifier::with_variables(Config::default(), "x,y").unwrap();
    for (first, second, expected) in [
        ("x^2+y^2=1", "x^2+y^2=2", Some(false)),
        ("x^2+2*x*y+y^2=0", "x+y=0", Some(true)),
        ("(x+y-2)^2=1", "x+y=1", Some(false)),
        ("x^2=y^2", "(x-y)*(y+x)=0", Some(true)),
        ("x^2=y^2", "x^2=1", Some(false)),
        ("(2*x+y-1)^2=0", "y=1-2*x", Some(true)),
        ("0=(3*y+1)^2", "3*y=-1", Some(true)),
        ("y^2=0", "x=0", Some(false)),
        ("x^2+2*y^2=0", "(x-y)^2+x^2=0", Some(true)),
        ("x^2+2*y^2=0", "(x-y)^2+(x-1)^2=0", Some(false)),
        ("x^2+2*y^2=0", "x^2+y^2=-1", Some(false)),
        ("x^2+2*y^2=-1", "0=1", Some(true)),
        ("y^2=-1", "(x-y)^2=-2", Some(true)),
        ("x^2=-1", "0=0", Some(false)),
        ("x^2+y^2=1", "(x^2+y^2-1)^2=0", None),
        ("x=y", "x/y=1", None),
    ] {
        for (key, answer) in [(first, second), (second, first)] {
            assert_eq!(
                v.verify(key, answer).equivalent(),
                expected,
                "{key} vs {answer}"
            );
        }
    }
    let tight = Verifier::with_variables(
        Config {
            limits: Limits {
                bits: 12,
                ..Limits::default()
            },
            ..Config::default()
        },
        "x,y",
    )
    .unwrap();
    let result = tight.verify("255*x^2+255*y^2=1", "x^2+y^2=1");
    assert_eq!(result.status, Status::ResourceLimitExceeded);
    assert_eq!(result.side, Some("comparison"));
}
