use std::ops::Range;

use fastrand::Rng;

pub(super) const TIMEOUT_TICKS: Range<u32> = 10..20;

#[derive(Debug)]
pub(super) struct ElectionTimer {
    rng: Rng,
    remaining: u32,
}

impl ElectionTimer {
    pub(super) fn new(seed: u64) -> Self {
        let mut rng = Rng::with_seed(seed);
        let remaining = rng.u32(TIMEOUT_TICKS);

        Self { rng, remaining }
    }

    pub(super) fn reset(&mut self) {
        self.remaining = self.rng.u32(TIMEOUT_TICKS);
    }

    pub(super) fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.remaining == 0
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn ticks_until_timeout(timer: &mut ElectionTimer) -> u32 {
        (1..).find(|_| timer.tick()).unwrap()
    }

    #[test]
    fn timeouts_vary_within_the_range() {
        let mut timer = ElectionTimer::new(1);
        let timeouts: BTreeSet<u32> = (0..1000)
            .map(|_| {
                timer.reset();
                ticks_until_timeout(&mut timer)
            })
            .collect();

        assert_eq!(timeouts, TIMEOUT_TICKS.collect());
    }

    #[test]
    fn the_same_seed_repeats_the_same_timeouts() {
        let timeouts = |seed| {
            let mut timer = ElectionTimer::new(seed);
            (0..20)
                .map(|_| {
                    timer.reset();
                    ticks_until_timeout(&mut timer)
                })
                .collect::<Vec<_>>()
        };

        assert_eq!(timeouts(7), timeouts(7));
        assert_ne!(timeouts(7), timeouts(8));
    }
}
