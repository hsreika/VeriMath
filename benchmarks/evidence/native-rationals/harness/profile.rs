use crate::{Config, Extraction, Verifier};
use std::{cell::RefCell, collections::HashMap, io::BufRead, time::Instant};
const LABELS: &[&str] = &LABELS_GO_HERE;
type Data = [(u64, u64); LABELS.len()];
thread_local! {
    static TOTAL:RefCell<Data>=const{RefCell::new([(0,0);LABELS.len()])};
}
pub(crate) struct Span(usize, Instant);
impl Span {
    pub fn new(i: usize) -> Self {
        Span(i, Instant::now())
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        let ns = self.1.elapsed().as_nanos() as u64;
        TOTAL.with_borrow_mut(|a| {
            a[self.0].0 += 1;
            a[self.0].1 += ns;
        });
    }
}
pub fn run() {
    let mut engines = HashMap::new();
    let mut cases = Vec::new();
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
        cases.push((v.clone(), key, ans, label.is_some()));
    }
    assert_eq!(cases.len(), 27553);
    let mut groups = [[[(0u64, 0u64); LABELS.len()]; 2]; 2];
    let mut elapsed = [[0u64; 2]; 2];
    let mut nums = [[0u64; 2]; 2];
    for round in 0..=7 {
        for (v, k, x, choice) in &cases {
            TOTAL.with_borrow_mut(|m| m.fill((0, 0)));
            let now = Instant::now();
            let result = v.verify(k, x);
            let dt = now.elapsed().as_nanos() as u64;
            if round == 0 {
                continue;
            }
            let g = usize::from(*choice);
            let h = usize::from(result.equivalent().is_some());
            elapsed[g][h] += dt;
            nums[g][h] += 1;
            TOTAL.with_borrow(|t| {
                for ((c, n), (cc, nn)) in groups[g][h].iter_mut().zip(t) {
                    *c += *cc;
                    *n += *nn
                }
            });
        }
    }
    println!("choice,decided,name,calls,ns");
    for g in 0..2 {
        for h in 0..2 {
            println!("{g},{h},verify,{},{}", nums[g][h], elapsed[g][h]);
            for (n, (count, ns)) in LABELS.iter().zip(groups[g][h]) {
                println!("{g},{h},{n},{count},{ns}");
            }
        }
    }
}
