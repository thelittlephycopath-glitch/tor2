//! Deterministic (seeded) jitter for service transition ordering.
//!
//! This module performs no I/O and introduces no dependencies. It provides a
//! small splitmix64-based PRNG and a Fisher-Yates shuffle so that independent
//! service transitions can be applied in a deterministic, seed-dependent
//! order.

/// A deterministic splitmix64 pseudo-random number generator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    /// Creates a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Returns the next pseudo-random 64-bit value.
    pub fn next_u64(&mut self) -> u64 {
        const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
        self.0 = self.0.wrapping_add(GAMMA);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a value in `0..bound` using multiply-high scaling.
    ///
    /// Returns `0` when `bound` is zero. The result is deterministic for a
    /// given seed and monotonic in the drawn word.
    pub fn next_bounded(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        let value = u128::from(self.next_u64());
        ((value * u128::from(bound)) >> 64) as u64
    }

    /// Returns a value in the inclusive range `min..=max`.
    ///
    /// Returns `min` when `max < min`.
    pub fn next_in_range(&mut self, min: u64, max: u64) -> u64 {
        if max <= min {
            return min;
        }
        let width = max - min;
        let offset = if width == u64::MAX {
            self.next_u64()
        } else {
            self.next_bounded(width + 1)
        };
        min.saturating_add(offset)
    }

    /// Derives a child seed by advancing the generator once.
    pub fn derive_seed(&mut self) -> u64 {
        self.next_u64()
    }
}

/// Returns a seeded Fisher-Yates permutation of `0..n`.
pub fn shuffled_order(n: usize, seed: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let mut rng = Rng::new(seed);
    for i in (1..n).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffled_order_is_deterministic_for_seed_one() {
        assert_eq!(shuffled_order(5, 1), vec![2, 1, 4, 3, 0]);
    }

    #[test]
    fn shuffled_order_of_zero_is_empty() {
        assert!(shuffled_order(0, 1).is_empty());
    }

    #[test]
    fn shuffled_order_of_one_is_identity() {
        assert_eq!(shuffled_order(1, 5), vec![0]);
    }

    #[test]
    fn rng_is_deterministic_for_the_same_seed() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..32 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_produce_different_first_values() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn next_bounded_stays_in_range_and_zero_bound_is_zero() {
        let mut rng = Rng::new(7);
        assert_eq!(rng.next_bounded(0), 0);
        for _ in 0..128 {
            assert!(rng.next_bounded(1) == 0);
            assert!(rng.next_bounded(10) < 10);
            assert!(rng.next_bounded(u64::MAX) < u64::MAX);
        }
    }

    #[test]
    fn next_in_range_covers_the_inclusive_bounds() {
        let mut rng = Rng::new(11);
        assert_eq!(rng.next_in_range(5, 5), 5);
        assert_eq!(rng.next_in_range(9, 3), 9);
        let mut seen_min = false;
        let mut seen_max = false;
        for _ in 0..2048 {
            let value = rng.next_in_range(2, 4);
            assert!((2..=4).contains(&value));
            seen_min |= value == 2;
            seen_max |= value == 4;
        }
        assert!(seen_min && seen_max);
        assert_eq!(Rng::new(3).next_in_range(0, u64::MAX), {
            let mut probe = Rng::new(3);
            probe.next_u64()
        });
    }

    #[test]
    fn derived_seeds_are_deterministic_and_differ_between_generators() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        let mut c = Rng::new(43);
        assert_eq!(a.derive_seed(), b.derive_seed());
        assert_ne!(a.derive_seed(), c.derive_seed());
    }
}
