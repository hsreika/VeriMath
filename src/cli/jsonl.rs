use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, BufRead, Read, Write};

use serde::{Deserialize, Serialize};

use super::Settings;
use crate::{Domain, Extraction, Status, Verdict, Verifier};

const MAX_RECORD_BYTES: usize = 1024 * 1024;
const MAX_GRADERS: usize = 8;

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Id {
    Text(String),
    Unsigned(u64),
    Signed(i64),
}

#[derive(Deserialize)]
struct Record<'a> {
    id: Option<Id>,
    #[serde(borrow)]
    expected: Cow<'a, str>,
    #[serde(borrow)]
    actual: Cow<'a, str>,
    variable: Option<char>,
    choices: Option<String>,
    completion: Option<bool>,
    extraction: Option<String>,
}

impl Record<'_> {
    fn settings(&self, default: Settings) -> Result<Settings, &'static str> {
        let domain = match (self.variable, self.choices.as_deref()) {
            (Some(_), Some(_)) => return Err("choose either variable or choices"),
            (Some(letter), None) => Domain::math(letter)?,
            (None, Some(labels)) => Domain::choices(labels)?,
            (None, None) => default.domain,
        };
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
#[serde(rename_all = "snake_case")]
enum Outcome {
    Result(Verdict),
    Error { code: &'static str, message: String },
}

impl Outcome {
    fn invalid(message: &str) -> Self {
        Self::Error {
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

#[derive(Default, Serialize)]
pub(super) struct Summary {
    rows: u64,
    invalid_records: u64,
    statuses: BTreeMap<&'static str, u64>,
}

impl Summary {
    pub(super) fn exit_code(&self) -> u8 {
        let failures = [
            Status::ResourceLimitExceeded,
            Status::Timeout,
            Status::Cancelled,
            Status::InternalExecutionFailure,
        ];
        if self.invalid_records > 0
            || failures
                .iter()
                .any(|s| self.statuses.contains_key(s.as_str()))
        {
            2
        } else {
            0
        }
    }
}

fn parse_record(bytes: &[u8]) -> Result<Record<'_>, Outcome> {
    let text = std::str::from_utf8(bytes).map_err(|_| Outcome::invalid("record must be UTF-8"))?;
    // Serde also accepts a struct represented as a positional array. Require
    // field names so an accidentally reversed pair cannot silently be graded.
    if !text.trim_ascii_start().starts_with('{') {
        return Err(Outcome::invalid(
            "expected a JSON object with expected and actual strings",
        ));
    }
    serde_json::from_str(text).map_err(|e| Outcome::invalid(&e.to_string()))
}

#[derive(Default)]
struct Graders(VecDeque<(Settings, Verifier)>);

impl Graders {
    fn verify(&mut self, row: &Record<'_>, default: Settings) -> Outcome {
        let settings = match row.settings(default) {
            Ok(settings) => settings,
            Err(message) => return Outcome::invalid(message),
        };
        if let Some((_, verifier)) = self.0.iter().find(|(key, _)| *key == settings) {
            return Outcome::Result(verifier.verify(&row.expected, &row.actual));
        }
        let verifier = settings.verifier();
        let result = verifier.verify(&row.expected, &row.actual);
        if self.0.len() == MAX_GRADERS {
            self.0.pop_front();
        }
        self.0.push_back((settings, verifier));
        Outcome::Result(result)
    }
}

pub(super) fn grade(
    mut reader: impl BufRead,
    writer: &mut impl Write,
    default: Settings,
) -> io::Result<Summary> {
    let mut summary = Summary::default();
    let mut graders = Graders::default();
    let mut input = Vec::new();
    let mut encoded = Vec::new();
    loop {
        input.clear();
        // The extra byte distinguishes an exactly full line ending in LF from
        // an oversized record. Drain its remainder without growing the buffer.
        let read = reader
            .by_ref()
            .take(MAX_RECORD_BYTES as u64 + 1)
            .read_until(b'\n', &mut input)?;
        if read == 0 {
            break;
        }
        summary.rows += 1;
        if input.last() == Some(&b'\n') {
            input.pop();
        }
        let parsed = if input.len() > MAX_RECORD_BYTES {
            reader.skip_until(b'\n')?;
            Err(Outcome::Error {
                code: "record_too_large",
                message: "record exceeds 1 MiB of encoded input".into(),
            })
        } else {
            let bytes = if summary.rows == 1 {
                input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&input)
            } else {
                &input
            };
            parse_record(bytes)
        };
        let (id, outcome) = match parsed {
            Err(error) => (None, error),
            Ok(row) => {
                let outcome = graders.verify(&row, default);
                (row.id, outcome)
            }
        };
        match &outcome {
            Outcome::Result(v) => *summary.statuses.entry(v.status.as_str()).or_default() += 1,
            Outcome::Error { .. } => summary.invalid_records += 1,
        }
        encoded.clear();
        serde_json::to_writer(
            &mut encoded,
            &Output {
                line: summary.rows,
                id,
                outcome,
            },
        )?;
        encoded.push(b'\n');
        writer.write_all(&encoded)?;
        writer.flush()?;
    }
    Ok(summary)
}
