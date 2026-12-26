//! Deterministic direct rational arithmetic differential stress harness.
//!
//! Include as a private crate-root module and call run() from a scratch
//! release binary. Q::is_inline() exposes its active storage for this test.
use crate::algebra::Q;
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

const SEED: u64 = 0xd1ff_e2e0_2026_1226;
const STRATA: [(&str, usize); 10] = [
    ("small_fraction", 60_000),
    ("small_integer", 40_000),
    ("full_width_fraction", 36_000),
    ("shared_denominator", 32_000),
    ("cross_cancellation", 30_000),
    ("wide_65_through_128", 28_000),
    ("mixed_width", 18_000),
    ("large_129_through_4096", 8_000),
    ("explicit_boundaries", 14_000),
    ("equal_opposite_reciprocal", 4_000),
];

type Raw = (BigInt, BigInt);

// SplitMix64 has defined wrapping semantics and an explicit fixed seed.
// This generator is only for reproducible test inputs.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn select<T: Clone>(&mut self, values: &[T]) -> T {
        values[(self.next() % values.len() as u64) as usize].clone()
    }

    fn sign(&mut self, value: BigInt) -> BigInt {
        if self.next() & 1 == 0 { value } else { -value }
    }

    fn signed_small(&mut self, radius: u64) -> BigInt {
        BigInt::from((self.next() % (2 * radius + 1)) as i64 - radius as i64)
    }

    fn nonzero(&mut self, bound: u64) -> BigInt {
        let magnitude = BigInt::from(self.next() % bound + 1);
        self.sign(magnitude)
    }

    fn big(&mut self, bits: usize) -> BigInt {
        assert!(bits > 0);
        let byte_count = bits.div_ceil(8);
        let mut bytes = Vec::with_capacity(byte_count);
        while bytes.len() < byte_count {
            bytes.extend_from_slice(&self.next().to_le_bytes());
        }
        bytes.truncate(byte_count);
        let high_bit = 1_u8 << ((bits - 1) % 8);
        let top = bytes.last_mut().unwrap();
        *top &= high_bit | (high_bit - 1);
        *top |= high_bit;
        self.sign(BigInt::from_bytes_le(Sign::Plus, &bytes))
    }

    fn small(&mut self) -> Raw {
        (self.signed_small(1_000_000), self.nonzero(100_000))
    }

    fn full(&mut self) -> Raw {
        let n = BigInt::from(self.next() as i64);
        let d = BigInt::from(self.next().max(1));
        (n, self.sign(d))
    }

    fn large(&mut self, widths: &[usize]) -> Raw {
        let n = self.select(widths);
        let d = self.select(widths);
        (self.big(n), self.big(d))
    }

    fn pair(&mut self, stratum: usize, index: usize, edges: &[BigInt]) -> (Raw, Raw) {
        match stratum {
            0 => (self.small(), self.small()),
            1 => (
                (self.signed_small(1_u64 << 31), self.nonzero(1)),
                (self.signed_small(1_u64 << 31), self.nonzero(1)),
            ),
            2 => (self.full(), self.full()),
            3 => {
                let (a, d) = self.full();
                let b = BigInt::from(self.next() as i64);
                let other_d = self.sign(d.clone());
                ((a, d), (b, other_d))
            }
            4 => {
                // A factor crosses the numerator and denominator. Some
                // instances promote on input and demote after multiplication.
                let width = self.select(&[31, 63, 64, 127, 128, 256, 512]);
                let factor = self.big(width);
                let a = (self.signed_small(1000), factor.clone());
                let b = (factor, self.nonzero(1000));
                if index & 1 == 0 { (a, b) } else { (b, a) }
            }
            5 => (
                self.large(&[65, 96, 127, 128]),
                self.large(&[65, 96, 127, 128]),
            ),
            6 => {
                let a = if index & 2 == 0 {
                    self.small()
                } else {
                    self.full()
                };
                let b = self.large(&[129, 192, 256, 512, 1024]);
                if index & 1 == 0 { (a, b) } else { (b, a) }
            }
            7 => (
                self.large(&[129, 256, 512, 1024, 2048, 4096]),
                self.large(&[129, 256, 512, 1024, 2048, 4096]),
            ),
            8 => {
                // Visit each named numerator and denominator combination as
                // the first operand; zero is explicitly disallowed only for
                // denominators. A random second operand avoids a fixed pattern.
                let n = edges[index % edges.len()].clone();
                let mut d = edges[(index / edges.len()) % edges.len()].clone();
                if d.is_zero() {
                    d = BigInt::one();
                }
                let n2 = self.select(edges);
                let mut d2 = self.select(edges);
                if d2.is_zero() {
                    d2 = BigInt::one();
                }
                ((n, d), (n2, d2))
            }
            9 => {
                let a = if index % 3 == 0 {
                    self.full()
                } else {
                    self.large(&[64, 128, 256, 512])
                };
                let b = match index % 4 {
                    0 => a.clone(),
                    1 => (-a.0.clone(), a.1.clone()),
                    2 if !a.0.is_zero() => (a.1.clone(), a.0.clone()),
                    _ => (BigInt::zero(), BigInt::one()),
                };
                (a, b)
            }
            _ => unreachable!(),
        }
    }
}

fn edge_values() -> Vec<BigInt> {
    let mut values = vec![0.into(), 1.into(), (-1).into(), 2.into(), (-2).into()];
    for bit in [31, 32, 62, 63, 64, 127, 128] {
        let power = BigInt::one() << bit;
        for delta in [-1_i32, 0, 1] {
            let value: BigInt = &power + delta;
            values.push(value.clone());
            values.push(-value);
        }
    }
    values
}

fn hash(value: &Q) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

// Compare components directly. BigRational's equality would also accept an
// unreduced numerator/denominator pair and would hide a normalization defect.
fn check_exact(optimized: &Q, original: &BigRational, at: (&str, usize, &str)) {
    let actual = optimized.ratio();
    assert_eq!(actual.numer(), original.numer(), "{at:?} numerator");
    assert_eq!(actual.denom(), original.denom(), "{at:?} denominator");
    assert!(actual.denom().is_positive(), "{at:?} positive denominator");
    assert_eq!(
        optimized.bits(),
        original.numer().bits().max(original.denom().bits()),
        "{at:?} bits"
    );
    assert_eq!(optimized.is_zero(), original.is_zero(), "{at:?} zero");
    assert_eq!(optimized.is_one(), original.is_one(), "{at:?} one");
}

fn check_properties(q: &Q, original: &BigRational, at: (&str, usize, &str)) {
    check_exact(q, original, at);
    assert_eq!(q.is_integer(), original.is_integer(), "{at:?} integral");
    assert_eq!(q.to_integer(), original.to_integer(), "{at:?} truncation");
    assert_eq!(q.is_positive(), original.is_positive(), "{at:?} positive");
    assert_eq!(q.is_negative(), original.is_negative(), "{at:?} negative");
    assert_eq!(q.to_string(), original.to_string(), "{at:?} display");
    // Normalization also applies when both supplied components exceed 128 bits.
    let factor = -(BigInt::one() << 139_usize) + BigInt::from(9);
    let alternate = Q::new(original.numer() * &factor, original.denom() * factor);
    check_exact(&alternate, original, at);
    assert_eq!(
        q.is_inline(),
        alternate.is_inline(),
        "{at:?} canonical storage"
    );
    assert_eq!(q, &alternate, "{at:?} alternate equality");
    assert_eq!(q.cmp(&alternate), Ordering::Equal, "{at:?} alternate order");
    assert_eq!(hash(q), hash(&alternate), "{at:?} alternate hash");
    if original.is_integer() {
        let from_integer = Q::from_integer(original.to_integer());
        check_exact(&from_integer, original, at);
        assert_eq!(
            q.is_inline(),
            from_integer.is_inline(),
            "{at:?} integer storage"
        );
        assert_eq!(q, &from_integer, "{at:?} integer equality");
        assert_eq!(hash(q), hash(&from_integer), "{at:?} integer hash");
    }
}

#[derive(Default)]
struct Arithmetic {
    operations: u64,
    inline_result: u64,
    promotions: u64,
    demotions: u64,
}

impl Arithmetic {
    fn record(&mut self, input_a_inline: bool, input_b_inline: bool, result: &Q) {
        self.operations += 1;
        self.inline_result += u64::from(result.is_inline());
        self.promotions += u64::from(input_a_inline && input_b_inline && !result.is_inline());
        self.demotions += u64::from((!input_a_inline || !input_b_inline) && result.is_inline());
    }

    fn render(&self) -> String {
        format!(
            "{{\"operations\":{},\"inline_result\":{},\"promotions\":{},\"demotions\":{}}}",
            self.operations, self.inline_result, self.promotions, self.demotions
        )
    }
}

#[derive(Default)]
struct Stats {
    operations: [Arithmetic; 4],
    unary: Arithmetic,
    chains: Arithmetic,
    inline_operands: u64,
    big_operands: u64,
    comparisons: u64,
    reconstructed: u64,
    skipped_zero_division: u64,
}

fn exercise_pair((raw_a, raw_b): (Raw, Raw), stats: &mut Stats, stratum: &str, index: usize) {
    let a = BigRational::new(raw_a.0.clone(), raw_a.1.clone());
    let b = BigRational::new(raw_b.0.clone(), raw_b.1.clone());
    let x = Q::new(raw_a.0, raw_a.1);
    let y = Q::new(raw_b.0, raw_b.1);
    let left = x.is_inline();
    let right = y.is_inline();
    stats.inline_operands += u64::from(left) + u64::from(right);
    stats.big_operands += u64::from(!left) + u64::from(!right);
    check_exact(&x, &a, (stratum, index, "construct_a"));
    check_exact(&y, &b, (stratum, index, "construct_b"));
    let expected_order = a.cmp(&b);
    assert_eq!(x.cmp(&y), expected_order, "{stratum}:{index} order");
    assert_eq!(x == y, a == b, "{stratum}:{index} equality");
    assert_eq!(
        y.cmp(&x),
        expected_order.reverse(),
        "{stratum}:{index} reverse order"
    );
    if x == y {
        assert_eq!(hash(&x), hash(&y), "{stratum}:{index} equal hash");
    }
    stats.comparisons += 1;

    let results = [(&x + &y, &a + &b), (&x - &y, &a - &b), (&x * &y, &a * &b)];
    for (operation, (actual, expected)) in results.into_iter().enumerate() {
        let label = ["add", "sub", "mul"][operation];
        check_exact(&actual, &expected, (stratum, index, label));
        stats.operations[operation].record(left, right, &actual);
    }
    if !b.is_zero() {
        let actual = &x / &y;
        let expected = &a / &b;
        check_exact(&actual, &expected, (stratum, index, "div"));
        stats.operations[3].record(left, right, &actual);
    } else {
        stats.skipped_zero_division += 1;
    }

    if index % 8 == 0 || stratum == "explicit_boundaries" {
        check_properties(&x, &a, (stratum, index, "properties_a"));
        check_properties(&y, &b, (stratum, index, "properties_b"));
        stats.reconstructed += 2;
        for (actual, expected, label) in [(-&x, -&a, "negate"), (x.clone().abs(), a.abs(), "abs")] {
            check_exact(&actual, &expected, (stratum, index, label));
            stats.unary.record(left, true, &actual);
        }
        if !x.is_zero() {
            let actual = x.clone().recip();
            check_exact(&actual, &a.recip(), (stratum, index, "reciprocal"));
            stats.unary.record(left, true, &actual);
        }
    }

    if index % 32 == 0 {
        // Chain multiple promotions and demotions without reconstructing from
        // the oracle between steps. A large signed integer guarantees that
        // many small inputs cross the representation boundary.
        let scale = Q::from_integer((BigInt::one() << 257_usize) - BigInt::from(1));
        let original_scale =
            BigRational::from_integer((BigInt::one() << 257_usize) - BigInt::from(1));
        let mut current = x.clone();
        let mut original = a.clone();
        for (label, step) in [
            ("mul", 0),
            ("div", 1),
            ("add", 2),
            ("sub", 3),
            ("mul", 0),
            ("div", 1),
            ("sub", 3),
            ("add", 2),
        ] {
            let prior_inline = current.is_inline();
            (current, original) = match step {
                0 => (&current * &scale, &original * &original_scale),
                1 => (&current / &scale, &original / &original_scale),
                2 => (&current + &scale, &original + &original_scale),
                3 => (&current - &scale, &original - &original_scale),
                _ => unreachable!(),
            };
            check_exact(&current, &original, (stratum, index, label));
            // Count transitions of the accumulator itself; the fixed scale
            // is intentionally big throughout the chain.
            stats.chains.record(prior_inline, true, &current);
        }
        assert_eq!(current, x, "{stratum}:{index} chained equality");
        assert_eq!(hash(&current), hash(&x), "{stratum}:{index} chained hash");
    }
}

pub fn run() {
    let mut rng = Generator(SEED);
    let edges = edge_values();
    let mut records = Vec::new();
    let mut binary_comparisons = 0;
    for (stratum, (name, count)) in STRATA.into_iter().enumerate() {
        let mut stats = Stats::default();
        for index in 0..count {
            let pair = rng.pair(stratum, index, &edges);
            exercise_pair(pair, &mut stats, name, index);
        }
        binary_comparisons += stats.operations.iter().map(|x| x.operations).sum::<u64>();
        records.push(format!(
            "{{\"stratum\":\"{name}\",\"pairs\":{count},\"inline_operands\":{},\"big_operands\":{},\"comparisons\":{},\"reconstructed\":{},\"skipped_zero_division\":{},\"add\":{},\"sub\":{},\"mul\":{},\"div\":{},\"unary\":{},\"chains\":{}}}",
            stats.inline_operands, stats.big_operands, stats.comparisons, stats.reconstructed,
            stats.skipped_zero_division, stats.operations[0].render(), stats.operations[1].render(),
            stats.operations[2].render(), stats.operations[3].render(), stats.unary.render(),
            stats.chains.render()
        ));
    }
    assert!(binary_comparisons >= 1_000_000);
    println!(
        "{{\"seed\":\"{SEED:#018x}\",\"independent_binary_operations\":{binary_comparisons},\"strata\":[{}],\"mismatches\":0}}",
        records.join(",")
    );
}
