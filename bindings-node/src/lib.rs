#![forbid(unsafe_code)]

use js_sys::{JsString, TypeError};
use serde::Serialize;
use verimath::{Config, Extraction, Limits, Status, Verdict, Verifier};
use wasm_bindgen::prelude::*;

mod options;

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
export type AnswerType = "auto" | "count" | "interval" | "mixed_number" | "ratio" | "tuple" | "set";
export type VerifierOptions = { extraction?: Extraction } & (
    | { choices: string; variable?: never; answerType?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { variable?: string; answerType?: AnswerType; choices?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { unit: string; absTol?: string; requireUnit?: boolean; answerType?: "auto" | "mixed_number"; choices?: never; variable?: never }
    | { absTol: string; unit?: never; requireUnit?: false; answerType?: "auto" | "mixed_number"; choices?: never; variable?: never }
);
export type Verdict = (
    | { status: "equivalent"; equivalent: true }
    | { status: "not_equivalent"; equivalent: false }
    | { status: "inconclusive" | "parse_failure" | "unsupported_expression" | "resource_limit_exceeded"
        | "timeout" | "cancelled" | "internal_execution_failure"; equivalent: null }
) & {
    message: string;
    side: "expected" | "actual" | null;
    /** Zero-based UTF-8 byte offset in the original operand. */
    offset: number | null;
    witness: string | null;
};
export type Grade = (expected: string, actual: string) => Verdict;
"#;

#[derive(Serialize)]
struct Decision {
    #[serde(flatten)]
    verdict: Verdict,
    equivalent: Option<bool>,
}

fn operand(text: JsString, side: &'static str, limits: &Limits) -> Result<String, Verdict> {
    let error = |status, message| Verdict {
        status,
        message,
        side: Some(side),
        offset: None,
        witness: None,
    };
    let limit = limits.input_bytes;
    let length = text.length() as usize;
    let oversized = || error(Status::ResourceLimitExceeded, "input byte limit exceeded");
    // Each code point takes at most two UTF-16 units. Beyond this ceiling even
    // the Python pre-conversion code-point limit is exceeded.
    if length > 2 * limit {
        return Err(oversized());
    }
    if !text.is_well_formed() {
        // Each isolated surrogate converts to one U+FFFD. Counting the result
        // preserves Python's diagnostic precedence without an unbounded copy.
        if length > limit && String::from(text).chars().count() > limit {
            return Err(oversized());
        }
        return Err(error(
            Status::ParseFailure,
            "string contains an unpaired Unicode surrogate",
        ));
    }
    if length > limit {
        return Err(oversized());
    }
    Ok(String::from(text))
}

fn grade(verifier: &Verifier, expected: JsValue, actual: JsValue) -> Result<JsValue, JsValue> {
    let expected = expected
        .dyn_into()
        .map_err(|_| TypeError::new("expected must be a string"))?;
    let actual = actual
        .dyn_into()
        .map_err(|_| TypeError::new("actual must be a string"))?;
    let verdict = match operand(expected, "expected", verifier.limits()) {
        Err(error) => error,
        Ok(key) => match operand(actual, "actual", verifier.limits()) {
            Ok(candidate) => verifier.verify(&key, &candidate),
            Err(error) => verifier.prepare(&key).err().unwrap_or(error),
        },
    };
    let equivalent = verdict.equivalent();
    Ok(Decision {
        verdict,
        equivalent,
    }
    .serialize(&serde_wasm_bindgen::Serializer::json_compatible())?)
}

/// Compare an answer key and a submission. Ungraded answers have equivalent = null.
#[wasm_bindgen(unchecked_return_type = "Verdict")]
pub fn verify(
    #[wasm_bindgen(unchecked_param_type = "string")] expected: JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] actual: JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "Extraction")] extraction: JsValue,
) -> Result<JsValue, JsValue> {
    let mode = options::extraction(extraction)?;
    GRADERS.with(|graders| {
        let (_, verifier) = graders
            .iter()
            .find(|(policy, _)| *policy == mode)
            .expect("one verifier per extraction policy");
        grade(verifier, expected, actual)
    })
}

/// Validate a question's grading rules once and reuse the returned function.
#[wasm_bindgen(js_name = createVerifier, unchecked_return_type = "Grade")]
pub fn create_verifier(
    #[wasm_bindgen(unchecked_optional_param_type = "VerifierOptions")] options: JsValue,
) -> Result<JsValue, JsValue> {
    let verifier = options::verifier(options)?;
    let callback = Closure::<dyn Fn(JsValue, JsValue) -> Result<JsValue, JsValue>>::new(
        move |expected, actual| grade(&verifier, expected, actual),
    );
    Ok(callback.into_js_value())
}
