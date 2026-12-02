use allocation_counter::measure;
use verimath::{Config, Status, Verdict, Verifier};

fn sample(fixture: &str, mode: &str, grade: impl Fn() -> Verdict) {
    let run = || {
        measure(|| {
            assert_eq!(grade().status, Status::Equivalent);
        })
    };
    let first = run();
    for _ in 0..7 {
        assert_eq!(run(), first, "unstable allocation counts: {fixture}/{mode}");
    }
    println!(
        "{fixture},{mode},{},{},{}",
        first.count_total, first.bytes_total, first.bytes_max
    );
}

fn main() {
    let verifier = Verifier::new(Config {
        cache_size: 0,
        ..Config::default()
    })
    .unwrap();
    println!("fixture,mode,allocations,total_bytes,peak_live_bytes");
    for (fixture, expected, actual) in [
        ("fraction", "1/2", "0.5"),
        ("degree_16", "(x+1)^16", "(1+x)^16"),
        ("absolute", "|2*x-1| <= 3", "-1 <= x <= 2"),
    ] {
        let reference = verifier.prepare(expected).unwrap();
        let candidate = verifier.prepare(actual).unwrap();
        sample(fixture, "uncached", || verifier.verify(expected, actual));
        sample(fixture, "prepared_reference", || reference.verify(actual));
        sample(fixture, "both_prepared", || reference.compare(&candidate));
    }
}
