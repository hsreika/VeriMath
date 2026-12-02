#![forbid(unsafe_code)]

use js_sys::{JsString, TypeError};
use serde::Serialize;
use verimath::{Config, Extraction, Limits, Verdict, Verifier};
use wasm_bindgen::prelude::*;

thread_local! {
    static GRADERS: [(Extraction, Verifier); 4] = [
        Extraction::Strict, Extraction::Completion, Extraction::FinalLine, Extraction::Gsm8k
    ].map(|extraction| (extraction, Verifier::new(Config {
        extraction, workers: 1, ..Config::default()
    }).expect("default limits and one worker")));
}

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
export type Extraction = "strict" | "completion" | "final_line" | "gsm8k";
export interface Verdict {
    status: "equivalent" | "not_equivalent" | "inconclusive" | "parse_failure"
        | "unsupported_expression" | "resource_limit_exceeded" | "timeout"
        | "cancelled" | "internal_execution_failure";
    equivalent: boolean | null;
    message: string;
    side: "expected" | "actual" | null;
    /** Zero-based UTF-8 byte offset in the original operand. */
    offset: number | null;
    witness: string | null;
}
"#;

#[derive(Serialize)]
struct Decision {
    #[serde(flatten)]
    verdict: Verdict,
    equivalent: Option<bool>,
}

fn operand(value: JsValue, name: &str) -> Result<String, JsValue> {
    let text = value
        .dyn_into::<JsString>()
        .map_err(|_| TypeError::new(&format!("{name} must be a string")))?;
    // One UTF-16 code unit occupies at least one UTF-8 byte. This prefix lets
    // the core report its usual limit verdict without copying an oversized input.
    let max = Limits::default().input_bytes as u32 + 1;
    let bounded = if text.length() > max {
        text.slice(0, max)
    } else {
        text
    };
    Ok(String::from(bounded))
}

/// Compare an answer key and a submission. Ungraded answers have equivalent = null.
#[wasm_bindgen(unchecked_return_type = "Verdict")]
pub fn verify(
    #[wasm_bindgen(unchecked_param_type = "string")] expected: JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] actual: JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "Extraction")] extraction: JsValue,
) -> Result<JsValue, JsValue> {
    let mode = if extraction.is_undefined() {
        Extraction::Strict
    } else {
        let text = extraction
            .dyn_into::<JsString>()
            .map_err(|_| TypeError::new("extraction must be a string"))?;
        String::from(text.slice(0, 16))
            .parse::<Extraction>()
            .map_err(TypeError::new)?
    };
    let expected = operand(expected, "expected")?;
    let actual = operand(actual, "actual")?;
    let verdict = GRADERS.with(|graders| {
        graders
            .iter()
            .find(|(policy, _)| *policy == mode)
            .expect("one verifier per extraction policy")
            .1
            .verify(&expected, &actual)
    });
    let equivalent = verdict.equivalent();
    Ok(Decision {
        verdict,
        equivalent,
    }
    .serialize(&serde_wasm_bindgen::Serializer::json_compatible())?)
}
