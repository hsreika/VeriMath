//! Private coefficient kernels, linked into a scratch copy of the tested source.
use crate::algebra::Q;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, ToPrimitive};
use std::{hint::black_box, io::BufRead, time::Instant};
const HYBRID: bool = false;

// Stage marker substitution preserves e7a51e9's actual i32 fast path for
// checked product and quotient. All compared kernels omit the outer budget.
fn mul(x: &Q, y: &Q) -> Q {
    /* old-only */
    return crate::algebra::small_ratio(x, y.numer(), y.denom()).unwrap_or_else(|| x * y); /* end-old */
    /* hybrid-only */
    x * y /* end-hybrid */
}
fn div(x: &Q, y: &Q) -> Q {
    /* old-only */
    return crate::algebra::small_ratio(x, y.denom(), y.numer()).unwrap_or_else(|| x / y); /* end-old */
    /* hybrid-only */
    x / y /* end-hybrid */
}
fn sum(q: &Q) -> i64 {
    /* old-only */
    let (n, d) = (q.numer().to_i64().unwrap(), q.denom().to_u64().unwrap()); /* end-old */
    /* hybrid-only */
    let (n, d) = q.short().unwrap(); /* end-hybrid */
    n + 3 * d as i64
}
fn small(i: i64) -> (i64, i64, i64, i64) {
    let n = (i * 37 + 17) % 257 - 128;
    let m = (i * 43 + 29) % 251 - 125;
    (
        if n == 0 { 1 } else { n },
        i * 23 % 97 + 2,
        if m == 0 { -1 } else { m },
        i * 19 % 89 + 2,
    )
}

fn operands(kind: &str, i: i64) -> (Q, Q) {
    let (a, b, c, d) = small(i);
    let q = |n: i64, d: i64| Q::new(n.into(), d.into());
    let wide = |x: i64, n: usize| (BigInt::one() << n) + x;
    match kind {
        "fraction" => (q(a, b), q(c, d)),
        "integer" => (q(a, 1), q(c, 1)),
        "dyadic" => (q(a, 1 << (b % 30)), q(c, 1 << (d % 30))),
        "cross" => (
            q(i64::MIN + i + 1, i64::MAX - i - 3),
            q(i64::MAX - i - 3, i64::MIN + i + 1),
        ),
        "wide" => (q(i64::MAX - i, b), q(i64::MIN + i, d)),
        "largeint" => (Q::from_integer(wide(a, 511)), Q::from_integer(wide(c, 259))),
        "large" => (
            Q::new(wide(a, 253), wide(b, 241)),
            Q::new(wide(c, 199), wide(d, 251)),
        ),
        "mixed" => (Q::new(wide(a, 245), wide(b, 235)), q(c, d)),
        _ => panic!("{kind}"),
    }
}
fn nvals(kind: &str) -> usize {
    if matches!(kind, "large" | "largeint" | "mixed") {
        256
    } else {
        4096
    }
}
fn observe<F: Fn(&Q, &Q) -> Q>(xs: &[(Q, Q)], f: F, reps: usize, checksum: bool) -> i64 {
    let mut s = 0;
    for _ in 0..reps {
        for (a, b) in xs {
            let result = f(a, b);
            if checksum {
                s += sum(&result);
            } else {
                black_box(&result);
            }
        }
    }
    s
}
fn gcd_loop(mut x: u64, mut y: u64) -> u64 {
    while y != 0 {
        (x, y) = (y, x % y);
    }
    x
}
fn compute(kind: &str, op: &str, xs: &[(Q, Q)], reps: usize, checksum: bool) -> i64 {
    match op {
        "add" => observe(xs, |a, b| a + b, reps, checksum),
        "sub" => observe(xs, |a, b| a - b, reps, checksum),
        "mul" => observe(xs, mul, reps, checksum),
        "div" => observe(xs, div, reps, checksum),
        "cmp" => {
            for _ in 0..reps {
                for (a, b) in xs {
                    black_box(a.cmp(b));
                }
            }
            0
        }
        "gcd" | "euclid" | "normalize" | "switch" => {
            for _ in 0..reps {
                for (i, (left, _)) in xs.iter().enumerate() {
                    let (a, b, _, _) = small(i as i64);
                    let wide = kind == "wide";
                    let (u, v) = if wide {
                        (i64::MAX - i as i64, i64::MAX / 7 + i as i64)
                    } else {
                        (a, b)
                    };
                    if op == "gcd" {
                        black_box(u.unsigned_abs().gcd(&(v as u64)));
                    } else if op == "euclid" {
                        black_box(gcd_loop(u.unsigned_abs(), v as u64));
                    } else if op == "switch" {
                        let step = Q::from_integer(BigInt::from(i64::MAX));
                        let mut x = left.clone();
                        for _ in 0..4 {
                            x = black_box(&x + &step);
                            x = black_box(&x - &step);
                        }
                        black_box(x);
                    } else {
                        black_box(Q::new(u.into(), v.into()));
                    }
                }
            }
            0
        }
        _ => panic!("{op}"),
    }
}
fn kernel(reps: usize, op: &str, kind: &str, checksum: bool) {
    let n = nvals(kind);
    let xs: Vec<_> = (0..n as i64).map(|i| operands(kind, i)).collect();
    let start = Instant::now();
    let value = compute(kind, op, &xs, reps, checksum);
    let elapsed = start.elapsed().as_nanos();
    println!("{op} {reps} {elapsed} {value}");
}
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 {
        kernel(args[1].parse().unwrap(), &args[2], "fraction", true);
        return;
    }
    println!(
        "{} {} {} {}",
        HYBRID,
        std::mem::size_of::<Q>(),
        std::mem::size_of::<crate::Value>(),
        std::mem::size_of::<crate::term::Term>()
    );
    for l in std::io::stdin().lock().lines() {
        let line = l.unwrap();
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        let op = fields.next().unwrap();
        let reps = fields.next().unwrap().parse().unwrap();
        kernel(reps, op, kind, false);
    }
}
