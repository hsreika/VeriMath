use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::Instant;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use web_time::Instant;

use crate::{Fault, Status};

/// Largest supported operand, in UTF-8 bytes.
pub const MAX_INPUT_BYTES: usize = 1_048_576;
pub(crate) const MAX_POLYNOMIAL_DEGREE: usize = 128;

/// Limits for one operand. Each field can be lowered independently.
#[derive(Clone, Debug)]
pub struct Limits {
    pub input_bytes: usize,
    pub depth: usize,
    pub tokens: usize,
    pub bits: u64,
    pub degree: usize,
    pub work: u64,
    pub timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            input_bytes: 65_536,
            depth: 24,
            tokens: 2_048,
            bits: 1024,
            degree: 32,
            work: 100_000,
            timeout: Duration::from_millis(250),
        }
    }
}

impl Limits {
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        if self.input_bytes > MAX_INPUT_BYTES
            || self.depth > 32
            || self.tokens > 8192
            || self.bits > 4096
            || self.degree > MAX_POLYNOMIAL_DEGREE
        {
            return Err(
                "limits exceed ceilings (1 MiB, depth 32, 8192 tokens, 4096 bits, degree 128)",
            );
        }
        Ok(())
    }
}

pub(crate) struct Budget<'a> {
    pub limits: &'a Limits,
    remaining: u64,
    start: Instant,
    deadline: Option<Instant>,
    cancelled: Option<&'a AtomicBool>,
}

impl<'a> Budget<'a> {
    pub fn new(limits: &'a Limits, cancelled: Option<&'a AtomicBool>) -> Self {
        Self::starting(limits, cancelled, Instant::now())
    }

    fn starting(limits: &'a Limits, cancelled: Option<&'a AtomicBool>, start: Instant) -> Self {
        Self {
            limits,
            remaining: limits.work,
            start,
            // Skip the subtraction on every charge. For an unrepresentable
            // deadline or a zero limit retain the original elapsed check.
            deadline: start.checked_add(limits.timeout).filter(|end| *end > start),
            cancelled,
        }
    }

    pub(crate) fn remaining_work(&self) -> u64 {
        self.remaining
    }

    #[inline]
    pub fn charge(&mut self, units: u64) -> Result<(), Fault> {
        if self.cancelled.is_some_and(|v| v.load(Ordering::Relaxed)) {
            return Err(Fault::new(Status::Cancelled, "verification was cancelled"));
        }
        if self.deadline.map_or_else(
            || self.start.elapsed() >= self.limits.timeout,
            |end| Instant::now() >= end,
        ) {
            return Err(Fault::new(
                Status::Timeout,
                "cooperative time limit reached",
            ));
        }
        self.remaining = self
            .remaining
            .checked_sub(units)
            .ok_or(Fault::limit("work budget exceeded"))?;
        Ok(())
    }

    /// Give each reference the work and wall time left after parsing the submission.
    pub(crate) fn comparison_budgets(&self) -> impl Fn() -> Self + '_ {
        let parse_time = self.start.elapsed();
        move || Self {
            remaining: self.remaining,
            ..Self::starting(self.limits, self.cancelled, Instant::now() - parse_time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_precedes_timeout_and_exhaustion() {
        let limits = Limits {
            work: 0,
            timeout: Duration::ZERO,
            ..Limits::default()
        };
        let flag = AtomicBool::new(true);
        let mut b = Budget::new(&limits, Some(&flag));
        assert_eq!(b.charge(1).unwrap_err().status, Status::Cancelled);
        flag.store(false, Ordering::Relaxed);
        assert_eq!(b.charge(1).unwrap_err().status, Status::Timeout);
        assert_eq!(
            b.comparison_budgets()().charge(0).unwrap_err().status,
            Status::Timeout
        );
    }

    #[test]
    fn comparisons_share_the_remaining_allowance_without_sharing_debits() {
        for timeout in [Duration::from_secs(60), Duration::MAX] {
            let limits = Limits {
                work: 3,
                timeout,
                ..Limits::default()
            };
            let flag = AtomicBool::new(false);
            let mut b = Budget::new(&limits, Some(&flag));
            b.charge(2).unwrap();
            let next = b.comparison_budgets();
            for _ in 0..2 {
                let mut cmp = next();
                assert_eq!(cmp.remaining_work(), 1);
                cmp.charge(1).unwrap();
                assert_eq!(
                    cmp.charge(1).unwrap_err().status,
                    Status::ResourceLimitExceeded
                );
            }
            flag.store(true, Ordering::Relaxed);
            assert_eq!(next().charge(0).unwrap_err().status, Status::Cancelled);
            assert_eq!(b.remaining_work(), 1);
        }
    }
}
