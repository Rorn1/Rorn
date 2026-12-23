use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Deadline(Instant);

impl Deadline {
    pub fn after(timeout: Duration) -> Self {
        Self(Instant::now() + timeout)
    }

    pub fn expired(self) -> bool {
        Instant::now() >= self.0
    }

    pub fn remaining(self) -> Option<Duration> {
        self.0.checked_duration_since(Instant::now())
    }
}

pub fn monotonic_now() -> Instant {
    Instant::now()
}

pub fn elapsed_since(start: Instant) -> Duration {
    start.elapsed()
}

pub fn duration_from_millis(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

pub fn saturating_add(left: Duration, right: Duration) -> Duration {
    left.saturating_add(right)
}

#[cfg(test)]
mod tests {
    use super::{duration_from_millis, elapsed_since, monotonic_now, saturating_add, Deadline};
    use std::time::Duration;

    #[test]
    fn monotonic_deadlines_and_duration_helpers_work() {
        let start = monotonic_now();
        assert!(elapsed_since(start) <= Duration::from_secs(1));
        assert_eq!(duration_from_millis(12).as_millis(), 12);
        assert_eq!(
            saturating_add(Duration::MAX, Duration::from_secs(1)),
            Duration::MAX
        );

        let expired = Deadline::after(Duration::ZERO);
        assert!(expired.expired());
        assert_eq!(expired.remaining(), None);
    }
}