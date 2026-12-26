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

fn statement(line: &str) -> Option<&str> {
    let line = line.trim();
    if !matches!(
        line.as_bytes().first(),
        Some(b't' | b'T' | b'h' | b'H' | b's' | b'S')
    ) {
        return None;
    }
    let (lead, rest) = super::without_connector(line).split_at_checked("the correct ".len())?;
    if !lead.eq_ignore_ascii_case("the correct ") {
        return None;
    }
    let noun = match rest.as_bytes().first()?.to_ascii_lowercase() {
        b's' => "statement is",
        b'p' => "proposition is",
        b'c' => "conclusion is",
        _ => return None,
    };
    super::after_lead(rest, &[noun])
}

fn written_label(field: &str) -> Option<u8> {
    let mut field = payload(field.trim())
        .trim_end_matches(['.', '!', '?', ';', '。', '．', '！', '？', '；'])
        .trim_end();
    for (open, close) in [
        ("**", "**"),
        ("*", "*"),
        ("__", "__"),
        ("_", "_"),
        (r"\[", r"\]"),
        (r"\(", r"\)"),
        ("$$", "$$"),
        ("$", "$"),
        (r"\boxed{", "}"),
        (r"\textbf{", "}"),
        (r"\text{", "}"),
        (r"\mathrm{", "}"),
        ("(", ")"),
    ] {
        if let Some(inside) = field.strip_prefix(open).and_then(|x| x.strip_suffix(close)) {
            field = inside.trim();
        }
    }
    match field.as_bytes() {
        [letter @ b'A'..=b'Z'] => Some(*letter),
        _ => None,
    }
}

// A reference to an option can be the submission itself. Look for the
// same marker in earlier sentences, including before a bare terminal box.
// Bound the subject scan since a line may contain many sentence starts.
fn linked_option(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    for at in memchr::memchr2_iter(b'b', b'B', &bytes[..bytes.len().min(256)]) {
        if matches!(bytes.get(at + 1), Some(b'y' | b'Y'))
            && at >= 10
            && bytes[at - 10..at].eq_ignore_ascii_case(b" is given ")
            && let Some(field) = super::after_lead(&line[at..], &["by option", "by choice"])
        {
            return Some((&line[..at - 10], field));
        }
    }
    None
}

// Intermediate steps may match different options in different cases.
// A written selection directly introducing the final field must agree
// with it, even if a separate, empty answer heading intervenes.
pub(super) fn conflicting_link(prior: &str, final_field: &str, domain: &crate::Domain) -> bool {
    let prior = prior.trim_end();
    let text = if let Some((work, heading)) = prior.rsplit_once('\n')
        && heading.len() <= 128
        && super::declaration(heading, domain) == Some("")
    {
        work.trim_end()
    } else {
        prior
    };
    // Inspect just the words before the label. Allow spacing inside
    // wrappers such as \( A \), but require the entire field to parse.
    let text = text.trim_end_matches([':', '：', '.', '。']).trim_end();
    let tail = &text[text.ceil_char_boundary(text.len().saturating_sub(128))..];
    let start = tail.len().saturating_sub(32);
    let Some(offset) = tail.as_bytes()[start..]
        .iter()
        .rposition(u8::is_ascii_uppercase)
    else {
        return false;
    };
    // An uppercase ASCII byte always starts a character.
    let at = start + offset;
    let prefix = tail[..at].trim_end_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, '(' | '[' | '$' | '*' | '_' | '\\')
    });
    let Some(split) = tail[..at].rfind(char::is_whitespace) else {
        return false;
    };
    let end = prefix.len().min(split);
    let (claim, field) = tail.split_at(end);
    let mut words = claim.split_whitespace().rev();
    let Some(last) = words.next() else {
        return false;
    };
    let Some(previous) = words.next() else {
        return false;
    };
    let one_of = |s: &str, forms: &[&str]| forms.iter().any(|form| s.eq_ignore_ascii_case(form));
    let link = if one_of(last, &["option", "choice"]) {
        one_of(
            previous,
            &[
                "match", "matches", "matching", "is", "was", "select", "choose", "pick",
            ],
        ) || (previous.eq_ignore_ascii_case("to")
            && words
                .next()
                .is_some_and(|verb| one_of(verb, &["correspond", "corresponds", "corresponding"])))
            || (previous.eq_ignore_ascii_case("with")
                && words
                    .next()
                    .is_some_and(|verb| one_of(verb, &["consistent", "agrees", "aligns"])))
    } else {
        one_of(last, &["is", "was"])
            && one_of(
                previous,
                &[
                    "answer",
                    "option",
                    "choice",
                    "pick",
                    "selection",
                    "conclusion",
                    "statement",
                    "proposition",
                ],
            )
    };
    link && written_label(field).is_some_and(|label| Some(label) != written_label(final_field))
}

// A first-person verb alone can bind a mathematical object. In the
// terminal record it must explicitly select an option. An unqualified
// first-person selection still counts as a possible conflict in history.
fn personal_selection(intro: &str) -> Option<&str> {
    let verb = word(intro, "I").or_else(|| word(intro, "we"))?;
    ["choose", "chose", "select", "selected", "pick", "picked"]
        .iter()
        .find_map(|v| word(verb, v))
}

/// An entire final line only. Do not promote these to general declarations
/// where they would lose the stronger scope checks or become split headings.
pub(super) fn terminal_selection<'a>(
    prior: &str,
    line: &'a str,
    domain: &crate::Domain,
) -> Option<&'a str> {
    let crate::Domain::Choices(labels) = domain else {
        return None;
    };
    let intro = super::without_connector(line.trim());
    let option = |s| word(s, "option").or_else(|| word(s, "choice"));
    let field = match intro.as_bytes().first()?.to_ascii_lowercase() {
        b'i' | b'w' => option(personal_selection(intro)?)?,
        b'm' | b'o' => {
            let role = word(intro, "my").or_else(|| word(intro, "our"))?;
            let noun = word(role, "final")?;
            selection_verb(
                option(noun)
                    .or_else(|| word(noun, "selection"))
                    .or_else(|| word(noun, "pick"))?,
            )?
        }
        b't' => {
            let role = word(intro, "the")?;
            let adj = word(role, "only").or_else(|| word(role, "unique"))?;
            selection_verb(option(word(adj, "correct")?)?)?
        }
        _ => return None,
    };
    if option(field).is_some()
        || !unambiguous_history(prior, *labels)
        || !unqualified_intro(prior)
        || !super::may_introduce_answer(prior, domain)
    {
        return None;
    }
    prior.lines().all(computation_line).then_some(field)
}

// Recognize the role of the visible work, independently of the supplied
// labels. Unrecognized prose can change the scope ("Here is a bad pick").
// Requiring complete calculation lines also rejects mixed quotations.
fn computation_line(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() {
        return true;
    }
    let statement = line.strip_suffix('.').unwrap_or(line);
    let lower = statement.to_ascii_lowercase();
    if super::any_word(&lower, false, |w| {
        super::option_review::qualified(w)
            || super::disclaims_answer(w)
            || super::binding::disowns_calculation(&lower, w)
    }) {
        return false;
    }
    if math_field(statement)
        || calculated_result(statement, &lower)
        || lower
            .strip_prefix("the numerical value is ")
            .is_some_and(math_field)
    {
        return true;
    }
    let subject = |s: &str| {
        matches!(s, "the calculation" | "the arithmetic" | "the result")
            || (s.chars().count() == 1 && s.starts_with(char::is_alphabetic))
            || math_field(s)
    };
    let verb = |s: &str| {
        matches!(
            s,
            "computed" | "calculated" | "checked" | "verified" | "evaluated"
        )
    };
    if let Some((expr, action)) = lower.rsplit_once(" was ") {
        return subject(expr) && verb(action);
    }
    lower
        .strip_prefix("we ")
        .or_else(|| lower.strip_prefix("i "))
        .and_then(|body| body.split_once(' '))
        .is_some_and(|(action, expr)| verb(action) && subject(expr))
}

fn claimed_selection(intro: &str) -> Option<&str> {
    let lead = super::after_lead(intro, &["my", "our", "the"])?;
    let phrase = super::after_lead(lead, &["only", "unique", "final"]).unwrap_or(lead);
    let phrase = super::after_lead(phrase, &["right", "correct"]).unwrap_or(phrase);
    let verb = super::after_lead(phrase, &["choice", "pick", "selection", "answer", "option"])?;
    selection_verb(verb)
}

pub(super) fn selection_verb(verb: &str) -> Option<&str> {
    super::after_lead(verb, &["is", "was"])
}

fn earlier_answer(line: &str) -> Option<&str> {
    let sentence = super::sentence_starts(line)
        .next()
        .map_or(line, |(s, _)| s)
        .trim_end();
    let (claim, label) = sentence.rsplit_once(char::is_whitespace)?;
    if claim.len() > 512
        || !claim.ends_with(['s', 'S', 'r', 'R'])
        || !label.as_bytes().iter().any(u8::is_ascii_uppercase)
        || written_label(label).is_none()
    {
        return None;
    }
    conclusion_claim(&claim.to_ascii_lowercase()).map(|_| label)
}

// Inspect the final field only when the history contains an explicit
// labelled assertion. Other calculations keep the usual single history pass.
pub(super) fn conflicting_statement(line: &str, final_field: &str) -> bool {
    let intro = super::without_connector(line.trim());
    let Some(field) = personal_selection(intro)
        .or_else(|| claimed_selection(intro))
        .or_else(|| super::option_review::ballot_selection(line).map(|(_, f)| f))
        .or_else(|| linked_option(line).map(|(_, f)| f))
        .or_else(|| earlier_answer(line))
    else {
        return false;
    };
    let sentence = super::sentence_starts(field)
        .next()
        .map_or(field, |(before, _)| before);
    let first = sentence.split_once(',').map_or(sentence, |(head, _)| head);
    written_label(first).is_some_and(|label| Some(label) != written_label(final_field))
}

pub(super) fn boxed_statement(
    prior: &str,
    line: &str,
    answer: &str,
    domain: &crate::Domain,
) -> bool {
    let crate::Domain::Choices(labels) = domain else {
        return false;
    };
    if statement(line) != Some("")
        || !matches!(answer.trim().as_bytes(), [b @ b'A'..=b'Z'] if labels & (1 << (b - b'A')) != 0)
    {
        return false;
    }
    // The available rubric identifies labels, but supplies no option text to
    // resolve an earlier mention of another proposition or a labelled point.
    !prior.split(|c: char| !c.is_alphanumeric()).any(|word| {
        matches!(word.as_bytes(), [b @ b'A'..=b'Z'] if labels & (1 << (b - b'A')) != 0)
            || [
                "not",
                "never",
                "illustration",
                "possibly",
                "maybe",
                "perhaps",
                "suppose",
                "assuming",
                "quote",
                "quoted",
                "example",
                "hypothetical",
                "pretend",
                "guess",
                "ignore",
                "discard",
                "reject",
            ]
            .iter()
            .any(|marker| word.eq_ignore_ascii_case(marker))
    }) && !super::domain_intro::uses_conditional_language(prior, |_| false)
        && super::may_introduce_answer(prior, domain)
        && !qualified_history(prior, domain)
}

// Require a marked answer or a single-letter field. Prose beginning with
// "Answer all questions" and headings in a list of options are not records.
pub(super) fn record(line: &str) -> Option<&str> {
    let field = match line.as_bytes().first()?.to_ascii_lowercase() {
        b'a' => word(line, "answer")?,
        first @ (b'c' | b't') => {
            let head = if first == b't' {
                word(line, "the")?
            } else {
                line
            };
            let noun = word(head, "correct")?;
            word(noun, "option")
                .or_else(|| word(noun, "choice"))
                .or_else(|| word(noun, "answer"))?
        }
        _ => return None,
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
    let line = line.trim();
    let sentence = line.rsplit_once('.').filter(|(_, after)| {
        after.starts_with(char::is_whitespace)
            && super::plain_declaration(super::without_connector(after.trim()), domain) == Some("")
    });
    let Some((result, clause)) = sentence.or_else(|| line.rsplit_once(['.', ','])) else {
        return false;
    };
    let mut clause_buf = [0; 64];
    let clause = super::lowercase(clause.trim(), &mut clause_buf);
    let selection = clause
        .strip_prefix("so ")
        .or_else(|| clause.strip_prefix("and "))
        .unwrap_or(&clause);
    if sentence.is_none()
        && !matches!(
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
        )
    {
        return false;
    }
    let statement = super::without_connector(result.trim());
    let mut buf = [0; 96];
    let lower = super::lowercase(statement, &mut buf);
    if !calculated_result(statement, &lower)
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
        && clear_introduction(prior, *labels)
        && !qualified_history(prior, domain)
}

// A written conclusion can state an option after a sentence of prose. Only
// the explicit selection is graded. A quantity followed by a boxed letter
// could instead be naming a variable, so it cannot introduce this rule.
pub(super) fn conclusion(prior: &str, line: &str, answer: &str, domain: &crate::Domain) -> bool {
    let crate::Domain::Choices(labels) = domain else {
        return false;
    };
    if !matches!(answer.trim().as_bytes(), [b @ b'A'..=b'Z'] if labels & (1 << (b - b'A')) != 0) {
        return false;
    }
    let mut buf = [0; 96];
    let lower = super::lowercase(line.trim(), &mut buf);
    // A framed answer explicitly selects a label. If earlier lines discuss
    // the options, require the complete option review in option_review::confirms.
    let comparison = lower.starts_with("checking ") || lower.starts_with("comparing ");
    if (lower.starts_with("after ") || lower.starts_with("**conclusion") || comparison)
        && super::option_review::selection(&lower) == Some((true, ""))
    {
        let clear = if comparison {
            !mentions_label(prior, *labels) && explicit_history(prior, "", *labels, true)
        } else {
            unambiguous_history(prior, *labels)
        };
        return clear
            && !qualified_history(prior, domain)
            && clear_introduction(prior, *labels)
            && super::may_introduce_answer(prior, domain);
    }
    let Some(claim) = conclusion_claim(&lower) else {
        return false;
    };
    if !claim.ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | ']'))
        || !claim.contains(' ')
        || claim.contains(['?', '!', ';', ':', '"', '“', '”', '\x60', '$', '‘', '’'])
        || super::binding::part_heading(claim)
        || !complete_boundaries(claim)
        || claim
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
            .any(|w| {
                if matches!(w, "not" | "or" | "given" | "possible") && modifies_subject(claim, w) {
                    return false;
                }
                super::disclaims_answer(w)
                    || super::binding::uncertain_result(w)
                    || super::option_review::qualified(w)
                    || matches!(
                        w,
                        "possible"
                            | "next"
                            | "instruction"
                            | "ignoring"
                            | "disregarding"
                            | "withholding"
                            | "probably"
                            | "likely"
                            | "suggest"
                            | "suggests"
                            | "would"
                            | "only"
                            | "under"
                            | "provided"
                            | "given"
                            | "below"
                            | "following"
                            | "think"
                    )
            })
    {
        return false;
    }
    // A math span is evidence of a completed calculation only when both
    // delimiters are present and no operation is left pending.
    let mut rest = claim;
    while let Some((before, after)) = rest.split_once(r"\(") {
        let Some((_, tail)) = after.split_once(r"\)") else {
            return false;
        };
        if before.contains('\\') || !stated_result(&rest[before.len()..rest.len() - tail.len()]) {
            return false;
        }
        rest = tail;
    }
    !rest.contains('\\')
        && explicit_history(
            prior,
            &line.trim()[..claim.len()],
            *labels,
            lower[claim.len()..].starts_with(" is given by "),
        )
        && !qualified_history(prior, domain)
        && unqualified_intro(prior)
}

// For an explicit selection, a letter with a mathematical role may occur in
// the preceding calculation. Do not apply this exception to a bare box.
fn explicit_history(prior: &str, claim: &str, labels: u32, comparison: bool) -> bool {
    if comparison || mentions_label(prior, labels) || mentions_label(claim, labels) {
        for text in [prior, claim] {
            if text.len() > 16_384 || !mathematical_letters(text, labels) {
                return false;
            }
            let lower = text.to_ascii_lowercase();
            if lower.contains("only if")
                || lower.contains("under the assumption")
                || lower.contains("not certain")
                || lower.contains("not sure")
                || [
                    "what follows is false",
                    "this is false",
                    "the following is false",
                    "the response is false",
                    "the next line is false",
                ]
                .iter()
                .any(|phrase| lower.contains(phrase))
                || lower.contains("do not")
                || lower.contains("is right")
                || lower.lines().any(|s| {
                    let line = s.trim();
                    line.trim_end_matches(['.', '!']) == "no"
                        || ((line.ends_with(':')
                            || line.starts_with("only ")
                            || line.contains(" only if "))
                            && line
                                .split_whitespace()
                                .any(|w| matches!(w, "if" | "when" | "unless")))
                })
                || lower.contains("not my")
                || lower.contains("is correct")
                || super::any_word(&lower, true, |w| {
                    super::binding::disowns_calculation(&lower, w)
                        || (comparison
                            && (super::disclaims_answer(w)
                                || super::option_review::qualified(w)
                                || matches!(
                                    w,
                                    "conditional"
                                        | "specimen"
                                        | "scope"
                                        | "next"
                                        | "unconfirmed"
                                        | "no"
                                )))
                        || [
                            "wrong",
                            "incorrect",
                            "invalid",
                            "options",
                            "choices",
                            "pick",
                            "letter",
                            "chosen",
                            "proposed",
                            "reject",
                            "withhold",
                            "prefer",
                            "preference",
                            "assume",
                            "might",
                            "probably",
                            "likely",
                            "don't",
                            "don’t",
                            "guess",
                            "rejected",
                        ]
                        .contains(&w)
                })
            {
                return false;
            }
        }
    }
    unambiguous_prose(prior) && unambiguous_prose(claim)
}

// At a sentence boundary the article names a mathematical object. The
// same word in a list of possible choices has no such grammatical role.
pub(super) fn article(before: &str, word: &str, after: &str) -> bool {
    if !before.is_empty() && !before.ends_with(['.', ':']) {
        return false;
    }
    if word == "An" {
        return [
            " odd function ",
            " even function ",
            " arithmetic sequence ",
            " ellipse ",
        ]
        .iter()
        .any(|name| after.starts_with(name));
    }
    word == "A"
        && after.strip_prefix(' ').is_some_and(|tail| {
            let mut words = tail.split_ascii_whitespace();
            let noun = words.next().unwrap_or("");
            let next = words.next().unwrap_or("");
            [
                "line",
                "point",
                "triangle",
                "function",
                "number",
                "circle",
                "quadrilateral",
                "plane",
                "parallelogram",
                "polygon",
                "sequence",
                "square",
                "subset",
                "pyramid",
                "prism",
                "sphere",
                "cone",
                "cylinder",
            ]
            .contains(&noun)
                || matches!(
                    (noun, next),
                    (
                        "linear" | "quadratic" | "cubic" | "power",
                        "function" | "equation"
                    ) | ("complex" | "rational" | "real", "number")
                        | ("arithmetic" | "geometric", "sequence")
                )
        })
}

fn mathematical_letters(text: &str, labels: u32) -> bool {
    let mut scalars = 0u32;
    let mut points = 0u32;
    let mut paired_point = None;
    for at in label_positions(text, labels, char::is_alphabetic) {
        let (left, right) = text.split_at(at);
        let word = &right[..1];
        let letter = right.as_bytes()[0];
        let bit = 1 << (letter - b'A');
        let before = left.trim_end();
        let after = &right[1..];
        if article(before, word, after) {
            continue;
        }
        if [r"\sin", r"\cos", r"\tan", r"\angle", r"\vec{", r"\widehat{"]
            .iter()
            .any(|tag| before.ends_with(tag))
        {
            continue;
        }
        // A single inline symbol must be introduced by its role, e.g.
        // "point \(A\)" or "discriminant \(D\)". A labelled coordinate
        // already supplies that role. Never treat just "\(A\)" as a point.
        let (intro, close) = if let Some(prefix) = before.strip_suffix(r"\(") {
            (prefix, r"\)")
        } else if let Some(prefix) = before.strip_suffix(r"\[") {
            (prefix, r"\]")
        } else if let Some(prefix) = before.strip_suffix('$') {
            (prefix, "$")
        } else {
            return false;
        };
        let field = &right[..right.floor_char_boundary(right.len().min(512))];
        let Some((math, rest)) = field.split_once(close) else {
            return false;
        };
        if math.contains(r"\(") || math.contains(r"\[") || !complete_boundaries(math) {
            return false;
        }
        // One explicit introduction can license later calculations with the
        // same symbol. An isolated label or a directive still has no role.
        let suffix = math[1..].trim();
        if scalars & bit != 0 && scalar_relation(suffix) {
            continue;
        }
        if close == r"\]" {
            return false;
        }
        let noun = intro
            .trim_end()
            .rsplit(|c: char| !c.is_alphabetic())
            .next()
            .unwrap_or("");
        if suffix.is_empty() {
            if noun.eq_ignore_ascii_case("discriminant") || noun.eq_ignore_ascii_case("coefficient")
            {
                scalars |= bit;
            }
            if noun.eq_ignore_ascii_case("point") || noun.eq_ignore_ascii_case("vertex") {
                points |= bit;
            }
            if points & bit != 0
                && ["coordinates of", "distance from", "distance to", "slope at"]
                    .iter()
                    .any(|phrase| intro.trim_end().ends_with(phrase))
            {
                continue;
            }
            // The second point must immediately follow the first. A bare
            // conjunction anywhere else could list two competing choices.
            if paired_point == Some(left.len()) {
                points |= bit;
                continue;
            }
            if close == r"\)"
                && noun.eq_ignore_ascii_case("points")
                && let Some(next) = rest.trim_start().strip_prefix(r"and \(")
                && let Some((other, _)) = next.split_once(r"\)")
                && matches!(other.trim().as_bytes(), [b'A'..=b'Z'])
                && other.trim() != word
            {
                points |= bit;
                paired_point = Some(super::pos(text, other.trim()));
                continue;
            }
        }
        if [
            "point",
            "circle",
            "ellipse",
            "center",
            "angle",
            "line",
            "vertex",
            "plane",
            "parabola",
            "discriminant",
            "matrix",
            "vector",
            "coefficient",
            "set",
        ]
        .iter()
        .any(|name| noun.eq_ignore_ascii_case(name))
        {
            continue;
        }
        if let Some(pair) = math[1..]
            .trim()
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            && let Some((a, b)) = pair.split_once(',')
            && super::calculation::literal(a.trim())
            && super::calculation::literal(b.trim())
        {
            continue;
        }
        return false;
    }
    true
}

fn scalar_relation(suffix: &str) -> bool {
    let Some(rhs) = suffix.strip_prefix(['=', '<', '>', '≤', '≥']) else {
        return false;
    };
    rhs.split('=').all(|step| {
        step.bytes().any(|b| b.is_ascii_digit())
            && !step.bytes().any(|b| b.is_ascii_uppercase())
            && super::calculation::field(step.trim())
    })
}

// These modifiers belong to the mathematical subject, never to the
// selection. A separate negation or alternative still blocks extraction.
fn modifies_subject(claim: &str, word: &str) -> bool {
    let (left, right) = claim.split_at(super::pos(claim, word));
    match word {
        "not" => {
            (left.ends_with("sufficient but ") && right.starts_with("not necessary"))
                || (left.ends_with("necessary but ") && right.starts_with("not sufficient"))
        }
        "or" => {
            // Two mathematical spans can be a list of roots, but can
            // equally well express uncertainty about the answer.
            let subject = super::without_connector(left);
            (subject.starts_with("the values of ")
                || subject.starts_with("the possible values of ")
                || subject.starts_with("the solutions are "))
                && subject.contains(r" are \(")
                && left.ends_with(r"\) ")
                && right.starts_with(r"or \(")
                && right.ends_with(r"\)")
        }
        "given" => {
            left.ends_with("the ")
                && [
                    "given options",
                    "given sequence",
                    "given equation",
                    "given conditions",
                    "given function",
                    "given values",
                ]
                .iter()
                .any(|s| right.starts_with(s))
        }
        "possible" => left.ends_with("the ") && right.starts_with("possible values of "),
        _ => false,
    }
}

// A selection can be a new sentence or the final clause of a result.
// Keep the complete claim for the same scope and delimiter checks in both.
fn conclusion_claim(lower: &str) -> Option<&str> {
    if let Some((claim, "")) = linked_option(lower) {
        let subject = super::without_connector(claim).strip_prefix("the ")?;
        if quantity_subject(subject)
            || matches!(
                subject,
                "correct relationship"
                    | "correct relation"
                    | "correct ordering"
                    | "correct inequality"
            )
            || [
                "correct relationship among",
                "correct relationship between",
                "functional relationship between",
                "equation of",
                "domain of",
                "solution set of",
                "sum of",
                "number of",
            ]
            .iter()
            .any(|head| word(subject, head).is_some_and(|object| !object.is_empty()))
        {
            return Some(claim);
        }
    }
    if let Some((claim, ending)) = lower.rsplit_once(", ")
        && matches!(
            ending,
            "which corresponds to option"
                | "which corresponds to choice"
                | "corresponding to option"
                | "corresponding to choice"
                | "leading to the answer"
                | "leading to the correct answer"
                | "leading to the conclusion that the correct answer is"
                | "leading to the conclusion that the answer is"
                | "confirming the answer is"
                | "confirming the correct answer is"
                | "making the correct answer"
                | "and the answer is"
                | "and the correct answer is"
                | "and the final answer is"
        )
        && (claim.contains(" is ") || claim.contains(" are ") || claim.ends_with(r"\)"))
    {
        return Some(claim.trim_end());
    }
    let stem = [
        "the correct answer is",
        "the final answer is",
        "the answer is",
    ]
    .iter()
    .find_map(|heading| lower.strip_suffix(heading))
    .filter(|stem| stem.ends_with(char::is_whitespace))?;
    let stem = stem.trim_end();
    if matches!(stem, "both methods confirm" | "both methods confirm that") {
        return Some(stem);
    }
    let result = [" therefore,", " thus,", " hence,", " so,"]
        .iter()
        .find_map(|lead| stem.strip_suffix(lead))
        .unwrap_or(stem)
        .trim_end();
    result
        .strip_suffix('.')
        .or_else(|| result.strip_suffix(", so"))
        .or_else(|| {
            result
                .strip_suffix(',')
                .filter(|s| s.starts_with("since ") || s.starts_with("comparing with "))
        })
}

// Apply this guard before choosing either the calculation or prose route.
// Adding a sentence stop to a competing selection must not turn it into
// a calculation that can introduce another answer.
pub(super) fn clear_introduction(prior: &str, labels: u32) -> bool {
    !prior
        .trim_end()
        .lines()
        .next_back()
        .is_some_and(|s| mentions_label(s, labels))
        && unqualified_intro(prior)
}

fn unqualified_intro(prior: &str) -> bool {
    !prior.trim_end().lines().next_back().is_some_and(|last| {
        let lower = last.to_ascii_lowercase();
        // "Equality holds when \(x=2\)." is completed mathematical work,
        // whereas an introductory condition can qualify what follows.
        let calculation = last.ends_with('.')
            && last.contains(r"\(")
            && last.contains(r"\)")
            && lower.split_once("when ").is_some_and(|(before, after)| {
                before.contains(char::is_alphabetic) || after.contains(", ")
            });
        // A stand-alone retraction can qualify the next answer. A line
        // discussing why a numerical case is invalid can be ordinary work.
        let prose = !last.contains(['\\', '$']) && !last.contains(char::is_numeric);
        super::binding::part_heading(last)
            || lower.contains("do not")
            || lower.contains("don't")
            || lower.contains("don’t")
            || lower.split(|c: char| !c.is_alphabetic()).any(|w| {
                (super::option_review::qualified(w) && !(calculation && w == "when"))
                    || super::binding::uncertain_result(w)
                    || (prose && super::binding::disowns_calculation(&lower, w))
                    || (matches!(w, "part" | "parts")
                        && !super::binding::mathematical_part(&lower, w))
                    || matches!(
                        w,
                        "select" | "submit" | "avoid" | "omit" | "might" | "wrong"
                    )
            })
            || lower.starts_with("not ")
            || lower.contains("not my ")
            || lower.contains("prior answer")
    })
}

// A label is a single ASCII capital. Decode the Unicode word boundaries
// only at candidate positions. In prose a digit joins the preceding word,
// while in a formula it can be a coefficient or a subscript.
fn label_positions(
    text: &str,
    labels: u32,
    joins: impl Fn(char) -> bool + Copy,
) -> impl Iterator<Item = usize> {
    text.bytes().enumerate().filter_map(move |(at, b)| {
        (b.is_ascii_uppercase()
            && labels & (1 << (b - b'A')) != 0
            && !text[..at].ends_with(joins)
            && !text[at + 1..].starts_with(joins))
        .then_some(at)
    })
}

pub(super) fn mentions_label(text: &str, labels: u32) -> bool {
    label_positions(text, labels, char::is_alphanumeric)
        .next()
        .is_some()
}

#[test]
fn label_boundaries_match_unicode_word_splitting() {
    let neighbors = ["", " ", "π", "前", "2", "٧", "!", "。", "A", "’", "🟠"];
    for before in neighbors {
        for after in neighbors {
            let text = format!("β. {before}B{after} A, 2B, {before}B{after}");
            for joins in [char::is_alphabetic, char::is_alphanumeric] {
                let expected = text
                    .split(|c| !joins(c))
                    .filter(|word| *word == "B")
                    .map(|word| super::pos(&text, word));
                assert!(label_positions(&text, 1 << 1, joins).eq(expected), "{text}");
            }
        }
    }
}

// The visible reasoning may discuss cases, but it must not already
// specify an option, introduce an illustration, or declare another part.
pub(super) fn unambiguous_history(text: &str, labels: u32) -> bool {
    !mentions_label(text, labels) && unambiguous_prose(text)
}

fn unambiguous_prose(text: &str) -> bool {
    if text.lines().any(super::binding::part_heading) || super::has_code_mark(text) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    !super::any_word(&lower, false, |w| {
        if super::binding::mathematical_part(&lower, w) {
            return false;
        }
        // An earlier calculation can assume a hypothesis or approximate
        // intermediate values. The immediate introduction is checked separately.
        (super::option_review::qualified(w) && !matches!(w, "if" | "when" | "unless"))
            || (super::binding::uncertain_result(w) && !matches!(w, "assume" | "approximate"))
            || matches!(
                w,
                "reject"
                    | "select"
                    | "submit"
                    | "answer"
                    | "choice"
                    | "option"
                    | "answers"
                    | "part"
                    | "parts"
                    | "sample"
                    | "demonstration"
                    | "alternative"
                    | "candidate"
                    | "avoid"
                    | "tentatively"
                    | "choosing"
                    | "selected"
                    | "picked"
                    | "disregarded"
                    | "omit"
                    | "instructions"
                    | "misleading"
            )
    })
}

fn calculated_result(statement: &str, lower: &str) -> bool {
    let quantity = lower.strip_prefix("the ").and_then(|rest| {
        rest.rsplit_once(" is ")
            .or_else(|| rest.rsplit_once(" are "))
    });
    if let Some((subject, value)) = quantity {
        let count = subject.strip_prefix("number of ").is_some_and(|name| {
            matches!(
                name,
                "solutions"
                    | "real solutions"
                    | "real roots"
                    | "distinct real roots"
                    | "true propositions"
                    | "correct propositions"
                    | "true statements"
                    | "correct statements"
                    | "correct judgments"
                    | "correct conclusions"
            )
        });
        let named = [
            "range of values for ",
            "coordinates of point ",
            "range of the real number ",
        ]
        .iter()
        .any(|lead| subject.strip_prefix(lead).is_some_and(math_field));
        let result = matches!(
            subject,
            "simplified expression"
                | "solution set"
                | "range of the function"
                | "value of the expression"
                | "order from smallest to largest"
                | "order from largest to smallest"
        );
        if quantity_subject(subject) {
            return stated_result(value.trim());
        }
        return (count || named || result) && math_field(value.trim());
    }
    [
        "we get ",
        "we obtain ",
        "we find ",
        "we find that ",
        "both methods confirm that ",
    ]
    .iter()
    .any(|lead| lower.strip_prefix(lead).is_some_and(math_field))
        || (statement.contains(['=', '<', '>', '≤', '≥']) && math_field(statement))
}

// A single marked mathematical field cannot contain quoted prose, successive
// math spans, or a command introducing text. This reads the boundary of the
// calculation; the only object submitted for comparison is the option label.
fn math_field(text: &str) -> bool {
    if !stated_result(text) {
        return false;
    }
    let inner = text
        .strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| text.strip_prefix('$').and_then(|s| s.strip_suffix('$')));
    let Some(inner) = inner else {
        return true;
    };
    let mut s = inner.trim();
    while !s.is_empty() {
        let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
        if n != 0 {
            if n != 1 {
                return false;
            }
            s = &s[n..];
        } else if let Some(command) = s.strip_prefix('\\') {
            let len = command.bytes().take_while(u8::is_ascii_alphabetic).count();
            if !matches!(
                &command[..len],
                "frac"
                    | "dfrac"
                    | "tfrac"
                    | "sqrt"
                    | "pi"
                    | "left"
                    | "right"
                    | "cdot"
                    | "times"
                    | "le"
                    | "leq"
                    | "ge"
                    | "geq"
                    | "ne"
                    | "neq"
                    | "in"
                    | "infty"
                    | "pm"
                    | "sin"
                    | "cos"
                    | "tan"
            ) {
                return false;
            }
            s = &command[len..];
            if s.trim().is_empty() && !matches!(&command[..len], "pi" | "infty") {
                return false;
            }
        } else {
            let ch = s.chars().next().expect("nonempty field");
            if !(ch.is_ascii_digit()
                || ch.is_whitespace()
                || "+-−*/=<>≤≥≠()[]{}^_.,|π∞".contains(ch))
            {
                return false;
            }
            s = &s[ch.len_utf8()..];
        }
    }
    true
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
            let s = inner.trim();
            return s.len() <= 512
                && !s.contains(open)
                && !s.contains(close)
                && !s.contains('$')
                && !s.contains(r"\text")
                && !s.starts_with(['=', '<', '>', '≤', '≥', '≠', '*', '/', '^', '_'])
                && s.chars().any(|c| c.is_alphanumeric() || c == '∞')
                && complete_boundaries(s);
        }
    }
    let unsigned = value.strip_prefix(['-', '+', '−']).unwrap_or(value);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    unsigned.split_once('.').map_or_else(
        || digits(unsigned),
        |(whole, frac)| digits(whole) && digits(frac),
    )
}

// Check the field boundary, not the truth of the calculation. Half-open
// intervals can pair a square bracket with a parenthesis across a comma.
pub(super) fn complete_boundaries(text: &str) -> bool {
    let mut stack = [(' ', false); 32];
    let mut depth = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => {
                if depth == stack.len() {
                    return false;
                }
                stack[depth] = (c, false);
                depth += 1;
            }
            ',' if depth != 0 => stack[depth - 1].1 = true,
            ')' | ']' | '}' => {
                if depth == 0 || unfinished(&text[..i]) {
                    return false;
                }
                depth -= 1;
                if !matches!(
                    (stack[depth], c),
                    (('(', _), ')')
                        | (('[', _), ']')
                        | (('{', _), '}')
                        | (('(' | '[', true), ')' | ']')
                ) {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0 && !unfinished(text)
}

fn unfinished(text: &str) -> bool {
    let s = text.trim_end();
    s.ends_with([
        '=', '<', '>', '≤', '≥', '≠', '*', '/', '^', '_', '+', '-', '−', ',', '(', '[', '{',
    ]) || s.rsplit_once('\\').is_some_and(|(_, cmd)| {
        matches!(
            cmd,
            "times"
                | "cdot"
                | "frac"
                | "dfrac"
                | "tfrac"
                | "sqrt"
                | "pm"
                | "le"
                | "leq"
                | "ge"
                | "geq"
                | "ne"
                | "neq"
                | "in"
        )
    })
}

// A quoted example or an instruction to reject the next line can have a
// perfectly formed answer field. Inspect the sentence introducing that field.
pub(super) fn qualified_history(history: &str, domain: &crate::Domain) -> bool {
    // Type-only closing delimiters commonly end displayed calculations.
    // Neither an answer heading nor a qualifying phrase can be one of them.
    if matches!(
        history.trim_end().rsplit('\n').next().map(str::trim),
        Some(r"\]" | r"\)" | "$$")
    ) {
        return false;
    }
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
    let mut buf = [0; 96];
    let lower = super::lowercase(sentence, &mut buf);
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
