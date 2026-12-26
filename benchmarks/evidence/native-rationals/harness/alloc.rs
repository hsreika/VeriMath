use crate::{Config, Extraction, Rubric, Status, Verifier};
use allocation_counter::measure;
use std::{collections::HashMap, hint::black_box, io::BufRead};
fn count(key: &str, n: u64, mut f: impl FnMut()) {
    let exec = || {
        measure(|| {
            f();
        })
    };
    let mut e = exec;
    let first = e();
    for _ in 0..4 {
        assert_eq!(first, e());
    }
    println!(
        "{key},{n},{},{},{}",
        first.count_total, first.bytes_total, first.bytes_max
    );
}
pub fn run() {
    let cfg = Config {
        workers: 1,
        cache_size: 0,
        ..Config::default()
    };
    let normal = Verifier::new(cfg.clone()).unwrap();
    let xy = Verifier::with_variables(cfg.clone(), "x,y").unwrap();
    let rational = Verifier::with_rubric(
        cfg.clone(),
        Rubric {
            answer_type: Some("rational_function"),
            ..Rubric::default()
        },
    )
    .unwrap();
    let matrix = Verifier::with_rubric(
        cfg.clone(),
        Rubric {
            answer_type: Some("matrix"),
            ..Rubric::default()
        },
    )
    .unwrap();
    println!("fixture,n,allocations,bytes,peak_bytes");
    for (name, v, k, x) in [
        ("integer", &normal, "731", "731"),
        ("fraction", &normal, "1/2", "0.5"),
        ("decimal", &normal, "123.125", "985/8"),
        ("degree16", &normal, "(x+1)^16", "(1+x)^16"),
        ("sparse", &normal, "(x^8+1)^4", "(1+x^8)^4"),
        ("multi", &xy, "(x+2*y)^6", "(2*y+x)^6"),
        ("derivative", &xy, "diff(x/(x+y),x)", "y/(x+y)^2"),
        ("integral", &xy, "integrate(x*y,x,-1,2)", "3*y/2"),
        ("rational", &rational, "(x^2-1)/(x-1)", "x+1, x!=1"),
        ("absolute", &normal, "|2*x-1|<=3", "-1<=x<=2"),
        (
            "matrix",
            &matrix,
            r"\begin{pmatrix}1&2\\3&4\end{pmatrix}*\begin{pmatrix}2&1\\1&2\end{pmatrix}",
            r"\begin{pmatrix}4&5\\10&11\end{pmatrix}",
        ),
        ("large", &normal, "(2^220+1)/3", "(2^220+1)/3"),
    ] {
        let verdict = v.verify(k, x);
        assert_eq!(verdict.status, Status::Equivalent, "{name} {verdict:?}");
        count(name, 1, || {
            black_box(v.verify(k, x));
        });
        let prepared = v.prepare(k).unwrap();
        count(&format!("{name}.prepared"), 1, || {
            black_box(prepared.verify(x));
        });
        let candidate = v.prepare(x).unwrap();
        count(&format!("{name}.both"), 1, || {
            black_box(prepared.compare(&candidate));
        });
    }
    for kind in [
        "fraction", "integer", "cross", "wide", "largeint", "large", "mixed",
    ] {
        let n = nvals(kind);
        let xs: Vec<_> = (0..n as i64).map(|i| operands(kind, i)).collect();
        for op in ["add", "sub", "mul", "div", "cmp", "normalize"] {
            if op == "normalize" && !matches!(kind, "fraction" | "wide") {
                continue;
            }
            count(&format!("arith.{kind}.{op}"), n as u64, || {
                black_box(compute(kind, op, &xs, 1, false));
            });
        }
    }
    let Some(sample) = std::env::args_os().nth(1) else {
        return;
    };
    let mut engines = HashMap::new();
    let mut cases = Vec::new();
    for line in std::io::BufReader::new(std::fs::File::open(sample).unwrap()).lines() {
        let (label, key, ans, _, _, _): (
            Option<String>,
            String,
            String,
            serde::de::IgnoredAny,
            serde::de::IgnoredAny,
            serde::de::IgnoredAny,
        ) = serde_json::from_str(&line.unwrap()).unwrap();
        let cfg = Config {
            extraction: Extraction::Completion,
            workers: 1,
            ..Config::default()
        };
        let v = engines.entry(label.clone()).or_insert_with(|| {
            match &label {
                Some(l) => Verifier::with_choices(cfg, l),
                None => Verifier::new(cfg),
            }
            .unwrap()
        });
        cases.push((v.clone(), key, ans));
    }
    assert_eq!(cases.len(), 27553);
    for (v, k, x) in &cases {
        black_box(v.verify(k, x));
    }
    count("openr1", cases.len() as u64, || {
        for (v, k, x) in &cases {
            black_box(v.verify(k, x));
        }
    });
}
