#![forbid(unsafe_code)]

use js_sys::{JsString, TypeError};
use serde::Serialize;
use verimath::{Config, Extraction, Limits, MembershipWitness, Status, Verdict, Verifier};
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
export type AnswerType = "complex" | "auto" | "count" | "interval" | "linear_factorization" | "matrix" | "mixed_number" | "periodic" | "ratio" | "rational_function" | "tuple" | "tuple_set" | "set";
export type VerifierOptions = { extraction?: Extraction } & (
    | { variables: string; assignments?: never; choices?: never; variable?: never; answerType?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { assignments: string; variables?: never; choices?: never; variable?: never; answerType?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { choices: string; variables?: never; assignments?: never; variable?: never; answerType?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { answerType: "complex"; variable?: never; variables?: never; assignments?: never; choices?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { variable?: string; variables?: never; answerType?: Exclude<AnswerType, "complex">; assignments?: never; choices?: never; unit?: never; absTol?: never; requireUnit?: false }
    | { unit: string; variables?: never; absTol?: string; requireUnit?: boolean; answerType?: "auto" | "mixed_number"; assignments?: never; choices?: never; variable?: never }
    | { absTol: string; variables?: never; unit?: never; requireUnit?: false; answerType?: "auto" | "mixed_number"; assignments?: never; choices?: never; variable?: never }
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
export type MembershipWitness = {
    variable: string;
    /** Exact reduced rational, such as "-1/5". */
    value: string;
} & ({ in_expected: true; in_actual: false } | { in_expected: false; in_actual: true });
export type Inspection =
    | (Extract<Verdict, { equivalent: false }> & { counterexample: MembershipWitness | null })
    | (Exclude<Verdict, { equivalent: false }> & { counterexample: null });
"#;

#[derive(Serialize)]
struct Decision {
    #[serde(flatten)]
    verdict: Verdict,
    equivalent: Option<bool>,
}

#[derive(Serialize)]
struct Inspection {
    #[serde(flatten)]
    decision: Decision,
    counterexample: Option<MembershipWitness>,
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

fn compare(
    verifier: &Verifier,
    expected: JsValue,
    actual: JsValue,
    with_counterexample: bool,
) -> Result<Inspection, JsValue> {
    let expected = expected
        .dyn_into()
        .map_err(|_| TypeError::new("expected must be a string"))?;
    let actual = actual
        .dyn_into()
        .map_err(|_| TypeError::new("actual must be a string"))?;
    let (verdict, counterexample) = match operand(expected, "expected", verifier.limits()) {
        Err(error) => (error, None),
        Ok(key) => match operand(actual, "actual", verifier.limits()) {
            Ok(candidate) if with_counterexample => verifier.inspect(&key, &candidate),
            Ok(candidate) => (verifier.verify(&key, &candidate), None),
            Err(error) => (verifier.prepare(&key).err().unwrap_or(error), None),
        },
    };
    let equivalent = verdict.equivalent();
    Ok(Inspection {
        decision: Decision {
            verdict,
            equivalent,
        },
        counterexample,
    })
}

fn grade(verifier: &Verifier, expected: JsValue, actual: JsValue) -> Result<JsValue, JsValue> {
    Ok(compare(verifier, expected, actual, false)?
        .decision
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

/// Grade with the supplied rules and return an exact counterexample when the
/// engine can distinguish two real solution sets by a rational point.
#[wasm_bindgen(unchecked_return_type = "Inspection")]
pub fn inspect(
    #[wasm_bindgen(unchecked_param_type = "string")] expected: JsValue,
    #[wasm_bindgen(unchecked_param_type = "string")] actual: JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "VerifierOptions")] options: JsValue,
) -> Result<JsValue, JsValue> {
    let verifier = options::verifier(options)?;
    Ok(compare(&verifier, expected, actual, true)?
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())?)
}

/// Version of the compiled verification engine.
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
