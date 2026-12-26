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
}
