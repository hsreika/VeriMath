//! Avoid narrowing a submitted solution or accepting an excluded point.
//! Ordinary arithmetic and unrelated subjects do not bind a later answer.
mod exclusion_list;
mod exclusions;
use super::{
    ambiguous, declaration, domain_intro::variable_predicate, open_range, without_connector,
};
use crate::{Domain, Fault};
use exclusions::{delimited, excluded_value, exclusion_body, remember_exclusions};

// Earlier exclusions and solved pairs can change a later single-variable
// answer even without an introductory "assume". Inspect the original
// visible prefix, before clause splitting: TeX spacing can include commas.
fn skip_spacing(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(rest) = after_command(s, r"\quad").or_else(|| after_command(s, r"\qquad")) {
            s = rest;
            continue;
        }
        let Some(rest) = s
            .strip_prefix('\\')
            .and_then(|s| s.strip_prefix([',', ':', ';', '!', ' ']))
        else {
            return s;
        };
        s = rest;
    }
}

fn after_command<'a>(s: &'a str, cmd: &str) -> Option<&'a str> {
    s.strip_prefix(cmd)
        .filter(|s| !s.starts_with(|c: char| c.is_ascii_alphabetic()))
}

fn difference(s: &str) -> Option<&str> {
    let rest = s.strip_prefix('ℝ').or_else(|| {
        let r = after_command(s, r"\mathbb")?.trim_start();
        r.strip_prefix("{R}").or_else(|| r.strip_prefix('R'))
    })?;
    let rest = skip_spacing(rest);
    (rest.starts_with('∖')
        || [r"\setminus", r"\smallsetminus", r"\backslash"]
            .iter()
            .any(|s| after_command(rest, s).is_some()))
    .then_some(rest)
}

fn real_exclusion(s: &str) -> bool {
    difference(s).is_some()
}

fn split_claim(text: &str) -> bool {
    // A line break before the operator, or between the operator and
    // the list, would separate two parts of a single claim on the
    // subsequent record scan. Include prose and TeX spelling of "in".
    for at in memchr::memchr3_iter(b'=', b'i', 0xe2, text.as_bytes()) {
        let s = &text[at..];
        let (start, tail) = if let Some(rest) = s.strip_prefix('=') {
            let sign = skip_spacing(rest);
            if !sign.starts_with('±') && after_command(sign, r"\pm").is_none() {
                continue;
            }
            (at, sign)
        } else if let Some(rest) = s.strip_prefix(['∈', '∉']).or_else(|| s.strip_prefix("in")) {
            let set = skip_spacing(rest);
            if !finite_members(set) && !real_exclusion(set) {
                continue;
            }
            let lead = &text[..at];
            if s.starts_with("in")
                && lead.as_bytes().last().is_some_and(u8::is_ascii_alphabetic)
                && !lead.ends_with(r"\not")
            {
                continue;
            }
            let start = if s.starts_with("in") {
                lead.strip_suffix(r"\not")
                    .or_else(|| lead.strip_suffix('\\'))
                    .map_or(at, str::len)
            } else {
                at
            };
            (
                start,
                after_command(set, r"\left").map_or(set, skip_spacing),
            )
        } else {
            continue;
        };
        if crate::parser::crosses_line(
            &text[text[..start].trim_end().len()..text.len() - tail.len()],
        ) {
            return true;
        }
    }
    memchr::memchr2_iter(b'\\', 0xe2, text.as_bytes()).any(|i| {
        let s = &text[i..];
        difference(s).is_some_and(|tail| crate::parser::crosses_line(&s[..s.len() - tail.len()]))
    })
}

fn solved_pair(tail: &str) -> bool {
    let Some(rhs) = tail.strip_prefix('=') else {
        return false;
    };
    let rhs = skip_spacing(rhs);
    rhs.starts_with('±') || after_command(rhs, r"\pm").is_some()
}

// A solved statement must start with the subject or a matching heading.
// A coefficient, index or function argument is not the subject. Preserve
// TeX command boundaries and spacing even across a delimited variable.
fn statement_tail(line: &str, name: char) -> Option<&str> {
    let tail = line.strip_prefix(name).or_else(|| {
        let letter = crate::variable::greek(name)?;
        after_command(line, letter.command)
    })?;
    Some(after_subject(tail))
}

fn after_subject(tail: &str) -> &str {
    let tail = skip_spacing(tail);
    tail.strip_prefix(r"\)")
        .or_else(|| tail.strip_prefix(r"\]"))
        .or_else(|| tail.strip_prefix("$$"))
        .or_else(|| tail.strip_prefix('$'))
        .map_or(tail, skip_spacing)
}

const ASSUMPTIONS: &[&str] = &[
    "assume",
    "assuming",
    "suppose",
    "given that",
    "given",
    "we require",
];
const NEGATIONS: &[&str] = &["is not equal to", "cannot equal", "must not equal"];

// Only direct assumptions can make ordinary comparisons into premises.
// Allow all the spacing, math openers, heading punctuation and bold
// markers accepted by restriction. A candidate still has to parse.
fn follows_assumption(before: &str) -> bool {
    let head = before.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, '\\' | '(' | '[' | '$' | '*' | ':')
    });
    head.as_bytes().last().is_some_and(u8::is_ascii_alphabetic)
        && ASSUMPTIONS.iter().any(|lead| {
            head.as_bytes()
                .get(head.len().saturating_sub(lead.len())..)
                .is_some_and(|s| s.eq_ignore_ascii_case(lead.as_bytes()))
        })
}

// No pair or set-difference marker was present. A veto still needs
// the subject in an assumption, exclusion, negative or set membership.
// Test the spelling only. Closing markup may terminate an earlier
// statement before the next line or the end of the visible prefix.
fn unmarked_span(prefix: &str, name: char) -> Option<(std::ops::Range<usize>, bool)> {
    if !name.is_ascii_alphabetic() {
        return Some((0..prefix.len(), true));
    }
    let mut lo = prefix.len();
    let mut hi = 0;
    let mut include = |i: usize| {
        lo = lo.min(i);
        hi = hi.max(i + 1);
    };
    let bytes = prefix.as_bytes();
    // Fused search for both the subject and "exc..." headings.
    // Other variable names still allow either spelling of this cue.
    let mut list = false;
    let mut inspect = |at: usize| {
        if at > 0 && bytes[at - 1].is_ascii_alphanumeric() {
            if exclusion_list::cue(bytes, at) {
                include(at);
                list = true;
            }
            return;
        }
        if bytes[at] != name as u8 {
            return;
        }
        let tail = prefix[at + 1..].trim_start();
        // Only a TeX command or a closing math delimiter can change
        // which token immediately follows the subject.
        let tail = if matches!(tail.as_bytes().first(), Some(b'\\' | b'$')) {
            after_subject(tail)
        } else {
            tail
        };
        let Some(&first) = tail.as_bytes().first() else {
            return;
        };
        match first.to_ascii_lowercase() {
            b'!' | 128.. => {
                include(at);
                return;
            }
            b'\\' => {
                if tail.starts_with(r"\ne")
                    || tail.starts_with(r"\notin")
                    || tail.starts_with(r"\in") && member_of(tail).is_some_and(restricted_set)
                {
                    include(at);
                    return;
                }
            }
            b'i' | b'c' | b'm' => {
                if NEGATIONS.iter().any(|claim| {
                    tail.get(..claim.len())
                        .is_some_and(|h| h.eq_ignore_ascii_case(claim))
                }) || member_of(tail).is_some_and(restricted_set)
                {
                    include(at);
                    return;
                }
            }
            b'$' => {}
            _ if !super::domain_intro::predicate_start(first) => return,
            _ => {}
        }
        if follows_assumption(&prefix[..at]) {
            include(at);
        }
    };
    if name.eq_ignore_ascii_case(&'x') {
        memchr::memchr2_iter(b'x', b'X', bytes).for_each(&mut inspect);
    } else {
        memchr::memchr3_iter(name as u8, b'x', b'X', bytes).for_each(&mut inspect);
    }
    (hi > lo).then_some((lo..hi, list))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Subject,    // The expression carries a variable or names a scalar.
    Interval,   // A literal range may also follow a direct assumption.
    Refinement, // A solution must satisfy every separate domain premise.
}

const SOLVED_LEADS: &[&str] = &[
    "the solution is",
    "the solutions are",
    "the roots are",
    "the root is",
    "the solution set is",
    "the domain is",
    "the domain of the function is",
    "the range is",
    "the interval is",
];

// Only the explicit subject can bind a solution. A case split starting
// with "for x < 0" or a worked example need not describe the final range.
fn restriction(record: &str, name: char, scope: Scope, terminal: bool, markers: bool) -> bool {
    let line = without_connector(record.trim());
    let bold = line.strip_prefix("**").and_then(|s| s.split_once("**"));
    let line = bold.map_or(line, |(head, _)| head);
    let initial = line.as_bytes().first().map(u8::to_ascii_lowercase);
    let assumption = matches!(initial, Some(b'a' | b's' | b'g' | b'w'))
        .then(|| super::after_lead(line, ASSUMPTIONS))
        .flatten();
    let exclusion = exclusion_body(line);
    let claim = assumption.or(exclusion).or_else(|| {
        (initial == Some(b't'))
            .then(|| super::after_lead(line, SOLVED_LEADS))
            .flatten()
    });
    if claim.is_none() && !terminal && scope == Scope::Interval && !markers {
        return false;
    }
    let s = claim
        .or_else(|| {
            super::after_lead(
                line,
                &[
                    "thus",
                    "therefore",
                    "hence",
                    "we have",
                    "we find",
                    "we get",
                    "let",
                    "for every",
                    "for all",
                    "for",
                    "since",
                    "where",
                    "provided",
                ],
            )
        })
        .unwrap_or(line);
    let s = if let Some((_, after)) = bold
        && s.is_empty()
    {
        after.trim_start()
    } else {
        s
    };
    // A second math delimiter is malformed, but must not conceal a
    // restriction. Only the separately parsed body can provide evidence.
    let mut body = s;
    while let Some(rest) = body
        .strip_prefix(r"\(")
        .or_else(|| body.strip_prefix(r"\["))
        .or_else(|| body.strip_prefix('$'))
    {
        body = rest.trim_start();
    }
    if real_exclusion(body) {
        return true;
    }
    if scope != Scope::Subject && exclusion.is_some() && exclusion_list::targets(record, name) {
        return true;
    }
    let Some(tail) = statement_tail(body, name) else {
        return false;
    };
    let membership = member_of(tail);
    if membership.is_some_and(real_exclusion) {
        return true;
    }
    if (claim.is_some() || terminal)
        && (solved_pair(tail) || membership.is_some_and(finite_members))
    {
        return true;
    }
    if scope == Scope::Subject || scope == Scope::Interval && claim.is_none() && !terminal {
        return false;
    }
    if exclusion.is_some() && tail.starts_with('=') || negative(tail) {
        return true;
    }
    if let Some(set) = membership {
        return restricted_set(set);
    }
    // A direct condition without a following calculation is different
    // from a derivation that treats x as an intermediate quantity.
    assumption.is_some() && !tail.contains([',', ';', '，', '；']) && variable_predicate(tail, true)
}

#[inline]
fn core_markers(s: &str) -> bool {
    use memchr::memmem::Finder;
    use std::sync::LazyLock;
    static PAIR: LazyLock<Finder<'static>> = LazyLock::new(|| Finder::new(br"\pm"));
    static REAL: LazyLock<Finder<'static>> = LazyLock::new(|| Finder::new(br"\mathbb"));
    // A possible Unicode marker still has to parse. For ASCII require
    // an actual set difference or a leading sign on a solved value.
    // Search only back to the previous sign so repeated tokens stay linear.
    let bytes = s.as_bytes();
    if memchr::memchr2(0xb1, 0x9d, bytes).is_some()
        || REAL.find_iter(bytes).any(|at| real_exclusion(&s[at..]))
    {
        return true;
    }
    let mut start = 0;
    PAIR.find_iter(bytes).any(|at| {
        let found = s[start..at]
            .rfind('=')
            .is_some_and(|i| solved_pair(&s[start + i..]));
        start = at;
        found
    })
}

fn member_marker(s: &str) -> bool {
    static MEMBER: std::sync::LazyLock<memchr::memmem::Finder<'static>> =
        std::sync::LazyLock::new(|| memchr::memmem::Finder::new(b"in"));
    let bytes = s.as_bytes();
    memchr::memchr_iter(0xe2, bytes).any(|at| {
        s[at..]
            .strip_prefix(['∈', '∉'])
            .is_some_and(|tail| finite_members(skip_spacing(tail)))
    }) || MEMBER.find_iter(bytes).any(|i| {
        // A word continuation cannot introduce a displayed finite set.
        if bytes.get(i + 2).is_some_and(u8::is_ascii_alphabetic) {
            return false;
        }
        let lead = &s[..i];
        (lead
            .as_bytes()
            .last()
            .is_none_or(|c| !c.is_ascii_alphabetic())
            || lead.ends_with(r"\not"))
            && finite_members(skip_spacing(&s[i + 2..]))
    })
}

fn has_markers(s: &str) -> bool {
    core_markers(s) || member_marker(s)
}

fn breaks(line: &str) -> impl DoubleEndedIterator<Item = (&str, &str)> {
    super::sentence_starts(line)
        .filter(|(head, tail)| !tail.is_empty() && !head.ends_with(r"\;") && !head.ends_with(r"\!"))
}

// Most mathematical histories use LF only. Preserve the complete set of
// vertical separators for mixed scripts, including unpaired CR.
fn records(prior: &str) -> impl Iterator<Item = &str> {
    // Check the final byte of every possible UTF-8 line separator.
    // A false hit only selects the fully decoded path.
    let plain = memchr::memchr3(b'\r', 11, 12, prior.as_bytes()).is_none()
        && memchr::memchr3(0x85, 0xa8, 0xa9, prior.as_bytes()).is_none();
    let (ascii, other) = if plain { (prior, "") } else { ("", prior) };
    ascii
        .rsplit('\n')
        .chain(other.rsplit([
            '\r', '\n', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
        ]))
        .map(str::trim)
        .filter(|r| !r.is_empty() && !matches!(*r, r"\]" | r"\)" | "$$" | "$"))
}

// A sentence can be a later independent calculation. Do not apply a
// naked root pair to a following quantity, such as the number of roots.
fn last_sentence(line: &str) -> &str {
    breaks(line).next_back().map_or(line, |(_, s)| s)
}

// "x != 2" on its own line is an explicit exclusion even if other
// working separates it from the final answer. A condition inside a
// longer case split does not identify the subject of the answer.
fn negative(tail: &str) -> bool {
    tail.starts_with('∉')
        || after_command(tail, r"\notin").is_some()
        || super::after_lead(tail, NEGATIONS).is_some()
        || tail.starts_with("!=")
        || tail.starts_with('≠')
        || after_command(tail, r"\ne").is_some()
        || after_command(tail, r"\neq").is_some()
}

fn member_of(tail: &str) -> Option<&str> {
    tail.strip_prefix('∈')
        .or_else(|| after_command(tail, r"\in"))
        .or_else(|| tail.strip_prefix('∉'))
        .or_else(|| after_command(tail, r"\notin"))
        .or_else(|| after_command(tail, "in"))
        .map(skip_spacing)
}

fn finite_members(set: &str) -> bool {
    let plain = after_command(set, r"\left").map_or(set, skip_spacing);
    plain.starts_with(['{', '∅'])
        || [r"\{", r"\emptyset", r"\varnothing"]
            .iter()
            .any(|s| plain.starts_with(s))
}

fn restricted_set(set: &str) -> bool {
    finite_members(set)
        || set.starts_with(['ℕ', 'ℚ', 'ℤ'])
        || after_command(set, r"\mathbb").is_some_and(|r| {
            ["{N}", "{Q}", "{Z}"]
                .iter()
                .any(|k| r.trim_start().starts_with(k))
        })
}

fn raw_claim(line: &str, name: char) -> bool {
    let subject = line
        .strip_prefix(r"\(")
        .or_else(|| line.strip_prefix(r"\["))
        .or_else(|| line.strip_prefix("$$"))
        .or_else(|| line.strip_prefix('$'))
        .unwrap_or(line);
    statement_tail(subject.trim_start(), name)
        .is_some_and(|s| negative(s) || member_of(s).is_some_and(finite_members))
}

fn record_restricts<'a>(
    line: &'a str,
    name: char,
    scope: Scope,
    terminal: bool,
    markers: bool,
    conflict: &mut impl FnMut(&'a str) -> bool,
) -> bool {
    if !markers && (scope == Scope::Subject || name.is_ascii() && !line.contains(name)) {
        return false;
    }
    if !terminal && scope == Scope::Interval && raw_claim(line, name) {
        return conflict(line);
    }
    // An earlier interim line only matters for an explicit claim or
    // assumption. Skip plain calculations with no sentence boundary.
    if !markers
        && !terminal
        && scope == Scope::Interval
        && line.is_ascii()
        && !matches!(
            line.as_bytes().first().map(u8::to_ascii_lowercase),
            Some(b'a' | b'e' | b'g' | b'h' | b's' | b't' | b'w' | b'*')
        )
        && memchr::memchr3(b'.', b'!', b';', line.as_bytes()).is_none()
        && !line.contains('?')
    {
        return false;
    }
    let mut start = 0;
    for (head, _) in breaks(line) {
        let s = head[start..].trim();
        if restriction(s, name, scope, false, markers) && conflict(s) {
            return true;
        }
        start = head.len();
    }
    let s = line[start..].trim();
    restriction(s, name, scope, terminal, markers) && conflict(s)
}

// A final heading can share its line with the preceding calculation.
fn split_heading(prefix: &str) -> (&str, &str) {
    let last = prefix.rsplit_once('\n').map_or(prefix, |(_, h)| h);
    let heading = last_sentence(last);
    (&prefix[..super::pos(prefix, heading)], heading)
}

fn scan<'a>(
    prefix: &'a str,
    name: char,
    scope: Scope,
    markers: bool,
    mut conflict: impl FnMut(&'a str) -> bool,
) -> bool {
    if markers && split_claim(prefix) {
        return true;
    }
    // In an ordinary interval history every veto needs a subject
    // or exclusion marker on the record itself. Still walk records
    // in reverse to keep the original terminal/nonterminal distinction.
    let (candidates, lists) = if !markers && scope == Scope::Interval {
        let Some(span) = unmarked_span(prefix, name) else {
            return false;
        };
        span
    } else {
        (0..prefix.len(), scope != Scope::Subject)
    };
    let (before, heading) = split_heading(prefix);
    let domain = Domain::Math(name, crate::AnswerType::Interval);
    let prior = if open_range::typed_heading(heading)
        || declaration(heading, &domain) == Some("")
        || bare_label(heading, "the range of").is_some()
    {
        before.trim_end()
    } else {
        prefix
    };
    let mut history = records(prior).peekable();
    let mut terminal = true;
    while let Some(line) = history.next() {
        let start = super::pos(prefix, line);
        if start + line.len() <= candidates.start {
            break;
        }
        if start >= candidates.end {
            terminal = false;
            continue;
        }
        if lists && exclusion_list::split_list(prior, line, name) {
            return true;
        }
        let marked = markers && has_markers(line);
        let headed_pair = !terminal && marked && {
            let heading = history.peek().copied();
            let heading = if heading.is_some_and(|s| matches!(s, r"\[" | r"\(" | "$$" | "$")) {
                history.next();
                history.peek().copied()
            } else {
                heading
            };
            heading.is_some_and(|s| {
                let plain = without_connector(s);
                let s = plain
                    .strip_prefix("**")
                    .and_then(|s| s.strip_suffix("**"))
                    .unwrap_or(plain);
                super::after_lead(s, SOLVED_LEADS) == Some("")
            })
        };
        if record_restricts(
            line,
            name,
            scope,
            terminal || headed_pair,
            marked,
            &mut conflict,
        ) {
            return true;
        }
        terminal = false;
    }
    false
}

pub(super) fn exceptional_claim(prefix: &str, name: char, interval: bool) -> bool {
    (core_markers(prefix) || interval && member_marker(prefix))
        && scan(prefix, name, Scope::Subject, true, |_| true)
}

// An unwrapped one-letter label can prevent a conflicting decision.
// It never supplies a new parameter binding to the grading interface.
fn bare_label(line: &str, prefix: &str) -> Option<char> {
    let s = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    super::after_lead(s.strip_suffix(" is")?, &[prefix])?
        .parse()
        .ok()
}

pub(crate) enum IntervalRole<'a> {
    Domain(std::ops::Range<usize>),
    Whole,
    Case(&'a str),
}

#[derive(Default)]
pub(crate) struct IntervalPremises<'a> {
    pub(crate) domain: Option<&'a str>,
    pub(crate) excluded: Vec<&'a str>,
    pub(crate) displays: Vec<(&'a str, IntervalRole<'a>)>,
}

// A literal interval contains no variable token, but it still answers
// a real-set question. Read its subject from the visible range heading
// or the configured variable, never from the other operand.
pub(crate) fn interval_premise<'a>(
    visible: &'a str,
    answer: &str,
    variable: char,
    open: bool,
    at: usize,
) -> Result<Option<IntervalPremises<'a>>, Fault> {
    let prefix = super::visible_prefix(visible, answer).trim();
    if prefix.is_empty() {
        return Ok(None);
    }
    let (_, heading) = split_heading(prefix);
    let excluded = excluded_value(heading, at)?;
    if open && excluded.is_some() {
        return Err(ambiguous("cannot confirm a separate exclusion for an open range").at(at));
    }
    let markers = has_markers(prefix);
    let name = open_range::range_parameter(heading)
        .or_else(|| bare_label(heading, "the range of"))
        .unwrap_or(variable);
    if !markers && open {
        return Ok(None);
    }
    let mut premise = IntervalPremises::default();
    // Only a solution can refine a domain. Another stated domain or
    // solution is a competing answer, even if the sets are nested.
    let prior = if excluded.is_some() {
        &prefix[..super::pos(prefix, heading)]
    } else {
        prefix
    };
    let scope = if open {
        Scope::Subject
    } else if excluded.is_some() || markers && open_range::solution_heading(heading) {
        Scope::Refinement
    } else {
        Scope::Interval
    };
    premise.excluded.extend(excluded);
    if scan(prior.trim_end(), name, scope, markers, |claim| {
        if scope == Scope::Interval
            && name == variable
            && remember_exclusions(prior, claim, name, &mut premise)
        {
            return false;
        }
        if premise.domain.is_none() {
            if scope == Scope::Refinement
                && let Some(body) = open_range::stated_domain(claim)
            {
                premise.domain = Some(body);
                return false;
            }
            // A disequality or finite list may be an answer. The parser
            // requires its entire solution set to match the final interval.
            if scope == Scope::Interval && name == variable && raw_claim(claim, name) {
                let end = claim.strip_suffix('.').unwrap_or(claim).trim_end();
                premise.domain = Some(
                    delimited(end)
                        .and_then(|(value, rest)| rest.is_empty().then_some(value.trim()))
                        .unwrap_or(end),
                );
                return false;
            }
        }
        true
    }) {
        return Err(ambiguous("cannot discard a preceding real-set claim").at(at));
    }
    Ok((premise.domain.is_some() || !premise.excluded.is_empty()).then_some(premise))
}

// A sentence can state a pair and then explicitly count the roots.
// Require a literal count and a complete integer magnitude. A zero
// magnitude has one distinct value. No count is supplied to the grader.
fn repeats_count(record: &str, answer: &str) -> bool {
    let Some((pair, claim)) = record.split_once(',') else {
        return false;
    };
    let Some((_, rhs)) = pair.split_once('=') else {
        return false;
    };
    let rhs = skip_spacing(rhs);
    let Some(magnitude) = rhs.strip_prefix('±').or_else(|| after_command(rhs, r"\pm")) else {
        return false;
    };
    let magnitude = skip_spacing(magnitude);
    let magnitude = magnitude
        .strip_suffix(r"\)")
        .or_else(|| magnitude.strip_suffix('$'))
        .unwrap_or(magnitude)
        .trim_end();
    if magnitude.is_empty() || !magnitude.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let size = if magnitude.bytes().all(|b| b == b'0') {
        "1"
    } else {
        "2"
    };
    let s = claim.trim().trim_end_matches('.').trim();
    let s = super::after_lead(s, &["so", "therefore", "hence", "thus"]).unwrap_or(s);
    let count = super::after_lead(s, &["the number of roots is", "the number of solutions is"])
        .or_else(|| {
            let tail = super::after_lead(s, &["there are", "there is"])?;
            let (number, unit) = tail.split_once(' ')?;
            matches!(unit, "root" | "roots" | "solution" | "solutions").then_some(number)
        });
    let Some(number) = count else { return false };
    let digits = match number {
        "zero" => "0",
        "one" => "1",
        "two" => "2",
        other => other,
    };
    size == digits && answer == digits
}

// A count or a different named quantity may legitimately follow a pair
// of roots. Only bind a scalar to an explicit subject or a neutral echo
// immediately following the solved record.
pub(crate) fn check_scalar_subject(
    prefix: &str,
    variable: char,
    answer: &str,
    at: usize,
) -> Result<(), Fault> {
    // A finite membership list has a meaning only in the declared
    // interval rubric. Do not scan ordinary scalar prose for "in".
    if prefix.is_empty() || !core_markers(prefix) {
        return Ok(());
    }
    check_subject(prefix, variable, answer, at)
}

#[cold]
fn check_subject(prefix: &str, variable: char, answer: &str, at: usize) -> Result<(), Fault> {
    if split_claim(prefix) {
        return Err(ambiguous("cannot discard a split real-set claim").at(at));
    }
    let Some(lead) = records(prefix).next() else {
        return Ok(());
    };
    let heading = last_sentence(lead);
    let before = &prefix[..super::pos(prefix, heading)];
    let name = if let Some(label) = super::binding::subject_spelling(heading) {
        if let Ok(name) = label.parse::<char>() {
            name
        } else if crate::variable::greek(variable).is_some_and(|v| v.command == label) {
            variable
        } else {
            return Ok(());
        }
    } else if let Some(name) = bare_label(heading, "the value of")
        .or_else(|| bare_label(heading, "the real number"))
        .or_else(|| bare_label(heading, "the parameter"))
    {
        name
    } else {
        let record =
            if declaration(heading, &Domain::Math(variable, crate::AnswerType::Auto)) == Some("") {
                records(before).next().map(last_sentence).unwrap_or("")
            } else {
                heading
            };
        if has_markers(record)
            && restriction(record, variable, Scope::Subject, true, true)
            && !repeats_count(record, answer)
        {
            return Err(ambiguous("cannot select one scalar after a real-set claim").at(at));
        }
        return Ok(());
    };
    if scan(before.trim(), name, Scope::Subject, true, |_| true) {
        return Err(ambiguous("cannot discard a restriction on the named value").at(at));
    }
    Ok(())
}
