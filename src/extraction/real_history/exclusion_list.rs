//! Locate exclusion lists that may affect a real solution set.
//! Detection can request review. Only exclusions::remember_exclusions
//! and the real-set parser can establish compatibility with the answer.
use super::super::{DELIMITERS, open_range, pos, without_connector};
use super::{
    exclusions::{exclusion_body, later_subject},
    statement_tail,
};

// All supported exclusion headings contain this sequence. Locating
// it does not establish that a clause is an exclusion.
pub(super) fn cue(bytes: &[u8], i: usize) -> bool {
    i > 0
        && bytes[i - 1].eq_ignore_ascii_case(&b'e')
        && bytes
            .get(i..i + 2)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"xc"))
}

// A heading may be emphasized separately from the list. Return a
// contiguous slice, including any fields outside the emphasis.
fn list_body(record: &str) -> Option<&str> {
    let line = without_connector(record.trim());
    if let Some(strong) = line.strip_prefix("**")
        && let Some((head, tail)) = strong.split_once("**")
        && let Some(values) = exclusion_body(head)
    {
        return Some(if values.is_empty() {
            let tail = tail.trim_start();
            tail.strip_prefix(':').unwrap_or(tail).trim_start()
        } else {
            &strong[pos(strong, values)..]
        });
    }
    exclusion_body(line)
}

// Layout and emphasis may surround a name or its entire assignment.
// These helpers only detect ambiguity. They never provide a value.
fn field_start(mut field: &str) -> &str {
    loop {
        field = super::skip_spacing(field);
        let Some(rest) = field
            .strip_prefix("**")
            .or_else(|| field.strip_prefix(r"\("))
            .or_else(|| field.strip_prefix(r"\["))
            .or_else(|| field.strip_prefix('$'))
        else {
            return field;
        };
        field = rest;
    }
}

fn joiner(text: &str) -> Option<&str> {
    let command = text.strip_prefix(r"\text{");
    let body = command.map_or(text, str::trim_start);
    for word in ["and", "or"] {
        if let Some((lead, rest)) = body.split_at_checked(word.len())
            && lead.eq_ignore_ascii_case(word)
        {
            if command.is_some() {
                return rest.trim_start().strip_prefix('}');
            }
            // A dropped space before a digit or an assignment still
            // leaves a possible continuation. Never certify it.
            let assignment = rest
                .strip_prefix(char::is_alphabetic)
                .is_some_and(|s| super::skip_spacing(s).starts_with('='));
            if assignment || !rest.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                return Some(rest);
            }
        }
    }
    super::after_command(text, r"\land").or_else(|| super::after_command(text, r"\lor"))
}

// Detect an assignment only at an item boundary. A comma inside
// f(a,x=1) or the 'and' in 'expand' cannot introduce another item.
fn assigned_item(list: &str, name: char) -> bool {
    let target = |s: &str| {
        let field = field_start(s);
        let field = joiner(field).map_or(field, field_start);
        statement_tail(field, name).is_some_and(|r| {
            r.strip_prefix("**")
                .map_or(r, super::skip_spacing)
                .starts_with('=')
        })
    };
    if target(list) {
        return true;
    }
    let mut value = false;
    let mut depth = 0usize;
    let mut skip = 0;
    for (at, c) in list.char_indices() {
        if at < skip {
            continue;
        }
        let tail = &list[at + c.len_utf8()..];
        match c {
            '=' | '0'..='9' => value = true,
            '(' | '[' if !list[..at].ends_with('\\') => depth += 1,
            ')' | ']' if !list[..at].ends_with('\\') => depth = depth.saturating_sub(1),
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' | '，' | ';' | '；' if depth == 0 && !list[..at].ends_with('\\') => {
                if value && target(tail) {
                    return true;
                }
            }
            '\\' if depth == 0 && value => {
                let rest = super::skip_spacing(&list[at..]);
                if rest.len() < list.len() - at {
                    let field = field_start(rest);
                    skip = list.len() - field.len();
                    if target(field) {
                        return true;
                    }
                } else if joiner(rest).is_some_and(target) {
                    return true;
                }
            }
            'a' | 'A' | 'o' | 'O'
                if depth == 0
                    && value
                    && list[..at].ends_with(char::is_whitespace)
                    && joiner(&list[at..]).is_some_and(target) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

// Detection only. The caller still needs a full proof from the original
// submitted text, including every field and its variable.
pub(super) fn targets(record: &str, name: char) -> bool {
    list_body(record).is_some_and(|body| assigned_item(body, name) || later_subject(body, name))
}

// Do not split an unfinished list into an unrelated assignment on the
// next line. A new sentence or an ordinary line break after a complete
// field does not carry the exclusion forward.
pub(super) fn split_list(prior: &str, line: &str, name: char) -> bool {
    let bytes = line.as_bytes();
    if !memchr::memchr2_iter(b'x', b'X', bytes).any(|at| cue(bytes, at)) {
        return false;
    }
    // Semicolons also separate sentences in the ordinary history scan.
    // An exclusion list cannot be certified by parsing only the first
    // sentence if it names this subject on either side of a semicolon.
    let mut start = 0;
    let mut pending = false;
    for (head, _) in super::breaks(line) {
        let sentence = head[start..].trim();
        start = head.len();
        let continues = head.ends_with([';', '；']);
        if pending || continues {
            let values = list_body(sentence).or_else(|| pending.then_some(sentence));
            if values.is_some_and(|s| assigned_item(s, name)) {
                return true;
            }
            pending = continues && values.is_some();
        }
    }
    let last = line[start..].trim();
    if pending && assigned_item(last, name) {
        return true;
    }
    let end = pos(prior, line) + line.len();
    if end == prior.len() {
        return false;
    }
    let Some(fields) = list_body(last).or_else(|| pending.then_some(last)) else {
        return false;
    };
    continued(fields, &prior[end..], name)
}

fn ends_with_joiner(fields: &str) -> bool {
    let segment = fields.trim_end_matches(':').trim_end();
    segment
        .rfind('\\')
        .is_some_and(|at| joiner(&segment[at..]) == Some(""))
        || segment.split_whitespace().next_back().and_then(joiner) == Some("")
}

fn continued<'a>(mut fields: &'a str, mut following: &'a str, name: char) -> bool {
    const BREAKS: [char; 7] = ['\n', '\r', '\x0b', '\x0c', '\u{85}', '\u{2028}', '\u{2029}'];

    let mut display: Option<&str> = None;
    for i in 0..open_range::MAX_PRIOR {
        following = following.trim_start();
        if following.is_empty() {
            return false;
        }
        let next = joiner(following).or_else(|| following.strip_prefix([',', '，', ';', '；']));
        // A display may span several physical lines. Preserve its
        // closer until it is seen, even across unrelated list fields.
        display = match display {
            Some(close) => (!fields.contains(close)).then_some(close),
            None => DELIMITERS.into_iter().find_map(|(open, close)| {
                let value = fields.strip_prefix(open)?;
                (!value.contains(close)).then_some(close)
            }),
        };
        if display.is_none()
            && !fields.is_empty()
            && !ends_with_joiner(fields)
            && !fields.ends_with([',', '，', ';', '；'])
            && (next.is_none() || fields.ends_with(['.', '。']))
        {
            if fields.ends_with(['.', '。']) {
                return false;
            }
            // A unary sign or binary operator may continue a literal.
            // A Markdown bullet introducing prose does not.
            if let Some(rest) = following.strip_prefix(['+', '-', '−', '/', '*', '^'])
                && fields.contains('=')
                && !(rest.starts_with(char::is_whitespace)
                    && rest.trim_start().starts_with(char::is_alphabetic))
            {
                let next_field = rest.trim_start().split(BREAKS).next().unwrap_or("");
                return assigned_item(fields, name) || assigned_item(next_field, name);
            }
            return following.starts_with('=') && fields.trim_end_matches("**").ends_with(name);
        }
        if i == 0 && assigned_item(fields, name) {
            return true;
        }
        let text = next.unwrap_or(following).trim_start();
        let n = text.find(BREAKS).unwrap_or(text.len());
        fields = text[..n].trim_end();
        if assigned_item(fields, name) {
            return true;
        }
        following = &text[n..];
    }
    true
}
