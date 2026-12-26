use crate::rational::Q;
use crate::{Config, Extraction, Verifier};
use std::{
    collections::HashMap,
    io::BufRead,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static COUNTS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
pub(super) fn measure(op: usize, lhs: &Q, rhs: &Q, value: Q) -> Q {
    let has_big = !lhs.is_inline() || !rhs.is_inline();
    let output_big = !value.is_inline();
    COUNTS[4 * op + 2 * (has_big as usize) + output_big as usize].fetch_add(1, Relaxed);
    value
}

pub fn run() {
    let mut engines = HashMap::new();
    let mut n = 0;
    let mut decided = 0;
    for line in
        std::io::BufReader::new(std::fs::File::open(std::env::args().nth(1).unwrap()).unwrap())
            .lines()
    {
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
        let r = v.verify(&key, &ans);
        n += 1;
        decided += usize::from(r.equivalent().is_some());
    }
    assert_eq!(n, 27553);
    eprintln!("total {n} decided {decided}");
    println!("op,small_small,small_big,big_small,big_big");
    for (i, op) in ["add", "sub", "mul", "div"].iter().enumerate() {
        print!("{op}");
        for j in 0..4 {
            print!(",{}", COUNTS[4 * i + j].load(Relaxed));
        }
        println!();
    }
}
