// Keep slices of the submission so the choice parser can report byte offsets.
fn word<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (head, tail) = text.split_at_checked(name.len())?;
    (head.eq_ignore_ascii_case(name)
        && (tail.is_empty()
            || tail.starts_with([':', '='])
            || tail.starts_with(char::is_whitespace)))
    .then(|| tail.trim_start())
}

pub(super) fn payload(text: &str) -> &str {
    word(text, "option")
        .or_else(|| word(text, "choice"))
        .unwrap_or(text)
}

// Require a marked answer or a single-letter field. Prose beginning with
// "Answer all questions" and headings in a list of options are not records.
pub(super) fn record(line: &str) -> Option<&str> {
    let field = if let Some(rest) = word(line, "answer") {
        rest
    } else {
        let head = word(line, "the").unwrap_or(line);
        let noun = word(head, "correct")?;
        word(noun, "option")
            .or_else(|| word(noun, "choice"))
            .or_else(|| word(noun, "answer"))?
    };
    if let Some(rest) = field.strip_prefix([':', '=']) {
        return Some(rest.trim_start());
    }
    if let Some(rest) = word(field, "is") {
        return Some(rest.strip_prefix(':').unwrap_or(rest).trim_start());
    }
    let value = payload(field);
    let mut chars = value.chars();
    let first = chars.next()?;
    (matches!(first, '(' | '$' | '\\')
        || (first.is_ascii_uppercase() && chars.next().is_none_or(|c| !c.is_alphanumeric())))
    .then_some(field)
}

// A calculation and its explicit selection can share the last line. Only a
// complete result followed by a separate answer clause introduces the box.
pub(super) fn result_then_selection(prior: &str, line: &str, domain: &crate::Domain) -> bool {
    let crate::Domain::Choices(labels) = domain else {
        return false;
    };
    let Some((result, clause)) = line.trim().rsplit_once(['.', ',']) else {
        return false;
    };
    let clause = clause.trim().to_ascii_lowercase();
    let selection = clause
        .strip_prefix("so ")
        .or_else(|| clause.strip_prefix("and "))
        .unwrap_or(&clause);
    if !matches!(
        selection,
        "the answer is"
            | "the correct answer is"
            | "the final answer is"
            | "the correct choice is"
            | "the correct option is"
            | "which corresponds to option"
            | "which corresponds to choice"
            | "corresponding to option"
            | "corresponding to choice"
    ) {
        return false;
    }
    let statement = super::without_connector(result.trim());
    let lower = statement.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("the ") else {
        return false;
    };
    let Some((subject, value)) = rest
        .rsplit_once(" is ")
        .or_else(|| rest.rsplit_once(" are "))
    else {
        return false;
    };
    if !quantity_subject(subject)
        || !stated_result(value.trim())
        || statement.contains(['?', '!', ';', ':', '"', '“', '”', '\x60'])
        || lower
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
            .any(|w| {
                super::disclaims_answer(w)
                    || matches!(
                        w,
                        "if" | "unless"
                            | "assuming"
                            | "suppose"
                            | "hypothetical"
                            | "possible"
                            | "quote"
                            | "quoted"
                            | "example"
                            | "illustration"
                            | "pretend"
                            | "ignore"
                            | "only"
                            | "under"
                            | "when"
                            | "answer"
                            | "option"
                            | "choice"
                    )
            })
    {
        return false;
    }
    // The caller has already removed a leading thought block. A previous
    // visible label can be an alternative selection, even in an unheaded line.
    ![prior, statement].iter().any(|s| {
        s.split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w.as_bytes(), [b @ b'A'..=b'Z'] if labels & (1 << (b - b'A')) != 0))
    }) && super::may_introduce_answer(prior, domain)
        && !qualified_history(prior, domain)
}

fn quantity_subject(subject: &str) -> bool {
    // The result must name a quantity. A quotation, an instruction or an
    // arbitrary sentence ending in "is 3" does not supply a calculation.
    let head = match subject.split_once(" of ") {
        Some((head, object)) if stated_result(object) => head,
        Some(_) => return false,
        None => subject,
    };
    let head = head
        .strip_prefix("maximum ")
        .or_else(|| head.strip_prefix("minimum "))
        .or_else(|| head.strip_prefix("total "))
        .unwrap_or(head);
    matches!(
        head,
        "value"
            | "values"
            | "sum"
            | "product"
            | "difference"
            | "quotient"
            | "ratio"
            | "number"
            | "probability"
            | "length"
            | "area"
            | "volume"
            | "radius"
            | "perimeter"
            | "distance"
            | "angle"
            | "coefficient"
            | "slope"
            | "range"
            | "mean"
            | "variance"
            | "median"
            | "period"
            | "result"
            | "order"
            | "correct order"
    )
}

fn stated_result(value: &str) -> bool {
    for (open, close) in [(r"\(", r"\)"), ("$", "$")] {
        if let Some(inner) = value.strip_prefix(open).and_then(|s| s.strip_suffix(close)) {
            return !inner.trim().is_empty() && !inner.contains(open) && !inner.contains(close);
        }
    }
    let unsigned = value.strip_prefix(['-', '+', '−']).unwrap_or(value);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    unsigned.split_once('.').map_or_else(
        || digits(unsigned),
        |(whole, frac)| digits(whole) && digits(frac),
    )
}

// A quoted example or an instruction to reject the next line can have a
// perfectly formed answer field. Inspect the sentence introducing that field.
pub(super) fn qualified_history(history: &str, domain: &crate::Domain) -> bool {
    let Some(line) = history
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && super::declaration(line, domain) != Some(""))
    else {
        return false;
    };
    let sentence = super::sentence_starts(line)
        .next_back()
        .map_or(line, |(_, tail)| tail);
    let lower = sentence.to_ascii_lowercase();
    let intro = lower.trim_end_matches(['.', '!', '?', ':']).trim_end();
    let terms = || intro.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')));
    let points_ahead = [
        "the following",
        "the next",
        "line below",
        "answer below",
        "choice below",
        "example below",
    ]
    .iter()
    .any(|phrase| intro.contains(phrase));
    let example = matches!(
        intro,
        "for example" | "an example" | "example" | "maybe" | "perhaps"
    ) || ((points_ahead || sentence.ends_with(':'))
        && terms().any(|w| matches!(w, "example" | "hypothetical" | "quote" | "quoted" | "guess")));
    example
        || [
            "do not",
            "don't",
            "don’t",
            "never submit",
            "never choose",
            "ignore",
            "discard",
            "pretend",
        ]
        .iter()
        .any(|lead| {
            intro
                .strip_prefix(lead)
                .is_some_and(|r| r.is_empty() || r.starts_with([' ', ',', ':']))
        })
        || (points_ahead
            && terms().any(|w| {
                super::disclaims_answer(w)
                    || matches!(
                        w,
                        "hypothetical" | "quote" | "quoted" | "ignore" | "discard"
                    )
            }))
}
