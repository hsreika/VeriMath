use js_sys::{JsString, Reflect, TypeError};
use verimath::{Config, Extraction, Rubric, Verifier};
use wasm_bindgen::prelude::*;

fn text(value: JsValue, name: &str) -> Result<Option<String>, JsValue> {
    if value.is_undefined() {
        return Ok(None);
    }
    let s = value
        .dyn_into::<JsString>()
        .map_err(|_| TypeError::new(&format!("{name} must be a string")))?;
    if s.length() > 256 || !s.is_well_formed() {
        return Err(TypeError::new(&format!("invalid {name} string")).into());
    }
    Ok(Some(s.into()))
}

pub(super) fn extraction(value: JsValue) -> Result<Extraction, JsValue> {
    Ok(text(value, "extraction")?
        .as_deref()
        .unwrap_or("strict")
        .parse()
        .map_err(TypeError::new)?)
}

pub(super) fn verifier(options: JsValue) -> Result<Verifier, JsValue> {
    let mut config = Config {
        workers: 1,
        ..Config::default()
    };
    if options.is_undefined() {
        return Ok(Verifier::new(config).expect("valid defaults"));
    }
    let invalid = || TypeError::new("options must be a plain object");
    if !options.is_object() || options.is_null() {
        return Err(invalid().into());
    }
    let prototype = Reflect::get_prototype_of(&options)?;
    if !prototype.is_null() && !Reflect::get_prototype_of(&prototype)?.is_null() {
        return Err(invalid().into());
    }
    let mut rubric = Rubric::default();
    let mut assignments = None;
    let (mut choices, mut kind, mut tolerance, mut unit) = (None, None, None, None);
    for key in Reflect::own_keys(&options)?.iter() {
        let name = text(key.clone(), "option name")?.expect("own key is defined");
        let value = Reflect::get(&options, &key)?;
        match name.as_str() {
            "extraction" => config.extraction = extraction(value)?,
            "variable" => {
                rubric.variable = text(value, "variable")?
                    .as_deref()
                    .map(str::parse)
                    .transpose()
                    .map_err(|_| TypeError::new("variable must be a single letter"))?
            }
            "choices" => choices = text(value, "choices")?,
            "assignments" => assignments = text(value, "assignments")?,
            "answerType" => kind = text(value, "answerType")?,
            "absTol" => tolerance = text(value, "absTol")?,
            "unit" => unit = text(value, "unit")?,
            "requireUnit" if value.is_undefined() => (),
            "requireUnit" => {
                rubric.require_unit = Some(
                    value
                        .as_bool()
                        .ok_or_else(|| TypeError::new("requireUnit must be a boolean"))?,
                )
            }
            _ => return Err(TypeError::new(&format!("unknown grading option {name:?}")).into()),
        }
    }
    rubric.choices = choices.as_deref();
    rubric.answer_type = kind.as_deref();
    rubric.abs_tol = tolerance.as_deref();
    rubric.unit = unit.as_deref();
    if let Some(fields) = assignments {
        if choices.is_some()
            || rubric.variable.is_some()
            || kind.is_some()
            || tolerance.is_some()
            || unit.is_some()
            || rubric.require_unit == Some(true)
        {
            return Err(TypeError::new("assignments require their own grading domain").into());
        }
        return Ok(Verifier::with_assignments(config, &fields).map_err(TypeError::new)?);
    }
    Ok(Verifier::with_rubric(config, rubric).map_err(TypeError::new)?)
}
