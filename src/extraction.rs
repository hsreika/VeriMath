mod exponential;
pub(crate) use exponential::{
    check_exponential, check_indexed_power, check_sequence, sequence_heading,
};
mod affine;
pub(crate) use affine::check_affine_expression;
mod polynomial;
pub(crate) use polynomial::check_polynomial_expression;
mod approximation;
mod cartesian;
pub(crate) use cartesian::claims::{LineFact, LineHistory, prior_line_claims};
pub(crate) use cartesian::conic::{ConicFact, conic_claims, locus_heading};
pub(crate) use cartesian::rewrites::{AxisBinding, PriorEquation, append_steps, prior_results};
pub(crate) use cartesian::{check_cartesian_line, check_equation, check_graph, worked_equations};
mod calculation;
mod choice_subject;
mod choices;
mod computed_choice;
mod domain_intro;
pub(crate) use domain_intro::check_domain_history;
mod real_history;
pub(crate) use real_history::{IntervalPremises, IntervalRole, interval_premise};
mod listed_set;
mod marked_quantity;
mod operand;
mod option_review;
mod scalar;
mod shape;
pub(crate) use listed_set::{check_integer_list, check_listed_set};
pub(crate) use marked_quantity::check_measurement;
pub(crate) use scalar::{ScalarHistory, check_scalar};
mod percentage;
pub(crate) use percentage::check_percentage;
pub(crate) use shape::{
    check_automatic_tuple, check_ratio_heading, check_shape, parameter_heading,
    standalone_constraint,
};
mod binding;
mod box_instruction;
mod named_tuple;
mod open_range;
mod tuple_set;
pub(crate) use binding::{ScalarLabel, check_single, point_claims, point_label};
pub(crate) use named_tuple::{check_named_tuple, tuple_heading_names};
pub(crate) use open_range::{open_range_history, prior_bounds};

use crate::units::Suffix;
use crate::{AnswerType, Domain, Extraction, Fault, Status};
use approximation::{approximate_box_history, completion_declaration, marked_approximation};

fn declaration<'a>(line: &'a str, domain: &Domain) -> Option<&'a str> {
    let trimmed = line.trim();
    if trimmed.starts_with('#') {
        let indent = &line[..line.len() - line.trim_start().len()];
        if indent.len() > 3 || !indent.bytes().all(|c| c == b' ') {
            return None;
        }
        return markdown_declaration(trimmed);
    }
    let line = trimmed;
    if line.starts_with("**") {
        return markdown_declaration(line);
    }
    plain_declaration(without_connector(line), domain)
}

fn plain_declaration<'a>(line: &'a str, domain: &Domain) -> Option<&'a str> {
    let leads: &[&str] = match line.as_bytes().first().map(u8::to_ascii_lowercase) {
        Some(b'a') => &["answer:"],
        Some(b'f') => &["final answer:", "final:"],
        Some(b't') => &[
            "the final answer is",
            "the correct answer is",
            "the answer is",
        ],
        Some(b'm') => &["my final answer is", "my answer is"],
        _ => &[],
    };
    let value = after_lead(line, leads);
    match (value, domain) {
        (None, Domain::Choices(_)) => choices::record(line),
        (None, Domain::TupleSet) => tuple_set::record(line),
        _ => value,
    }
}

fn after_lead<'a>(line: &'a str, leads: &[&str]) -> Option<&'a str> {
    leads.iter().find_map(|lead| {
        let (head, rest) = line.split_at_checked(lead.len())?;
        if !head.eq_ignore_ascii_case(lead) {
            return None;
        }
        if lead.ends_with(':') {
            return Some(rest.trim());
        }
        if rest.is_empty() || rest.starts_with(':') || rest.starts_with(char::is_whitespace) {
            let rest = rest.trim_start();
            return Some(rest.strip_prefix(':').unwrap_or(rest).trim());
        }
        None
    })
}

fn assignment_declaration<'a>(line: &'a str, domain: &Domain) -> Option<&'a str> {
    if !matches!(domain, Domain::Assignments(_)) {
        return None;
    }
    field_heading(line)
}

fn field_heading(line: &str) -> Option<&str> {
    after_lead(
        without_connector(line.trim()),
        &[
            "the values are",
            "the real numbers are",
            "the coefficients are",
            "the parameters are",
        ],
    )
}

pub(crate) fn written_fields(
    input: &str,
    mode: Extraction,
    domain: &Domain,
) -> Option<crate::assignments::Fields> {
    let end = input.trim_end();
    // Every inferred record needs at least two equal signs. A completion
    // can span lines only between the display delimiters and its body.
    // If the closing delimiter is on its own line the plain fallback
    // cannot produce fields, so the last body line covers both cases.
    if mode != Extraction::Strict {
        let display = if mode == Extraction::Completion {
            end.strip_suffix(r"\]")
        } else {
            None
        };
        let tail = display.map_or(end, str::trim_end);
        let bytes = tail.as_bytes();
        let mut markers = memchr::memrchr2_iter(b'=', b'\n', bytes);
        if bytes[markers.next()?] != b'=' || bytes[markers.next()?] != b'=' {
            return None;
        }
        if display.is_some()
            && let Some((_, record)) = assignment_display(end)
        {
            return crate::assignments::Fields::written(record);
        }
    }
    let line = &end[memchr::memrchr(b'\n', end.as_bytes()).map_or(0, |i| i + 1)..];
    if mode == Extraction::Strict && !line.contains('=') {
        return None;
    }
    let text = if mode == Extraction::Strict {
        input
    } else {
        declaration(line, domain)
            .or_else(|| field_heading(line))
            .unwrap_or(line)
    };
    crate::assignments::Fields::written(text)
}

#[test]
fn written_assignments_require_two_fields_on_the_body_line() {
    let domain = Domain::Math('x', AnswerType::Auto);
    for whitespace in ["", "\n", "\r\n  ", "\n\t\n\u{2003}"] {
        let text =
            format!("Prior a = 9\n\\[{whitespace}\\boxed{{a=1}}, \\boxed{{b=2}}{whitespace}\\]");
        let fields = written_fields(&text, Extraction::Completion, &domain).unwrap();
        assert_eq!(fields, crate::assignments::Fields::parse("a,b").unwrap());
        let single = format!("a = 1\n\\[{whitespace}\\boxed{{b=2}}{whitespace}\\]");
        assert!(written_fields(&single, Extraction::Completion, &domain).is_none());
    }
    let separate = "a=1,\nb=2";
    assert!(written_fields(separate, Extraction::Strict, &domain).is_some());
    assert!(written_fields(separate, Extraction::Completion, &domain).is_none());
    assert!(written_fields(separate, Extraction::FinalLine, &domain).is_none());
}

fn assignment_display(text: &str) -> Option<(&str, &str)> {
    let end = text.trim_end().strip_suffix(r"\]")?.trim_end();
    // The trimmed record must fit on one line. Check that line before
    // searching a potentially long completion for the opening delimiter.
    if !end.rsplit('\n').next()?.contains('=') {
        return None;
    }
    let (prefix, body) = end.rsplit_once(r"\[")?;
    let record = body.trim();
    (record.starts_with(r"\boxed{")
        && record.contains('=')
        && record.matches(r"\boxed{").nth(1).is_some()
        && !record.contains(['\r', '\n']))
    .then_some((prefix, record))
}

fn without_connector(line: &str) -> &str {
    let prefixes: &[&str] = match line.as_bytes().first().map(u8::to_ascii_lowercase) {
        Some(b't') => &["therefore,", "thus,"],
        Some(b'h') => &["hence,"],
        Some(b's') => &["so,"],
        _ => return line,
    };
    for prefix in prefixes {
        if let Some((head, rest)) = line.split_at_checked(prefix.len())
            && head.eq_ignore_ascii_case(prefix)
        {
            return rest.trim_start();
        }
    }
    line
}

// A decimal point or punctuation inside a word does not start an answer sentence.
fn sentence_starts(line: &str) -> impl DoubleEndedIterator<Item = (&str, &str)> {
    // Only two UTF-8 leading bytes can start a non-ASCII terminator here.
    // Skip the rest of each calculation without decoding every character.
    line.bytes().enumerate().filter_map(|(i, byte)| {
        let width = match byte {
            b'.' | b'!' | b'?' | b';' => 1,
            0xe3 | 0xef if line[i..].starts_with(['。', '．', '！', '？', '；']) => 3,
            _ => return None,
        };
        let (before, after) = line.split_at(i + width);
        let tail = after.trim_start();
        (width > 1 || after.len() != tail.len()).then_some((before, tail))
    })
}

fn inline_choice<'a>(text: &'a str, line: &'a str, domain: &Domain) -> Option<(&'a str, &'a str)> {
    let Domain::Choices(labels) = domain else {
        return None;
    };
    let (before, sentence) = sentence_starts(line.trim_end()).next_back()?;
    let intro = without_connector(sentence);
    if intro.len() == sentence.len() {
        return None;
    }
    let value = plain_declaration(intro, domain)?;
    // The connector must follow a completed calculation. A second selection,
    // quotation or example on the same line is not evidence for a new choice.
    let result = before.strip_suffix('.')?.trim_end();
    if !(result.ends_with(|c: char| c.is_ascii_digit())
        || result.ends_with(r"\)")
        || result.ends_with(r"\]")
        || result.ends_with('$'))
        || result.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(word.as_bytes(), [c @ b'A'..=b'Z'] if labels & (1 << (c - b'A')) != 0)
                || [
                    "suppose",
                    "assuming",
                    "pretend",
                    "quote",
                    "quoted",
                    "illustration",
                ]
                .iter()
                .any(|marker| word.eq_ignore_ascii_case(marker))
        })
    {
        return None;
    }
    let start = pos(text, before);
    let history = &text[..start + before.len()];
    (may_introduce_answer(history, domain)
        && may_introduce_answer(&text[..start], domain)
        && choices::clear_introduction(&text[..start], *labels))
    .then_some((value, history))
}

fn answer_title(title: &str) -> bool {
    ["answer", "final answer", "correct answer"]
        .iter()
        .any(|name| title.eq_ignore_ascii_case(name))
}

fn without_closing_hashes(line: &str) -> &str {
    let stem = line.trim_end_matches('#');
    if stem.ends_with([' ', '\t']) {
        stem.trim_end()
    } else {
        line
    }
}

fn markdown_declaration(line: &str) -> Option<&str> {
    let line = if line.starts_with('#') {
        let title = line.trim_start_matches('#');
        if line.len() - title.len() > 6 || !title.starts_with([' ', '\t']) {
            return None;
        }
        let title = without_closing_hashes(title.trim_start());
        if !title.starts_with("**") {
            let (name, value) = title
                .split_once(':')
                .unwrap_or((title, &title[title.len()..]));
            return answer_title(name).then(|| value.trim());
        }
        title
    } else {
        line
    };
    let (heading, rest) = line.strip_prefix("**")?.split_once("**")?;
    if !answer_title(heading.strip_suffix(':').unwrap_or(heading)) {
        return None;
    }
    let value = if heading.ends_with(':') {
        rest
    } else if let Some(value) = rest.strip_prefix(':') {
        value
    } else if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        rest
    } else {
        return None;
    };
    Some(value.trim())
}

// All of the heading markers checked here have at least six ASCII
// bytes. Check 32 overlapping starts with five lookahead bytes. The
// compiler can vectorize the fixed, branch-free loop. Every potential
// match and the remaining suffix still undergo the full grammar check.
#[inline]
fn heading_window(bytes: &[u8], possible: impl Fn(&[u8]) -> bool) -> usize {
    let mut start = 0;
    while let Some(window) = bytes[start..].first_chunk::<37>() {
        let mut found = false;
        for i in 0..32 {
            found |= possible(&window[i..i + 6]);
        }
        if found {
            break;
        }
        start += 32;
    }
    start
}

// Every plain or Markdown math declaration contains "answer" or "final:".
// Keep the entire first possible line. Resume skipping only after
// the grammar has ruled out a heading awaiting a value.
fn math_declaration_history(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let start = heading_window(bytes, |s| {
        let first = s[0] | 32;
        ((first == b'a') & ((s[3] | 32) == b'w')) | ((first == b'f') & (s[5] == b':'))
    });
    let end = memchr::memchr3_iter(b'w', b'W', b':', &bytes[start..])
        .map(|i| i + start)
        .find(|&i| {
            let (prefix, word) = if bytes[i] == b':' {
                (5, b"final:")
            } else {
                (3, b"answer")
            };
            i >= prefix
                && bytes
                    .get(i - prefix..i - prefix + word.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(word))
        })?;
    Some(&text[text[..end].rfind('\n').map_or(0, |i| i + 1)..])
}

#[test]
fn scalar_history_resumes_only_after_ruling_out_a_declaration() {
    let domain = Domain::Math('x', AnswerType::Auto);
    let prior = "We seek an answer.\nMore work.\nAn answer must be real.\n";
    for (body, conflict) in [
        ("A calculation follows.\nThe root is positive.", false),
        ("Final answer:\n\n", false),
        ("Final answer:\r\n  \n  3", true),
        ("More steps.\n**Answer:** 3", true),
        ("More steps.\nFinal: 3", true),
    ] {
        let text = format!("{prior}{body}");
        assert_eq!(
            scan_declarations(&text, &domain, None, false),
            conflict,
            "{text}"
        );
        assert_eq!(
            scan_declarations(&text, &domain, None, true),
            conflict,
            "{text}"
        );
    }
}

#[test]
fn math_declaration_filter_preserves_first_candidate_at_every_alignment() {
    for prefix in ["", "λ", "计算。", "🙃"] {
        for len in 0..80 {
            let padding = format!("{prefix}{}\n", "x".repeat(len));
            for title in ["answer", "FiNaL:", "ANSWER", "final:", "AnSwEr"] {
                for suffix in ["", " 17", "\nMore work follows.\nAnswer: 18"] {
                    let tail = format!("{title}{suffix}");
                    assert_eq!(
                        math_declaration_history(&format!("{padding}{tail}")),
                        Some(tail.as_str())
                    );
                }
            }
        }
    }
}

// Index two adjacent three-byte windows in each selection cue. Every cue
// contains at least one of its two windows at an even byte offset. A hit
// still needs the complete ASCII comparison and the original grammar.
fn choice_declaration_history(text: &str) -> Option<&str> {
    const CUES: [(&[u8], usize); 12] = [
        (b"answer", 1),
        (b"final:", 2),
        (b"correct", 1),
        (b"choose", 2),
        (b"chose", 0),
        (b"select", 0),
        (b"pick", 0),
        (b"choice", 1),
        (b"option", 0),
        (b"the false ", 4),
        (b"the true ", 4),
        (b" is given by ", 4),
    ];
    const fn key(a: u8, b: u8, c: u8) -> usize {
        ((a as usize & 31) << 5) ^ (b as usize & 31) ^ ((c as usize & 31) << 2)
    }
    const INDEX: [u8; 1024] = {
        let mut index = [0; 1024];
        let mut i = 0;
        while i < CUES.len() * 2 {
            let (cue, start) = CUES[i / 2];
            let at = start + i % 2;
            let slot = key(cue[at], cue[at + 1], cue[at + 2]);
            assert!(index[slot] == 0);
            index[slot] = (i + 1) as u8;
            i += 1;
        }
        index
    };
    let bytes = text.as_bytes();
    for (i, triple) in bytes.windows(3).enumerate().step_by(2) {
        let hit = INDEX[key(triple[0], triple[1], triple[2])];
        if hit == 0 {
            continue;
        }
        let index = usize::from(hit) - 1;
        let (cue, start) = CUES[index / 2];
        let at = start + index % 2;
        if i >= at
            && bytes[i - at..]
                .get(..cue.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(cue))
        {
            // Only a claimed selection ("my choice was A") needs a
            // standalone noun cue. "Option A" in an enumeration need
            // not start a full scan. Other forms have their own cues.
            if cue == b"correct" {
                // Both a labelled record and an assertion about the
                // correct/incorrect statement require a following noun.
                let rest = &text[i - at + cue.len()..];
                if !rest.starts_with(char::is_whitespace) {
                    continue;
                }
            } else if matches!(cue, b"choice" | b"option") {
                let rest = text[i - at + cue.len()..].trim_start();
                let verb = rest.strip_prefix(':').unwrap_or(rest).trim_start();
                if choices::selection_verb(verb).is_none() {
                    continue;
                }
            }
            return Some(&text[text[..i].rfind('\n').map_or(0, |j| j + 1)..]);
        }
    }
    None
}

#[test]
fn choice_history_indexes_both_alignments_and_keeps_the_first_line() {
    for cue in [
        "Answer: C",
        "Final: C",
        "correct statement is C",
        "I choose C",
        "I chose C",
        "I select C",
        "I pick C",
        "My choice is C",
        "My option was C",
        "The false claim",
        "The true claim",
        "x is given by choice C",
    ] {
        for pad in ["", " ", "α", "字", "🧭", "é x"] {
            let line = format!("{pad}{}\nAnswer: D", cue.to_ascii_uppercase());
            let history = format!("We compare α and β.\n{line}");
            assert_eq!(
                choice_declaration_history(&history),
                Some(line.as_str()),
                "{cue} after {pad}"
            );
        }
    }
    for text in ["a pic", "🧭cho", "sel", "Option A", "選択肢", "the fal"] {
        assert!(choice_declaration_history(text).is_none());
    }
}

fn already_answered(context: &str, domain: &Domain, selected: Option<&str>) -> bool {
    let conflict = scan_declarations(context, domain, selected, true);
    debug_assert_eq!(
        conflict,
        scan_declarations(context, domain, selected, false)
    );
    conflict
}

// A declaration with an answer, including one split across two lines, must
// not be overwritten by a later answer. Ignore a heading still awaiting its value.
fn scan_declarations(
    mut context: &str,
    domain: &Domain,
    selected: Option<&str>,
    filter: bool,
) -> bool {
    let mut awaiting_value = false;
    while !context.is_empty() {
        // Once a heading has been read, its value can be on an unmarked
        // line. Never skip the next nonempty line in that case.
        if filter && !awaiting_value {
            let history = match domain {
                Domain::Math(..) | Domain::Multivariate(_) => math_declaration_history(context),
                Domain::Choices(_) => choice_declaration_history(context),
                _ => Some(context),
            };
            let Some(history) = history else {
                return false;
            };
            context = history;
        }
        let (line, tail) = context.split_once('\n').unwrap_or((context, ""));
        context = tail;
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            continue;
        }
        // A conflicting selection requires a standalone uppercase
        // letter. Even one outside the rubric can contradict the answer.
        // An empty or malformed declaration still counts independently.
        let plausible = selected.filter(|_| choices::mentions_label(line, choices::ALL_LABELS));
        let conflicts =
            |part: &str| plausible.is_some_and(|value| choices::conflicting_statement(part, value));
        let whole = completion_declaration(line, domain)
            .map(|(value, _)| value)
            .or_else(|| {
                // A connector can introduce a formatted claim just as it
                // can introduce a plain one. Count it in the history only.
                let start = line.trim();
                let tail = without_connector(start);
                if tail.len() < start.len() && tail.starts_with(['*', '#']) {
                    markdown_declaration(tail)
                } else {
                    None
                }
            })
            .or_else(|| assignment_declaration(line, domain))
            .or_else(|| conflicts(line).then_some(line));
        if awaiting_value && whole.is_none() {
            return true;
        }
        let declared = whole.or_else(|| {
            sentence_starts(line.trim_end()).find_map(|(_, tail)| {
                let tail = without_connector(tail);
                if tail.starts_with("**") || tail.starts_with('#') {
                    markdown_declaration(tail).or_else(|| conflicts(tail).then_some(tail))
                } else {
                    plain_declaration(tail, domain)
                        .or_else(|| assignment_declaration(tail, domain))
                        .or_else(|| conflicts(tail).then_some(tail))
                }
            })
        });
        match declared {
            Some("") => awaiting_value = true,
            Some(_) => return true,
            None => {}
        }
    }
    false
}

// Keep short, case-insensitive markers off the heap. Lowercasing
// touches ASCII bytes only, so all UTF-8 offsets stay valid.
fn lowercase<'a>(text: &'a str, scratch: &'a mut [u8]) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    if let Some(buf) = scratch.get_mut(..text.len()) {
        if !text.bytes().any(|c| c.is_ascii_uppercase()) {
            return Cow::Borrowed(text);
        }
        buf.copy_from_slice(text.as_bytes());
        buf.make_ascii_lowercase();
        Cow::Borrowed(std::str::from_utf8(buf).expect("ASCII case conversion preserves UTF-8"))
    } else {
        Cow::Owned(text.to_ascii_lowercase())
    }
}

// Use byte boundaries only when every character is ASCII. In particular,
// a typographic apostrophe inside a contraction belongs to the word.
fn any_word(text: &str, contractions: bool, mut test: impl FnMut(&str) -> bool) -> bool {
    if !text.is_ascii() {
        return text
            .split(|c: char| !(c.is_alphabetic() || contractions && matches!(c, '\'' | '’')))
            .any(|word| !word.is_empty() && test(word));
    }
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        if !b.is_ascii_alphabetic() && !(contractions && b == b'\'') {
            if i > start && test(&text[start..i]) {
                return true;
            }
            start = i + 1;
        }
    }
    start < text.len() && test(&text[start..])
}

#[test]
fn word_scan_keeps_contractions_and_multilingual_boundaries() {
    for text in [
        "Don't take A's value.",
        "Don’t. 前面的。a\u{301} A₁ :π",
        "A'\nB",
    ] {
        for contractions in [false, true] {
            let mut expected = text
                .split(|c: char| !(c.is_alphabetic() || contractions && matches!(c, '\'' | '’')))
                .filter(|word| !word.is_empty());
            assert!(!any_word(text, contractions, |word| expected.next() != Some(word)));
            assert!(expected.next().is_none());
        }
    }
}

#[inline]
fn disclaims_answer(word: &str) -> bool {
    matches!(
        word,
        "not"
            | "never"
            | "cannot"
            | "except"
            | "reject"
            | "rejected"
            | "exclude"
            | "excluded"
            | "incorrect"
            | "wrong"
            | "false"
            | "possibly"
            | "maybe"
            | "perhaps"
            | "might"
            | "could"
            | "guess"
            | "example"
            | "candidate"
            | "alternative"
            | "either"
            | "or"
    ) || word.ends_with("n't")
        || word.ends_with("n’t")
}

// A new answer sentence cannot complete a request to withhold, guess or illustrate
// the next value. Read past a pending answer heading to check the preceding line.
fn may_introduce_answer(prior: &str, domain: &Domain) -> bool {
    may_introduce_record(prior, domain, matches!(domain, Domain::TupleSet))
}

fn may_introduce_record(prior: &str, domain: &Domain, complete_list: bool) -> bool {
    let last = prior
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && declaration(line, domain) != Some(""));
    last.is_none_or(|line| {
        if matches!(line, r"\]" | r"\)" | "$$") {
            return true;
        }
        if !line.ends_with(['.', '!']) {
            return false;
        }
        let mut buf = [0; 96];
        let lower = lowercase(line, &mut buf);
        if complete_list && (lower.starts_with("for ") || lower.contains(" for ")) {
            return false;
        }
        !lower
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
            .any(|word| {
                disclaims_answer(word)
                    || ((matches!(domain, Domain::Assignments(_)) || complete_list)
                        && matches!(
                            word,
                            "suppose"
                                | "possible"
                                | "conditionally"
                                | "candidates"
                                | "alternatives"
                                | "examples"
                        ))
                    || (complete_list
                        && matches!(
                            word,
                            "partial"
                                | "subset"
                                | "some"
                                | "sample"
                                | "when"
                                | "provided"
                                | "only"
                                | "under"
                                | "assuming"
                                | "supposing"
                                | "pretend"
                                | "quote"
                                | "quoted"
                        ))
                    || matches!(
                        word,
                        "if" | "unless" | "hypothetical" | "discard" | "ignore"
                    )
            })
    })
}

// Stop as soon as the previous word settles the qualifier. Walking
// the full sentence first is costly on long unpunctuated derivations.
fn intro_words(mut text: &str) -> impl Iterator<Item = &str> {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
    std::iter::from_fn(move || {
        let end = text.trim_end_matches(|c| !word(c) && !matches!(c, '.' | '!' | '?' | ';'));
        text = end.trim_end_matches(word);
        (text.len() < end.len()).then_some(&end[text.len()..])
    })
}

#[test]
fn intro_scan_matches_sentence_boundaries_and_lowercasing() {
    for prior in [
        "",
        "IGNORE THIS",
        "I won't",
        "∴ 答案",
        "ภาคหนึ่ง",
        "DON’T",
        "3×π",
    ] {
        for boundary in [".", "?", ";", "!", ",", "，", "\r\n", ""] {
            for ending in ["", "**", " the final ansWer is", " *it’s* 3", "🧮β’s"] {
                let text = format!("{prior}{boundary}{ending}");
                let expected = text
                    .rsplit(['.', '?', ';', '!'])
                    .next()
                    .unwrap()
                    .rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
                    .filter(|w| !w.is_empty());
                assert!(intro_words(&text).eq(expected));
                for n in [0, 4, 16, 96] {
                    let mut buf = [0; 96];
                    assert_eq!(lowercase(&text, &mut buf[..n]), text.to_ascii_lowercase());
                }
            }
        }
    }
}

// Match the rightmost comma or line break without walking the entire
// history to classify its encoding. A UTF-8 comma can straddle a window,
// so look up the two preceding bytes in the original slice.
fn last_clause_start(tail: &str) -> usize {
    const COMMA: &[u8] = "，".as_bytes();
    let bytes = tail.as_bytes();
    let mut end = bytes.len();
    while end > 0 {
        let start = end.saturating_sub(256);
        let ascii = memchr::memrchr3(b',', b'\n', b'\r', &bytes[start..end]).map(|i| start + i + 1);
        let from = ascii.unwrap_or(start);
        for hit in memchr::memchr_iter(COMMA[2], &bytes[from..end]).rev() {
            let after = from + hit + 1;
            if bytes[..after].ends_with(COMMA) {
                return after;
            }
        }
        if let Some(after) = ascii {
            return after;
        }
        end = start;
    }
    0
}

#[test]
fn clause_boundaries_match_unicode_split_across_windows() {
    for prefix in ["", "ASCII", "αβ\u{8c}𐀌", "甲，乙", "\r\n", "one，two,three"] {
        for delimiter in ["", ",", "\r", "\n", "，", "、", "\u{8c}", "𐀌"] {
            for width in [
                0, 1, 31, 127, 128, 253, 254, 255, 256, 257, 509, 510, 511, 512,
            ] {
                let s = format!("{prefix}{delimiter}{}", "a".repeat(width));
                let expected = s.rsplit([',', '\n', '\r', '，']).next().unwrap();
                assert_eq!(&s[last_clause_start(&s)..], expected);
            }
        }
    }
}

fn qualified_intro(context: &str, domain: &Domain) -> bool {
    // Walk backwards over the words that can introduce the boxed value.
    // A qualifier inside the question's subject (e.g. "numbers that are
    // not divisible by four") does not thereby qualify the submitted answer.
    let lead = context.trim_end();
    if lead.ends_with('?') {
        return true;
    }
    let stem = lead.trim_end_matches(['.', ';']);
    // The loop below skips "is". Handle that frequent suffix once.
    let sentence = stem.strip_suffix(" is").unwrap_or(stem);
    let mut words = intro_words(sentence);
    // Crossing a connector like "it" in "I guess it is" is safe only
    // within the same clause. Ignore earlier rejected options and premises.
    let mut bridge = None;
    let mut before_be = false;
    while let Some(word) = words.next() {
        if bridge.is_some_and(|start| pos(sentence, word) < start) {
            break;
        }
        let mut buf = [0; 16];
        let lower = lowercase(word, &mut buf);
        let word = lower.as_ref();
        match word {
            "is" | "are" | "was" | "be" | "as" | "a" | "an" | "the" | "this" | "following"
            | "answer" | "option" | "number" | "value" | "result" | "choice" | "sure"
            | "certain" => {}
            "guessing" | "tentative" | "tentatively" | "probably" | "presumably" | "unlikely"
            | "uncertain" | "unsure" | "doubt" | "suspect" | "whether" | "hypothetical"
            | "provisional" | "provisionally" => return !lead.ends_with(['.', ';']),
            "may" => return before_be,
            "if" if bridge.is_some() => return true,
            "periodic" | "family" | "progression" | "solutions" | "solution"
                if matches!(domain, Domain::Periodic(_)) => {}
            "it" | "that" | "would" | "should" | "final" | "correct" | "actual" | "my"
            | "solution" | "convinced" => {
                if lead.ends_with(['.', ';']) {
                    return false;
                }
                bridge.get_or_insert_with(|| {
                    let tail = sentence
                        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '，'));
                    last_clause_start(tail)
                });
            }
            "about" if bridge.is_some() => return false,
            "approximate" | "approximately" | "approx" | "roughly" | "about" | "estimate"
            | "estimated" | "approximation" | "rounded" => return true,
            "bound" | "bounds" | "than" | "most" | "least" | "from" => {
                let patterns: &[&str] = match word {
                    "bound" | "bounds" => &["upper", "lower"],
                    "than" => &["less", "greater", "rather", "more"],
                    "most" | "least" => &["at"],
                    _ => &["different"],
                };
                return words
                    .next()
                    .is_some_and(|prior| patterns.iter().any(|p| prior.eq_ignore_ascii_case(p)));
            }
            "close" | "instead" => return true,
            "set" | "finite" | "singleton"
                if matches!(
                    domain,
                    Domain::Math(_, AnswerType::Set) | Domain::Periodic(_)
                ) => {}
            "of" | "to" | "equal" | "equals" | "choose" | "submit" | "use" | "select" | "write"
            | "give" | "take" | "report" | "pick" | "include" | "return" | "accept" | "exactly"
            | "actually" | "necessarily" => {}
            _ => return disclaims_answer(word),
        }
        before_be = word == "be";
    }
    false
}

fn ambiguous(message: &'static str) -> Fault {
    Fault::new(Status::Inconclusive, message)
}

fn check_answer_history(prior: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    check_final_history(prior, domain, at, None)
}

fn check_final_history(
    prior: &str,
    domain: &Domain,
    at: usize,
    field: Option<&str>,
) -> Result<(), Fault> {
    let selected = if matches!(domain, Domain::Choices(_)) {
        field
    } else {
        None
    };
    if selected.is_some_and(|field| choices::conflicting_link(prior, field, domain))
        || already_answered(prior, domain, selected)
    {
        return Err(ambiguous("multiple final answer declarations").at(at));
    }
    if matches!(domain, Domain::Choices(_)) && choices::qualified_history(prior, domain) {
        return Err(ambiguous("choice follows a qualified introduction").at(at));
    }
    if matches!(domain, Domain::TupleSet) && tuple_set::ambiguous_history(prior, domain) {
        return Err(
            ambiguous("tuple set follows a separate box or a qualified introduction").at(at),
        );
    }
    Ok(())
}

pub(crate) fn pos(input: &str, slice: &str) -> usize {
    slice.as_ptr() as usize - input.as_ptr() as usize
}

/// Both slices belong to one validated response. Earlier claims live
/// in the visible portion. Diagnostic offsets always use the full input.
#[derive(Clone, Copy)]
pub(crate) struct AnswerSource<'a> {
    pub input: &'a str,
    pub visible: &'a str,
}

impl<'a> AnswerSource<'a> {
    fn prefix(self, answer: &str) -> &'a str {
        debug_assert!(pos(self.input, self.visible) + self.visible.len() <= self.input.len());
        debug_assert!(pos(self.visible, answer) + answer.len() <= self.visible.len());
        visible_prefix(self.visible, answer)
    }
}

fn record_prefix<'a>(input: &'a str, answer: &str) -> Result<&'a str, Fault> {
    let visible = without_reasoning(input)?;
    Ok(visible_prefix(visible, answer))
}

const DELIMITERS: [(&str, &str); 4] = [(r"\[", r"\]"), ("$$", "$$"), (r"\(", r"\)"), ("$", "$")];

// Read exactly one display, including delimiters and any sentence period.
fn following_display(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    for (open, close) in DELIMITERS {
        let Some(display) = rest.strip_prefix(open) else {
            continue;
        };
        let (body, after) = display.split_once(close)?;
        let body = body.trim();
        // A separately displayed record contains one complete expression.
        // Multiple visible math lines are outside the proof grammar.
        if body.is_empty() || body.contains(['\n', '\r']) {
            return None;
        }
        let after = after.trim_start_matches([' ', '\t', '\r']);
        let after = after
            .strip_prefix('.')
            .unwrap_or(after)
            .trim_start_matches([' ', '\t', '\r']);
        return (after.is_empty() || after.starts_with('\n')).then_some((body, after.trim_start()));
    }
    None
}

pub(crate) fn visible_prefix<'a>(visible: &'a str, answer: &str) -> &'a str {
    let prefix = &visible[..pos(visible, answer)];
    let heading = prefix.trim_end().strip_suffix(r"\boxed{").unwrap_or(prefix);
    // Strip only the current math opener. A preceding display may itself
    // end in dollars, and its closing delimiter belongs to the history.
    let trimmed = heading.trim_end();
    [r"\(", r"\[", "$$", "$"]
        .into_iter()
        .find_map(|opener| trimmed.strip_suffix(opener))
        .unwrap_or(heading)
}

// An earlier division may carry a restriction that vanished from the
// conclusion. Permit positive integer divisors and a repetition of the
// exact outer denominator only. Bound nested-brace scans independently.
fn safe_divisors(prior: &str, answer: &str) -> bool {
    if domain_intro::has_division_sign(prior)
        || prior.contains(r"\div")
        || prior.contains(r"\over")
        || prior.contains("^{-")
    {
        return false;
    }
    let denominator = |text| {
        let (_, tail) = split_closing_brace(text)?;
        split_closing_brace(tail.strip_prefix('{')?)
    };
    let outer = [r"\frac{", r"\tfrac{", r"\dfrac{"]
        .iter()
        .find_map(|lead| answer.strip_prefix(lead))
        .and_then(denominator)
        .filter(|(_, tail)| tail.is_empty())
        .map(|(d, _)| d.trim());
    for (count, (at, _)) in prior
        .match_indices("frac")
        .filter(|(at, _)| {
            prior[..*at].ends_with('\\')
                || prior[..*at].ends_with(r"\d")
                || prior[..*at].ends_with(r"\t")
        })
        .enumerate()
    {
        if count >= 16 {
            return false;
        }
        let Some((d, _)) = prior[at + 4..]
            .trim_start()
            .strip_prefix('{')
            .and_then(denominator)
        else {
            return false;
        };
        let d = d.trim();
        if Some(d) != outer
            && (!d.bytes().all(|c| c.is_ascii_digit()) || !d.bytes().any(|c| c != b'0'))
        {
            return false;
        }
    }
    true
}

pub(crate) fn standalone_real_set(visible: &str, answer: &str, domain: &Domain) -> bool {
    let lead = visible_prefix(visible, answer).trim();
    !crate::parser::crosses_line(lead)
        && (standalone_lead(lead, domain)
            || open_range::typed_heading(lead)
                && open_range::range_parameter(lead)
                    .is_none_or(|c| matches!(domain,Domain::Math(name,_) if c == *name)))
}

pub(crate) fn standalone_answer(visible: &str, answer: &str, domain: &Domain) -> bool {
    standalone_lead(visible_prefix(visible, answer), domain)
}

fn standalone_lead(lead: &str, domain: &Domain) -> bool {
    let lead = lead.trim();
    lead.is_empty() || (!lead.contains('\n') && declaration(lead, domain) == Some(""))
}

// Numeric answers normally go through the scalar claim checker. A
// separate formula in the variable can simplify to a number too.
pub(crate) fn may_repeat_fraction(prior: &str, variable: char) -> bool {
    let prior = prior.trim_start();
    if prior.is_empty() {
        return false;
    }
    // An introductory sentence can only precede one terminal display.
    // A longer span between delimiters is a derivation, or exceeds
    // terminal_math's bound on a single formula.
    let first = polynomial::formula_lead(prior);
    if !first.starts_with(|c: char| {
        c == variable
            || matches!(
                c,
                '0'..='9' | '\\' | '$' | '(' | '{' | '.' | '+' | '−' | '-' | '='
            )
    }) {
        let Some(i) = memchr::memchr2(b'\\', b'$', prior.as_bytes()) else {
            return false;
        };
        let rest = &prior[i..];
        // Count up to four bytes of delimiters around the body.
        if let Some(tail) = rest.as_bytes().get(calculation::DISPLAY_BYTES + 4..)
            && memchr::memrchr2(b'\\', b'$', tail).is_some()
        {
            return false;
        }
        return following_display(rest).is_some_and(|(body, tail)| {
            polynomial::mentions_variable(body, variable)
                && memchr::memchr2(b'\\', b'$', tail.as_bytes()).is_none()
        });
    }
    polynomial::mentions_variable(prior, variable)
        && (memchr::memchr3(b'/', b'^', b'\\', prior.as_bytes()).is_some()
            || !prior.is_ascii() && prior.contains(['÷', '⁄', '∕']))
}

// A preceding display must be confirmed even with a declared domain.
// Cancellation in an earlier fraction can remove an excluded input.
pub(crate) fn rational_display<'a>(
    visible: &'a str,
    answer: &str,
    domain: &Domain,
    at: usize,
    budget: &mut crate::Budget,
    submitted: &crate::Value,
) -> Result<Option<&'a str>, Fault> {
    let lead = visible_prefix(visible, answer).trim_end();
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let prior = if declaration(line, domain) == Some("") {
        prior
    } else {
        lead
    };
    match (domain, submitted) {
        (Domain::Math(variable, AnswerType::Auto), crate::Value::Scalar(p)) => {
            return polynomial::repeated_calculation(prior, *variable, p.0.len() <= 1, at);
        }
        (Domain::RationalFunction(variable), _) if polynomial::bare_formula(prior, *variable) => {
            let text = prior.trim();
            return Ok(Some(text.strip_suffix('.').unwrap_or(text).trim_end()));
        }
        _ => {}
    }
    let (work, display) = polynomial::previous_display(prior);
    if !work.trim().is_empty() {
        let Domain::RationalFunction(variable) = domain else {
            return Err(ambiguous("expected an unconditional rational expression").at(at));
        };
        budget.charge(work.len() as u64).map_err(|e| e.at(at))?;
        if polynomial::unconfirmed_rational_work(work, *variable) {
            return Err(ambiguous(
                "an earlier expression may change the rational function or its domain",
            )
            .at(at));
        }
    }
    Ok(display)
}

/// A symbolic conclusion must be self-contained. Earlier substitutions,
/// branches and competing answers cannot silently constrain its parameters.
pub(crate) fn check_symbolic<'a>(
    source: AnswerSource<'a>,
    answer: &str,
    domain: &Domain,
    letters: &[char],
    ring: &Domain,
    budget: &mut crate::Budget,
) -> Result<Option<&'a str>, Fault> {
    let input = source.input;
    let lead = source.prefix(answer).trim_end();
    if lead.is_empty() {
        return Ok(None);
    }
    let at = pos(input, answer);
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let review = || ambiguous("expected one unconditional symbolic expression").at(at);
    let marked = declaration(line, domain) == Some("") || affine::affine_record(line) == Some("");
    let prior = if marked { prior } else { lead };
    let (work, display) = polynomial::previous_display(prior);
    if !marked && (display.is_none() || !work.is_empty()) {
        return Err(review());
    }
    if work.is_empty() {
        return Ok(display);
    }
    check_answer_history(work, domain, at)?;
    let is_name = |s: &str| s.len() == 1 && letters.contains(&(s.as_bytes()[0] as char));
    if domain_intro::has_domain_relation(work)
        || domain_intro::uses_conditional_language(work, is_name)
        || !may_introduce_record(prior, domain, true)
        || !safe_divisors(work, answer)
        || has_code_mark(work)
        || memchr::memchr2(b';', b'?', work.as_bytes()).is_some()
        || work.contains(r"\boxed")
        || affine::has_expression_claim(work)
        || work
            .to_ascii_lowercase()
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|w| {
                disclaims_answer(w)
                    || matches!(
                        w,
                        "for"
                            | "case"
                            | "cases"
                            | "part"
                            | "parts"
                            | "branch"
                            | "assume"
                            | "suppose"
                            | "ignore"
                            | "instead"
                            | "only"
                            | "discard"
                            | "let"
                            | "set"
                            | "approximate"
                            | "approximately"
                            | "undefined"
                            | "restrict"
                            | "odd"
                            | "even"
                            | "modulo"
                            | "mod"
                            | "cancel"
                            | "cancelling"
                            | "canceling"
                            | "divide"
                            | "dividing"
                    )
            })
    {
        return Err(review());
    }
    polynomial::check_work(
        input,
        work,
        display.is_some(),
        polynomial::Parameters::Inferred(letters, ring),
        budget,
    )?;
    Ok(display)
}

/// Accept a standalone formula, optionally preceded by a short note
/// describing the method. A prior assignment, angle convention or
/// restriction could change the meaning even if algebra cancels it.
pub(crate) fn check_elementary(
    input: &str,
    visible: &str,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let prefix = visible_prefix(visible, answer).trim();
    let (method, heading) = prefix.rsplit_once(['.', '\n']).unwrap_or(("", prefix));
    let heading = heading.trim();
    let mut action = false;
    let neutral = method.len() <= 96
        && method
            .split([' ', '-'])
            .filter(|w| !w.is_empty())
            .all(|word| {
                let mut buf = [0; 16];
                if word.len() > buf.len() {
                    return false;
                }
                match lowercase(word, &mut buf).as_ref() {
                    "use" | "used" | "using" | "apply" | "applied" | "applying" | "expand"
                    | "expanded" | "expanding" | "simplify" | "simplifying" => {
                        action = true;
                        true
                    }
                    "we" | "the" | "a" | "an" | "and" | "by" | "with" | "standard" | "sum"
                    | "difference" | "product" | "quotient" | "chain" | "angle" | "double"
                    | "addition" | "trigonometric" | "exponential" | "formula" | "identity"
                    | "rule" | "identities" | "rules" => true,
                    _ => false,
                }
            });
    if neutral
        && (method.is_empty() || action)
        && (without_connector(heading).is_empty()
            || declaration(heading, domain) == Some("")
            || ["thus", "therefore", "hence", "so"]
                .iter()
                .any(|s| heading.eq_ignore_ascii_case(s)))
    {
        return Ok(());
    }
    Err(ambiguous("expected an unconditional elementary function answer").at(pos(input, answer)))
}

/// A function rule can be one branch, an example or an intermediate definition.
/// Only accept a whole visible answer with an unconditional result heading.
pub(crate) fn check_definition(
    source: AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
    polynomial: bool,
) -> Result<(), Fault> {
    let input = source.input;
    let heading = without_connector(source.prefix(answer).trim()).trim();
    if heading.is_empty() || declaration(heading, domain) == Some("") {
        return Ok(());
    }
    let label = heading.trim_end_matches(':').trim_end();
    if label.eq_ignore_ascii_case("the function is")
        || label.eq_ignore_ascii_case("the only solution is")
        || polynomial && label.eq_ignore_ascii_case("the polynomial is")
    {
        return Ok(());
    }
    Err(ambiguous("expected a standalone unconditional function definition").at(pos(input, answer)))
}

/// An intermediate interval (e.g. one case of a union) is not a complete answer.
pub(crate) fn standalone_open_range(
    input: &str,
    answer: &str,
    domain: &Domain,
) -> Result<bool, Fault> {
    let prefix = record_prefix(input, answer)?.trim();
    if prefix.is_empty() {
        return Ok(true);
    }
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    let heading = declaration(line, domain) == Some("") || open_range::typed_heading(line);
    let history = prior.to_ascii_lowercase();
    Ok(heading
        && may_introduce_record(prior, domain, true)
        && !domain_intro::uses_conditional_language(prior, |_| false)
        && (history.is_ascii() || !history.contains(['∞', '∪']))
        // Allow a restatement of the task, but no previous interval claim.
        && !history.lines().any(|line| {
            open_range::competing_claim(line)
                || (open_range::mentions_range(line) || line.contains("solution"))
                && !(["to determine ", "to find ", "we need to find "].iter()
                    .any(|intro| line.trim_start().starts_with(intro))
                    && !line.contains(" is ") && !line.contains(" are "))
        })
        && !history.split(|c: char| !c.is_alphabetic()).any(|word| {
            disclaims_answer(word)
                || matches!(
                    word,
                    "inf"
                        | "infty"
                        | "infinity"
                        | "cup"
                        | "union"
                        | "box"
                        | "boxed"
                        | "case"
                        | "cases"
                        | "part"
                        | "parts"
                        | "partial"
                        | "ignore"
                        | "discard"
                        | "answer"
                )
        }))
}

pub(crate) fn check_linear_operation(
    source: AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
    heading: &str,
    message: &'static str,
) -> Result<(), Fault> {
    let input = source.input;
    let lead = without_connector(source.prefix(answer).trim()).trim();
    let label = lead.trim_end_matches(':').trim_end();
    if lead.is_empty()
        || (!lead.contains(['\n', '\r'])
            && (declaration(lead, domain) == Some("") || label.eq_ignore_ascii_case(heading)))
    {
        return Ok(());
    }
    Err(ambiguous(message).at(pos(input, answer)))
}

pub(crate) fn check_matrix(
    source: AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let prefix = source.prefix(answer).trim_end();
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let heading = label.is_empty()
        || declaration(line, domain) == Some("")
        || ["the product is", "the resulting matrix is", "the matrix is"]
            .iter()
            .any(|heading| label.eq_ignore_ascii_case(heading))
        || ["the product ", "the matrix "].iter().any(|lead| {
            label
                .strip_prefix(lead)
                .and_then(|s| s.strip_suffix(" is"))
                .and_then(|s| s.strip_prefix(r"\(")?.strip_suffix(r"\)"))
                .map(str::trim)
                .is_some_and(|name| {
                    (1..=2).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_uppercase())
                })
        });
    if heading
        && may_introduce_record(prior, domain, true)
        && !prior.contains(r"\boxed{")
        && !domain_intro::uses_conditional_language(prior, |_| false)
    {
        return Ok(());
    }
    Err(ambiguous("expected an unconditional final matrix").at(at))
}

pub(crate) fn check_binary(
    source: AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
    truth: bool,
) -> Result<(), Fault> {
    let input = source.input;
    let prefix = source.prefix(answer);
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    let subject = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let heading = line.trim().is_empty()
        || declaration(line, domain) == Some("")
        || (truth
            && [
                "the statement is",
                "the given statement is",
                "the assertion is",
                "the proposition is",
            ]
            .iter()
            .any(|s| subject.eq_ignore_ascii_case(s)));
    let qualified = prior.split(|c: char| !c.is_alphabetic()).any(|w| {
        [
            "yes",
            "no",
            "true",
            "false",
            "if",
            "unless",
            "when",
            "for",
            "only",
            "assuming",
            "assume",
            "suppose",
            "under",
            "otherwise",
            "except",
            "case",
            "cases",
            "conditional",
            "conditionally",
            "maybe",
            "perhaps",
            "example",
            "quote",
            "quoted",
            "pretend",
            "ignore",
            "discard",
        ]
        .iter()
        .any(|literal| w.eq_ignore_ascii_case(literal))
    });
    if !heading
        || qualified
        || prior.contains(r"\boxed")
        || !may_introduce_record(prior, domain, true)
    {
        return Err(ambiguous("expected one unconditional yes/no answer or truth value").at(at));
    }
    Ok(())
}

fn unbox<'a>(input: &str, s: &'a str) -> Result<(&'a str, &'a str), Fault> {
    let rest = s
        .strip_prefix(r"\boxed{")
        .ok_or(Fault::parse("expected boxed answer"))?;
    split_closing_brace(rest).ok_or_else(|| Fault::parse("unclosed boxed answer").at(pos(input, s)))
}

// The opening brace has already been consumed.
fn split_closing_brace(rest: &str) -> Option<(&str, &str)> {
    let mut depth = 1;
    for (i, byte) in rest.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&rest[..i], rest[i + 1..].trim()));
                }
            }
            _ => {}
        }
    }
    None
}

fn ends_in_single_letter(s: &str) -> bool {
    let mut chars = s.chars().rev();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || crate::variable::greek(c).is_some())
        && !chars.next().is_some_and(char::is_alphabetic)
}

// TeX control symbols for spacing are invisible. Keep a slice of the original
// input so diagnostics still point to the submitted box.
fn before_tex_spacing(mut s: &str) -> &str {
    while let Some(prefix) = s
        .trim_end()
        .strip_suffix([',', ':', ';', '!'])
        .and_then(|p| p.strip_suffix('\\'))
    {
        s = prefix;
    }
    s
}

fn ends_in_factorial(line: &str) -> bool {
    let Some(prefix) = line.trim_end().strip_suffix('!') else {
        return false;
    };
    let base = prefix.trim_end_matches(['!', ' ', '\t']);
    ends_in_single_letter(base)
        || base.ends_with(|c: char| {
            c.is_ascii_digit() || matches!(c, ')' | ']' | '}' | '|' | 'π' | '\\')
        })
}

// Most responses have no '<' before the closing tag. For dense
// inequalities, look for the common tag suffix instead of checking
// every comparison. Remember a nested opening until the close is known.
fn reasoning_end<'a>(text: &'a str, nested: &mut Option<usize>) -> Option<&'a str> {
    let mut starts = memchr::memchr_iter(b'<', text.as_bytes());
    for _ in 0..6 {
        let i = starts.next()?;
        let tag = &text[i..];
        if let Some(answer) = tag.strip_prefix("</think>") {
            return Some(answer);
        }
        if tag.starts_with("<think>") {
            nested.get_or_insert(i);
        }
    }
    let start = starts.next()?;
    const SUFFIX: &[u8] = b"think>";
    static TAG: std::sync::LazyLock<memchr::memmem::Finder<'static>> =
        std::sync::LazyLock::new(|| memchr::memmem::Finder::new(SUFFIX));
    for at in TAG.find_iter(&text.as_bytes()[start..]) {
        let i = start + at;
        let prefix = &text[..i];
        if prefix.ends_with("</") {
            return Some(&text[i + SUFFIX.len()..]);
        }
        if prefix.ends_with('<') {
            nested.get_or_insert(i - 1);
        }
    }
    None
}

pub(crate) fn without_reasoning(input: &str) -> Result<&str, Fault> {
    let s = if let Some(thinking) = input.trim_start().strip_prefix("<think>") {
        // A missing close takes precedence over a nested block.
        let mut nested = None;
        let final_text = reasoning_end(thinking, &mut nested).ok_or_else(|| {
            ambiguous("reasoning block has no final answer").at(pos(input, input.trim_start()))
        })?;
        if let Some(i) = nested {
            return Err(ambiguous("nested reasoning block").at(pos(input, thinking) + i));
        }
        final_text.trim_end()
    } else {
        input.trim_end()
    };
    let mut close = None;
    for i in memchr::memchr_iter(b'<', s.as_bytes()) {
        if s[i..].starts_with("<think>") {
            return Err(
                ambiguous("unexpected reasoning marker in final text").at(pos(input, s) + i)
            );
        }
        if close.is_none() && s[i..].starts_with("</think>") {
            close = Some(i);
        }
    }
    if let Some(i) = close {
        return Err(ambiguous("unexpected reasoning marker in final text").at(pos(input, s) + i));
    }
    Ok(s)
}

#[test]
fn dense_inequalities_preserve_reasoning_tag_priority_and_byte_offsets() {
    for count in (0..=12).chain([64, 2048]) {
        let prefix = format!("  <think>π{} ≠ think>.", "α < β ".repeat(count));
        let answer = format!("{prefix}</think> 4  ");
        assert_eq!(without_reasoning(&answer).unwrap(), " 4");
        for (tail, detail, offset) in [
            ("<think>", "reasoning block has no final answer", 2),
            ("<think></think> 4", "nested reasoning block", prefix.len()),
            (
                "<think>π<think></think>",
                "nested reasoning block",
                prefix.len(),
            ),
            (
                "</think> 4 <think>",
                "unexpected reasoning marker in final text",
                prefix.len() + "</think> 4 ".len(),
            ),
            (
                "</think> 4 </think>",
                "unexpected reasoning marker in final text",
                prefix.len() + "</think> 4 ".len(),
            ),
        ] {
            let fault = without_reasoning(&format!("{prefix}{tail}")).unwrap_err();
            assert_eq!(fault.status, Status::Inconclusive);
            assert_eq!((fault.detail, fault.offset), (detail, Some(offset)));
        }
    }
}

fn boxed_subject(line: &str) -> bool {
    let line = line.trim();
    if !line
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("the "))
        || line.contains(['.', '!', '?', ';', ':'])
    {
        return false;
    }
    let mut words = line.split_ascii_whitespace().rev();
    match words.next() {
        Some("is" | "are") => {}
        Some("be") if words.next() == Some("should") => {}
        _ => return false,
    }
    !words.any(|word| {
        ["is", "are", "was", "were", "equals", "but", "instead"]
            .iter()
            .any(|other| word.eq_ignore_ascii_case(other))
    })
}

pub(crate) fn periodic_index(input: &str) -> Option<char> {
    let at = input.rfind(r"\boxed{")?;
    let (_, tail) = unbox(input, &input[at..]).ok()?;
    crate::parser::periodic::boxed_binding(tail).map(|(_, index)| index)
}

// A separately displayed copy can confirm a completed answer sentence.
// Keep the first record intact for the ordinary operand and history checks.
// Never merge a list of boxes or infer a match from the reference.
fn restated_box<'a>(
    s: &'a str,
    first: usize,
    last: usize,
    domain: &Domain,
    again: &str,
    suffix: &str,
) -> Option<(&'a str, usize)> {
    let (value, _) = unbox(s, &s[first..last]).ok()?;
    if again != value {
        return None;
    }
    let scalar = match domain {
        Domain::Math('x', AnswerType::Auto) => {
            if !calculation::closed_constant(value) {
                return None;
            }
            true
        }
        Domain::Choices(labels) if matches!(value.as_bytes(), [b @ b'A'..=b'Z'] if labels & (1 << (b-b'A')) != 0) => {
            false
        }
        _ => return None,
    };
    let (prior, heading) = s[..first].rsplit_once('\n').unwrap_or(("", &s[..first]));
    let (heading, close) = heading
        .trim_end()
        .strip_suffix(r"\(")
        .map_or((heading.trim(), ""), |head| (head.trim(), r"\)"));
    let named = without_connector(heading).to_ascii_lowercase();
    let simple = declaration(heading, domain) == Some("")
        || scalar
            && matches!(
                named.as_str(),
                "the result is"
                    | "the value is"
                    | "the sum is"
                    | "the minimum value is"
                    | "the maximum value is"
                    | "the total is"
                    | "the product is"
            );
    let ordinary = simple
        && (!scalar
            || value
                .strip_prefix('-')
                .unwrap_or(value)
                .bytes()
                .all(|b| b.is_ascii_digit()));
    if !(ordinary || scalar && box_instruction::declared_scalar(&s[..first], domain))
        || binding::check_binding_history(prior, domain, first, false).is_err()
        || matches!(domain, Domain::Choices(mask) if !choices::unambiguous_history(prior, *mask))
    {
        return None;
    }
    let tail = s[pos(s, value) + value.len() + 1..last].strip_prefix(close)?;
    let end = pos(s, tail.strip_prefix('.').unwrap_or(tail));
    if !s[end..last]
        .trim_start_matches([' ', '\t', '\r'])
        .starts_with('\n')
    {
        return None;
    }
    let mut echo = s[end..last].trim();
    let display = echo.ends_with(r"\[");
    if display {
        echo = echo.strip_suffix(r"\[")?.trim();
    }
    if !echo.is_empty() && declaration(echo, domain) != Some("") {
        return None;
    }
    let suffix = suffix.strip_suffix('.').unwrap_or(suffix).trim_end();
    (suffix == if display { r"\]" } else { "" }).then_some((&s[..end], first))
}

// Scan the visible submission once. A spaced or alternative TeX box can
// carry a competing answer even though we cannot grade that syntax.
// Keep both ends of an ordinary group for the list and copy checks.
fn completion_boxes(input: &str, text: &str) -> Result<Option<(usize, usize)>, Fault> {
    let mut bounds = None;
    let bytes = text.as_bytes();
    // This pattern is fixed for every response in a batch. Reuse the
    // preprocessed matcher without retaining any input between calls.
    static BOX: std::sync::LazyLock<memchr::memmem::Finder<'static>> =
        std::sync::LazyLock::new(|| memchr::memmem::Finder::new(b"box"));
    for at in BOX.find_iter(bytes) {
        let (prefix, tail) = bytes.split_at(at);
        if prefix.ends_with(br"\") && tail.starts_with(b"boxed{") {
            bounds.get_or_insert((at - 1, at - 1)).1 = at - 1;
            continue;
        }
        // A longer control word such as \boxedt is a different command.
        for (lead, name) in [(r"\", "boxed"), (r"\f", "box"), (r"\frame", "box")] {
            if prefix.ends_with(lead.as_bytes())
                && tail.starts_with(name.as_bytes())
                && !tail.get(name.len()).is_some_and(u8::is_ascii_alphabetic)
            {
                return Err(ambiguous("unsupported box command in the final text")
                    .at(pos(input, text) + at - lead.len()));
            }
        }
    }
    Ok(bounds)
}

fn boxed_completion<'a>(
    input: &str,
    s: &'a str,
    first: usize,
    i: usize,
    domain: &Domain,
    units: &mut Suffix<'a>,
    budget: &mut crate::Budget,
) -> Result<&'a str, Fault> {
    // Check the closing brace even when earlier boxes are present.
    let (answer, tail) = unbox(input, &s[i..])?;
    let (i, answer, tail) =
        if first != i && !box_instruction::standalone(s, first, i, answer, tail, domain) {
            let Some((record, first)) = restated_box(s, first, i, domain, answer, tail) else {
                if matches!(domain, Domain::Math('x', AnswerType::Auto))
                    && let Some(items) = listed_set::boxed_list(s, first, i, domain)
                {
                    return Ok(items);
                }
                return Err(Fault::new(
                    Status::Inconclusive,
                    "multiple boxed answers in the final text",
                )
                .at(pos(input, s) + i));
            };
            let (value, end) = unbox(input, &record[first..])?;
            (first, value, end)
        } else {
            (i, answer, tail)
        };
    let box_offset = pos(input, s) + i;
    let leading = &s[..i];
    let prefix = leading.trim_end();
    // Typeset answers can put the sentence stop just inside the math span.
    // Only a complete closing delimiter may follow it. The opener and the
    // contents of the span are checked below against the original input.
    let punctuated_span = tail
        .strip_prefix('.')
        .map(str::trim_start)
        .filter(|s| matches!(*s, "$" | "$$" | r"\)" | r"\]"));
    let tail = punctuated_span.unwrap_or_else(|| tail.strip_suffix('.').unwrap_or(tail).trim_end());
    let operand = || {
        Fault::new(
            Status::Inconclusive,
            "box is an operand of a larger expression",
        )
        .at(box_offset)
    };
    let tail = if matches!(domain, Domain::Periodic(_)) {
        crate::parser::periodic::boxed_binding(tail).map_or(tail, |(closing, _)| closing)
    } else {
        tail
    };
    let tail = units.peel(tail)?;
    // A unit can be inside a math span and immediately after the closing box.
    let mut closing = tail;
    for delimiter in ["$$", "$", r"\]", r"\)"] {
        if let Some(inner) = tail.strip_suffix(delimiter) {
            if units.peel(inner.trim_end())?.is_empty() {
                closing = delimiter;
            }
            break;
        }
    }
    let open = match closing {
        "" => "",
        "$" => "$",
        "$$" => "$$",
        r"\]" => r"\[",
        r"\)" => r"\(",
        _ => {
            return Err(
                Fault::parse("unexpected text following the final box").at(pos(input, tail))
            );
        }
    };
    // A self-contained numeric equality can put its last term in the
    // box. Keep the usual operand and history checks for every other span.
    if matches!(prefix.as_bytes().last(), Some(b'=' | b']' | b'$'))
        && first == i
        && units.found.is_none()
        && matches!(domain, Domain::Math('x', AnswerType::Auto))
        && let Some(steps) = calculation::displayed_steps(leading, prefix, open, domain)
    {
        calculation::check_display(input, steps, answer, domain, budget)?;
        return Ok(answer);
    }
    // With an explicit closing delimiter, the box must fill the math span.
    let before = prefix.strip_suffix(open).ok_or_else(operand)?;
    if open.starts_with('$') && before.ends_with('$') {
        return Err(Fault::parse("mismatched dollar delimiter around final box").at(box_offset));
    }
    let raw_context = if open.is_empty() { leading } else { before };
    if punctuated_span.is_some() {
        // Punctuation can also close a displayed intermediate or rounded result.
        // Require the whole submission or an explicit, unconditional answer heading.
        let lead = raw_context.trim_end();
        let (prior, heading) = lead.rsplit_once('\n').unwrap_or(("", lead));
        let explicit_heading = declaration(heading, domain) == Some("");
        let declared_scalar = !explicit_heading
            && first == i
            && matches!(domain, Domain::Math('x', AnswerType::Auto))
            && units.found.is_none()
            && calculation::closed_constant(answer.trim())
            && calculation::punctuated_heading(without_connector(heading.trim()));
        if !lead.is_empty()
            && ((!explicit_heading && !declared_scalar)
                || !declared_scalar && !may_introduce_record(prior, domain, true)
                || approximation::needs_precision_rubric(prior, domain))
        {
            return Err(ambiguous(
                "expected an explicit final answer before the punctuated math span",
            )
            .at(box_offset));
        }
        if declared_scalar {
            calculation::confirm_display(input, prior, answer, domain, None, budget)?;
        }
    }
    let context = before_tex_spacing(raw_context);
    let before = context.trim_end();
    let spaced = context.len() != raw_context.len();
    if operand::before_box(before, domain) {
        return Err(operand());
    }
    if let Domain::Multivariate(names) = domain {
        let last_word = before
            .rsplit(|c: char| !c.is_alphabetic())
            .next()
            .unwrap_or("");
        if names.contains_word(last_word) {
            return Err(operand());
        }
    }
    if open.is_empty() || spaced {
        if open.is_empty() && before.ends_with('$') {
            return Err(
                Fault::parse("expected closing dollar delimiter after final box").at(box_offset),
            );
        }
        // An unwrapped box appended to a number, a group, or an identifier
        // can be a factor in a larger product rather than a final answer.
        let attached =
            !spaced && context.len() == before.len() && before.ends_with(char::is_alphanumeric);
        if attached
            || ends_in_single_letter(before)
            || before.ends_with(|c: char| c.is_ascii_digit() || matches!(c, ')' | ']' | '}'))
        {
            return Err(operand());
        }
    }
    // A display immediately before a boxed equation is an additional claim.
    // The polynomial parser must verify both residuals under one budget.
    if matches!(domain, Domain::Multivariate(_))
        && answer.contains('=')
        && (before.ends_with(r"\]") || before.ends_with("$$"))
    {
        check_equation(AnswerSource { input, visible: s }, answer, domain)?
            .ok_or_else(|| ambiguous("expected a preceding equation to confirm").at(box_offset))?;
    } else {
        domain_intro::check_intro(context, domain, box_offset)?;
    }
    let approximate_history = approximate_box_history(context, domain);
    if approximate_history.is_none() && qualified_intro(context, domain) {
        return Err(
            ambiguous("boxed value is introduced as a qualified or rejected answer").at(box_offset),
        );
    }
    let (prior, line) = context.rsplit_once('\n').unwrap_or(("", context));
    if ends_in_factorial(line) {
        return Err(operand());
    }
    let choice_heading = matches!(domain, Domain::Choices(_))
        && declaration(line, domain).is_some_and(|value| choices::payload(value).is_empty());
    let inline = inline_choice(context, line, domain)
        .and_then(|(value, history)| value.is_empty().then_some(history));
    let result_selection = matches!(domain, Domain::Choices(_))
        && !choice_heading
        && inline.is_none()
        && (choices::result_then_selection(prior, line, domain)
            || choices::terminal_selection(prior, line, domain) == Some("")
            || choices::boxed_statement(prior, line, answer, domain)
            || choices::conclusion(prior, line, answer, domain)
            || option_review::confirms(prior, line, answer, domain));
    if approximate_history.is_none()
        && !choice_heading
        && markdown_declaration(line.trim()).is_some_and(|payload| !payload.is_empty())
    {
        return Err(
            ambiguous("expected a standalone box after the Markdown answer heading").at(box_offset),
        );
    }
    // "The probability is" immediately before the box introduces this value.
    // A completed line or an earlier assertion in the same sentence still counts.
    let history = approximate_history.or(inline).unwrap_or_else(|| {
        if choice_heading || result_selection || boxed_subject(line) {
            prior
        } else {
            context
        }
    });
    check_final_history(history, domain, box_offset, Some(answer))?;
    if matches!(domain, Domain::Choices(_))
        && inline.is_none()
        && !(line.trim().is_empty() || choice_heading || result_selection)
    {
        let evidence =
            computed_choice::calculation(prior, line, answer, domain).ok_or_else(|| {
                ambiguous("expected a single final choice on its own answer line").at(box_offset)
            })?;
        calculation::check_arithmetic(input, evidence, domain, budget)?;
    }
    // Only an operator-like suffix can need the bold-heading exception.
    if !choice_heading && precedes_operand(before) {
        let intro = before.lines().next_back().unwrap_or("").trim_start();
        if markdown_declaration(intro) != Some("") {
            return Err(operand());
        }
    }
    Ok(answer)
}

// A terminal TeX control word or operator can apply to the box even
// when the evaluator does not implement the operation.
fn precedes_operand(before: &str) -> bool {
    match before.chars().next_back() {
        Some(
            '+' | '-' | '*' | '/' | '^' | '<' | '>' | '=' | '(' | '{' | '|' | '[' | '~' | '\\',
        ) => true,
        Some('×' | '·' | '⁄' | '⩽' | '⩾' | 'π' | '±' | '÷' | '\u{2200}'..='\u{22ff}') => {
            true
        }
        Some(c) if c.is_ascii_alphabetic() => {
            before.ends_with("sqrt")
                || before.ends_with("cbrt")
                || ["sin", "cos", "tan", "pi"].iter().any(|name| {
                    before
                        .strip_suffix(name)
                        .is_some_and(|s| !s.ends_with(char::is_alphabetic))
                })
                || before
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .ends_with('\\')
                || before.strip_suffix("in").is_some_and(|s| {
                    s.ends_with(char::is_whitespace) && ends_in_single_letter(s.trim_end())
                })
        }
        _ => false,
    }
}

fn has_code_mark(text: &str) -> bool {
    memchr::memchr2(b'\x60', b'~', text.as_bytes()).is_some()
}

// A truncated fenced example can end in what looks like a real answer.
fn check_code_fences(input: &str, s: &str) -> Result<(), Fault> {
    if !has_code_mark(s) {
        return Ok(());
    }
    let mut open = None;
    for line in s.lines() {
        let fence = line.trim_start_matches(' ');
        if line.len() - fence.len() > 3 {
            continue;
        }
        let Some(mark @ (b'`' | b'~')) = fence.bytes().next() else {
            continue;
        };
        let width = fence.bytes().take_while(|&c| c == mark).count();
        if width < 3 {
            continue;
        }
        let rest = &fence[width..];
        match open {
            Some((kind, n, _)) if kind == mark && width >= n && rest.trim().is_empty() => {
                open = None;
            }
            None if mark == b'~' || !rest.contains('`') => {
                open = Some((mark, width, pos(input, fence)))
            }
            _ => {}
        }
    }
    match open {
        Some((_, _, offset)) => Err(ambiguous("unfinished code fence in final text").at(offset)),
        None => Ok(()),
    }
}

fn gsm_marker(line: &str) -> Option<&str> {
    let line = line.trim();
    let tail = line
        .strip_prefix("####")
        .or_else(|| line.strip_prefix("A:"))?;
    (tail.is_empty() || tail.starts_with([' ', '\t'])).then(|| tail.trim())
}

// Read one numeric field without treating calculations in the working as answers.
// Keep the original slice for byte diagnostics when a grouped numeral needs a copy.
pub(crate) fn gsm8k(
    input: &str,
    reference: bool,
) -> Result<(&str, std::borrow::Cow<'_, str>), Fault> {
    use std::borrow::Cow;
    let s = if reference {
        input.trim_end()
    } else {
        without_reasoning(input)?
    };
    let (previous, last) = s.rsplit_once('\n').unwrap_or(("", s));
    let value = match gsm_marker(last) {
        Some(n) => {
            if previous.lines().any(|line| gsm_marker(line).is_some()) {
                return Err(ambiguous("multiple GSM8K answer markers").at(pos(input, last.trim())));
            }
            n
        }
        None if reference && previous.trim().is_empty() => last.trim(),
        None => {
            return Err(
                ambiguous("expected a final numeric line starting with '#### ' or 'A: '")
                    .at(pos(input, last.trim())),
            );
        }
    };
    check_code_fences(input, s)?;

    let magnitude = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = magnitude
        .split_once('.')
        .map_or((magnitude, None), |(w, f)| (w, Some(f)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let mut groups = whole.split(',');
    let first = groups.next().expect("split always yields a field");
    let grouped = first.len() != whole.len();
    let valid_whole = if grouped {
        first.len() <= 3 && digits(first) && groups.all(|g| g.len() == 3 && digits(g))
    } else {
        digits(whole) || (whole.is_empty() && fraction.is_some())
    };
    if !valid_whole || !fraction.is_none_or(digits) {
        return Err(
            Fault::parse("expected one decimal with valid digit grouping").at(pos(input, value)),
        );
    }
    let number = if grouped {
        Cow::Owned(value.replace(',', ""))
    } else {
        Cow::Borrowed(value)
    };
    Ok((value, number))
}

fn marked_line(line: &str) -> Option<&str> {
    let (prefix, answer) = line.trim().split_at_checked("Final answer:".len())?;
    prefix
        .eq_ignore_ascii_case("Final answer:")
        .then(|| answer.trim())
}

fn declared_value<'a>(answer: &'a str, domain: &Domain) -> &'a str {
    // A bare choice already handles its own optional period.
    answer
        .strip_suffix('.')
        .filter(|inner| {
            !matches!(domain, Domain::Choices(_)) || inner.trim_end().ends_with(['$', ')', ']'])
        })
        .unwrap_or(answer)
        .trim_end()
}

fn completion_value<'a>(
    input: &'a str,
    answer: &'a str,
    domain: &Domain,
    units: &mut Suffix<'a>,
) -> Result<&'a str, Fault> {
    // A closing math delimiter distinguishes a terminal factorial from an
    // exclamation in prose. A strict math field already supplies this context.
    if matches!(domain, Domain::Math(_, AnswerType::Count)) && answer.ends_with('!') {
        return Err(
            ambiguous("put a terminal factorial in math delimiters or a box")
                .at(pos(input, answer) + answer.len() - 1),
        );
    }
    strict(input, answer, domain, units)
}

fn check_field_history(prior: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    check_answer_history(prior, domain, at)?;
    if prior.contains(r"\boxed{")
        || matches!(domain, Domain::Assignments(fields) if prior.lines().any(|line| fields.looks_like_record(line)))
        || !may_introduce_answer(prior, domain)
    {
        return Err(ambiguous(
            "boxed fields follow a competing answer or a qualified introduction",
        )
        .at(at));
    }
    Ok(())
}

pub(crate) fn extract<'a>(
    input: &'a str,
    visible: &'a str,
    mode: Extraction,
    domain: &Domain,
    units: &mut Suffix<'a>,
    budget: &mut crate::Budget,
) -> Result<&'a str, Fault> {
    if mode == Extraction::Strict {
        return strict(input, input.trim(), domain, units);
    }
    let answer = extract_visible(input, visible, mode, domain, units, budget)?;
    if matches!(
        domain,
        Domain::RationalFunction(_) | Domain::Multivariate(_) | Domain::Periodic(_)
    ) {
        check_domain_history(visible, answer, domain, pos(input, answer))?;
    }
    Ok(answer)
}

fn extract_visible<'a>(
    input: &'a str,
    s: &'a str,
    mode: Extraction,
    domain: &Domain,
    units: &mut Suffix<'a>,
    budget: &mut crate::Budget,
) -> Result<&'a str, Fault> {
    let (previous, last) = s.rsplit_once('\n').unwrap_or(("", s));
    if mode == Extraction::FinalLine {
        let answer = marked_line(last).filter(|a| !a.is_empty()).ok_or(
            ambiguous("expected a final line starting with 'Final answer:'")
                .at(pos(input, last.trim_start())),
        )?;
        if previous.lines().any(|line| marked_line(line).is_some()) {
            return Err(
                ambiguous("multiple final answer declarations").at(pos(input, last.trim_start()))
            );
        }
        check_code_fences(input, s)?;
        if matches!(domain, Domain::TupleSet) {
            check_answer_history(previous, domain, pos(input, answer))?;
        }
        domain_intro::check_intro(previous, domain, pos(input, answer))?;
        let answer = marked_approximation(answer, domain).unwrap_or(answer);
        let value = completion_value(input, declared_value(answer, domain), domain, units)?;
        if matches!(domain, Domain::Assignments(_)) && answer.contains(r"\boxed{") {
            check_field_history(previous, domain, pos(input, answer))?;
        }
        return Ok(value);
    }
    check_code_fences(input, s)?;
    let boxes = completion_boxes(input, s)?;
    if let Domain::Assignments(fields) = domain
        && let Some((prefix, record)) = assignment_display(s)
        && fields.starts_boxed_field(record)
    {
        let heading = prefix.trim_end();
        let (prior, line) = heading.rsplit_once('\n').unwrap_or(("", heading));
        let label = without_connector(line.trim())
            .trim_end_matches(':')
            .trim_end();
        let at = pos(input, record);
        if !heading.is_empty()
            && declaration(line, domain) != Some("")
            && field_heading(line) != Some("")
            && ![
                "the solution is",
                "the solution to the system is",
                "the solution of the system is",
            ]
            .iter()
            .any(|s| label.eq_ignore_ascii_case(s))
        {
            return Err(ambiguous("expected a complete assignment display").at(at));
        }
        binding::check_structured_history(prior, domain, at)?;
        check_field_history(prior, domain, at)?;
        return Ok(record);
    }
    if let Domain::Assignments(fields) = domain
        && last.contains(r"\boxed{")
    {
        let (prior, heading) = previous
            .trim_end()
            .rsplit_once('\n')
            .unwrap_or(("", previous.trim_end()));
        let declared = declaration(last, domain)
            .or_else(|| assignment_declaration(last, domain))
            .map(|answer| (previous, answer))
            .or_else(|| (declaration(heading, domain) == Some("")).then_some((prior, last.trim())))
            .or_else(|| previous.trim().is_empty().then_some(("", last.trim())));
        if let Some((prior, answer)) = declared
            && fields.starts_boxed_field(answer)
        {
            check_field_history(prior, domain, pos(input, answer))?;
            return completion_value(input, declared_value(answer, domain), domain, units);
        }
    }
    // Member boxes belong to a single parsed list. Selecting the last box
    // would discard other tuples and could give a partial answer full credit.
    if !matches!(domain, Domain::TupleSet)
        && let Some((first, i)) = boxes
    {
        let s = if last.trim_start().starts_with('#') && declaration(last, domain).is_some() {
            without_closing_hashes(s)
        } else {
            s
        };
        return boxed_completion(input, s, first, i, domain, units, budget);
    }
    // A display introduced by a declaration may span several physical lines.
    let opening = match last.trim() {
        r"\]" => Some(r"\["),
        r"\)" => Some(r"\("),
        "$$" => Some("$$"),
        _ => None,
    };
    if let Some(opening) = opening
        && let Some(line) = previous.lines().rev().find(|line| line.trim() == opening)
    {
        let start = pos(s, line);
        let lead = s[..start].trim_end();
        let (prior, intro) = lead.rsplit_once('\n').unwrap_or(("", lead));
        let heading = completion_declaration(intro, domain)
            .filter(|(value, _)| value.is_empty())
            .map(|(_, approximate)| (prior, approximate))
            .or_else(|| {
                tuple_set::display_history(s, intro, domain).map(|history| (history, false))
            });
        if let Some((prior, approximate)) = heading {
            check_final_history(prior, domain, pos(input, line), Some(s[start..].trim()))?;
            if approximate && !may_introduce_answer(prior, domain) {
                return Err(
                    ambiguous("approximate answer follows a qualified introduction")
                        .at(pos(input, line)),
                );
            }
            return strict(input, s[start..].trim(), domain, units);
        }
    }
    let previous_trimmed = previous.trim_end();
    let (before_heading, heading) = previous_trimmed
        .rsplit_once('\n')
        .unwrap_or(("", previous_trimmed));
    let declared = completion_declaration(last, domain)
        .map(|(v, approx)| (v, approx, previous))
        .or_else(|| {
            choices::terminal_selection(previous, last, domain).map(|v| (v, false, previous))
        })
        .or_else(|| inline_choice(s, last, domain).map(|(v, prior)| (v, false, prior)))
        .or_else(|| {
            let ("", approximate) = completion_declaration(heading, domain)? else {
                return None;
            };
            let value = last.trim();
            if !approximate && let Some(rest) = marked_approximation(value, domain) {
                return Some((rest, true, before_heading));
            }
            Some((value, approximate, before_heading))
        });
    if let Some((answer, approximate, prior)) = declared {
        if answer.is_empty() {
            return Err(ambiguous("answer declaration has no value").at(pos(input, last.trim())));
        }
        domain_intro::check_intro(prior, domain, pos(input, answer))?;
        check_final_history(prior, domain, pos(input, last.trim_start()), Some(answer))?;
        if approximate && !may_introduce_answer(prior, domain) {
            return Err(
                ambiguous("approximate answer follows a qualified introduction")
                    .at(pos(input, answer)),
            );
        }
        let answer = if matches!(domain, Domain::Choices(_)) {
            choices::payload(answer)
        } else {
            answer
        };
        return completion_value(input, declared_value(answer, domain), domain, units);
    }
    completion_value(input, s.trim(), domain, units)
}

fn strict<'a>(
    input: &str,
    s: &'a str,
    domain: &Domain,
    units: &mut Suffix<'a>,
) -> Result<&'a str, Fault> {
    let mut s = units.peel(s)?;
    for (left, right) in [("$$", "$$"), ("$", "$"), (r"\[", r"\]"), (r"\(", r"\)")] {
        if let Some(rest) = s.strip_prefix(left) {
            if matches!(domain, Domain::TupleSet)
                && matches!(left, "$" | r"\(")
                && rest
                    .split_once(right)
                    .is_some_and(|(_, tail)| !tail.trim().is_empty())
            {
                break;
            }
            // Separate inline math spans belong to individual fields. Leave
            // their delimiters in the original slice for the assignment parser.
            if matches!(left, "$" | r"\(")
                && let Domain::Assignments(fields) = domain
                && fields.starts_boxed_field(rest)
                && rest
                    .split_once(right)
                    .is_some_and(|(_, tail)| !tail.trim().is_empty())
            {
                break;
            }
            s = rest
                .strip_suffix(right)
                .ok_or_else(|| Fault::parse("unclosed math delimiter").at(pos(input, s)))?
                .trim();
            if let Some(prefix) = s.strip_suffix('.')
                && prefix.ends_with(['}', ')'])
            {
                s = prefix;
            }
            break;
        }
    }
    if s.starts_with(r"\boxed{") {
        let (answer, tail) = unbox(input, s)?;
        if !tail.trim().is_empty()
            && (matches!(domain, Domain::TupleSet)
                || matches!(domain, Domain::Assignments(fields) if fields.starts_boxed_field(s)))
        {
            return Ok(s);
        }
        let tail = units.peel(tail)?;
        if !tail.is_empty() {
            return Err(Fault::parse("unexpected text following the box").at(pos(input, tail)));
        }
        s = answer;
    }
    Ok(s)
}
