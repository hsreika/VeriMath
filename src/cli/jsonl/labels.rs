use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};

use serde::de::IntoDeserializer;
use serde::{Deserialize, Deserializer, Serialize};

use super::{
    EXECUTION_FAILURES, Graders, Outcome, Output, Record, RecordError, Settings, decode,
    read_record,
};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Decision {
    Equivalent,
    NotEquivalent,
    Review,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Label {
    IsCorrect(bool),
    ExpectedDecision(Decision),
}

impl Label {
    fn decision(self) -> Decision {
        match self {
            Self::IsCorrect(true) => Decision::Equivalent,
            Self::IsCorrect(false) => Decision::NotEquivalent,
            Self::ExpectedDecision(decision) => decision,
        }
    }
}

// A missing label field is allowed, an explicit null is a data error.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn decision_label<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decision>, D::Error> {
    // Accept a JSON string only. Serde also decodes enum variants from objects.
    Decision::deserialize(String::deserialize(d)?.into_deserializer()).map(Some)
}

#[derive(Deserialize)]
struct LabelFields {
    #[serde(default, deserialize_with = "present")]
    is_correct: Option<bool>,
    #[serde(default, deserialize_with = "decision_label")]
    expected_decision: Option<Decision>,
}

fn read_label(text: &str) -> Result<Label, RecordError> {
    let fields: LabelFields = decode(text)?;
    match (fields.is_correct, fields.expected_decision) {
        (Some(correct), None) => Ok(Label::IsCorrect(correct)),
        (None, Some(decision)) => Ok(Label::ExpectedDecision(decision)),
        _ => Err(RecordError::invalid(
            "provide exactly one of is_correct or expected_decision",
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Finding {
    CorrectAccept,
    CorrectReject,
    CorrectReview,
    UnexpectedAccept,
    UnexpectedReject,
    FalseAccept,
    FalseReject,
    UngradedCorrect,
    UngradedIncorrect,
    InvalidReference,
    ExecutionFailure,
    InvalidRecord,
}

impl Finding {
    fn agrees(&self) -> bool {
        matches!(
            self,
            Self::CorrectAccept | Self::CorrectReject | Self::CorrectReview
        )
    }

    fn classify(outcome: &Outcome, label: Decision) -> Self {
        let Outcome::Result(graded) = outcome else {
            return Self::InvalidRecord;
        };
        let verdict = &graded.result;
        match (verdict.equivalent(), label) {
            (Some(true), Decision::Equivalent) => Self::CorrectAccept,
            (Some(false), Decision::NotEquivalent) => Self::CorrectReject,
            (Some(true), Decision::NotEquivalent) => Self::FalseAccept,
            (Some(false), Decision::Equivalent) => Self::FalseReject,
            (Some(true), Decision::Review) => Self::UnexpectedAccept,
            (Some(false), Decision::Review) => Self::UnexpectedReject,
            (None, _) if EXECUTION_FAILURES.contains(&verdict.status) => Self::ExecutionFailure,
            (None, _) if verdict.side == Some("expected") => Self::InvalidReference,
            (None, Decision::Equivalent) => Self::UngradedCorrect,
            (None, Decision::NotEquivalent) => Self::UngradedIncorrect,
            (None, Decision::Review) => Self::CorrectReview,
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
        } else if self.counts.keys().all(Finding::agrees) {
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
    #[serde(flatten)]
    label: Option<Label>,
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
        label: read_label(text),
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
                let finding = Finding::classify(&outcome, label.decision());
                (row.id, Some(label), outcome, finding)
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
        if !finding.agrees() {
            let row = Output {
                line: summary.rows,
                id,
                outcome,
            };
            serde_json::to_writer(
                &mut *writer,
                &Issue {
                    row,
                    label,
                    finding,
                },
            )?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(summary)
}
