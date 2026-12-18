#![no_main]
use libfuzzer_sys::fuzz_target;
use std::sync::OnceLock;
use verimath::{AnswerType, Config, Extraction, Status, Verifier};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    static ENGINES: OnceLock<(Verifier, Verifier, Verifier, Verifier, Verifier)> = OnceLock::new();
    let (strict, completion, choices, final_line, gsm8k) = ENGINES.get_or_init(|| {
        let config = Config {
            cache_size: 0,
            ..Config::default()
        };
        let strict = Verifier::new(config.clone()).unwrap();
        let final_line = Verifier::new(Config {
            extraction: Extraction::FinalLine,
            ..config.clone()
        })
        .unwrap();
        let gsm8k = Verifier::new(Config {
            extraction: Extraction::Gsm8k,
            ..config.clone()
        })
        .unwrap();
        let completion = Config {
            extraction: Extraction::Completion,
            ..config
        };
        (
            strict,
            Verifier::new(completion.clone()).unwrap(),
            Verifier::with_choices(completion, "AB").unwrap(),
            final_line,
            gsm8k,
        )
    });
    static AREA: OnceLock<Verifier> = OnceLock::new();
    let area = AREA.get_or_init(|| {
        let config = Config {
            extraction: Extraction::Completion,
            cache_size: 0,
            ..Config::default()
        };
        Verifier::with_unit(config, "cm²", None, true).unwrap()
    });
    for grader in [completion, final_line, gsm8k, area] {
        let result = grader.verify("1", s);
        if let Some(offset) = result.offset {
            assert_eq!(result.side, Some("actual"));
            assert!(s.is_char_boundary(offset));
        }
        assert!(result.explain(Some("1"), Some(s)).len() < 1024);
    }
    if s.starts_with('G') && s.len() <= 2048 {
        let duplicate = format!("{s}\nA: 1\n#### 1");
        assert!(gsm8k.verify("1", &duplicate).equivalent().is_none());
    }
    if s.starts_with('F') && s.len() <= 2048 {
        let duplicate = format!("{s}\nFinal answer: 2\nFinal answer: 1");
        assert!(final_line.verify("1", &duplicate).equivalent().is_none());
    }
    if let (Some(a), Some(b)) = (
        choices.verify("A", s).equivalent(),
        choices.verify("B", s).equivalent(),
    ) {
        assert_ne!(
            a, b,
            "a single selection from AB must match exactly one label"
        );
    }
    if let Ok(prepared) = strict.prepare(s) {
        let result = prepared.verify(s);
        assert!(matches!(
            result.status,
            Status::Equivalent | Status::Timeout
        ));
    }
    if let [b'W', lo, hi, ..] = data {
        let (lo, hi) = ((*lo).min(*hi), (*lo).max(*hi));
        let expected = format!("x in [{lo},{hi}]");
        let candidate = format!("x in ({lo},{hi}]");
        let (verdict, witness) = strict.inspect(&expected, &candidate);
        if verdict.status != Status::Timeout {
            assert_eq!(verdict.equivalent(), Some(false));
            if let Some(w) = witness {
                assert_eq!(w.value, lo.to_string());
                assert!(w.in_expected && !w.in_actual);
            }
        }
    }
    if let [b'%', n, spacing, ..] = data {
        static RATIO: OnceLock<Verifier> = OnceLock::new();
        let ratio = RATIO
            .get_or_init(|| Verifier::with_unit(Config::default(), "ratio", None, false).unwrap());
        let sign = ["%", r"\%", "％", " percent"][usize::from(*spacing) % 4];
        let candidate = format!(r"\boxed{{{n}{sign}}}");
        for (numerator, expected) in [(u16::from(*n), true), (u16::from(*n) + 1, false)] {
            let verdict = ratio.verify(&format!("{numerator}/100"), &candidate);
            if verdict.status != Status::Timeout {
                assert_eq!(verdict.equivalent(), Some(expected));
            }
        }
    }
    if let [b'G', n, d, ..] = data {
        static ANGLE: OnceLock<Verifier> = OnceLock::new();
        let grade = ANGLE
            .get_or_init(|| Verifier::with_unit(Config::default(), "deg", None, true).unwrap());
        let degrees = i32::from(*n as i8);
        let denom = i32::from(*d) + 1;
        let key = format!("{degrees}/{denom}");
        for (value, equal) in [(degrees, true), (degrees + 1, false)] {
            let radians = format!("({value}*pi/{}) rad", 180 * denom);
            let result = grade.verify(&key, &radians);
            if result.status != Status::Timeout {
                assert_eq!(result.equivalent(), Some(equal));
            }
        }
    }
    static DURATION: OnceLock<Verifier> = OnceLock::new();
    let duration = DURATION.get_or_init(|| {
        Verifier::with_unit(
            Config {
                cache_size: 0,
                ..Config::default()
            },
            "s",
            None,
            true,
        )
        .unwrap()
    });
    let outcome = duration.verify("60", s);
    if let Some(offset) = outcome.offset {
        assert!(s.is_char_boundary(offset));
    }
    if let [b'U', n, ..] = data {
        let key = (u32::from(*n) * 60).to_string();
        for (unit, correct) in [("min", true), ("kg", false)] {
            let result = duration.verify(&key, &format!("{n} {unit}"));
            if result.status != Status::Timeout {
                assert_eq!(result.equivalent(), Some(correct));
            }
        }
    }
    static MIXED_DURATION: OnceLock<Verifier> = OnceLock::new();
    let mixed_duration = MIXED_DURATION.get_or_init(|| {
        Verifier::with_mixed_number(Config::default(), Some("h"), None, true).unwrap()
    });
    if let Some(offset) = mixed_duration.verify("1 1/2", s).offset {
        assert!(s.is_char_boundary(offset));
    }
    static NUMERIC: OnceLock<Verifier> = OnceLock::new();
    let numeric = NUMERIC
        .get_or_init(|| Verifier::with_absolute_tolerance(Config::default(), "0.01").unwrap());
    let _ = numeric.verify("0", s);
    if let [b'T', a, b, ..] = data {
        let reference = format!("{a}/100");
        let submission = format!("{b}/100");
        let result = numeric.verify(&reference, &submission);
        if result.status != Status::Timeout {
            assert_eq!(result.equivalent(), Some(a.abs_diff(*b) <= 1));
        }
    }
    static TYPED: OnceLock<[Verifier; 5]> = OnceLock::new();
    let [point, set, interval, ratio, mixed] = TYPED.get_or_init(|| {
        [
            AnswerType::Tuple,
            AnswerType::Set,
            AnswerType::Interval,
            AnswerType::Ratio,
            AnswerType::MixedNumber,
        ]
        .map(|kind| {
            Verifier::with_answer_type(
                Config {
                    cache_size: 0,
                    ..Config::default()
                },
                'x',
                kind,
            )
            .unwrap()
        })
    });
    for (grader, reference) in [
        (point, "(0,1)"),
        (set, "{0,1}"),
        (interval, "(0,1)"),
        (ratio, "0:2:3"),
        (mixed, "-1 1/2"),
    ] {
        let _ = grader.verify(reference, s);
    }
    if let [b'C', a, b, ..] = data {
        let pair = point.verify(&format!("({a},{b})"), &format!("({b},{a})"));
        let permuted = set.verify(&format!("{{{a},{b}}}"), &format!("{{{b},{a},{a}}}"));
        if pair.status != Status::Timeout {
            assert_eq!(pair.equivalent(), Some(a == b));
        }
        if permuted.status != Status::Timeout {
            assert_eq!(permuted.equivalent(), Some(true));
        }
    }
    // A nonzero scaling preserves an affine equation. Shifting the constant
    // changes the set because the coefficient of y never vanishes.
    if let [b'Q', a, b, k, ..] = data {
        static PLANE: OnceLock<Verifier> = OnceLock::new();
        let v = PLANE.get_or_init(|| Verifier::with_variables(Config::default(), "x,y").unwrap());
        let (a, b, k) = (u32::from(*a), u32::from(*b), u32::from(*k) + 1);
        let key = format!("{a}*x+y={b}");
        for delta in [0, 1] {
            let text = format!("{}={}*x+{k}*y", b * k + delta, a * k);
            let verdict = v.verify(&key, &text);
            if verdict.status != Status::Timeout {
                assert_eq!(verdict.equivalent(), Some(delta == 0));
            }
        }
    }
    // An integer square root brackets sqrt(n) within one unit of its floor.
    if let [b'B', hi, lo, ..] = data {
        static TOLERANCE: OnceLock<Verifier> = OnceLock::new();
        let v = TOLERANCE
            .get_or_init(|| Verifier::with_absolute_tolerance(Config::default(), "1").unwrap());
        let n = u32::from(u16::from_be_bytes([*hi, *lo]));
        let base = n.isqrt();
        let candidate = format!("sqrt({n})-pi");
        for (center, expected) in [(base, true), (base + 2, false)] {
            let verdict = v.verify(&format!("{center}-pi"), &candidate);
            if verdict.status != Status::Timeout {
                assert_eq!(verdict.equivalent(), Some(expected));
            }
        }
    }
    // The difference of squares holds exactly, even with a pi coefficient.
    if let [b'P', a, b, ..] = data {
        let (a, b) = (u32::from(*a), u32::from(*b));
        let product = format!("({a}+{b}pi)*({a}-{b}pi)");
        let expanded = format!("{}-{}*pi^2", a * a, b * b);
        for (candidate, expected) in [(&expanded, true), (&format!("{expanded}+1"), false)] {
            let verdict = strict.verify(&product, candidate);
            if verdict.status != Status::Timeout {
                assert_eq!(verdict.equivalent(), Some(expected));
            }
        }
    }
    // Positive real roots obey sqrt(n*k²) = k*sqrt(n), including zero.
    if let [b'R', n, k, ..] = data {
        let (n, k) = (u32::from(*n), u32::from(*k));
        let root = format!("sqrt({})", n * k * k);
        let scaled = format!("{k}*sqrt({n})");
        let equivalent = strict.verify(&root, &scaled);
        let perturbed = strict.verify(&root, &format!("{scaled}+1"));
        assert!(matches!(
            equivalent.status,
            Status::Equivalent | Status::Timeout
        ));
        assert!(matches!(
            perturbed.status,
            Status::NotEquivalent | Status::Timeout
        ));
    }
});
