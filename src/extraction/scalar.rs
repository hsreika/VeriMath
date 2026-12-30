//! Earlier independent scalar conclusions in automatic completions.
mod qualification;

use super::{after_lead, ambiguous, declaration, pos, without_connector};
use crate::{
    AnswerType, Budget, Domain, Fault, Value,
    algebra::Coefficients,
    parser::{calculation_constant, crosses_line, must_propagate},
};

// Only an explicit final result applies across intervening prose.
// Other records can be intermediate work.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Bare,
    Report,
    Label,
    Final,
}

fn reported(text: &str) -> Option<(&str, Scope)> {
    let mut line = without_connector(text.trim());
    let hashes = line.trim_start_matches('#');
    let heading = hashes.len() != line.len();
    if heading {
        if line.len() - hashes.len() > 6 || !hashes.starts_with([' ', '\t']) {
            return None;
        }
        line = super::without_closing_hashes(hashes.trim_start());
    }
    let classify = |s: &str| {
        if s.eq_ignore_ascii_case("final result") || s.eq_ignore_ascii_case("the final result is") {
            Some(Scope::Final)
        } else if s.eq_ignore_ascii_case("result") {
            Some(Scope::Label)
        } else {
            (after_lead(s, REPORTS) == Some("")).then_some(Scope::Report)
        }
    };
    const REPORTS: &[&str] = &[
        "the result is",
        "the exact result is",
        "the calculated result is",
        "the computed result is",
    ];
    if let Some((head, tail)) = line.strip_prefix("**").and_then(|s| s.split_once("**")) {
        let scope = classify(head.trim_end_matches(':'))?;
        return Some((tail.trim().strip_prefix(':').unwrap_or(tail).trim(), scope));
    }
    if let Some(colon) = memchr::memchr(b':', &line.as_bytes()[..line.len().min(32)])
        && let Some(scope) = classify(line[..colon].trim_end())
    {
        let rest = &line[colon + 1..];
        return Some((rest.trim(), scope));
    }
    if heading && let Some(scope) = classify(line) {
        return Some((&line[line.len()..], scope));
    }
    if let Some(rest) = after_lead(line, &["the final result is"]) {
        return Some((rest, Scope::Final));
    }
    after_lead(line, REPORTS).map(|s| (s, Scope::Report))
}

// A complete numeric record may end in an unknown unit, or
// contain an unsupported symbolic term. Named equations, lists
// and prose paragraphs have no such independent scalar payload.
fn independent(text: &str) -> bool {
    let text = without_stop(text).trim_start();
    let body = match super::calculation::terminal_math(text) {
        Some(("", inner)) => inner.trim(),
        _ => text,
    };
    if bare(body) {
        return true;
    }
    if body.contains('=')
        || [r"\(", r"\[", "$", "- ", "* "]
            .iter()
            .any(|p| body.starts_with(p))
    {
        return false;
    }
    let Some(first) = body.split_whitespace().next() else {
        return false;
    };
    if first.ends_with('.') && body.len() > first.len() {
        return false;
    }
    let atom = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_digit() || "+-−√π(\\.".contains(c))
            || s.chars().count() == 1
    };
    atom(first)
        && body
            .split_whitespace()
            .filter(|w| !atom(w))
            .nth(1)
            .is_none()
}

// The scalar subject check and the final-result check consume the
// same visible history. A negative preflight must exclude every marker
// from both grammars. Only then can we skip both scans.
pub(crate) struct ScalarHistory<'a> {
    prior: &'a str,
    inspect: bool,
}

// A real-set marker contains pm, bb or one of the Unicode bytes
// checked by core_markers. Every "result" heading includes "sul".
// The two-byte overlap covers matches across block boundaries.
// Any hit falls back to the full grammar, including case and scope.
fn may_have_claim(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some(last) = bytes.len().checked_sub(34) else {
        return true;
    };
    let mut start = 0;
    loop {
        let w = &bytes[start..start + 34];
        let mut possible = false;
        for i in 0..32 {
            let a = w[i];
            let b = w[i + 1];
            let c = w[i + 2];
            possible |= (a == 0xb1)
                | (a == 0x9d)
                | ((b == b'p') & (c == b'm'))
                | ((b == b'b') & (c == b'b'))
                | (((a | 32) == b's') & ((b | 32) == b'u') & ((c | 32) == b'l'));
        }
        if possible {
            return true;
        }
        if start == last {
            return w[32..].iter().any(|&b| matches!(b, 0xb1 | 0x9d));
        }
        start = (start + 32).min(last);
    }
}

impl<'a> ScalarHistory<'a> {
    pub(crate) fn new(prior: &'a str) -> Self {
        Self {
            prior,
            inspect: true,
        }
    }
    pub(crate) fn check(prior: &'a str, variable: char, s: &str, at: usize) -> Result<Self, Fault> {
        let inspect = may_have_claim(prior);
        if inspect {
            super::real_history::check_scalar_subject(prior, variable, s, at)?;
        }
        Ok(Self { prior, inspect })
    }
}

// A final conclusion can be separated from the box by unrelated
// prose. Preserve the first independent declaration for review when
// the suffix grammar cannot check it.
fn earlier_final(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let start = super::heading_window(bytes, |s| {
        ((s[0] | 32) == b'f') & ((s[4] | 32) == b'l') & (s[5] == b' ')
    });
    let mut scanned = 0;
    for i in memchr::memchr2_iter(b'f', b'F', &bytes[start..]).map(|i| i + start) {
        if i < scanned {
            continue;
        }
        if !bytes[i..]
            .get(..12)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"final result"))
        {
            continue;
        }
        let line = &text[text[..i].rfind('\n').map_or(0, |k| k + 1)..];
        let line = line.split_once('\n').map_or(line, |(line, _)| line);
        scanned = pos(text, line) + line.len();
        let declared = |s: &str| {
            let Some((payload, Scope::Final)) = reported(s) else {
                return false;
            };
            if payload.is_empty() {
                return text[scanned..]
                    .trim_start()
                    .lines()
                    .next()
                    .is_some_and(independent);
            }
            // A sentence after a declaration cannot erase the claim.
            // Keep factorial operators inside numeric equalities.
            let record = super::sentence_starts(payload)
                .find(|(before, after)| statement_boundary(before, after))
                .map_or(payload, |(before, _)| before);
            independent(record)
        };
        if declared(line.trim_start())
            || super::sentence_starts(line.trim_start())
                .any(|(before, s)| !numbered(before) && declared(s))
        {
            return Some(i);
        }
    }
    None
}

// A whole history of bare numeric records has no named intermediate
// subject. A formula for x or any ordinary explanation breaks this rule.
fn bare(text: &str) -> bool {
    (text.contains(|c: char| c.is_ascii_digit() || c == 'π') || text.contains("pi"))
        && text.chars().all(|c| {
            c.is_whitespace() || c.is_ascii_alphanumeric() || "+-*/^(){}[].\\=−×·÷π√!".contains(c)
        })
        && text.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
            matches!(
                word,
                "" | "sqrt"
                    | "cbrt"
                    | "pi"
                    | "left"
                    | "right"
                    | "frac"
                    | "tfrac"
                    | "dfrac"
                    | "cdot"
                    | "times"
                    | "div"
            )
        })
}

fn numbered(text: &str) -> bool {
    text.strip_suffix('.')
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn statement_boundary(before: &str, after: &str) -> bool {
    !before.ends_with('!') || !after.starts_with(['+', '-', '*', '/', '='])
}

// Remove only a single terminal mark. Do not split decimal points.
fn without_stop(text: &str) -> &str {
    text.strip_suffix(['.', ';', '。', '．', '；'])
        .unwrap_or(text)
        .trim_end()
}

// Look only at possible sentence terminators. The uncommon alternative
// punctuation uses the same Unicode iterator as the other history checks.
#[inline]
fn last_record(text: &str) -> (&str, &str) {
    let text = match text.as_bytes().last() {
        Some(b'.' | b';' | 0x80.. | b' ' | b'\t'..=b'\r') => without_stop(text),
        _ => text,
    };
    let (prior, line) = match memchr::memrchr(b'\n', text.as_bytes()) {
        Some(k) => (&text[..k], text[k + 1..].trim_start()),
        None => ("", text.trim_start()),
    };
    let sentence = if memchr::memrchr3(b'?', 0xe3, 0xef, line.as_bytes()).is_some() {
        super::sentence_starts(line).rfind(|(before, after)| statement_boundary(before, after))
    } else {
        memchr::memrchr3_iter(b'.', b'!', b';', line.as_bytes()).find_map(|i| {
            let (head, rest) = line.split_at(i + 1);
            let tail = rest.trim_start();
            (rest.len() != tail.len() && statement_boundary(head, tail)).then_some((head, tail))
        })
    };
    if let Some((before, tail)) = sentence
        && !numbered(before)
    {
        (text[..pos(text, tail)].trim_end(), tail)
    } else {
        (prior.trim_end(), line)
    }
}

fn heading(text: &str) -> Option<(&str, Scope)> {
    let (prev, last) = last_record(text);
    let ("", scope) = reported(last)? else {
        return None;
    };
    Some((prev, scope))
}

// Read a complete scalar result, either inline or following its own
// title. A numeric RHS of an assignment to another quantity is not a
// declaration of the submitted answer.
fn previous(text: &str) -> Option<(&str, &str, Scope)> {
    let trimmed = without_stop(text);
    if let Some((prefix, body)) = super::calculation::terminal_math(trimmed) {
        let lead = prefix.trim_end();
        if let Some((prior, strong)) = heading(lead) {
            return Some((prior, body, strong));
        }
        if !bare(body) {
            return None;
        }
        return (lead.is_empty() || prefix[lead.len()..].contains('\n')).then_some((
            lead,
            body,
            Scope::Bare,
        ));
    }
    let (prior, line) = last_record(text);
    if let Some((body, scope)) = reported(line) {
        return (!body.is_empty()).then_some((prior, body, scope));
    }
    if let Some((before, strong)) = heading(prior) {
        return Some((before, line, strong));
    }
    if !bare(line) {
        return None;
    }
    Some((prior, line, Scope::Bare))
}

// This is a grammar for independent answers. Earlier prose or
// assignments can give an intermediate quantity a different subject.
fn can_start(lead: &str, inspect: bool) -> bool {
    let Some(first) = lead.as_bytes().first() else {
        return false;
    };
    match first.to_ascii_lowercase() {
        b't' if !matches!(lead.as_bytes().get(1), Some(b'h' | b'H')) => false,
        b't' | b'r' | b'f' | b'h' | b's' | b'*' | b'#' => {
            lead.starts_with("sqrt") || inspect && reported(lead).is_some()
        }
        b'c' => lead.starts_with("cbrt"),
        b'p' => lead.starts_with("pi"),
        b'\\' | b'$' | b'0'..=b'9' | b'-' | b'+' | b'.' | b'(' => true,
        _ => lead.starts_with(['−', '√', 'π']),
    }
}

// A nested Result: field in the last sentence may have a different scope.
fn embedded(rest: &str) -> bool {
    let line = rest.rsplit('\n').next().unwrap_or("");
    memchr::memchr_iter(b':', line.as_bytes()).any(|i| {
        i >= 6
            && line.as_bytes()[i - 6..i].eq_ignore_ascii_case(b"result")
            && (i == 6
                || line[..i - 6]
                    .trim_end()
                    .ends_with(['.', ':', ';', '。', '．', '；']))
            && line[i + 1..]
                .trim_start()
                .starts_with(|c: char| c.is_ascii_digit() || "+-−\\$(".contains(c))
    })
}

fn reject_final(text: &str, at: usize) -> Result<(), Fault> {
    if earlier_final(text).is_some() {
        return Err(ambiguous("competing final result").at(at));
    }
    Ok(())
}

fn equals_claim(
    value: &Value,
    proof: crate::constant::Constant,
    at: usize,
    budget: &mut Budget,
) -> Result<bool, Fault> {
    Ok(match value {
        Value::Constant(c) => &proof == c,
        Value::SignedRoot(r) => r.matches_constant(&proof, budget).map_err(|e| e.at(at))?,
        Value::Scalar(p) if p.0.len() <= 1 => {
            matches!(&p.0, Coefficients::Constant(q) if proof.into_rational().as_ref() == Ok(q))
        }
        _ => return Err(ambiguous("expected a closed scalar comparison").at(at)),
    })
}

fn claims<'a>(
    lead: &'a str,
    domain: &Domain,
    inspect: bool,
    excluded: &mut Option<&'a str>,
    at: usize,
) -> Result<Vec<&'a str>, Fault> {
    let mut out = Vec::new();
    if lead.is_empty() || lead.ends_with('=') {
        return Ok(out);
    }
    let standalone = can_start(lead, inspect);
    let mut rest = lead;
    let mut headings = 0;
    let mut intro = None;
    while rest.ends_with([':', '*', '#', 's', 'S']) {
        let (before, last) = last_record(rest);
        if declaration(last, domain) != Some("") && !matches!(reported(last), Some(("", _))) {
            if rest.len() == lead.len() {
                *excluded = qualification::check(rest, last, "", at)?;
                if inspect {
                    reject_final(rest, at)?;
                }
                return Ok(out);
            }
            intro = Some(last);
            break;
        }
        headings += 1;
        if headings > 8 {
            return Err(ambiguous("too many scalar headings").at(at));
        }
        rest = before;
    }
    if !rest.is_empty() {
        *excluded = qualification::previous(rest, intro, "", at)?;
    }
    if !standalone && !inspect {
        return Ok(out);
    }
    let first_final = if inspect { earlier_final(rest) } else { None };
    if !standalone && first_final.is_none() {
        // The allowed arithmetic spellings contain no u. After removing
        // the current title, the final u in a labelled numeric result
        // must therefore belong to its introduction.
        let bytes = rest.as_bytes();
        if !memchr::memrchr2(b'u', b'U', bytes).is_some_and(|i| {
            i >= 3
                && bytes
                    .get(i - 3..i + 3)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"result"))
        }) {
            if embedded(rest) {
                return Err(ambiguous("unclear scope of an earlier result").at(at));
            }
            return Ok(out);
        }
    }
    let mut labelled = 0;
    let mut unchecked = rest.len();
    while !rest.is_empty() {
        let Some((prior, value, scope)) = previous(rest) else {
            if out.is_empty() && embedded(rest) {
                return Err(ambiguous("unclear scope of an earlier result").at(at));
            }
            out.truncate(labelled);
            break;
        };
        let declared = matches!(scope, Scope::Final | Scope::Label);
        if !standalone && !declared && first_final.is_none() {
            out.truncate(labelled);
            break;
        }
        if out.len() >= 8 {
            return Err(ambiguous("too many earlier scalar results").at(at));
        }
        // A complete bare display followed by a box is already checked by
        // check_display, using the same budget.
        if rest.len() == lead.len()
            && scope == Scope::Bare
            && prior.is_empty()
            && value.contains('=')
            && (lead.ends_with(r"\]") || lead.ends_with("$$"))
        {
            return Ok(out);
        }
        out.push(value);
        if declared && (bare(value) || (scope == Scope::Final && independent(value))) {
            unchecked = prior.len();
            labelled = out.len();
        }
        rest = prior;
    }
    if let Some(i) = first_final
        && i < unchecked
    {
        return Err(ambiguous("competing final result").at(at));
    }
    Ok(out)
}

pub(crate) fn check_scalar<'a>(
    input: &str,
    history: ScalarHistory<'a>,
    answer: &'a str,
    domain: &Domain,
    value: &Value,
    mut used: usize,
    budget: &mut Budget,
) -> Result<Option<super::binding::ScalarLabel<'a>>, Fault> {
    let lead = history.prior.trim();
    if lead.is_empty() {
        return Ok(None);
    }
    let at = pos(input, answer);
    let mut confirm_exclusion = |s: &str| -> Result<(), Fault> {
        let offset = pos(input, s);
        let rejected =
            || ambiguous("expected a submission distinct from the withdrawn value").at(offset);
        if s.is_empty() || s.len() > 512 || crosses_line(s) {
            return Err(rejected());
        }
        let proof = calculation_constant(input, s, domain, None, &mut used, budget)
            .map_err(|e| if must_propagate(&e) { e } else { rejected() })?;
        if equals_claim(value, proof, offset, budget)? {
            return Err(rejected());
        }
        Ok(())
    };
    // Only a heading ending in a delimited parameter and " is"
    // can label a number. An empty answer or result heading can
    // follow another complete scalar result.
    let heading = lead.trim_end_matches(':').trim_end();
    if let Some(subject) = heading.strip_suffix(" is") {
        let parameter = subject.trim_end().ends_with([')', '$']);
        if parameter
            || !subject.as_bytes().last_chunk::<6>().is_some_and(|word| {
                word.eq_ignore_ascii_case(b"answer") || word.eq_ignore_ascii_case(b"result")
            })
        {
            if !matches!(value, Value::Scalar(p) if p.0.len() > 1) {
                let (prior, title) = last_record(lead);
                if qualification::qualified_title(title) {
                    return Err(ambiguous("qualified scalar heading").at(at));
                }
                if let Some(s) = qualification::previous(prior, None, title, at)? {
                    confirm_exclusion(s)?;
                }
            }
            if history.inspect {
                reject_final(lead, at)?;
            }
            if parameter
                && used < budget.limits.tokens
                && input[..at].trim_end().ends_with(r"\boxed{")
            {
                return Ok(super::binding::scalar_label(lead, answer, at));
            }
            return Ok(None);
        }
    }
    if matches!(value, Value::Scalar(p) if p.0.len() > 1) {
        return Ok(None);
    }
    let mut excluded = None;
    let fields = claims(lead, domain, history.inspect, &mut excluded, at)?;
    if let Some(s) = excluded {
        confirm_exclusion(s)?;
    }
    if fields.is_empty() {
        return Ok(None);
    }
    let conflict = |s: &str| {
        ambiguous("expected consistent scalar results before the answer").at(pos(input, s))
    };
    let mut count = 0;
    let mut check = |s: &str, used: &mut usize, count_formula: bool| {
        if s.is_empty() || s.len() > 512 || crosses_line(s) {
            return Err(conflict(s));
        }
        // Only inside a complete formula, where the exclamation
        // cannot punctuate the final answer.
        let syntax = if count_formula && s.contains('!') {
            &Domain::Math('x', AnswerType::Count)
        } else {
            domain
        };
        let proof = calculation_constant(input, s, syntax, None, used, budget)
            .map_err(|e| if must_propagate(&e) { e } else { conflict(s) })?;
        if !equals_claim(value, proof, pos(input, s), budget)? {
            return Err(conflict(s));
        }
        Ok(())
    };
    // A numeric calculation cannot rely on the formal-polynomial
    // convention for 0^0. Tokens for the answer were counted above.
    if answer.contains('^') {
        check(answer, &mut 0, false)?;
    }
    for field in fields {
        let count_formula = field.contains('=') && !field.contains("!=");
        for term in field.split('=').map(str::trim) {
            count += 1;
            if count > 8 {
                return Err(conflict(term));
            }
            used += 1;
            check(term, &mut used, count_formula)?;
        }
    }
    Ok(None)
}

#[test]
fn scalar_history_prefilter_never_skips_a_claim_marker() {
    for marker in [
        r"\pm",
        r"\mathbb",
        "±",
        "ℝ",
        "Final result",
        "fINAL ReSULT",
        "result",
        "RESULT",
    ] {
        for left in 0..68 {
            for right in 0..37 {
                let s = format!("{}{}{}", "a".repeat(left), marker, "x".repeat(right));
                assert!(may_have_claim(&s), "{s}");
            }
        }
    }
    assert!(!may_have_claim(&"ordinary text ".repeat(8)));
}

#[test]
fn final_result_headings_survive_every_alignment_and_case() {
    for prefix in ["", "λ", "计算。", "🙃"] {
        for len in 0..80 {
            let padding = format!("{prefix}{}\n", "x".repeat(len));
            for title in ["FiNaL ReSuLt", "final result", "FINAL RESULT"] {
                for suffix in ["", ": 17", ": 0.5", ": 17\nMore work follows here."] {
                    let sample = format!("{padding}{title}{suffix}");
                    if suffix.is_empty() {
                        assert_eq!(earlier_final(&sample), None);
                    } else {
                        assert_eq!(earlier_final(&sample), Some(padding.len()));
                    }
                }
            }
        }
    }
    for s in [
        "Final sums",
        "The final result is approximate.",
        "2. Final result: 5",
    ] {
        assert_eq!(earlier_final(s), None);
    }
}
