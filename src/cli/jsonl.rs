use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};

use rayon::prelude::*;

use serde::{Deserialize, Serialize};

use super::Settings;
use crate::diagnostic::visible;
use crate::{Extraction, Rubric, Status, Verifier};

mod answers;
mod labels;
use answers::{Expected, Graded};
pub(super) use labels::check_labels;

const MAX_RECORD_BYTES: usize = 1024 * 1024;
const MAX_GRADERS: usize = 8;

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Id {
    Text(String),
    Unsigned(u64),
    Signed(i64),
}

impl Id {
    fn label(&self) -> String {
        match self {
            Self::Text(s) => {
                let end = s.char_indices().nth(48).map_or(s.len(), |(i, _)| i);
                let more = if end == s.len() { "" } else { "..." };
                format!("{:?}{more}", &s[..end])
            }
            Self::Signed(n) => n.to_string(),
            Self::Unsigned(n) => n.to_string(),
        }
    }
}

#[derive(Deserialize)]
struct Record<'a> {
    id: Option<Id>,
    #[serde(borrow, deserialize_with = "answers::deserialize")]
    expected: Expected<'a>,
    #[serde(borrow)]
    actual: Cow<'a, str>,
    variable: Option<char>,
    choices: Option<String>,
    assignments: Option<String>,
    variables: Option<String>,
    answer_type: Option<String>,
    abs_tol: Option<String>,
    unit: Option<String>,
    require_unit: Option<bool>,
    completion: Option<bool>,
    extraction: Option<String>,
}

impl Record<'_> {
    fn settings(&self, default: &Settings) -> Result<Settings, &'static str> {
        let domain = default.domain.with_options(
            Rubric {
                variable: self.variable,
                choices: self.choices.as_deref(),
                answer_type: self.answer_type.as_deref(),
                abs_tol: self.abs_tol.as_deref(),
                unit: self.unit.as_deref(),
                require_unit: self.require_unit,
            },
            self.assignments.as_deref(),
            self.variables.as_deref(),
        )?;
        let extraction = match (self.completion, self.extraction.as_deref()) {
            (Some(_), Some(_)) => return Err("choose either completion or extraction"),
            (_, Some(name)) => name.parse()?,
            (Some(true), None) => Extraction::Completion,
            (Some(false), None) => Extraction::Strict,
            (None, None) => default.extraction,
        };
        Ok(Settings { domain, extraction })
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum Outcome {
    Result(Graded),
    Error { error: RecordError },
}

#[derive(Serialize)]
struct RecordError {
    code: &'static str,
    message: String,
}

impl RecordError {
    fn invalid(message: &str) -> Self {
        Self {
            code: "invalid_record",
            message: message.chars().take(256).collect(),
        }
    }
}

#[derive(Serialize)]
struct Output {
    line: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Id>,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(untagged)]
enum Reason {
    Verdict {
        status: &'static str,
        side: Option<&'static str>,
        message: &'static str,
    },
    Record {
        error: &'static str,
    },
}

impl Outcome {
    fn review_reason(&self) -> Option<Reason> {
        match self {
            Self::Result(Graded { result: v, .. }) if v.status == Status::Equivalent => None,
            Self::Result(Graded { result: v, .. }) => Some(Reason::Verdict {
                status: v.status.as_str(),
                side: v.side,
                message: v.message,
            }),
            Self::Error { error } => Some(Reason::Record { error: error.code }),
        }
    }
}

#[derive(Default, Serialize)]
struct Occurrences {
    count: u64,
    lines: Vec<u64>,
}

#[derive(Serialize)]
struct ReviewGroup {
    #[serde(flatten)]
    reason: Reason,
    #[serde(flatten)]
    occurrences: Occurrences,
}

#[derive(Default, Serialize)]
pub(super) struct Summary {
    rows: u64,
    invalid_records: u64,
    statuses: BTreeMap<&'static str, u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Vec<ReviewGroup>>,
}

impl Summary {
    pub(super) fn exit_code(&self) -> u8 {
        if self.invalid_records > 0
            || EXECUTION_FAILURES
                .iter()
                .any(|s| self.statuses.contains_key(s.as_str()))
        {
            2
        } else {
            0
        }
    }
}

const EXECUTION_FAILURES: [Status; 4] = [
    Status::ResourceLimitExceeded,
    Status::Timeout,
    Status::Cancelled,
    Status::InternalExecutionFailure,
];

fn record_text(bytes: &[u8], first: bool) -> Result<&str, RecordError> {
    let bytes = if first {
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
    } else {
        bytes
    };
    let text =
        std::str::from_utf8(bytes).map_err(|_| RecordError::invalid("record must be UTF-8"))?;
    // Serde also accepts a struct represented as a positional array. Require
    // field names so an accidentally reversed pair cannot silently be graded.
    if !text.trim_ascii_start().starts_with('{') {
        return Err(RecordError::invalid(
            "expected a JSON object with expected and actual fields",
        ));
    }
    Ok(text)
}

fn decode<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, RecordError> {
    serde_json::from_str(text).map_err(|e| RecordError::invalid(&e.to_string()))
}

#[derive(Default)]
struct Graders(VecDeque<(Settings, Verifier)>);

impl Graders {
    fn verify(&mut self, row: &Record<'_>, default: &Settings) -> Outcome {
        let settings = match row.settings(default) {
            Ok(settings) => settings,
            Err(message) => {
                return Outcome::Error {
                    error: RecordError::invalid(message),
                };
            }
        };
        if let Some((_, verifier)) = self.0.iter().find(|(key, _)| *key == settings) {
            return Outcome::Result(row.expected.grade(verifier, &row.actual));
        }
        let verifier = settings.verifier();
        let result = row.expected.grade(&verifier, &row.actual);
        if self.0.len() == MAX_GRADERS {
            self.0.pop_front();
        }
        self.0.push_back((settings, verifier));
        Outcome::Result(result)
    }
}

// A bounded physical-line read shared by grading and inspection.
fn read_record<'a, T>(
    reader: &mut impl BufRead,
    input: &'a mut Vec<u8>,
    first: bool,
    parse: impl FnOnce(&'a str) -> Result<T, RecordError>,
) -> io::Result<Option<Result<T, RecordError>>> {
    input.clear();
    let read = reader
        .by_ref()
        .take(MAX_RECORD_BYTES as u64 + 1)
        .read_until(b'\n', input)?;
    if read == 0 {
        return Ok(None);
    }
    if input.last() == Some(&b'\n') {
        input.pop();
    }
    if input.len() > MAX_RECORD_BYTES {
        reader.skip_until(b'\n')?;
        return Ok(Some(Err(RecordError {
            code: "record_too_large",
            message: "record exceeds 1 MiB of encoded input".into(),
        })));
    }
    Ok(Some(record_text(input, first).and_then(parse)))
}

pub(super) fn explain_line(
    mut reader: impl BufRead,
    writer: &mut impl Write,
    line: u64,
    default: Settings,
) -> io::Result<u8> {
    // Skip earlier records without allocating, parsing or grading them.
    for n in 1..line {
        if reader.skip_until(b'\n')? == 0 {
            return super::invalid(&format!("requested line {line}, input has {} lines", n - 1));
        }
    }
    let mut input = Vec::new();
    let Some(parsed) = read_record(&mut reader, &mut input, line == 1, decode::<Record>)? else {
        return super::invalid(&format!(
            "requested line {line}, input has {} lines",
            line - 1
        ));
    };
    write!(writer, "JSONL line {line}")?;
    if let Ok(row) = &parsed
        && let Some(id) = &row.id
    {
        write!(writer, " (id {})", id.label())?;
    }
    writeln!(writer)?;
    let outcome = parsed.and_then(|row| {
        let settings = row.settings(&default).map_err(RecordError::invalid)?;
        Ok((settings, row))
    });
    match outcome {
        Ok((settings, row)) => row
            .expected
            .explain(writer, &settings.verifier(), &row.actual),
        Err(e) => {
            writeln!(writer, "[{}] {}", e.code, visible(&e.message))?;
            Ok(2)
        }
    }
}

fn evaluate(
    parsed: Result<Record<'_>, RecordError>,
    line: u64,
    graders: &mut Graders,
    default: &Settings,
) -> Output {
    let (id, outcome) = match parsed {
        Ok(row) => {
            let outcome = graders.verify(&row, default);
            (row.id, outcome)
        }
        Err(error) => (None, Outcome::Error { error }),
    };
    Output { line, id, outcome }
}

// A window fits inside a single bounded read. Complete lines can run concurrently
// without waiting for a live producer to send another row.
const WINDOW_BYTES: usize = 512 * 1024;
const WINDOW_ROWS: usize = 256;

#[derive(Default)]
struct Lane {
    graders: Graders,
    ready: Vec<Output>,
}

impl Lane {
    fn grade(&mut self, rows: &[&[u8]], first: u64, default: &Settings) {
        for (i, bytes) in rows.iter().enumerate() {
            let line = first + i as u64;
            self.ready.push(evaluate(
                record_text(bytes, line == 1).and_then(decode),
                line,
                &mut self.graders,
                default,
            ));
        }
    }
}

struct ParallelRows {
    pool: rayon::ThreadPool,
    lanes: Vec<Lane>,
}

impl ParallelRows {
    fn new(workers: usize) -> io::Result<Self> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .map_err(io::Error::other)?;
        Ok(Self {
            pool,
            lanes: (0..workers).map(|_| Lane::default()).collect(),
        })
    }

    fn evaluate_window(
        &mut self,
        bytes: &[u8],
        first: u64,
        default: &Settings,
        output: &mut Vec<Output>,
    ) -> usize {
        let mut start = 0;
        let mut rows = Vec::new();
        for end in memchr::memchr_iter(b'\n', bytes).take(WINDOW_ROWS) {
            rows.push(&bytes[start..end]);
            start = end + 1;
        }
        if rows.len() < 2 {
            return 0;
        }
        let width = rows.len().div_ceil(self.lanes.len());
        self.pool.install(|| {
            self.lanes
                .par_iter_mut()
                .zip(rows.par_chunks(width))
                .enumerate()
                .for_each(|(i, (lane, chunk))| {
                    lane.grade(chunk, first + (i * width) as u64, default)
                });
        });
        for lane in &mut self.lanes {
            output.append(&mut lane.ready);
        }
        start
    }
}

pub(super) fn grade_input(
    input: impl Read,
    writer: &mut impl Write,
    default: Settings,
    review: bool,
    workers: usize,
) -> io::Result<Summary> {
    let mut parallel = if workers > 1 {
        Some(ParallelRows::new(workers)?)
    } else {
        None
    };
    let mut reader = if parallel.is_some() {
        BufReader::with_capacity(WINDOW_BYTES, input)
    } else {
        BufReader::new(input)
    };
    let mut summary = Summary::default();
    // Only native static reasons become keys. Per-row error text can contain arbitrary input.
    let mut reasons = review.then(BTreeMap::<Reason, Occurrences>::new);
    let mut graders = Graders::default();
    let mut input = Vec::new();
    let mut encoded = Vec::new();
    let mut ready = Vec::new();
    loop {
        if let Some(parallel) = &mut parallel {
            let consumed = parallel.evaluate_window(
                reader.fill_buf()?,
                summary.rows + 1,
                &default,
                &mut ready,
            );
            reader.consume(consumed);
        }
        if ready.is_empty() {
            let Some(parsed) = read_record(&mut reader, &mut input, summary.rows == 0, decode)?
            else {
                break;
            };
            ready.push(evaluate(parsed, summary.rows + 1, &mut graders, &default));
        }
        for row in ready.drain(..) {
            summary.rows += 1;
            let outcome = &row.outcome;
            match outcome {
                Outcome::Result(graded) => {
                    *summary
                        .statuses
                        .entry(graded.result.status.as_str())
                        .or_default() += 1
                }
                Outcome::Error { .. } => summary.invalid_records += 1,
            }
            if let Some(groups) = &mut reasons
                && let Some(reason) = outcome.review_reason()
            {
                let group = groups.entry(reason).or_default();
                group.count += 1;
                if group.lines.len() < 3 {
                    group.lines.push(summary.rows);
                }
            }
            encoded.clear();
            serde_json::to_writer(&mut encoded, &row)?;
            encoded.push(b'\n');
            writer.write_all(&encoded)?;
            writer.flush()?;
        }
    }
    summary.review = reasons.map(|groups| {
        let mut ranked: Vec<_> = groups
            .into_iter()
            .map(|(reason, occurrences)| ReviewGroup {
                reason,
                occurrences,
            })
            .collect();
        ranked.sort_unstable_by_key(|g| {
            (
                std::cmp::Reverse(g.occurrences.count),
                g.occurrences.lines[0],
            )
        });
        ranked
    });
    Ok(summary)
}
