use verimath::{AnswerType, Config, Extraction, Limits, Status, Verifier};

fn completion(config: Config, variable: char) -> Verifier {
    Verifier::with_answer_type(
        Config {
            extraction: Extraction::Completion,
            ..config
        },
        variable,
        AnswerType::Auto,
    )
    .unwrap()
}

#[test]
fn standalone_explicit_range_headings() {
    let grade = completion(Config::default(), 'x');
    for candidate in [
        r"The range of real values for \(k\) is \(\boxed{(2,\infty)}\).",
        r"The range of real values of \(k\) is \(\boxed{(2,\infty)}\).",
        r"The range of real number \(k\) is \(\boxed{(2,\infty)}\).",
        r"The range of values for the real number \(k\) is \(\boxed{(2,\infty)}\).",
        r"The range of \(k\) is \(\boxed{(2,\infty)}\).",
        r"The range of real values for $k$ is \(\boxed{(2,\infty)}\).",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), Some(true), "{candidate}: {result:?}");
    }
    for candidate in [
        r"The range of real values for \(k\) might be \(\boxed{(2,\infty)}\).",
        r"The range of real values for \(k,l\) is \(\boxed{(2,\infty)}\).",
        r"For k>2, the range of real values for \(k\) is \(\boxed{(2,\infty)}\).",
        "Earlier restriction: k>3.\nThe range of real values for \\(k\\) is \\(\\boxed{(2,\\infty)}\\).",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), None, "{candidate}: {result:?}");
    }
    // The same type policy still applies independently to the reference.
    assert_eq!(
        grade
            .verify(
                "x>2",
                r"The range of real values for \(x\) is \(\boxed{(2,\infty)}\)."
            )
            .equivalent(),
        None
    );
    assert_eq!(
        grade
            .verify(
                "(3,inf)",
                r"The range of real values for \(x\) is \(\boxed{(2,\infty)}\)."
            )
            .equivalent(),
        None
    );
}

#[test]
fn repeated_explicit_range_claims_have_the_same_role_scope_and_value() {
    let grade = completion(Config::default(), 'x');
    for candidate in [
        "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x\\in(2,\\infty)\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\).\n\\[\\boxed{(2,\\infty)}\\]",
        "The solution set is \\((2,\\infty)\\).\nThus, the solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\).\nThe solution to the inequality is \\(x\\in(2,\\infty)\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is:\n\\[\nx>2\n\\]\nThe solution set is:\n\\[\\boxed{(2,\\infty)}\\]",
        "The range of real values for \\(k\\) is \\(k>2\\).\nThe range of real values for \\(k\\) is \\boxed{(2,\\infty)}",
        "The range of \\(k\\) is \\((2,\\infty)\\).\nThe range of real values for \\(k\\) is \\boxed{(2,\\infty)}",
        "The domain is \\(x>2\\).\nThe domain of the function is \\boxed{(2,\\infty)}",
        "The interval is \\(x\\in(2,\\infty)\\).\nThe interval is \\boxed{(2,\\infty)}",
        "<think>Other calculations.</think>\nThe solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), Some(true), "{candidate}: {result:?}");
    }
    let grade = completion(Config::default(), 't');
    let result = grade.verify(
        "(2,inf)",
        "The solution set is \\(t>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
    );
    assert_eq!(result.equivalent(), Some(true), "{result:?}");
    let result = grade.verify(
        "(2,inf)",
        "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
    );
    assert_eq!(result.equivalent(), None);
}

#[test]
fn repeated_claims_do_not_discard_other_roles_variables_or_restrictions() {
    let grade = completion(Config::default(), 'x');
    for candidate in [
        "The solution set is \\(x>1\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>=2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x\\in[2,\\infty)\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(y>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\).\nThe solution set is \\(x>3\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The range of \\(k\\) is \\(k>2\\).\nThe range of \\(t\\) is \\boxed{(2,\\infty)}",
        "The range of \\(k\\) is \\(t>2\\).\nThe range of \\(k\\) is \\boxed{(2,\\infty)}",
        "The domain is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The range of \\(x\\) is \\(x>2\\).\nThe range is \\boxed{(2,\\infty)}",
        "The solution set is \\(x^2>4\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "For x<5.\nThe solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set might be \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\) if x is an integer.\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)} if y>0",
        "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}\n\\boxed{(2,\\infty)}",
        "Part (a): The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "Answer: \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is:\n\\[\nx>2\nx<5\n\\]\nThe solution set is \\boxed{(2,\\infty)}",
        "The solution set is \\(x>2\\).\nFinal answer: \\boxed{(2,\\infty)}",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), None, "{candidate}: {result:?}");
    }

    let result = grade.verify(
        "(-inf,inf)",
        "The solution set is \\((1)<2\\).\nThe solution set is \\boxed{(-\\infty,\\infty)}",
    );
    assert_eq!(result.equivalent(), None, "{result:?}");
    let candidate = "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}";
    assert_eq!(grade.verify("x>2", candidate).equivalent(), None);
    assert_eq!(grade.verify("(3,inf)", candidate).equivalent(), None);
}

#[test]
fn repeated_range_claims_share_limits_and_original_offsets() {
    let candidate = "The solution set is \\(x>2\\).\nThe solution set is \\boxed{(2,\\infty)}";
    let grade = completion(
        Config {
            limits: Limits {
                tokens: 5,
                ..Limits::default()
            },
            ..Config::default()
        },
        'x',
    );
    let r = grade.verify("(2,inf)", candidate);
    assert_eq!(r.status, Status::ResourceLimitExceeded, "{r:?}");
    assert_eq!(r.side, Some("actual"));
    assert_eq!(r.offset, candidate.find("x>2"));
    let grade = completion(Config::default(), 'x');
    let candidate = "<think>Déjà.</think>\nThe solution set is \\(x>1\\).\nThe solution set is \\boxed{(2,\\infty)}";
    let r = grade.verify("(2,inf)", candidate);
    assert_eq!(r.equivalent(), None);
    assert_eq!(r.side, Some("actual"));
    assert_eq!(r.offset, candidate.find("(2,"));
}

#[test]
fn standalone_prior_solved_bound_must_match_the_explicit_final_range() {
    let grade = completion(Config::default(), 'x');
    for candidate in [
        "x>2.\nThe range is \\boxed{(2,\\infty)}",
        "2<x.\nThe range is \\boxed{(2,\\infty)}",
        "\\(x>2\\).\nThe range is \\boxed{(2,\\infty)}",
        "\\[\nx>2\n\\]\nThe range is \\boxed{(2,\\infty)}",
        "We simplify the expression.\nThe range is \\boxed{(2,\\infty)}",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), Some(true), "{candidate}: {result:?}");
    }
    for candidate in [
        "x>1.\nThe range is \\boxed{(2,\\infty)}",
        "x>=2.\nThe range is \\boxed{(2,\\infty)}",
        "2>x.\nThe interval is \\boxed{(2,\\infty)}",
        "\\(x>1\\).\nThe solution set is \\boxed{(2,\\infty)}",
        "\\[\nx>1\n\\]\nThe domain is \\boxed{(2,\\infty)}",
        "1<x<3.\nThe range is \\boxed{(2,\\infty)}",
        "k>1.\nThe range of \\(k\\) is \\boxed{(2,\\infty)}",
    ] {
        let result = grade.verify("(2,inf)", candidate);
        assert_eq!(result.equivalent(), None, "{candidate}: {result:?}");
        assert_eq!(
            result.message, "the preceding solved bound and boxed range differ",
            "{candidate}: {result:?}"
        );
    }
    let same = "x>\\sqrt{2}.\nThe range is \\boxed{(\\sqrt{2},\\infty)}";
    assert_eq!(
        grade.verify(r"(\sqrt{2},\infty)", same).equivalent(),
        Some(true)
    );
    let different = "x>=\\sqrt{2}.\nThe range is \\boxed{(\\sqrt{2},\\infty)}";
    assert_eq!(
        grade.verify(r"(\sqrt{2},\infty)", different).equivalent(),
        None
    );

    let limited = completion(
        Config {
            limits: Limits {
                tokens: 5,
                ..Limits::default()
            },
            ..Config::default()
        },
        'x',
    );
    let result = limited.verify("(2,inf)", "x>2.\nThe range is \\boxed{(2,\\infty)}");
    assert_eq!(result.status, Status::ResourceLimitExceeded);
}

#[test]
fn every_visible_solved_bound_on_the_subject_needs_to_agree() {
    let grade = completion(Config::default(), 'x');
    let final_line = r"The range is \boxed{(2,\infty)}";
    for prior in [
        "We simplify.\nx>1.",
        "x>2.\nx>1.",
        "x>1.\nx>2.",
        "We have \\(x>1\\).\nx>2.",
        "2<x.\nWe have \\(x\\geq 2\\).",
        "2<x.\n\\[\nx<3\n\\]",
        "Thus, we find x>2.\n\\(x>1/(1-1)\\).",
    ] {
        let candidate = format!("{prior}\n{final_line}");
        for key in ["(2,inf)", "(1,inf)"] {
            let result = grade.verify(key, &candidate);
            assert_eq!(result.equivalent(), None, "{candidate}: {result:?}");
        }
    }
    let good = format!("We simplify.\n2<x.\nWe have \\(x>4/2\\).\n{final_line}");
    assert_eq!(grade.verify("(2,inf)", &good).equivalent(), Some(true));

    let bad = format!(
        "<think>Other work.</think>\nWe simplify.\nx>2.\nWe obtain \\(x≥2\\).\n{final_line}"
    );
    let result = grade.verify("(2,inf)", &bad);
    assert_eq!(result.status, Status::Inconclusive);
    assert_eq!(result.side, Some("actual"));
    assert_eq!(result.offset, bad.find("x≥2"));
    for prior in [
        "x>2.\n".repeat(9),
        format!("x>2{}.\n", " ".repeat(512) + "+0"),
    ] {
        let candidate = prior + final_line;
        assert_eq!(grade.verify("(2,inf)", &candidate).equivalent(), None);
    }
}

#[test]
fn only_explicit_premises_can_be_strict_supersets() {
    let grade = completion(Config::default(), 'x');
    let check = |line: &str| {
        let candidate = format!("{line}\nThe range is \\boxed{{(2,\\infty)}}.");
        grade.verify("(2,inf)", &candidate).equivalent()
    };
    for line in [
        r"Since \(x>0\), we can divide.",
        r"With \(x>=2\), the denominator is positive.",
        r"We have positivity, implying \(1<x\).",
        r"2x>4 \implies x>2.",
        r"We rearrange.",
    ] {
        assert_eq!(check(line), Some(true), "{line}");
    }
    for line in [
        r"Earlier restriction: x>0.",
        r"Earlier restriction: 3 < \(x\).",
        r"**3 ≥ x**.",
        r"Since \(x>3\), we can divide.",
        r"Since \(x<5\), we work on the left.",
        r"Since \(x≠3\), we can divide.",
        r"Since \(x\ne 3\), we can divide.",
        r"With \(x>0\) and \(x>3\), we proceed.",
        r"Since \(x>3\) and \(x>0\), we proceed.",
        r"2x>6 \implies x>3.",
        r"x>3 \implies x>2.",
        r"x>0.",
    ] {
        assert_eq!(check(line), None, "{line}");
    }
}
