#![no_main]
use libfuzzer_sys::fuzz_target;
use std::sync::OnceLock;
use verimath::{Config, Extraction, Status, Verifier};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    static ENGINES: OnceLock<(Verifier, Verifier)> = OnceLock::new();
    let (strict, completion) = ENGINES.get_or_init(|| {
        let config = Config {
            cache_size: 0,
            ..Config::default()
        };
        (
            Verifier::new(config.clone()).unwrap(),
            Verifier::new(Config {
                extraction: Extraction::Completion,
                ..config
            })
            .unwrap(),
        )
    });
    let _ = completion.verify("1", s);
    if let Ok(prepared) = strict.prepare(s) {
        let result = prepared.verify(s);
        assert!(matches!(
            result.status,
            Status::Equivalent | Status::Timeout
        ));
    }
});
