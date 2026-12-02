use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};

use serde::{Deserialize, Serialize};

use super::{
    EXECUTION_FAILURES, Graders, Outcome, Output, Record, RecordError, Settings, decode,
    read_record,
};

#[derive(Deserialize)]
struct Label {
    is_correct: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Finding {
    CorrectAccept,
    CorrectReject,
    FalseAccept,
    FalseReject,
    UngradedCorrect,
    UngradedIncorrect,
    InvalidReference,
    ExecutionFailure,
    InvalidRecord,
}

impl Finding {
    fn classify(outcome: &Outcome, label: bool) -> Self {
        let Outcome::Result(graded) = outcome else {
            return Self::InvalidRecord;
        };
        let verdict = &graded.result;
        match (verdict.equivalent(), label) {
            (Some(true), true) => Self::CorrectAccept,
            (Some(false), false) => Self::CorrectReject,
            (Some(true), false) => Self::FalseAccept,
            (Some(false), true) => Self::FalseReject,
            (None, _) if EXECUTION_FAILURES.contains(&verdict.status) => Self::ExecutionFailure,
            (None, _) if verdict.side == Some("expected") => Self::InvalidReference,
            (None, true) => Self::UngradedCorrect,
            (None, false) => Self::UngradedIncorrect,
        }
    }
}

#[derive(Default, Serialize)]
pub(in crate::cli) struct LabelSummary {
    rows: u64,
    counts: BTreeMap<Finding, u64>,
}

impl LabelSummary {
    pub(in crate::cli) fn exit_code(&self) -> u8 {
        use Finding::*;
        if self.rows == 0
            || [InvalidReference, ExecutionFailure, InvalidRecord]
                .iter()
                .any(|key| self.counts.contains_key(key))
        {
            2
        } else if self
            .counts
            .keys()
            .all(|k| matches!(k, CorrectAccept | CorrectReject))
        {
            0
        } else {
            1
        }
    }
}

#[derive(Serialize)]
struct Issue {
    #[serde(flatten)]
    row: Output,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_correct: Option<bool>,
    finding: Finding,
}

struct LabeledRecord<'a> {
    row: Record<'a>,
    label: Result<Label, RecordError>,
}

fn labeled_record(text: &str) -> Result<LabeledRecord<'_>, RecordError> {
    // Keep ordinary batch metadata opaque. Read the extra field only in this
    // command and skip unrelated fields without building a JSON value tree.
    Ok(LabeledRecord {
        row: decode(text)?,
        label: decode(text),
    })
}

pub(in crate::cli) fn check_labels(
    input: impl Read,
    writer: &mut impl Write,
    default: &Settings,
) -> io::Result<LabelSummary> {
    let mut reader = BufReader::new(input);
    let mut graders = Graders::default();
    let mut summary = LabelSummary::default();
    let mut buffer = Vec::new();
    while let Some(parsed) =
        read_record(&mut reader, &mut buffer, summary.rows == 0, labeled_record)?
    {
        summary.rows += 1;
        let (id, label, outcome, finding) = match parsed {
            Ok(LabeledRecord {
                row,
                label: Ok(label),
            }) => {
                let outcome = graders.verify(&row, default);
                let finding = Finding::classify(&outcome, label.is_correct);
                (row.id, Some(label.is_correct), outcome, finding)
            }
            Ok(LabeledRecord {
                row,
                label: Err(error),
            }) => (
                row.id,
                None,
                Outcome::Error { error },
                Finding::InvalidRecord,
            ),
            Err(error) => (None, None, Outcome::Error { error }, Finding::InvalidRecord),
        };
        *summary.counts.entry(finding).or_default() += 1;
        if !matches!(finding, Finding::CorrectAccept | Finding::CorrectReject) {
            let row = Output {
                line: summary.rows,
                id,
                outcome,
            };
            serde_json::to_writer(
                &mut *writer,
                &Issue {
                    row,
                    is_correct: label,
                    finding,
                },
            )?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(summary)
}
