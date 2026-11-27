//! Per-provider request pacing: a token bucket that blocks the caller until
//! a request may go out, so a provider never exceeds its documented limit.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) struct RateLimiter {
    capacity: f64,
    /// Tokens added per second.
    refill: f64,
    state: Mutex<(f64, Instant)>,
}

impl RateLimiter {
    /// At most `requests` per `per`, allowing a burst of `requests`.
    pub fn new(requests: u32, per: Duration) -> Self {
        let capacity = f64::from(requests.max(1));
        Self {
            capacity,
            refill: capacity / per.as_secs_f64(),
            state: Mutex::new((capacity, Instant::now())),
        }
    }

    /// Takes one token, sleeping until one is available.
    pub fn acquire(&self) {
        let wait = self.reserve(Instant::now());
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }

    /// Takes one token at `now`; returns how long the caller must wait first.
    fn reserve(&self, now: Instant) -> Duration {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let (tokens, last) = *state;
        let tokens = (tokens + now.saturating_duration_since(last).as_secs_f64() * self.refill)
            .min(self.capacity);
        let tokens = tokens - 1.0;
        *state = (tokens, now.max(last));
        if tokens >= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(-tokens / self.refill)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_a_burst_then_paces_requests() {
        let limiter = RateLimiter::new(25, Duration::from_secs(60));
        let start = Instant::now();
        for _ in 0..25 {
            assert_eq!(limiter.reserve(start), Duration::ZERO);
        }
        let wait = limiter.reserve(start);
        assert!(wait > Duration::from_millis(2300) && wait <= Duration::from_millis(2400));
        // A minute later the bucket is full again.
        let later = start + Duration::from_secs(120);
        assert_eq!(limiter.reserve(later), Duration::ZERO);
    }
}
