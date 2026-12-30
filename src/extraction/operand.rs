use super::{sentence_starts, split_closing_brace};

fn one_of(word: &str, choices: &[&str]) -> bool {
    choices
        .iter()
        .any(|choice| word.eq_ignore_ascii_case(choice))
}

// Before a box an ordinal can introduce the radicand. This veto
// also covers unsupported indices. An intervening 'is' ends the scan.
fn root_modifier(word: &str) -> bool {
    let tail = word.trim_start_matches(|c: char| c.is_ascii_digit());
    if tail.len() < word.len() {
        return one_of(tail, &["st", "nd", "rd", "th"]);
    }
    one_of(
        word,
        &[
            "square",
            "cube",
            "nth",
            "th",
            "first",
            "second",
            "third",
            "fourth",
            "fifth",
            "sixth",
            "seventh",
            "eighth",
            "ninth",
            "tenth",
            "eleventh",
            "twelfth",
            "thirteenth",
            "fourteenth",
            "fifteenth",
            "sixteenth",
            "seventeenth",
            "eighteenth",
            "nineteenth",
            "twentieth",
            "thirtieth",
            "fortieth",
            "fiftieth",
            "sixtieth",
            "seventieth",
            "eightieth",
            "ninetieth",
            "hundredth",
        ],
    )
}

fn log_name(word: &str) -> bool {
    one_of(word, &["ln", "log", "logarithm"])
}

fn based_log(prefix: &str) -> bool {
    // The function and its boxed argument may occupy adjacent math spans.
    let prefix = [r"\)", r"\]", "$$", "$"]
        .iter()
        .find_map(|end| prefix.strip_suffix(end))
        .unwrap_or(prefix)
        .trim_end();
    if !prefix.ends_with(|c: char| c == '}' || c.is_ascii_digit()) {
        return false;
    }
    let Some((name, base)) = prefix.rsplit_once('_') else {
        return false;
    };
    let name = name
        .trim_end()
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("");
    let base = base.trim();
    log_name(name)
        && ((!base.is_empty() && base.bytes().all(|b| b.is_ascii_digit()))
            || base
                .strip_prefix('{')
                .and_then(split_closing_brace)
                .is_some_and(|(_, tail)| tail.is_empty()))
}

fn function(word: &str) -> bool {
    log_name(word)
        || one_of(
            word,
            &[
                "sqrt",
                "cbrt",
                "sin",
                "cos",
                "tan",
                "arcsin",
                "arccos",
                "arctan",
                "asin",
                "acos",
                "atan",
                "arcsine",
                "arccosine",
                "arctangent",
                "sine",
                "cosine",
                "tangent",
                "conj",
                "conjugate",
                "modulus",
                "abs",
                "reciprocal",
                "factorial",
            ],
        )
}

fn set_operator(word: &str) -> bool {
    one_of(
        word,
        &[
            "union",
            "intersection",
            "difference",
            "complement",
            "powerset",
            "power",
            "subset",
            "subsets",
            "filter",
            "remove",
            "minus",
            "subtract",
            "intersect",
            "excluding",
            "without",
        ],
    )
}

fn binary_operator(word: &str, set: bool) -> bool {
    one_of(
        word,
        &[
            "sum",
            "add",
            "product",
            "multiply",
            "difference",
            "subtract",
            "quotient",
            "divide",
            "ratio",
            "gcd",
            "lcm",
        ],
    ) || set && set_operator(word)
}

// "Resulting in a sum of 5" reports a total. "The sum of 2 and 3"
// introduces operands. Only recognize the former with its reporting phrase.
fn reported_amount<'a>(noun: &str, mut words: impl Iterator<Item = &'a str>) -> bool {
    if !one_of(noun, &["sum", "difference", "ratio", "product", "quotient"]) {
        return false;
    }
    let Some(article) = words.find(|w| {
        !one_of(
            w,
            &["total", "digit", "common", "maximum", "minimum", "final"],
        )
    }) else {
        return false;
    };
    if !one_of(article, &["a", "an", "the"]) {
        return false;
    }
    let Some(verb) = words.next() else {
        return false;
    };
    if verb.eq_ignore_ascii_case("in") {
        return words
            .next()
            .is_some_and(|w| one_of(w, &["resulting", "results", "resulted"]));
    }
    if verb.eq_ignore_ascii_case("to") {
        return words
            .next()
            .is_some_and(|w| one_of(w, &["leading", "leads", "amounts", "amounting"]));
    }
    if verb.eq_ignore_ascii_case("by") && noun.eq_ignore_ascii_case("difference") {
        return words.any(|w| {
            one_of(
                w,
                &["more", "fewer", "greater", "less", "smaller", "larger"],
            )
        });
    }
    if verb.eq_ignore_ascii_case("with") {
        return words.any(|w| {
            one_of(
                w,
                &["exists", "achieved", "achieves", "attained", "attains"],
            )
        });
    }
    one_of(
        verb,
        &[
            "giving", "yielding", "gives", "yields", "have", "has", "had",
        ],
    )
}

fn last_sentence(prefix: &str) -> &str {
    sentence_starts(prefix)
        .next_back()
        .map_or(prefix, |(_, tail)| tail)
}

fn qualified_report(prefix: &str) -> bool {
    last_sentence(prefix)
        .split(|c: char| !c.is_alphabetic() && c != '\'' && c != '’')
        .any(|w| {
            super::disclaims_answer(&w.to_ascii_lowercase())
                || one_of(w, &["if", "unless", "assuming"])
        })
}

/// A box naming an operand does not by itself assert a final value. Read
/// backward from the box so an intervening "is" can introduce a genuine result.
pub(super) fn before_box(prefix: &str, domain: &crate::Domain) -> bool {
    // These complete words stop the backward operator scan. Neither
    // the word nor a trailing heading colon can end a log base.
    let end = prefix.strip_suffix(':').unwrap_or(prefix);
    if end.ends_with(" is")
        || end.ends_with(" are")
        || end.ends_with(" answer")
        || end.ends_with(" Answer")
    {
        debug_assert!(!scan_operand(prefix, domain));
        return false;
    }
    scan_operand(prefix, domain)
}

fn scan_operand(prefix: &str, domain: &crate::Domain) -> bool {
    let periodic = matches!(domain, crate::Domain::Periodic(_));
    let set = periodic || matches!(domain, crate::Domain::Math(_, crate::AnswerType::Set));
    let complex = matches!(domain, crate::Domain::Complex);
    if based_log(prefix) {
        return true;
    }
    if prefix.ends_with(['.', ';', '!', '?']) {
        return false;
    }
    let mut words = last_sentence(prefix)
        .rsplit(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty());
    let Some(last) = words.find(|w| {
        !one_of(
            w,
            &[
                "a",
                "an",
                "the",
                "this",
                "given",
                "following",
                "positive",
                "negative",
                "real",
                "complex",
                "number",
                "value",
                "quantity",
                "expression",
                "angle",
            ],
        ) && !(set && one_of(w, &["finite", "singleton", "set", "sets"]))
            && !(periodic
                && one_of(
                    w,
                    &["periodic", "solution", "solutions", "family", "progression"],
                ))
    }) else {
        return false;
    };
    if last.eq_ignore_ascii_case("root") && words.clone().next().is_some_and(root_modifier) {
        return true;
    }
    // "Apply the sixth root to ..." and "evaluate the sixth root
    // function at ..." still supply the argument, not the result.
    if one_of(
        last,
        &["to", "at", "of", "on", "for", "from", "using", "radicand"],
    ) {
        let mut lead = words.clone();
        let mut name = lead.next();
        if name.is_some_and(|word| one_of(word, &["function", "with"])) {
            name = lead.next();
        }
        if name.is_some_and(|word| word.eq_ignore_ascii_case("root"))
            && lead.next().is_some_and(root_modifier)
        {
            return true;
        }
    }
    if prefix.ends_with(':') && last.eq_ignore_ascii_case("reciprocal") {
        let mut lead = words.clone();
        if lead.next().is_some_and(|w| w.eq_ignore_ascii_case("the"))
            && lead.next().is_some_and(|w| w.eq_ignore_ascii_case("is"))
        {
            return qualified_report(prefix);
        }
    }
    if function(last)
        || one_of(last, &["minus", "plus", "times", "over", "twice", "half"])
        || set && set_operator(last)
    {
        return true;
    }
    if last.eq_ignore_ascii_case("of") {
        let Some(name) = words.next() else {
            return false;
        };
        if reported_amount(name, words.clone()) {
            return qualified_report(prefix);
        }
        if function(name)
            || binary_operator(name, set)
            || one_of(
                name,
                &[
                    "root",
                    "square",
                    "cube",
                    "power",
                    "complement",
                    "supplement",
                    "half",
                ],
            )
            || set && set_operator(name)
        {
            return true;
        }
        if one_of(name, &["value", "part"]) {
            return complex
                || words
                    .next()
                    .is_some_and(|w| one_of(w, &["absolute", "real", "imaginary"]));
        }
        // For example, "the logarithm base 2 of the number [box]".
        return name.bytes().all(|b| b.is_ascii_digit())
            && words.next().is_some_and(|w| w.eq_ignore_ascii_case("base"))
            && words.next().is_some_and(log_name);
    }
    if !one_of(last, &["and", "with", "from", "between", "by", "to"]) {
        return false;
    }
    if last.eq_ignore_ascii_case("to")
        && words
            .next()
            .is_some_and(|w| one_of(w, &["complementary", "supplementary"]))
    {
        return true;
    }
    // "Multiply 2 by [box]" and "the difference between {1.5} and [box]".
    // Stop at a completed sentence or result introduction. Decimal points
    // do not end sentences.
    last_sentence(prefix)
        .rsplit(|c: char| !c.is_alphabetic())
        .take_while(|w| {
            !one_of(
                w,
                &[
                    "is",
                    "are",
                    "was",
                    "were",
                    "equals",
                    "gives",
                    "yields",
                    "therefore",
                    "thus",
                    "hence",
                    "so",
                    "leading",
                    "giving",
                    "resulting",
                ],
            )
        })
        .any(|w| {
            if last.eq_ignore_ascii_case("by") {
                one_of(w, &["multiply", "multiplied", "divide", "divided"])
            } else if last.eq_ignore_ascii_case("to") {
                w.eq_ignore_ascii_case("add")
            } else if last.eq_ignore_ascii_case("from") {
                one_of(w, &["subtract", "remove"])
            } else {
                binary_operator(w, set)
            }
        })
}
