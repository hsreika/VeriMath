//! Identify complete visible percentage claims without using the reference.
//! The parser checks their exact values against the submitted quantity.
use super::{
    after_lead, ambiguous, marked_quantity::labelled_history, may_introduce_record, pos,
    without_connector,
};
use crate::{Domain, Fault};

fn percent_heading(line: &str) -> Option<&str> {
    after_lead(
        without_connector(line.trim()),
        &[
            "the percentage is",
            "the probability is",
            "the discount is",
            "the discount rate is",
            "the interest rate is",
            "the growth rate is",
            "the average monthly growth rate is",
            "the average annual growth rate is",
            "the percentage change is",
            "the percentage increase is",
            "the percentage decrease is",
        ],
    )
}

pub(crate) fn check_percentage<'a>(
    input: &'a str,
    visible: &'a str,
    magnitude: &str,
    domain: &Domain,
) -> Result<Vec<&'a str>, Fault> {
    let at = pos(input, magnitude);
    let message = "expected one complete exact percentage answer";
    let prefix = super::visible_prefix(visible, magnitude);
    if prefix.trim().is_empty() {
        return Ok(Vec::new());
    }
    let prior = labelled_history(
        prefix,
        at,
        domain,
        |line| percent_heading(line).or_else(|| declared_heading(line, domain).then_some("")),
        message,
    )?;
    if prior.is_empty() {
        return Ok(Vec::new());
    }
    if prior.contains(['٪', '﹪', '‰', '‱']) {
        return Err(ambiguous(message).at(at));
    }
    // Inspect complete visible records only. Unrelated intermediate equations
    // need not express a percentage, but an earlier marked calculation or
    // unlabelled terminal scalar must independently confirm the answer.
    // A bare box may repeat a named result. Equal magnitudes alone
    // cannot justify switching the subject of the result.
    let heading = prefix.rsplit('\n').next().unwrap_or("").trim();
    let mut role = None;
    if !heading.is_empty()
        && super::declaration(heading, domain) != Some("")
        && super::approximation::completion_declaration(heading, domain) != Some(("", true))
    {
        bind_role(&mut role, heading);
    }
    let mut claims = Vec::new();
    let first = prior.trim();
    let mut rest = first;
    let mut displayed = false;
    while !rest.is_empty() {
        let offset = pos(input, rest);
        let (claim, tail) = if let Some((body, tail)) = super::following_display(rest) {
            let marked = has_percent(body);
            let standalone =
                tail.is_empty() || displayed || rest.len() == first.len() || scalar_display(body);
            let check = marked || standalone;
            if (!marked && standalone && body.contains('='))
                || (!check && disputed(&body.to_ascii_lowercase()))
            {
                return Err(ambiguous(message).at(offset));
            }
            if check && !displayed {
                // A closing delimiter cannot hide a qualifier on the previous line.
                let lead = prior[..pos(prior, rest)].trim_end();
                if !(may_introduce_record(lead, domain, true) || calculation_label(lead)) {
                    return Err(ambiguous(message).at(offset));
                }
            }
            displayed = check;
            (check.then_some(body), tail)
        } else {
            displayed = false;
            let (line, tail) = rest.split_once('\n').unwrap_or((rest, ""));
            if line.starts_with(r"\[")
                || line.starts_with("$$")
                || line.starts_with(r"\(") && !line.contains(r"\)")
            {
                return Err(ambiguous(message).at(offset));
            }
            let mut claim = None;
            for sentence in sentences(line.trim()) {
                let mut buf = [0; 192];
                let lower = super::lowercase(sentence, &mut buf);
                if disputed(&lower) {
                    return Err(ambiguous(message).at(offset));
                }
                if has_percent(sentence) {
                    let record = without_connector(sentence);
                    if prior_input(&lower) {
                        continue;
                    }
                    if claim.is_some() {
                        return Err(ambiguous(message).at(offset));
                    }
                    let value =
                        reported_percent(record).ok_or_else(|| ambiguous(message).at(offset))?;
                    if !bind_role(&mut role, &record[..pos(record, value)]) {
                        return Err(ambiguous(message).at(offset));
                    }
                    claim = Some(value);
                } else if let Some(value) = subject_value(&lower) {
                    // An empty title introduces a quantity even if neutral
                    // explanations separate it from the next calculation.
                    if !value.is_empty() || !bind_role(&mut role, sentence) {
                        return Err(ambiguous(message).at(offset));
                    }
                } else if unmarked_claim(&lower) {
                    return Err(ambiguous(message).at(offset));
                }
            }
            (claim, tail.trim_start())
        };
        if let Some(body) = claim {
            if claims.len() >= 8 || body.len() > 512 || body.is_empty() {
                return Err(ambiguous(message).at(offset));
            }
            claims.push(body);
        }
        rest = tail;
    }
    if !displayed && !may_introduce_record(prior, domain, true) {
        return Err(ambiguous(message).at(at));
    }
    Ok(claims)
}

fn plain_label(line: &str) -> &str {
    without_connector(line.trim())
        .trim_matches(['*', '_', '#', '`'])
        .trim()
}

fn bind_role<'a>(role: &mut Option<&'a str>, label: &'a str) -> bool {
    let label = plain_label(label).trim_end_matches(':').trim_end();
    role.get_or_insert(label).eq_ignore_ascii_case(label)
}

// TeX control words do not turn a numeric equality into a
// derivation about a variable, e.g. \frac{0}{0}=0.
fn scalar_display(body: &str) -> bool {
    !super::any_word(body, false, |word| {
        !body[..pos(body, word)].ends_with('\\') && !matches!(word, "pi" | "π" | "e" | "i")
    })
}

fn calculation_label(text: &str) -> bool {
    let line = text.rsplit('\n').next().unwrap_or("").trim();
    if percent_heading(line) == Some("") {
        return true;
    }
    line.strip_suffix(':').is_some_and(|label| {
        let lower = label.trim_end().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "the calculation is"
                | "the arithmetic is"
                | "converting to a percentage"
                | "converting this to a percentage"
        ) || change_label(&lower)
    })
}

fn subject_value(lower: &str) -> Option<&str> {
    let line = plain_label(lower);
    if let Some(value) = percent_heading(line).or_else(|| reported_percent(line)) {
        return Some(value);
    }
    let trim = line.trim_end_matches(':').trim_end();
    if change_label(trim) {
        return Some("");
    }
    named_value(line)
}

fn change_label(label: &str) -> bool {
    let Some(label) = label.strip_prefix("the percentage ") else {
        return false;
    };
    let Some((operation, noun)) = label.strip_suffix(" is").and_then(|s| s.split_once(" in "))
    else {
        return false;
    };
    matches!(operation, "change" | "increase" | "decrease")
        && matches!(
            noun.strip_prefix("the ").unwrap_or(noun),
            "amount"
                | "value"
                | "rate"
                | "area"
                | "volume"
                | "length"
                | "price"
                | "speed"
                | "time"
                | "quantity"
                | "cost"
                | "mass"
                | "distance"
        )
}

fn has_percent(text: &str) -> bool {
    text.contains(['%', '％'])
        || text
            .split(|c: char| !c.is_alphabetic())
            .any(|w| w.eq_ignore_ascii_case("percent"))
}

fn sentences(line: &str) -> impl Iterator<Item = &str> {
    let mut rest = line;
    super::sentence_starts(line)
        .chain(std::iter::once((line, &line[line.len()..])))
        .filter_map(move |(_, tail)| {
            let body = rest[..pos(rest, tail)].trim();
            rest = tail;
            let body = body.strip_suffix('.').unwrap_or(body).trim_end();
            (!body.is_empty()).then_some(body)
        })
}

// Keep data in the work (dates, counts, elapsed time) separate from
// reported results. An earlier numerical conclusion may neither lend its
// unit to the final value nor silently take its unit from the box.
fn starts_number(text: &str) -> bool {
    // Detect a possible competing claim without interpreting its scale
    // or treating emphasis and TeX commands as digits.
    let value =
        text.trim_start_matches(|c: char| c.is_whitespace() || "+-−([{$.*_~:=,`\\".contains(c));
    value.starts_with(char::is_numeric)
        // A command may be styling a number. A plain variable in
        // \( t \) followed by a duration elsewhere is not a command.
        || text[..pos(text, value)].ends_with('\\') && value.starts_with(char::is_alphabetic)
        || value.starts_with("frac")
        || value.starts_with("dfrac")
        || value.starts_with("tfrac")
}

fn unmarked_claim(text: &str) -> bool {
    if !text.contains(char::is_numeric) {
        return false;
    }
    if starts_number(without_connector(text)) || text.contains("percentage point") {
        return true;
    }
    super::any_word(text, false, |word| {
        let before = &text[..pos(text, word)];
        let tail = &text[before.len() + word.len()..];
        let rest = tail.trim_start_matches([' ', ':', ',', '=']);
        match word {
            "submit" | "answer" | "conclude" | "returned" | "expected" | "obtained" | "got"
            | "submission" => true,
            "total" | "amount"
                if matches!(before, "- initial " | "- final ")
                    && tail.trim_start().starts_with('=') =>
            {
                false
            }
            "this" | "that" | "it" | "had" | "off" | "result" | "value" | "amount"
            | "probability" | "percentage" | "percentages" | "ratio" | "rate" | "increase"
            | "decrease" | "discount" | "fraction" | "total" | "proportion" | "solution"
            | "conclusion" | "change" | "difference" => {
                let rest = after_lead(rest, &[r"\( r \)", r"\(r\)", "r"]).unwrap_or(rest);
                let value = after_lead(
                    rest,
                    &[
                        "is",
                        "was",
                        "equals",
                        "of",
                        "by",
                        "as",
                        "will be",
                        "would be",
                        "should be",
                    ],
                )
                .unwrap_or(rest);
                starts_number(after_lead(value, &["exactly"]).unwrap_or(value))
            }
            "to" if before.ends_with("out ") => starts_number(rest),
            "gives" | "equals" | "find" | "found" | "yields" => starts_number(rest),
            _ => false,
        }
    })
}

fn disputed(lower: &str) -> bool {
    lower.contains("no answer")
        || lower.ends_with(" as data")
        || super::any_word(lower, true, |w| {
            super::binding::uncertain_result(w)
                || super::binding::disowns_calculation(lower, w)
                || super::disclaims_answer(w)
                || matches!(
                    w,
                    "approx"
                        | "rough"
                        | "probable"
                        | "unclear"
                        | "tentative"
                        | "hypothetical"
                        | "guesses"
                        | "guessed"
                        | "invalidate"
                        | "invalidated"
                        | "preliminary"
                        | "sample"
                        | "illustration"
                        | "illustrative"
                        | "think"
                        | "believe"
                        | "partial"
                        | "quotation"
                        | "quoted"
                        | "quote"
                        | "option"
                        | "scenario"
                        | "conditional"
                        | "conditionally"
                )
        })
}

fn declared_heading(line: &str, domain: &Domain) -> bool {
    if !matches!(domain, Domain::Numeric { .. }) {
        return false;
    }
    if super::approximation::completion_declaration(line, domain) == Some(("", true)) {
        return true;
    }
    named_value(line) == Some("")
}

fn named_value(line: &str) -> Option<&str> {
    let line = without_connector(line.trim());
    let line = after_lead(line, &["the", "my", "our"]).unwrap_or(line);
    let line = after_lead(
        line,
        &["required", "requested", "computed", "final", "exact"],
    )
    .unwrap_or(line);
    let subject = line.split([' ', ':']).next().unwrap_or("");
    let mut buf = [0; 24];
    let lower = super::lowercase(subject, &mut buf);
    if !matches!(
        lower.as_ref(),
        "ratio"
            | "percentage"
            | "fraction"
            | "proportion"
            | "result"
            | "value"
            | "rate"
            | "probability"
            | "yield"
            | "return"
            | "interest"
            | "profit"
            | "discount"
            | "loss"
            | "growth"
            | "success"
    ) {
        return None;
    }
    let verb = line[subject.len()..].trim_start_matches([' ', ':']);
    let verb = after_lead(verb, &["rate", "percentage", "ratio"]).unwrap_or(verb);
    if verb.is_empty() {
        Some(verb)
    } else {
        after_lead(verb, &["is", "equals"])
    }
}

fn prior_input(text: &str) -> bool {
    let Some(rest) = after_lead(
        text,
        &[
            "given",
            "use the given",
            "the initial",
            "the original",
            "the previous year's",
            "the previous year’s",
        ],
    ) else {
        return false;
    };
    let rest = after_lead(rest, &["a", "the"]).unwrap_or(rest);
    let Some(value) = after_lead(
        rest,
        &[
            "probability",
            "discount",
            "growth rate",
            "tax rate",
            "rate",
            "interest rate",
        ],
    ) else {
        return false;
    };
    if (text.starts_with("the original ") || text.starts_with("the initial "))
        && !value.starts_with("was ")
    {
        return false;
    }
    let value = after_lead(value, &["of", "is", "was"]).unwrap_or(value);
    let mark = value.find(['%', '％']).or_else(|| value.find(" percent"));
    let Some(end) = mark else {
        return false;
    };
    let number = value[..end].trim();
    let number = number.strip_suffix('\\').unwrap_or(number).trim_end();
    if !super::approximation::is_written_bound(
        number.strip_prefix(['+', '-', '−']).unwrap_or(number),
    ) {
        return false;
    }
    let tail = value[end..]
        .strip_prefix(['%', '％'])
        .or_else(|| value[end..].strip_prefix(" percent"))
        .unwrap_or("")
        .trim();
    if tail.is_empty() {
        return true;
    }
    // The rest of a premise must describe a method, never its outcome.
    let Some(object) = after_lead(
        tail,
        &[
            ", we calculate",
            ", we compute",
            "to calculate",
            "to compute",
        ],
    ) else {
        return false;
    };
    let object = after_lead(object, &["the"]).unwrap_or(object);
    let object = after_lead(object, &["requested", "required"]).unwrap_or(object);
    matches!(
        object,
        "percentage"
            | "rate"
            | "probability"
            | "change"
            | "percentage change"
            | "percentage increase"
            | "percentage decrease"
            | "increase"
            | "decrease"
            | "growth rate"
            | "discount"
    )
}

// Earlier named rates are assertions. Compare the exact value even
// when another line supplies the final answer.
fn reported_percent(line: &str) -> Option<&str> {
    let line = after_lead(
        line,
        &[
            "converting this to a percentage,",
            "converting to a percentage,",
            "as a percentage,",
        ],
    )
    .unwrap_or(line);
    let subject = after_lead(line, &["the"])?;
    let subject = after_lead(
        subject,
        &[
            "average annual",
            "average monthly",
            "monthly average",
            "annual average",
            "annual",
            "monthly",
        ],
    )
    .unwrap_or(subject);
    let rest = after_lead(
        subject,
        &[
            "growth rate",
            "discount rate",
            "interest rate",
            "percentage",
            "probability",
        ],
    )?;
    let rest = after_lead(rest, &[r"\( r \)", r"\(r\)", "r"]).unwrap_or(rest);
    after_lead(rest, &["is"])
}
