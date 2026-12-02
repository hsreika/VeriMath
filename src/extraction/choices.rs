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
