use std::borrow::Cow;
use std::fmt;
use std::io::{self, Write};

use serde::de::{Error, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{MAX_REFERENCES, Status, Verdict, Verifier};

pub(super) enum Expected<'a> {
    One(Cow<'a, str>),
    Any(Vec<Cow<'a, str>>),
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Expected<'de>, D::Error> {
    struct Answers;
    impl<'de> Visitor<'de> for Answers {
        type Value = Expected<'de>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                f,
                "a reference string or an array of 1 to {MAX_REFERENCES} reference strings"
            )
        }
        fn visit_borrowed_str<E: Error>(self, s: &'de str) -> Result<Self::Value, E> {
            Ok(Expected::One(Cow::Borrowed(s)))
        }
        fn visit_str<E: Error>(self, s: &str) -> Result<Self::Value, E> {
            Ok(Expected::One(Cow::Owned(s.to_owned())))
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            #[derive(Deserialize)]
            struct Key<'a>(#[serde(borrow)] Cow<'a, str>);
            let mut keys = Vec::new();
            while keys.len() < MAX_REFERENCES {
                let Some(Key(key)) = seq.next_element().map_err(|e| {
                    A::Error::custom(format_args!("reference {}: {e}", keys.len() + 1))
                })?
                else {
                    break;
                };
                keys.push(key);
            }
            if keys.is_empty()
                || (keys.len() == MAX_REFERENCES && seq.next_element::<IgnoredAny>()?.is_some())
            {
                return Err(A::Error::custom("expected 1 to 64 reference strings"));
            }
            Ok(Expected::Any(keys))
        }
    }
    d.deserialize_any(Answers)
}

#[derive(Serialize)]
pub(super) struct Graded {
    pub(super) result: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    reference_index: Option<usize>,
}

impl Expected<'_> {
    pub(super) fn grade(&self, verifier: &Verifier, actual: &str) -> Graded {
        match self {
            Self::One(key) => Graded {
                result: verifier.verify(key, actual),
                reference_index: None,
            },
            Self::Any(keys) => {
                let (index, result) = grade_alternatives(verifier, keys, actual);
                Graded {
                    result,
                    reference_index: Some(index + 1),
                }
            }
        }
    }

    pub(super) fn explain(
        &self,
        out: &mut impl Write,
        verifier: &Verifier,
        actual: &str,
    ) -> io::Result<u8> {
        let keys = match self {
            Self::One(key) => return crate::cli::write_inspection(out, verifier, key, actual),
            Self::Any(keys) => keys,
        };
        let (index, verdict) = grade_alternatives(verifier, keys, actual);
        writeln!(out, "Reference {} of {}", index + 1, keys.len())?;
        let key = &keys[index];
        // Optional evidence concerns only the selected comparison. Keep the original decision.
        let witness = if verdict.status == Status::NotEquivalent {
            verifier.inspect(key, actual).1
        } else {
            None
        };
        crate::cli::write_diagnostic(out, &verdict, key, actual, witness)
    }
}

fn grade_alternatives(
    verifier: &Verifier,
    keys: &[Cow<'_, str>],
    actual: &str,
) -> (usize, Verdict) {
    let mut prepared = Vec::with_capacity(keys.len());
    for (index, key) in keys.iter().enumerate() {
        match verifier.prepare(key) {
            Ok(reference) => prepared.push(reference),
            Err(result) => return (index, result),
        }
    }
    verifier
        .verify_prepared_any(&prepared, actual)
        .expect("nonempty keys prepared by this verifier")
}
