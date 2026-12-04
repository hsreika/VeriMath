use super::{Domain, after_lead, declaration, may_introduce_answer, pos, sentence_starts};

pub(super) fn record(line: &str) -> Option<&str> {
    after_lead(
        line,
        &[
            "the solution set is",
            "the solutions are",
            "the integer solutions are",
            "the final solutions are",
            "the pairs are",
            "the ordered pairs are",
            "the integer pairs are",
            "the pairs of real numbers are",
            "the triples are",
            "the ordered triples are",
            "the valid triples are",
        ],
    )
}

// A complete-list heading may follow a verification sentence on the same
// line. Restrict this to a positive check of the solutions before a display.
pub(super) fn display_history<'a>(text: &'a str, line: &str, domain: &Domain) -> Option<&'a str> {
    if !matches!(domain, Domain::TupleSet) {
        return None;
    }
    let (check, heading) = sentence_starts(line.trim()).next_back()?;
    if declaration(heading, domain) != Some("") || !check.ends_with('.') {
        return None;
    }
    let mut words = check
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty());
    let first = words.clone().next()?;
    if !["all", "both", "each", "verifying"]
        .iter()
        .any(|w| first.eq_ignore_ascii_case(w))
        || !words.any(|word| {
            ["satisfy", "verified", "verifying"]
                .iter()
                .any(|w| word.eq_ignore_ascii_case(w))
        })
    {
        return None;
    }
    let start = pos(text, check);
    may_introduce_answer(&text[..start], domain).then_some(&text[..start + check.len()])
}

fn prior_tuple_record(line: &str) -> bool {
    let line = line
        .trim_start()
        .trim_start_matches(['$', '{'])
        .trim_start_matches(r"\(")
        .trim_start_matches(r"\{")
        .trim_start();
    line.strip_prefix('(').is_some_and(|inside| {
        inside
            .trim_start_matches([' ', '+', '-'])
            .starts_with(|c: char| c.is_ascii_digit())
            && inside
                .split_once(')')
                .is_some_and(|(entry, _)| entry.contains(','))
    })
}

pub(super) fn ambiguous_history(prior: &str, domain: &Domain) -> bool {
    prior.contains(r"\boxed")
        || prior.lines().any(prior_tuple_record)
        || !may_introduce_answer(prior, domain)
}
