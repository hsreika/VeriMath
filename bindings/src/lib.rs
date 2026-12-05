use pyo3::exceptions::{PyException, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyString, PyTuple};
use std::time::Duration;
use verimath::{
    Config, Extraction, Limits, MAX_BATCH, MAX_BATCH_BYTES, MAX_INPUT_BYTES, MAX_REFERENCES,
    Prepared, Rubric, Status, Verdict, Verifier,
};

pyo3::create_exception!(_native, VerificationError, PyException);

/// A grading decision and its diagnostic. Inspect equivalent for True, False, or None.
#[pyclass(name = "Result", module = "verimath", frozen)]
struct PyVerdict(Verdict);

#[pymethods]
impl PyVerdict {
    #[getter]
    fn status(&self) -> &str {
        self.0.status.as_str()
    }
    #[getter]
    /// True for a match, False for a mathematical difference, or None when ungraded.
    fn equivalent(&self) -> Option<bool> {
        self.0.equivalent()
    }
    #[getter]
    fn message(&self) -> &str {
        self.0.message
    }
    #[getter]
    fn side(&self) -> Option<&str> {
        self.0.side
    }
    #[getter]
    fn offset(&self) -> Option<usize> {
        self.0.offset
    }
    #[getter]
    fn witness(&self) -> Option<&str> {
        self.0.witness
    }
    /// Show the offending source line when an original operand and an offset are available.
    #[pyo3(signature = (expected=None, actual=None))]
    fn explain(
        &self,
        expected: Option<&Bound<'_, PyString>>,
        actual: Option<&Bound<'_, PyString>>,
    ) -> String {
        // An oversized or non-UTF-8 Python operand still has a printable verdict.
        // Convert only the relevant operand and only if a location was recorded.
        fn source<'a>(value: Option<&'a Bound<'_, PyString>>) -> Option<&'a str> {
            value
                .filter(|s| s.len().is_ok_and(|n| n <= MAX_INPUT_BYTES))
                .and_then(|s| s.to_str().ok())
        }
        match (self.0.side, self.0.offset) {
            (Some("expected"), Some(_)) => self.0.explain(source(expected), None),
            (Some("actual"), Some(_)) => self.0.explain(None, source(actual)),
            _ => self.0.explain(None, None),
        }
    }

    fn __bool__(&self) -> PyResult<bool> {
        Err(PyTypeError::new_err(
            "inspect result.status or result.equivalent",
        ))
    }
    fn __repr__(&self) -> String {
        format!(
            "Result(status={:?}, message={:?})",
            self.status(),
            self.message()
        )
    }
}

fn error(py: Python<'_>, verdict: Verdict) -> PyErr {
    reference_error(py, verdict, None)
}

fn reference_error(py: Python<'_>, verdict: Verdict, index: Option<usize>) -> PyErr {
    let exc = match index {
        Some(position) => {
            VerificationError::new_err(format!("reference {position}: {}", verdict.message))
        }
        None => VerificationError::new_err(verdict.message),
    };
    let value = exc.value(py);
    match value
        .setattr("result", PyVerdict(verdict))
        .and_then(|()| value.setattr("reference_index", index))
    {
        Ok(()) => exc,
        Err(e) => e,
    }
}

fn diagnostic(status: Status, side: &'static str, message: &'static str) -> Verdict {
    Verdict {
        status,
        message,
        side: Some(side),
        offset: None,
        witness: None,
    }
}

// Check code points before asking CPython to allocate its cached UTF-8
// representation. One code point encodes to at most four bytes.
fn view<'a>(
    value: &'a Bound<'_, PyString>,
    limits: &Limits,
    side: &'static str,
) -> Result<&'a str, Verdict> {
    let length = value.len().map_err(|_| {
        diagnostic(
            Status::InternalExecutionFailure,
            side,
            "could not read string length",
        )
    })?;
    if length > limits.input_bytes {
        return Err(diagnostic(
            Status::ResourceLimitExceeded,
            side,
            "input byte limit exceeded",
        ));
    }
    value.to_str().map_err(|_| {
        diagnostic(
            Status::ParseFailure,
            side,
            "string contains an unpaired Unicode surrogate",
        )
    })
}

fn pair_views<'a>(
    py: Python<'_>,
    v: &Verifier,
    expected: &'a Bound<'_, PyString>,
    actual: &'a Bound<'_, PyString>,
) -> Result<(&'a str, &'a str), Verdict> {
    let expected = view(expected, v.limits(), "expected")?;
    let actual = view(actual, v.limits(), "actual").map_err(|actual_error| {
        // The Rust verifier prepares the reference first. Preserve its diagnostic
        // even when the candidate fails CPython's pre-conversion size check.
        py.detach(|| v.prepare(expected))
            .err()
            .unwrap_or(actual_error)
    })?;
    Ok((expected, actual))
}

fn verify_inputs(
    py: Python<'_>,
    v: &Verifier,
    expected: &Bound<'_, PyString>,
    actual: &Bound<'_, PyString>,
) -> PyVerdict {
    let result = pair_views(py, v, expected, actual).map(|(a, b)| py.detach(|| v.verify(a, b)));
    PyVerdict(result.unwrap_or_else(|e| e))
}

/// A rational assignment that belongs to exactly one of two real solution sets.
#[pyclass(name = "MembershipWitness", module = "verimath", frozen, get_all)]
struct PyMembershipWitness {
    variable: char,
    value: String,
    in_expected: bool,
    in_actual: bool,
}

fn inspection(
    (verdict, witness): (Verdict, Option<verimath::MembershipWitness>),
) -> (PyVerdict, Option<PyMembershipWitness>) {
    (
        PyVerdict(verdict),
        witness.map(|p| PyMembershipWitness {
            variable: p.variable,
            value: p.value,
            in_expected: p.in_expected,
            in_actual: p.in_actual,
        }),
    )
}

/// An exact reference that can be reused across candidates and threads.
#[pyclass(name = "Prepared", module = "verimath", frozen)]
struct PyPrepared(Prepared);

#[pymethods]
impl PyPrepared {
    /// Grade one candidate using this reference and its verifier's extraction policy.
    fn verify(&self, py: Python<'_>, actual: &Bound<'_, PyString>) -> PyVerdict {
        PyVerdict(
            view(actual, self.0.limits(), "actual")
                .map(|s| py.detach(|| self.0.verify(s)))
                .unwrap_or_else(|e| e),
        )
    }

    /// Return the grading result and an optional point distinguishing real solution sets.
    fn inspect(
        &self,
        py: Python<'_>,
        actual: &Bound<'_, PyString>,
    ) -> (PyVerdict, Option<PyMembershipWitness>) {
        inspection(
            view(actual, self.0.limits(), "actual")
                .map(|s| py.detach(|| self.0.inspect(s)))
                .unwrap_or_else(|e| (e, None)),
        )
    }

    /// Compare two prepared answers without parsing either one again.
    fn compare(&self, py: Python<'_>, actual: &PyPrepared) -> PyVerdict {
        PyVerdict(py.detach(|| self.0.compare(&actual.0)))
    }
}

/// A validated list of acceptable answers with stable one-based positions.
#[pyclass(name = "PreparedAnswers", module = "verimath", frozen)]
struct PyPreparedAnswers {
    verifier: Verifier,
    keys: Vec<Prepared>,
}

#[pymethods]
impl PyPreparedAnswers {
    /// Return the one-based reference index and its grading result.
    fn verify(&self, py: Python<'_>, actual: &Bound<'_, PyString>) -> PyResult<(usize, PyVerdict)> {
        let actual = match view(actual, self.verifier.limits(), "actual") {
            Ok(s) => s,
            Err(verdict) => return Ok((1, PyVerdict(verdict))),
        };
        let (index, verdict) = py
            .detach(|| self.verifier.verify_prepared_any(&self.keys, actual))
            .map_err(PyValueError::new_err)?;
        Ok((index + 1, PyVerdict(verdict)))
    }
}

/// Reuse limits, a bounded reference cache and workers across grading calls.
/// Set completion=True to accept a terminal boxed answer in candidate text.
/// Use extraction="final_line" to require a final line beginning "Final answer:".
/// Use extraction="gsm8k" for numeric GSM8K references and marked model submissions.
/// Set variable to the problem's single real variable (default 'x').
/// Set answer_type to complex, count, interval, linear_factorization, matrix, mixed_number, periodic, ratio, rational_function, tuple, tuple_set or set when the question specifies its answer format.
/// Set abs_tol="0.01" for an inclusive absolute-error bound on real constants.
/// For a single-choice question, pass choices="ABCD" with its allowed labels.
/// Use variables="x,y" for polynomials in independent real variables.
/// Use assignments="width,height" to require one exact scalar per named field.
#[pyclass(name = "Verifier", module = "verimath", frozen)]
struct PyVerifier(Verifier);

#[pymethods]
impl PyVerifier {
    #[new]
    #[pyo3(signature = (*, completion=None, cache_size=32, workers=None, input_bytes=65536,
        depth=24, tokens=2048, bits=1024, degree=32, work=100000, timeout_ms=250, variable=None, choices=None, extraction=None, answer_type=None, abs_tol=None, unit=None, require_unit=false, assignments=None, variables=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        completion: Option<bool>,
        cache_size: usize,
        workers: Option<usize>,
        input_bytes: usize,
        depth: usize,
        tokens: usize,
        bits: u64,
        degree: usize,
        work: u64,
        timeout_ms: u64,
        variable: Option<char>,
        choices: Option<&str>,
        extraction: Option<&str>,
        answer_type: Option<&str>,
        abs_tol: Option<&Bound<'_, PyString>>,
        unit: Option<&Bound<'_, PyString>>,
        require_unit: bool,
        assignments: Option<&str>,
        variables: Option<&str>,
    ) -> PyResult<Self> {
        let extraction = match (completion, extraction) {
            (Some(_), Some(_)) => {
                return Err(PyValueError::new_err(
                    "choose either completion or extraction",
                ));
            }
            (_, Some(name)) => name.parse().map_err(PyValueError::new_err)?,
            (Some(true), _) => Extraction::Completion,
            _ => Extraction::Strict,
        };
        let config = Config {
            limits: Limits {
                input_bytes,
                depth,
                tokens,
                bits,
                degree,
                work,
                timeout: Duration::from_millis(timeout_ms),
            },
            extraction,
            cache_size,
            workers: workers.unwrap_or_else(|| Config::default().workers),
        };
        if let Some(fields) = assignments.or(variables) {
            if (assignments.is_some() && variables.is_some())
                || variable.is_some()
                || choices.is_some()
                || answer_type.is_some()
                || abs_tol.is_some()
                || unit.is_some()
                || require_unit
            {
                return Err(PyValueError::new_err(if variables.is_some() {
                    "polynomial variables require their own grading domain"
                } else {
                    "assignments require their own grading domain"
                }));
            }
            let constructor = if variables.is_some() {
                Verifier::with_variables
            } else {
                Verifier::with_assignments
            };
            return constructor(config, fields)
                .map(Self)
                .map_err(PyValueError::new_err);
        }
        if require_unit && unit.is_none() {
            return Err(PyValueError::new_err("require_unit needs a declared unit"));
        }
        if abs_tol.is_some() || unit.is_some() {
            let mixed = answer_type == Some("mixed_number");
            if choices.is_some()
                || variable.is_some()
                || !matches!(answer_type, None | Some("auto" | "mixed_number"))
            {
                return Err(PyValueError::new_err(
                    "numeric settings accept auto or mixed_number without variables or choices",
                ));
            }
            let tolerance = abs_tol
                .map(|s| {
                    if s.len()? > 256 {
                        return Err(PyValueError::new_err("abs_tol exceeds 256 bytes"));
                    }
                    s.to_str()
                })
                .transpose()?;
            let unit = unit
                .map(|s| {
                    if s.len()? > 32 {
                        return Err(PyValueError::new_err("unknown declared unit"));
                    }
                    s.to_str()
                })
                .transpose()?;
            let verifier = if mixed {
                Verifier::with_mixed_number(config, unit, tolerance, require_unit)
            } else if let Some(unit) = unit {
                Verifier::with_unit(config, unit, tolerance, require_unit)
            } else {
                Verifier::with_absolute_tolerance(
                    config,
                    tolerance.expect("one numeric option supplied"),
                )
            };
            return verifier.map(Self).map_err(PyValueError::new_err);
        }
        match (choices, variable, answer_type) {
            (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                Err("choose either choices or a mathematical answer type and variable")
            }
            (Some(labels), None, None) => Verifier::with_choices(config, labels),
            (None, variable, answer_type) => Verifier::with_rubric(
                config,
                Rubric {
                    variable,
                    answer_type,
                    ..Rubric::default()
                },
            ),
        }
        .map(Self)
        .map_err(PyValueError::new_err)
    }

    /// Grade an expected answer and a candidate using this verifier's limits and policy.
    fn verify(
        &self,
        py: Python<'_>,
        expected: &Bound<'_, PyString>,
        actual: &Bound<'_, PyString>,
    ) -> PyVerdict {
        verify_inputs(py, &self.0, expected, actual)
    }

    /// Grade a pair and return a rational membership witness when available.
    fn inspect(
        &self,
        py: Python<'_>,
        expected: &Bound<'_, PyString>,
        actual: &Bound<'_, PyString>,
    ) -> (PyVerdict, Option<PyMembershipWitness>) {
        inspection(
            pair_views(py, &self.0, expected, actual)
                .map(|(a, b)| py.detach(|| self.0.inspect(a, b)))
                .unwrap_or_else(|e| (e, None)),
        )
    }

    /// Parse a reference once. A rejected reference raises VerificationError with a result attribute.
    fn prepare(&self, py: Python<'_>, expected: &Bound<'_, PyString>) -> PyResult<PyPrepared> {
        let expected = view(expected, self.0.limits(), "expected").map_err(|v| error(py, v))?;
        py.detach(|| self.0.prepare(expected))
            .map(PyPrepared)
            .map_err(|v| error(py, v))
    }

    /// Prepare 1–64 acceptable answers. A rejected key raises VerificationError
    /// with its one-based reference_index and its original result diagnostic.
    fn prepare_any(
        &self,
        py: Python<'_>,
        expected: &Bound<'_, PyAny>,
    ) -> PyResult<PyPreparedAnswers> {
        let snapshot = if let Ok(list) = expected.cast::<PyList>() {
            list.get_slice(0, MAX_REFERENCES + 1).to_tuple()
        } else if let Ok(tuple) = expected.cast::<PyTuple>() {
            tuple.clone()
        } else {
            return Err(PyTypeError::new_err(
                "expected a list or tuple of reference answers",
            ));
        };
        if !(1..=MAX_REFERENCES).contains(&snapshot.len()) {
            return Err(PyValueError::new_err("expected 1 to 64 reference answers"));
        }
        let mut keys = Vec::with_capacity(snapshot.len());
        for (index, item) in snapshot.iter().enumerate() {
            let position = index + 1;
            let key = item
                .cast::<PyString>()
                .map_err(|_| PyTypeError::new_err(format!("reference {position} must be text")))?;
            let key = view(key, self.0.limits(), "expected")
                .and_then(|s| py.detach(|| self.0.prepare(s)))
                .map_err(|v| reference_error(py, v, Some(position)))?;
            keys.push(key);
        }
        Ok(PyPreparedAnswers {
            verifier: self.0.clone(),
            keys,
        })
    }

    fn _verify_prepared_any(
        &self,
        py: Python<'_>,
        references: &Bound<'_, PyList>,
        actual: &Bound<'_, PyString>,
    ) -> PyResult<(usize, PyVerdict)> {
        let keys = references
            .to_tuple()
            .iter()
            .map(|item| Ok(item.cast::<PyPrepared>()?.get().0.clone()))
            .collect::<PyResult<Vec<_>>>()?;
        PyPreparedAnswers {
            verifier: self.0.clone(),
            keys,
        }
        .verify(py, actual)
    }

    /// Grade (expected, actual) pairs in order. A rejected batch raises VerificationError.
    fn verify_batch(&self, py: Python<'_>, pairs: &Bound<'_, PyList>) -> PyResult<Vec<PyVerdict>> {
        // Copy at most one extra reference so admission and conversion see the same
        // list contents even when another Python thread replaces the caller's rows.
        let snapshot = pairs.get_slice(0, MAX_BATCH + 1);
        if snapshot.len() > MAX_BATCH {
            return Err(error(
                py,
                Verdict {
                    status: Status::ResourceLimitExceeded,
                    message: "batch exceeds 4096 pairs",
                    side: Some("batch"),
                    offset: None,
                    witness: None,
                },
            ));
        }
        // Strong references keep strings alive across detachment, including if a
        // different Python thread replaces elements of the caller's mutable list.
        let owned: Vec<(Py<PyString>, Py<PyString>)> = snapshot.extract()?;
        let mut code_points = 0usize;
        for (a, b) in &owned {
            code_points = code_points
                .saturating_add(a.bind(py).len()?)
                .saturating_add(b.bind(py).len()?);
            if code_points > MAX_BATCH_BYTES {
                return Err(error(
                    py,
                    diagnostic(
                        Status::ResourceLimitExceeded,
                        "batch",
                        "batch exceeds 8 MiB of input",
                    ),
                ));
            }
        }
        let mut views = Vec::with_capacity(owned.len());
        let mut rejected = Vec::new();
        let mut bytes = 0usize;
        for (i, (a, b)) in owned.iter().enumerate() {
            let pair = pair_views(py, &self.0, a.bind(py), b.bind(py));
            match pair {
                Ok((a, b)) => {
                    bytes = bytes.saturating_add(a.len()).saturating_add(b.len());
                    if bytes > MAX_BATCH_BYTES {
                        return Err(error(
                            py,
                            diagnostic(
                                Status::ResourceLimitExceeded,
                                "batch",
                                "batch exceeds 8 MiB of input",
                            ),
                        ));
                    }
                    views.push((a, b));
                }
                Err(e) => rejected.push((i, e)),
            }
        }
        let valid = py
            .detach(|| self.0.verify_batch(&views))
            .map_err(|v| error(py, v))?;
        let mut valid = valid.into_iter();
        let mut rejected = rejected.into_iter().peekable();
        Ok((0..owned.len())
            .map(|i| {
                PyVerdict(
                    rejected
                        .next_if(|(index, _)| *index == i)
                        .map(|(_, e)| e)
                        .unwrap_or_else(|| valid.next().expect("one verdict per accepted pair")),
                )
            })
            .collect())
    }
}

/// Compare two complete mathematical answers using exact arithmetic.
/// The result's equivalent property is True, False, or None. For an ungraded
/// answer, inspect status and message before assigning a score.
#[pyfunction]
fn verify(
    py: Python<'_>,
    expected: &Bound<'_, PyString>,
    actual: &Bound<'_, PyString>,
) -> PyVerdict {
    verify_inputs(py, verimath::default_verifier(), expected, actual)
}

#[pyfunction]
fn _run_cli(py: Python<'_>, args: Vec<String>) -> PyResult<u8> {
    Ok(py.detach(|| verimath::run_cli(&args))?)
}

#[pymodule(gil_used = false)]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("_MAX_REFERENCES", MAX_REFERENCES)?;
    m.add("_MAX_BATCH", MAX_BATCH)?;
    m.add("_MAX_BATCH_BYTES", MAX_BATCH_BYTES)?;
    m.add_class::<PyVerdict>()?;
    m.add_class::<PyMembershipWitness>()?;
    m.add_class::<PyVerifier>()?;
    m.add_class::<PyPrepared>()?;
    m.add_class::<PyPreparedAnswers>()?;
    m.add("VerificationError", m.py().get_type::<VerificationError>())?;
    m.add_function(wrap_pyfunction!(verify, m)?)?;
    m.add_function(wrap_pyfunction!(_run_cli, m)?)
}
