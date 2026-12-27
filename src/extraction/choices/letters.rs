//! Separate mathematical names from competing labels before a response
//! explicitly selects an option. These roles never license a bare box.

use super::{article, complete_boundaries, label_positions};
use crate::extraction::{calculation, pos};

pub(super) fn mathematical_letters(text: &str, labels: u32) -> bool {
    let mut scalars = 0u32;
    let mut points = 0u32;
    let mut list_end = None;
    let mut coordinates_end = None;
    let mut coordinate_names = 0u32;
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
            if list_end.is_some_and(|end| at <= end) {
                points |= bit;
                continue;
            }
            let pair = geometry_phrase(intro, &["distance between", "slope between"]);
            if close == r"\)"
                && (pair
                    || geometry_phrase(
                        intro,
                        &[
                            "points",
                            "vertices",
                            "midpoints",
                            "coordinates of",
                            "distances from",
                        ],
                    ))
                && let Some(last) = point_list(bit, rest, if pair { 2 } else { 8 })
            {
                points |= bit;
                list_end = Some(pos(text, last));
                continue;
            }
            if noun.eq_ignore_ascii_case("curve") || noun.eq_ignore_ascii_case("hyperbola") {
                continue;
            }
            if geometry_phrase(
                intro,
                &[
                    "angle at",
                    "right-angled at",
                    "line through",
                    "altitude from",
                    "tangent at",
                ],
            ) {
                points |= bit;
                continue;
            }
        }
        if coordinate_tuple(suffix) {
            let adjacent = coordinates_end.is_some_and(|end| {
                intro
                    .get(end..)
                    .is_some_and(|s| matches!(s.trim(), "and" | "," | ", and"))
            });
            if adjacent || coordinate_intro(intro) {
                if !adjacent {
                    coordinate_names = 0;
                }
                if coordinate_names & bit != 0 {
                    return false;
                }
                coordinate_names |= bit;
                coordinates_end = Some(pos(text, rest));
                points |= bit;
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
        // A literal pair also works on its own, without a heading.
        if let Some(pair) = suffix.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
            && let Some((a, b)) = pair.split_once(',')
            && calculation::literal(a.trim())
            && calculation::literal(b.trim())
        {
            continue;
        }
        return false;
    }
    true
}

// Read the complete list before licensing any of its letters. A comma
// may separate the names but only an explicit final "and" closes a list.
// Return the last proven name so no intervening prose can be skipped.
fn point_list(initial: u32, mut rest: &str, limit: usize) -> Option<&str> {
    let mut seen = initial;
    // Keep the whole list within the caller's 512-byte span.
    for _ in 1..limit {
        rest = rest.trim_start();
        let tail = rest.strip_prefix(',').map(str::trim_start);
        let next = tail.unwrap_or(rest);
        let (last, name) = if let Some(name) = next.strip_prefix("and ") {
            (true, name)
        } else {
            (false, tail?)
        };
        let (name, more) = name.strip_prefix(r"\(")?.split_once(r"\)")?;
        let name = name.trim();
        let [b @ b'A'..=b'Z'] = *name.as_bytes() else {
            return None;
        };
        let bit = 1 << (b - b'A');
        if seen & bit != 0 {
            return None;
        }
        if last {
            return Some(name);
        }
        seen |= bit;
        rest = more;
    }
    None
}

fn geometry_phrase(intro: &str, phrases: &[&str]) -> bool {
    let s = intro.trim_end();
    phrases.iter().any(|phrase| {
        s.len()
            .checked_sub(phrase.len())
            .and_then(|i| s.split_at_checked(i))
            .is_some_and(|(head, tail)| {
                !head.ends_with(char::is_alphanumeric) && tail.eq_ignore_ascii_case(phrase)
            })
    })
}

// A heading licenses a list only until the end of a contiguous sequence
// of points. Do not carry it into a separate instruction or a new line
// of unrelated prose.
fn coordinate_intro(intro: &str) -> bool {
    let mut prefix = intro.trim_end();
    if let Some(head) = prefix.strip_suffix('-')
        && head.trim_end_matches([' ', '\t']).ends_with('\n')
    {
        prefix = head.trim_end();
    }
    let prefix = prefix.trim_end_matches([':', '*']);
    geometry_phrase(
        prefix,
        &[
            "point",
            "points",
            "vertex",
            "vertices",
            "coordinates",
            "coordinate setup",
            "coordinates setup",
        ],
    ) || prefix.ends_with("-plane")
}

fn coordinate_tuple(suffix: &str) -> bool {
    let Some(tuple) = suffix.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
        return false;
    };
    let mut count = 0;
    for item in tuple.split(',') {
        count += 1;
        if count > 3 {
            return false;
        }
        let item = item.trim();
        if calculation::literal(item) {
            continue;
        }
        let name = item.strip_prefix(['-', '+']).unwrap_or(item);
        if !matches!(
            name.as_bytes(),
            [b'a'..=b'z']
                | [b'a'..=b'z', b'_', b'0'..=b'9']
                | [b'a'..=b'z', b'_', b'{', b'0'..=b'9', b'}']
        ) {
            return false;
        }
    }
    count >= 2
}

fn scalar_relation(suffix: &str) -> bool {
    let Some(rhs) = suffix.strip_prefix(['=', '<', '>', '≤', '≥']) else {
        return false;
    };
    rhs.split('=').all(|step| {
        step.bytes().any(|b| b.is_ascii_digit())
            && !step.bytes().any(|b| b.is_ascii_uppercase())
            && calculation::field(step.trim())
    })
}
