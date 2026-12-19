use super::{after_lead, sentence_starts, without_connector};
use crate::Domain;

// A correct statement in the working can differ from the option the task asks
// the model to select. Require an explicit selection criterion as well as a
// complete review of the supplied alphabet.
pub(super) fn selection(line: &str) -> Option<(bool, &str)> {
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
    let wants_true = if word.eq_ignore_ascii_case("correct")
        || (framed.is_none() && word.eq_ignore_ascii_case("true"))
    {
        true
    } else if framed.is_none()
        && (word.eq_ignore_ascii_case("incorrect") || word.eq_ignore_ascii_case("false"))
    {
        false
    } else {
        return None;
    };
    let nouns: &[&str] = if framed.is_none() {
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
        ]
    } else {
        &["answer is", "choice is", "option is"]
    };
    Some((wants_true, after_lead(rest, nouns)?))
}

fn named_field(text: &str) -> &str {
    for name in ["option ", "choice ", "statement ", "proposition "] {
        if let Some((head, tail)) = text.split_at_checked(name.len())
            && head.eq_ignore_ascii_case(name)
        {
            return tail.trim_start();
        }
    }
    text
}

fn label(text: &str) -> Option<(u32, &str)> {
    let (first, rest) = text.split_at_checked(1)?;
    let b = first.as_bytes()[0];
    b.is_ascii_uppercase().then(|| (1 << (b - b'A'), rest))
}

fn row_heading(line: &str) -> Option<(u32, &str)> {
    let bold = line.strip_prefix("**");
    let field = named_field(bold.unwrap_or(line));
    let (bit, rest) = if let Some(parenthesized) = field.strip_prefix('(') {
        let (bit, tail) = label(parenthesized)?;
        (bit, tail.strip_prefix(')')?)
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
            })?
    } else {
        rest.strip_prefix(':')?
    };
    Some((bit, body.trim_start()))
}

fn verdict_word(text: &str) -> Option<bool> {
    let text = text.trim().strip_suffix('.').unwrap_or(text.trim());
    if text.eq_ignore_ascii_case("correct") || text.eq_ignore_ascii_case("true") {
        Some(true)
    } else if text.eq_ignore_ascii_case("incorrect") || text.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn assertion(sentence: &str) -> Option<(u32, bool)> {
    let (bit, rest) = label(named_field(without_connector(sentence)))?;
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
        ],
    )
    .unwrap_or(line);
    verdict_word(field)
}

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
    let criterion = selection(line).or_else(|| {
        let field = after_lead(line.trim(), &["**conclusion**:", "**conclusion:**"])?;
        field.get(..4)?.eq_ignore_ascii_case("the ").then_some(())?;
        selection(field)
    });
    let Some((wants_true, "")) = criterion else {
        return false;
    };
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
        let heading = row_heading(text);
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
            qualified(word)
                || super::binding::disowns_calculation(&lower, word)
                || (matches!(word, "part" | "parts")
                    && !super::binding::mathematical_part(&lower, word))
        }) || [
            "do not read",
            "not sure",
            "not certain",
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
