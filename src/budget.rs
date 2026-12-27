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
    cancelled: Option<&'a AtomicBool>,
}

impl<'a> Budget<'a> {
    pub fn new(limits: &'a Limits, cancelled: Option<&'a AtomicBool>) -> Self {
        Self {
            limits,
            remaining: limits.work,
            start: Instant::now(),
            cancelled,
        }
    }

    pub(crate) fn remaining_work(&self) -> u64 {
        self.remaining
    }

    pub fn charge(&mut self, units: u64) -> Result<(), Fault> {
        if self.cancelled.is_some_and(|v| v.load(Ordering::Relaxed)) {
            return Err(Fault::new(Status::Cancelled, "verification was cancelled"));
        }
        if self.start.elapsed() >= self.limits.timeout {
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
            start: Instant::now() - parse_time,
            ..*self
        }
    }
}
