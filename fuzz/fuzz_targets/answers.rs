#![no_main]
use libfuzzer_sys::fuzz_target;
use std::sync::OnceLock;
use verimath::{Config, Extraction, Status, Verifier};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    static ENGINES: OnceLock<(Verifier, Verifier, Verifier)> = OnceLock::new();
    let (strict, completion, choices) = ENGINES.get_or_init(|| {
        let config = Config {
            cache_size: 0,
            ..Config::default()
        };
        let strict = Verifier::new(config.clone()).unwrap();
        let completion = Config {
            extraction: Extraction::Completion,
            ..config
        };
        (
            strict,
            Verifier::new(completion.clone()).unwrap(),
            Verifier::with_choices(completion, "AB").unwrap(),
        )
    });
    let _ = completion.verify("1", s);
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
