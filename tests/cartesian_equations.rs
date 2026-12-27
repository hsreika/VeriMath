use verimath::{Config, Extraction, Limits, Status, Verifier};

#[test]
fn polynomial_graph_and_implicit_equation_agree_in_both_directions() {
    let grade = Verifier::default();
    for (graph, equation) in [
        ("y=x", "x-y=0"),
        ("y=2x+3", "2y-4x=6"),
        ("y=-2x-3", "6x+3y=-9"),
        ("y=x^2+1", "x^2-y=-1"),
        ("y=(x-2)^2", "y+4x=x^2+4"),
        ("y=2x^3-1/3", "6x^3-3y=1"),
        ("y=x^8-2x^4", "2x^8-4x^4-2y=0"),
        ("y=x/2", "3y=3x/2"),
    ] {
        assert_eq!(grade.verify(graph, equation).equivalent(), Some(true));
        assert_eq!(grade.verify(equation, graph).equivalent(), Some(true));
        let a = grade.prepare(graph).unwrap();
        let b = grade.prepare(equation).unwrap();
        assert_eq!(a.compare(&b).equivalent(), Some(true));
        assert_eq!(b.compare(&a).equivalent(), Some(true));
    }
}

#[test]
fn automatic_graph_bridge_only_confirms_proportional_planar_polynomials() {
    let grade = Verifier::default();
    for equation in [
        "x^2-y=0",
        "x^2-y=2",
        "x^2+y=1",
        "x^2+3x-y=-1",
        "x^2-x*y=1",
        "(x^2+1-y)^2=0",
        "(x^2+1-y)*(x^2+1)=0",
        "x^2-y+1+z=0",
        "x^2-y+1+z-z=0",
        "x^2-y+1=0, x>0",
        "(x^2+1-y)/x=0",
        "f(x)=x^2+1",
        "a_n=n^2+1",
    ] {
        assert_eq!(
            grade.verify("y=x^2+1", equation).equivalent(),
            None,
            "{equation}"
        );
        assert_eq!(
            grade.verify(equation, "y=x^2+1").equivalent(),
            None,
            "{equation}"
        );
    }
    assert_eq!(
        grade.verify("y=x^2+1", "x^2-y+z=0").status,
        Status::UnsupportedExpression
    );
    let declared = Verifier::with_variables(Config::default(), "x,y").unwrap();
    assert_eq!(declared.verify("x+y=1", "y=1-x").equivalent(), Some(true));
    assert_eq!(declared.verify("x+y=1", "y=2-x").equivalent(), Some(false));
}

#[test]
fn graph_bridge_respects_extraction_and_limits() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        grade
            .verify("y=x-2", r"The equation of the line is \boxed{x-y=2}.")
            .equivalent(),
        Some(true)
    );
    assert_eq!(
        grade
            .verify("x-y=2", r"The equation of the line is \boxed{y=x-2}.")
            .equivalent(),
        Some(true)
    );
    for candidate in [
        r"For x>0, \boxed{y=x-2}",
        r"For x>0, \boxed{x-y=2}",
        r"The two answers are \boxed{y=x-2} and \boxed{x-y=2}",
        r"The equation of the circle is \boxed{y=x-2}",
        r"The equation of the line is \boxed{y=x-2}, where x>0",
    ] {
        assert_eq!(
            grade.verify("x-y=2", candidate).equivalent(),
            None,
            "{candidate}"
        );
    }
    let small = Verifier::new(Config {
        limits: Limits {
            degree: 2,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    assert_eq!(
        small.verify("y=x^3", "x^3-y=0").status,
        Status::ResourceLimitExceeded
    );
}

#[test]
fn explicit_line_checks_prior_standalone_equations_and_result_declarations() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    let key = "x-y=2";
    let tail = r"The equation of the line is \boxed{y=x-2}.";
    for prior in [
        "x-y=7.",
        r"\(x-y=7\).",
        r"The line equation is \(x-y=7\).",
        r"The final line is \(x-y=7\).",
        r"The sought line is \(x-y=7\).",
        r"The equation is \(x-y=7\).",
        r"The tangent is \(x-y=7\).",
        "The graph is y=x-7.",
        "The line equation is z=7.",
        "The line equation is:\n\n\\[\nz=7\n\\]",
        "The function graph is:\n\\(y=z+7\\).",
        "The equation is:\n\\[ x-y=7 \\]",
        "x-y=2=7.",
        "The given line is:\nThe final line is x-y=7.",
        "The graph is y=x-2=3.",
        "x=2.\nWe simplify the expression.",
        "We get x=7.",
        r"\(x-y=7\) is the line.",
        r"\[y-1=x-3 \implies y=x-7 \implies x-y=2\].",
        r"\[y-1=x-6 \implies y=x-2\].",
        r"\[y-1=x-3 \implies y=x-7\].",
        r"\[y-1=x-3 \implies\].",
        r"\[\implies y=x-2\].",
        r"\[y=x-3 \implies x-y=2\].",
        r"\[y=x-2 \implies x-y=3\].",
        r"\[y=x-2 \implies x-y=4 \implies x-y=2\].",
        "y=x-7.\nWe simplify.",
        "y=0.\nWe simplify.",
        r"\(y=x-7\).",
        r"\(x-y=7\) is the answer.",
        "x-y=4 but it is rounded.",
        "Our equation is x-y=9.",
        "Our line is x-y=9.",
        r"We get \(y=x-7\).",
        "We obtain y=x-7.",
        r"Thus, we get \(x-y=7\).",
        r"We simplify. The final line is \(x-y=7\).",
        "x-y=7.\n\nWe simplify the expression.",
        "x-y=2.\n\nx-y=7.\nThe calculation is complete.",
        "x-y=7.\n\nx-y=2.\nThe calculation is complete.",
        "\\[\nx-y=7\n\\]\nWe simplify the expression.",
        "\\[\nUnfinished display.\nx-y=7.\nThe calculation is complete.",
    ] {
        let text = format!("{prior}\n{tail}");
        assert_eq!(grade.verify(key, &text).equivalent(), None, "{text}");
    }
    for prior in [
        "x-y=2.",
        "2x-2y=4.\n\nx-y=2.\nThe calculation is complete.",
        r"The graph is \(y=x-2\).",
        r"Given the line \(x-y=7\).",
        "The given line is:\n\n\\[\nx-y=7\n\\]\nWe simplify the expression.",
        r"The original curve is \(y=x^2\).",
        r"The other line is \(x-y=7\).",
        "Evaluate at x=2.\nWe simplify the expression.",
        r"\[y-1=x-3 \implies y=x-2 \implies x-y=2\].",
        r"\[y=x-2 \implies x-y=2\].",
        "y=x-2.\nWe simplify.",
        r"\(y=x-2\).",
        "Thus, we get:\n\\[\n y - 1 = 1(x - 3) \\implies y = x - 2\n\\].",
    ] {
        let text = format!("{prior}\n{tail}");
        let result = grade.verify(key, &text);
        assert_eq!(result.equivalent(), Some(true), "{text}: {result:?}");
    }
    for prior in [
        "x>0.",
        "For x=2.",
        "The range is restricted.",
        "The ray is bounded.",
    ] {
        let text = format!("{prior}\n{tail}");
        assert_eq!(grade.verify(key, &text).equivalent(), None, "{text}");
    }
}

#[test]
fn earlier_line_claims_share_the_final_answer_token_budget() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        limits: Limits {
            tokens: 9,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    let text = "<think>π</think>\nx-y=2.\nThe equation of the line is \\boxed{y=x-2}.";
    let result = grade.verify("x-y=2", text);
    assert_eq!(result.status, Status::ResourceLimitExceeded);
    assert_eq!(result.side, Some("actual"));
    assert_eq!(result.offset, text.find("x-y=2"));
}

#[test]
fn a_stated_line_property_must_hold_in_both_representations() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (key, boxed) in [("y=x-2", "x-y=2"), ("x-y=2", "y=x-2")] {
        for fact in [
            "The slope is 1.",
            r"The slope is \(\frac{2}{2}\).",
            "The y-intercept is -2.",
            "The x-intercept is 2.",
            "The line passes through (3,1).",
            "The line goes through the point (2,0).",
        ] {
            let submitted = format!("{fact}\nThe equation of the line is \\boxed{{{boxed}}}");
            let r = grade.verify(key, &submitted);
            assert_eq!(r.equivalent(), Some(true), "{submitted} {r:?}");
        }
        for fact in [
            "The slope is -1.",
            "The slope is 1/0.",
            "The slope is 1.000000000001.",
            "The line has slope 2/3.",
            "The x-intercept is 0.",
            "The y-intercept is 7.",
            "The line passes through (1,3).",
            "The line contains the point (3,1,2).",
        ] {
            let submitted = format!("{fact}\nThe equation of the line is \\boxed{{{boxed}}}");
            assert_eq!(
                grade.verify(key, &submitted).equivalent(),
                None,
                "{submitted}"
            );
        }
    }
}

#[test]
fn all_line_claims_survive_prose_and_sentence_boundaries() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (key, boxed) in [("y=x-2", "x-y=2"), ("x-y=2", "y=x-2")] {
        let assess = |prior: &str, expected| {
            let submitted = format!(
                "<think>The slope is 8.</think>\n{prior}\nThe equation of the line is \\boxed{{{boxed}}}."
            );
            let result = grade.verify(key, &submitted);
            assert_eq!(result.equivalent(), expected, "{submitted}: {result:?}");
        };
        for prior in [
            "The slope is 8.\nWe simplify.",
            "We simplify.\n\nThe slope is 8.",
            "The slope is 4.\nThe y-intercept is -2.",
            "slope=7.\nWe simplify.",
            "The slope equals 2.",
            "Slope 7.",
            "We have slope 7.",
            "x-intercept=3.",
            "The intercept is 8.",
            "The slope is 1. The intercept is 0.",
            "The slope is 1.\nThe y-intercept is -2.\nThe slope is 9.",
            "The slope is 1. The y-intercept is -3.",
            "Thus, the slope is 8. We simplify.",
            "The line passes through (1,1).\nWe simplify.",
            "The slope is:\n8.",
            "The slope is:\n\\[\n8\n\\]\nWe simplify.",
            "**The slope is 8.**\nWe simplify.",
            "The slope is 1/0.\nThe x-intercept is 2.",
            "The slope is 8.\nWe simplify:\n\\[x-y=2\\]",
            "The slope is 1.\nThe line goes through (1,-1,2).",
            "The correct line is \\(x-y=7\\).",
            "The final equation is x-y=7.",
            "The line has equation x-y=7.",
            "The given point is (2,0).\nx-y=7.",
        ] {
            assess(prior, None);
        }
        for prior in [
            "The slope is 1.\nThe y-intercept is -2.",
            "Slope=1.\nx-intercept=2.",
            "The slope equals 1.",
            "The slope is 1. The x-intercept is 2.",
            "The line passes through (3,1).\nWe simplify.",
            "The slope is:\n1.",
            "The given line has slope 8.\nThe slope is 1.",
            "We simplify.\nThe slope is 1.0.\nThe line passes through (2,0).",
        ] {
            assess(prior, Some(true));
        }
        assess(&"The slope is 1.\n".repeat(16), Some(true));
        assess(&"The slope is 1.\n".repeat(17), None);
    }
}

#[test]
fn earlier_properties_and_displays_use_the_remaining_line_budget() {
    for (key, boxed) in [("y=x-2", "x-y=2"), ("x-y=2", "y=x-2")] {
        let grade = Verifier::new(Config {
            extraction: Extraction::Completion,
            limits: Limits {
                tokens: 6,
                ..Limits::default()
            },
            ..Config::default()
        })
        .unwrap();
        let text = format!(
            "<think>π</think>\nThe slope is 1.\nThe x-intercept is 2.\nThe equation of the line is \\boxed{{{boxed}}}."
        );
        let result = grade.verify(key, &text);
        assert_eq!(
            result.status,
            Status::ResourceLimitExceeded,
            "{text}: {result:?}"
        );
        assert_eq!(result.side, Some("actual"));
        assert_eq!(result.offset, text.find("2."));
    }
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        limits: Limits {
            tokens: 10,
            ..Limits::default()
        },
        ..Config::default()
    })
    .unwrap();
    let text =
        "The slope is 1.\nWe simplify:\n\\[x-y=2\\]\nThe equation of the line is \\boxed{x-y=2}.";
    let result = grade.verify("y=x-2", text);
    assert_eq!(result.status, Status::ResourceLimitExceeded, "{result:?}");
    assert_eq!(result.offset, text.find("1."));
}

#[test]
fn line_calculations_confirm_every_equality_and_the_named_axis() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (key, boxed) in [("y=-2x+4", "2x+y=4"), ("2x+y=4", "y=-2x+4")] {
        let assess = |prior: &str, expected| {
            let submitted = format!("{prior}\nThe equation of the line is \\boxed{{{boxed}}}.");
            let result = grade.verify(key, &submitted);
            assert_eq!(result.equivalent(), expected, "{submitted}: {result:?}");
        };
        for prior in [
            "The slope is:\n\\[\n-\\frac{1}{\\frac{1}{2}} = -2\n\\]\nWe simplify.",
            r"Thus, the x-intercept is the point \((2,0)\).",
            "The y-intercept is (0,4).",
            "The line has a slope of -2.",
            "Its slope is -2.",
            "The line crosses the y-axis at (0,4).",
            "The slope of the given line is 7.\nThis line passes through (1,2).",
            "- The slope is -2.",
        ] {
            assess(prior, Some(true));
        }
        for prior in [
            "The slope is 1=-2.",
            "The slope is -2=1=-2.",
            "The slope is -2=1/0.",
            "The x-intercept is (0,4).",
            "The x-intercept is (1,2).",
            "The y-intercept is the point (2,0).",
            "The y-intercept is (0,3).",
            "This line passes through (2,1).",
            "The line has a slope of 8.",
            "Its slope is -1.",
            "Therefore the slope is 8.",
            "- The slope is -1.",
            "The slope of the tangent line is 1.",
            "The line intersects the y-axis at (1,2).",
            "**The slope is** 8.",
            "The correct line is 2x+y=7.\nWe simplify:\n\\[2x+y=4\\]",
            "The required equation is 2x+y=7.",
            "So the line is 2x+y=7.",
            "\\(xy=2\\).",
            "\\(\\sin(x)=y\\).",
        ] {
            assess(prior, None);
        }
    }
}

#[test]
fn every_part_of_a_combined_point_and_slope_claim_is_checked() {
    let grade = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (key, boxed) in [("y=3x-3", "3x-y=3"), ("3x-y=3", "y=3x-3")] {
        for (prior, expected) in [
            (
                "The line passes through A(1,0) and has a slope of 3.",
                Some(true),
            ),
            ("The line passes through A(1,0) and has a slope of 4.", None),
            ("The line passes through A(1,2) and has a slope of 3.", None),
            ("The line passes through (1,0): 3(1)-3=0.", Some(true)),
            ("The line passes through (1,0): 3(2)-3=0.", None),
            ("The line passes through (1,2): 3(1)-3=0.", None),
            ("The line passes through (1,0): 0.1(6)=0.6.", None),
            ("The line passes through (1,0): 3/1(2)=6.", None),
            ("The line passes through (1,0): 3/-1(2)=-6.", None),
            ("The line passes through (1,0): 3/+1(2)=6.", None),
            ("The line passes through (1,0): 2^-1(2)=1.", None),
            ("The line passes through (1,0): 3/(-1)*2=-6.", Some(true)),
            (
                "The slope is 3, matching the derivative at x=1.",
                Some(true),
            ),
            ("The slope is 8, matching the derivative at x=1.", None),
            (
                "The slope is 3, matching the derivative at x=1, for x>1.",
                None,
            ),
            ("The slope is 3, confirming the equation 3x-y=2.", None),
            (
                "The slope is 3, confirming the equation 3x-y=3.",
                Some(true),
            ),
        ] {
            let text = format!("{prior}\nThe equation of the line is \\boxed{{{boxed}}}.");
            let r = grade.verify(key, &text);
            assert_eq!(r.equivalent(), expected, "{text}: {r:?}");
        }
    }
}

#[test]
fn qualification_cannot_be_hidden_by_a_valid_calculation() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (key, boxed) in [("x-y=2", "y=x-2"), ("y=x-2", "x-y=2")] {
        let grade = |prior: &str| {
            v.verify(key,&format!("{prior}\nWe simplify. The slope is 1.\nThe equation of the line is \\boxed{{{boxed}}}."))
        };
        for prior in [
            "Do not submit this.",
            "Don't use this.",
            "This is provisional.",
            "I retract my solution.",
            "I am unsure.",
            "Possibly.",
            "Ignore the following step.",
            "For x>0.",
            "Only a segment.",
            "The line is x-y=3 or x-y=2.",
            "m=7.",
        ] {
            let r = grade(prior);
            assert_eq!(r.equivalent(), None, "{prior}: {r:?}");
        }
        for prior in [
            "The slope is:\n\\[\n(2)/2=1\n\\]\nWe are done.",
            "The y-intercept is -2.",
        ] {
            let r = grade(prior);
            assert_eq!(r.equivalent(), Some(true), "{prior}: {r:?}");
        }
    }
}

#[test]
fn slope_symbols_require_a_declared_role_and_exact_consistency() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    let grade = |prior: &str| {
        v.verify(
            "x-y=2",
            &format!("{prior}\nThe equation of the line is \\boxed{{y=x-2}}."),
        )
    };
    for prior in [
        "Let the slope \\(m\\) be the tangent of the inclination.\n\\[\nm=\\tan(45^\\circ)=1\n\\]\nWe simplify.",
        "The slope \\(m\\) is 1.",
        "The slope is:\n\\[m=1\\]\nWe simplify.",
    ] {
        let result = grade(prior);
        assert_eq!(result.equivalent(), Some(true), "{prior}: {result:?}");
    }
    for prior in [
        "m=1.",
        "Let the slope \\(m\\) be given.\n\\[\nm=\\tan(45^\\circ)=2\n\\]\nWe simplify.",
        "The slope \\(m\\) is 2.",
        "The slope is:\n\\[m=2\\]\nWe simplify.",
        "The slope is 0.\nWe simplify.\nThe slope is 1.",
        "We simplify. Do not submit this.\nWe calculate.",
    ] {
        let result = grade(prior);
        assert_eq!(result.equivalent(), None, "{prior}: {result:?}");
    }
}

#[test]
fn a_minus_inside_a_property_or_equation_is_never_a_bullet() {
    let v = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for prior in [
        "The slope is:\n- 1.",
        "The slope is:\n\\[\n- 1\n\\]\nWe simplify.",
        "The slope is:\n#1.",
        "The slope is 1..",
        "The x-intercept is the point 2.",
        "**The slope** is 8.",
        "We conclude that the slope is 8.",
        "The slope is 1. But the slope is 8.",
        "- x-y=2.",
    ] {
        let text = format!("{prior}\nThe equation of the line is \\boxed{{y=x-2}}.");
        let r = v.verify("x-y=2", &text);
        assert_eq!(r.equivalent(), None, "{text}: {r:?}");
    }
    for prior in ["The slope is:\n- 1.", "- x-y=2.", "- The slope is -1."] {
        let text = format!("{prior}\nThe equation of the line is \\boxed{{y=-x-2}}.");
        let r = v.verify("x+y=-2", &text);
        assert_eq!(r.equivalent(), Some(true), "{text}: {r:?}");
    }
}

#[test]
fn a_bold_instruction_is_distinct_from_a_property_declaration() {
    let verifier = Verifier::new(Config {
        extraction: Extraction::Completion,
        ..Config::default()
    })
    .unwrap();
    for (prior, expected) in [
        (
            r"**Calculate the slope**: The slope \(m\) is given by \(\frac{\text{rise}}{\text{run}}=-6/3=-2\).",
            Some(true),
        ),
        (
            r"**Calculate the slope**: The slope \(m\) is given by \(\frac{\text{rise}}{\text{run}}=-6/0=-2\).",
            None,
        ),
        ("The slope is given by rise/run=8/4=-2.", None),
        ("The slope is given by run/rise=-2.", None),
        ("**The slope** is 8.", None),
        ("**Calculate the slope**: The slope is 8.", None),
        ("The slope is -2 and the point is (1,-1).", Some(true)),
        ("The slope is -2 and the point is (1,1).", None),
        ("The slope is 2 and the point is (1,-1).", None),
    ] {
        let text = format!("{prior}\nThe equation of the line is \\boxed{{y=-2x+1}}.");
        let outcome = verifier.verify("2x+y=1", &text);
        assert_eq!(outcome.equivalent(), expected, "{text}: {outcome:?}");
    }
}
