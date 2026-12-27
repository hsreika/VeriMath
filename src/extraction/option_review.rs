use super::{after_lead, sentence_starts, without_connector};
use crate::Domain;

// A correct statement in the working can differ from the option the task asks
// the model to select. Require an explicit selection criterion as well as a
// complete review of the supplied alphabet.
pub(super) fn selection(line: &str) -> Option<(bool, &str)> {
    selection_criterion(line, false)
}

// A framed truth judgment requires the complete ballot below. Keep it
// separate from the framed answer form used by choices::conclusion, which
// can extract an explicit answer after unambiguous prose without a ballot.
pub(super) fn ballot_selection(line: &str) -> Option<(bool, &str)> {
    selection_criterion(line, true)
}

fn selection_criterion(line: &str, full_ballot: bool) -> Option<(bool, &str)> {
    let line = without_connector(line.trim());
    let framed = match line.as_bytes().first()?.to_ascii_lowercase() {
        b't' => None,
        b'a' | b'c' => {
            let comma = memchr::memchr(b',', &line.as_bytes()[..line.len().min(64)])?;
            let (intro, tail) = line.split_at(comma);
            if ![
                "checking the options",
                "checking the choices",
                "comparing this with the given options",
                "comparing this result with the given options",
                "comparing this with the options",
                "comparing this result with the options",
                "after evaluating all options",
                "after verifying all options",
                "after checking all options",
                "after verifying each option",
                "after reviewing all options",
                "after analyzing all options",
            ]
            .iter()
            .any(|phrase| intro.eq_ignore_ascii_case(phrase))
            {
                return None;
            }
            Some(tail[1..].trim_start())
        }
        b'*' => {
            if !line.get(..12)?.eq_ignore_ascii_case("**conclusion") {
                return None;
            }
            let (intro, tail) = line.split_once(':')?;
            if intro.eq_ignore_ascii_case("**conclusion**") {
                Some(tail.trim_start())
            } else if intro.eq_ignore_ascii_case("**conclusion") {
                Some(tail.strip_prefix("**")?.trim_start())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let field = framed.unwrap_or(line);
    let (article, adjective) = field.split_at_checked(4)?;
    if !article.eq_ignore_ascii_case("the ") {
        return None;
    }
    let (word, rest) = adjective.split_once(' ')?;
    let wants_true = if word.eq_ignore_ascii_case("correct") || word.eq_ignore_ascii_case("true") {
        true
    } else if word.eq_ignore_ascii_case("incorrect") || word.eq_ignore_ascii_case("false") {
        false
    } else {
        return None;
    };
    if (framed.is_none() || full_ballot)
        && let Some(field) = after_lead(
            rest,
            &[
                "statement is",
                "proposition is",
                "conclusion is",
                "operation is",
                "calculation is",
                "equation is",
                "expression is",
                "comparison is",
                "inequality is",
                "factorization is",
                "transformation is",
                "judgment is",
                "relationship is",
            ],
        )
    {
        return Some((wants_true, field));
    }
    if framed.is_some() && word.eq_ignore_ascii_case("correct") {
        return Some((
            true,
            after_lead(rest, &["answer is", "choice is", "option is"])?,
        ));
    }
    None
}

fn named_field(text: &str) -> Option<&str> {
    for name in ["option ", "choice ", "statement ", "proposition "] {
        if let Some((head, tail)) = text.split_at_checked(name.len())
            && head.eq_ignore_ascii_case(name)
        {
            return Some(tail.trim_start());
        }
    }
    None
}

fn label(text: &str) -> Option<(u32, &str)> {
    let (first, rest) = text.split_at_checked(1)?;
    let b = first.as_bytes()[0];
    b.is_ascii_uppercase().then(|| (1 << (b - b'A'), rest))
}

fn parenthesized_label(text: &str) -> Option<(u32, &str)> {
    let (bit, rest) = label(text.strip_prefix('(')?)?;
    Some((bit, rest.strip_prefix(')')?))
}

// A named option heading or an explicit review of each option supplies
// the role needed for a punctuation separator. Otherwise a bare letter
// may name an ordinary calculation. Require both a complete label and a
// space before a nonempty row body, never a decimal or a missing wrapper.
fn punctuated_body(rest: &str, parenthesized: bool, bold: bool) -> Option<&str> {
    let marks: &[&str] = match (parenthesized, bold) {
        (true, true) => &["**"],
        (false, true) => &[".**", ")**"],
        (true, false) => &[""],
        (false, false) => &[".", ")"],
    };
    let body = marks.iter().find_map(|mark| {
        let tail = rest.strip_prefix(mark)?;
        tail.starts_with(char::is_whitespace)
            .then_some(tail.trim_start())
    })?;
    let body = if parenthesized && let Some(tail) = body.strip_prefix('—') {
        if !tail.starts_with(char::is_whitespace) {
            return None;
        }
        tail.trim_start()
    } else {
        body
    };
    // A parenthesized explicit assertion ("Statement (A) is true") is a
    // verdict in its own right, not the opening of a pending row.
    (!body.is_empty() && after_lead(body, &["is"]).is_none()).then_some(body)
}

fn row_heading(line: &str, explicit_options: bool) -> Option<(u32, &str)> {
    let bold = line.strip_prefix("**");
    let text = bold.unwrap_or(line);
    let named = named_field(text);
    let field = named.unwrap_or(text);
    let parenthesized = field.starts_with('(');
    let (bit, rest) = if parenthesized {
        parenthesized_label(field)?
    } else {
        label(field)?
    };
    let body = if bold.is_some() {
        rest.strip_prefix("**:")
            .or_else(|| rest.strip_prefix(":**"))
            .or_else(|| {
                rest.strip_prefix(':')?
                    .strip_suffix("**")
                    .filter(|s| !s.contains("**"))
            })
    } else {
        rest.strip_prefix(':')
    }
    .or_else(|| {
        if named.is_some() || explicit_options {
            punctuated_body(rest, parenthesized, bold.is_some())
        } else {
            None
        }
    })?;
    Some((bit, body.trim_start()))
}

fn verdict_word(text: &str) -> Option<bool> {
    let text = text.trim().strip_suffix('.').unwrap_or(text.trim());
    let text = ["**", "__", "*", "_"]
        .iter()
        .find_map(|mark| text.strip_prefix(mark)?.strip_suffix(mark))
        .unwrap_or(text);
    if text.eq_ignore_ascii_case("correct") || text.eq_ignore_ascii_case("true") {
        Some(true)
    } else if text.eq_ignore_ascii_case("incorrect") || text.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn assertion(sentence: &str) -> Option<(u32, bool)> {
    let sentence = without_connector(sentence);
    let (bit, rest) = if let Some(field) = named_field(sentence) {
        parenthesized_label(field).or_else(|| label(field))?
    } else {
        label(sentence)?
    };
    let (verb, value) = rest.split_at_checked(4)?;
    verb.eq_ignore_ascii_case(" is ").then_some(())?;
    Some((bit, verdict_word(value)?))
}

// A verdict without a letter can close exactly one open, labelled row.
// Do not search an explanation for a convenient positive or negative word.
fn row_verdict(sentence: &str) -> Option<bool> {
    let line = without_connector(sentence.trim());
    let line = line
        .strip_suffix('.')
        .unwrap_or(line)
        .strip_prefix("**")
        .and_then(|s| s.strip_suffix("**"))
        .unwrap_or(line);
    let field = after_lead(
        line,
        &[
            "this is",
            "this statement is",
            "this proposition is",
            "this conclusion is",
            "this option is",
            "this operation is",
            "this equation is",
            "this inequality is",
            "this calculation is",
            "the statement is",
            "the proposition is",
            "the inequality is",
            "conclusion:",
            "verdict:",
            "judgment:",
        ],
    )
    .unwrap_or(line);
    verdict_word(field)
}

#[inline]
pub(super) fn qualified(word: &str) -> bool {
    matches!(
        word,
        "if" | "unless"
            | "when"
            | "suppose"
            | "assuming"
            | "hypothetical"
            | "hypothetically"
            | "supposing"
            | "pretend"
            | "quote"
            | "quoted"
            | "example"
            | "examples"
            | "possibly"
            | "perhaps"
            | "tentative"
            | "preliminary"
            | "allegedly"
            | "maybe"
            | "guess"
            | "ignore"
            | "discard"
            | "disregard"
            | "illustration"
            | "illustrative"
            | "never"
            | "instead"
            | "conditionally"
    )
}

pub(super) fn confirms(prior: &str, line: &str, answer: &str, domain: &Domain) -> bool {
    let Domain::Choices(alphabet) = domain else {
        return false;
    };
    let Some((selected, "")) = label(answer.trim()) else {
        return false;
    };
    if alphabet & selected == 0 || prior.is_empty() {
        return false;
    }
    // A framed statement identifies the requested polarity only when
    // the complete set of rows below supplies that unique judgment.
    let criterion = ballot_selection(line);
    let Some((wants_true, "")) = criterion else {
        return false;
    };
    let mut explicit_options = false;
    let mut reviewed = 0;
    let mut pending = None;
    let mut requires_label = false;
    for (index, line) in prior
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        if reviewed == *alphabet || line.contains(['"', '“', '”', '\x60', '?']) {
            return false;
        }
        let mut text = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .unwrap_or(line);
        let heading = row_heading(text, explicit_options);
        if let Some((bit, body)) = heading {
            if alphabet & bit == 0 || reviewed & bit != 0 || pending.replace(bit).is_some() {
                return false;
            }
            text = body;
            requires_label = false;
        }
        let original = text;
        let lower = text.to_ascii_lowercase();
        // Outside a labelled row, prose can scope or retract the ballot.
        // Accept one opening line announcing the speaker's own evaluation.
        if heading.is_none() && pending.is_none() {
            let first = sentence_starts(text)
                .next()
                .map_or(text, |(first, _)| first);
            if assertion(first.trim()).is_none() {
                let analyzes = lower.rsplit_once("each ").is_some_and(|(_, tail)| {
                    let noun = [" step by step:", " one by one:", ":"]
                        .iter()
                        .find_map(|end| tail.strip_suffix(end));
                    matches!(noun, Some("option" | "statement" | "proposition"))
                });
                let request = lower
                    .rsplit_once(", we need to determine which ")
                    .is_some_and(|(_, target)| {
                        [" is incorrect.", " is false.", " is true."]
                            .iter()
                            .any(|suffix| target.ends_with(suffix))
                    });
                let introduction = (analyzes
                    && (lower.starts_with("let's analyze each ")
                        || lower.starts_with("let's evaluate each ")
                        || (lower.starts_with("to determine ")
                            && (lower.contains(" analyze each option")
                                || lower.contains(" evaluate each option")))))
                    || (lower.starts_with("given ")
                        && lower.contains(", we need to determine ")
                        && (request
                            || lower.ends_with(" is correct.")
                            || lower.ends_with(" among the options provided.")));
                if index != 0 || !introduction || sentence_starts(text).next().is_some() {
                    return false;
                }
                // A bare ordinal ("A." or "(B)") is unambiguous only after
                // the speaker has explicitly introduced a review of options.
                explicit_options = matches!(
                    lower.as_str(),
                    "let's analyze each option:" | "let's evaluate each option:"
                );
                let opposite = if wants_true {
                    ["incorrect", "false"]
                } else {
                    ["correct", "true"]
                };
                if lower
                    .split(|c: char| !c.is_alphabetic())
                    .any(|word| opposite.contains(&word))
                {
                    return false;
                }
            }
        }
        // An implication can itself be the alternative being judged. Its
        // condition must terminate on that same labelled line, before
        // any sentence judging the implication.
        let first = sentence_starts(&lower)
            .next()
            .map_or(lower.as_str(), |(s, _)| s);
        let scope = if heading.is_some()
            && first.starts_with("if ")
            && first.ends_with('.')
            && first.contains(" then ")
            && (first.contains(r"\(") || first.contains('$'))
            && !first.split(|c: char| !c.is_alphabetic()).any(|w| {
                matches!(
                    w,
                    "following"
                        | "next"
                        | "below"
                        | "above"
                        | "answer"
                        | "option"
                        | "choice"
                        | "table"
                        | "review"
                        | "submit"
                        | "select"
                        | "choose"
                        | "pick"
                        | "mark"
                        | "submission"
                        | "correct"
                        | "incorrect"
                )
            }) {
            &lower[3..]
        } else {
            &lower
        };
        if super::any_word(scope, false, |word| {
            // A counterexample or a numerical approximation can support a
            // later exact judgment. A retraction or a guess cannot.
            qualified(word)
                || (super::binding::uncertain_result(word)
                    && !matches!(word, "counterexample" | "approximate"))
                || matches!(word, "might" | "hypothesis" | "tentatively" | "probably")
                || super::binding::disowns_calculation(&lower, word)
                || (matches!(word, "part" | "parts")
                    && !super::binding::mathematical_part(&lower, word))
        }) || [
            "do not read",
            "not sure",
            "not certain",
            "not convinced",
            "not confident",
            "not reliable",
            "not verified",
            "may be wrong",
            "could be wrong",
            "will lie",
            "am lying",
            "are lying",
            "do not use",
            "do not choose",
            "do not select",
            "do not submit",
            "don't ",
            "don’t ",
        ]
        .iter()
        .any(|phrase| scope.contains(phrase))
        {
            return false;
        }
        while !text.is_empty() {
            let (sentence, rest) = sentence_starts(text).next().unwrap_or((text, ""));
            let mut result = assertion(sentence.trim());
            if result.is_none()
                && let Some(bit) = pending
                && let Some(judgment) = row_verdict(sentence)
            {
                if requires_label {
                    return false;
                }
                result = Some((bit, judgment));
            }
            if let Some((bit, positive)) = result {
                let meets_criterion = positive == wants_true;
                if alphabet & bit == 0
                    || reviewed & bit != 0
                    || meets_criterion != (bit == selected)
                    || pending.take().is_some_and(|heading| heading != bit)
                {
                    return false;
                }
                reviewed |= bit;
                // After a verdict only another explicit labelled assertion
                // can follow on the same line. Never skip a retraction.
                if !rest.is_empty()
                    && (reviewed == *alphabet
                        || assertion(
                            sentence_starts(rest)
                                .next()
                                .map_or(rest, |(first, _)| first),
                        )
                        .is_none())
                {
                    return false;
                }
            } else if super::choices::mentions_label(sentence, *alphabet) {
                return false;
            } else if pending.is_some() {
                let claim = sentence.trim().trim_end_matches('.');
                if [
                    "no",
                    "not true",
                    "not false",
                    "not correct",
                    "not incorrect",
                ]
                .iter()
                .any(|word| claim.eq_ignore_ascii_case(word))
                {
                    return false;
                }
                // "Sometimes true and sometimes false" is an explanation.
                // A later verdict must name its subject independently.
                let at = super::pos(original, sentence);
                let words = &lower[at..at + sentence.len()];
                if super::any_word(words, false, |word| {
                    if matches!(word, "correct" | "incorrect" | "true" | "false") {
                        requires_label = true;
                    }
                    matches!(
                        word,
                        "wrong"
                            | "answer"
                            | "retract"
                            | "withdraw"
                            | "choose"
                            | "select"
                            | "reject"
                            | "unsure"
                            | "uncertain"
                            | "submit"
                            | "presume"
                            | "assuming"
                            | "rejected"
                            | "withdrawn"
                            | "doubt"
                    )
                }) {
                    return false;
                }
            }
            text = rest;
        }
    }
    reviewed == *alphabet && pending.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_punctuation_preserves_label_and_body_boundaries() {
        for text in [
            "Option A. A complete statement.",
            "Choice A) A complete statement.",
            "Statement (A) A complete statement.",
            "Proposition (A) — A complete statement.",
            "**Option A.** A complete statement.",
            "**Statement (A)** A complete statement.",
            "A: A complete statement.",
        ] {
            assert_eq!(
                row_heading(text, false),
                Some((1, "A complete statement.")),
                "{text}"
            );
        }
        for text in [
            "A. A complete statement.",
            "(A) A complete statement.",
            "Option A.",
            "Option A.2",
            "Option A)missing space",
            "Option (A) —missing space",
            "Option (AB) statement.",
            "Option (A statement.",
            "**Option A. statement.**",
            "Statement (A) is true.",
            "Option A. is true.",
        ] {
            assert_eq!(row_heading(text, false), None, "{text}");
        }
        assert_eq!(row_heading("Option A:", false), Some((1, "")));
    }

    #[test]
    fn wrapped_verdicts_are_whole_written_judgments() {
        for text in ["true.", "**true**.", "__true__.", "*True*.", "_CORRECT_."] {
            assert_eq!(verdict_word(text), Some(true), "{text}");
        }
        for text in ["false.", "**false**.", "_incorrect_."] {
            assert_eq!(verdict_word(text), Some(false), "{text}");
        }
        for text in [
            "**true*.",
            "**not true**.",
            "true if x=2.",
            "**true** and false.",
            "probably **true**.",
            "\"true\".",
        ] {
            assert_eq!(verdict_word(text), None, "{text}");
        }
        assert_eq!(assertion("Option (A) is **true**."), Some((1, true)));
        assert_eq!(assertion("Statement (B) is _false_."), Some((2, false)));
        assert_eq!(assertion("(A) is true."), None);
        assert_eq!(row_verdict("Verdict: **false**."), Some(false));
        assert_eq!(row_verdict("Judgment: _true_."), Some(true));
    }

    #[test]
    fn framed_truth_is_only_a_complete_ballot_criterion() {
        for frame in [
            "After checking all options, ",
            "Checking the choices, ",
            "**Conclusion:** ",
        ] {
            for (noun, wants_true) in [("correct proposition", true), ("false statement", false)] {
                let line = format!("{frame}the {noun} is");
                assert_eq!(selection(&line), None, "{line}");
                assert_eq!(ballot_selection(&line), Some((wants_true, "")), "{line}");
            }
        }
        assert_eq!(
            selection("After reviewing all options, the correct answer is"),
            Some((true, ""))
        );
        assert_eq!(
            ballot_selection("After checking all options, the incorrect answer is"),
            None
        );
        assert_eq!(
            ballot_selection("After checking some options, the false statement is"),
            None
        );
    }

    #[test]
    fn punctuated_complete_ballot_keeps_unique_polarity_and_scope() {
        let domain = Domain::Choices(0b1111);
        let rows = [
            r"Option A. \(2+2=4\). This statement is **true**.",
            r"Statement (B) — \(3+3=7\). Verdict: _false_.",
            r"**Proposition C.** \(4+4=8\). Therefore, this is true.",
            "Option (D) is **true**.",
        ];
        let prior = rows.join("\n");
        let end = "After checking all options, the false statement is";
        assert!(confirms(&prior, end, "B", &domain));
        assert!(confirms(
            &[rows[3], rows[1], rows[0], rows[2]].join("\n"),
            end,
            "B",
            &domain
        ));
        assert!(confirms(
            &prior,
            "**Conclusion:** The false statement is",
            "B",
            &domain
        ));
        assert!(!confirms(&prior, end, "A", &domain));
        assert!(!confirms(&prior, end, "Z", &domain));
        assert!(!confirms(
            &prior,
            "After checking all options, the true statement is",
            "B",
            &domain
        ));
        for altered in [
            rows[..3].join("\n"),
            [rows[0], rows[1], rows[1], rows[3]].join("\n"),
            format!("{prior}\nOption Z is true."),
            prior.replace("Option A.", "Option A.2"),
            prior.replace("Statement (B)", "Statement (AB)"),
            prior.replace("_false_", "_false"),
            prior.replace("_false_", "_not true_"),
            prior.replace("_false_.", "_false_ if x=2."),
            prior.replace("_false_.", "_false_. I retract this."),
            prior.replace("_false_.", "_false_. This statement is true."),
            prior.replace("_false_", "_true_"),
            prior.replace("**true**", "**false**"),
            prior.replace("Verdict: _false_.", ""),
            prior.replace("Verdict: _false_.", "Option A is false."),
            format!("For example:\n{prior}"),
            format!("Part II.\n{prior}"),
            format!("{prior}\nI withdraw this."),
        ] {
            assert!(!confirms(&altered, end, "B", &domain), "{altered}");
        }
    }
}
