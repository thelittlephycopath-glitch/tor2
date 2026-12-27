//! Bounded retry decisions for the opt-in automatic recovery path.
//!
//! This module never schedules work or starts the VPN. An embedder owns persistence and
//! execution; these functions only decide whether a retry is allowed and what it should change.

/// Bounded exponential backoff with saturation at a maximum delay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryBackoffPolicy {
    pub base_delay_millis: u64,
    pub maximum_delay_millis: u64,
    pub maximum_attempts: u32,
}

impl Default for RecoveryBackoffPolicy {
    fn default() -> Self {
        Self {
            base_delay_millis: 1_000,
            maximum_delay_millis: 60_000,
            maximum_attempts: 5,
        }
    }
}

impl RecoveryBackoffPolicy {
    /// Returns `None` when the base delay is zero, the maximum is below the base, or the
    /// attempt budget is zero.
    pub fn new(
        base_delay_millis: u64,
        maximum_delay_millis: u64,
        maximum_attempts: u32,
    ) -> Option<Self> {
        if base_delay_millis == 0
            || maximum_delay_millis < base_delay_millis
            || maximum_attempts == 0
        {
            return None;
        }
        Some(Self {
            base_delay_millis,
            maximum_delay_millis,
            maximum_attempts,
        })
    }

    /// Returns the delay before a 1-based attempt, or `None` after the retry budget.
    ///
    /// The delay doubles per attempt and saturates at the configured maximum without overflow.
    pub fn delay_before_attempt(&self, attempt: u32) -> Option<u64> {
        if attempt == 0 || attempt > self.maximum_attempts {
            return None;
        }
        let mut delay = self.base_delay_millis;
        for _ in 1..attempt {
            delay = if delay > self.maximum_delay_millis / 2 {
                self.maximum_delay_millis
            } else {
                delay.saturating_mul(2)
            };
        }
        Some(delay)
    }

    /// Returns a deterministic jittered delay bounded to
    /// `[base, min(maximum, base + base * spread_permille / 1000)]`.
    ///
    /// The bound is never loosened: jitter only adds a bounded delay on top
    /// of the exponential backoff and never exceeds `maximum_delay_millis`.
    /// Zero spread or a saturated backoff returns the plain backoff delay.
    pub fn jittered_delay_before_attempt(
        &self,
        attempt: u32,
        seed: u64,
        spread_permille: u32,
    ) -> Option<u64> {
        let base = self.delay_before_attempt(attempt)?;
        if spread_permille == 0 || base >= self.maximum_delay_millis {
            return Some(base);
        }
        let headroom = self.maximum_delay_millis - base;
        let scaled = u128::from(base) * u128::from(spread_permille) / 1_000;
        let span = scaled.min(u128::from(headroom)) as u64;
        if span == 0 {
            return Some(base);
        }
        let mut rng =
            crate::jitter::Rng::new(seed ^ u64::from(attempt).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let offset = rng.next_in_range(0, span);
        Some(base.saturating_add(offset).min(self.maximum_delay_millis))
    }
}

/// A single bounded reconnect decision.
///
/// `rotated_bridge_lines` is `Some` only when manual bridge lines should be reordered so the
/// next attempt starts with a different line. Rotation is a permutation: no line is dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomaticRecoveryPlan {
    pub next_attempt: u32,
    pub delay_millis: u64,
    pub rotated_bridge_lines: Option<Vec<String>>,
}

/// Rotates the first bridge line to the end. Lists with fewer than two lines are unchanged.
pub fn rotate_bridge_lines(lines: &[String]) -> Vec<String> {
    if lines.len() < 2 {
        return lines.to_vec();
    }
    let mut rotated = lines[1..].to_vec();
    rotated.push(lines[0].clone());
    rotated
}

/// Rotates bridge lines with a seeded Fisher-Yates permutation.
///
/// Lists with fewer than two lines are unchanged. The result is always a
/// permutation of the input, deterministic for a given seed, and still keeps
/// retries from repeatedly starting with the same fixed order.
pub fn shuffled_bridge_lines(lines: &[String], seed: u64) -> Vec<String> {
    if lines.len() < 2 {
        return lines.to_vec();
    }
    let order = crate::jitter::shuffled_order(lines.len(), seed);
    order
        .into_iter()
        .map(|index| lines[index].clone())
        .collect()
}

/// Jittered variant of [`plan_automatic_recovery`].
///
/// With `seed = None` this is identical to [`plan_automatic_recovery`].
/// With `Some(seed)`, the retry delay receives bounded seeded jitter and
/// bridge lines are rotated by a seeded permutation rather than a fixed
/// first-to-last rotation.
pub fn plan_automatic_recovery_jittered(
    enabled: bool,
    attempts_so_far: u32,
    manual_bridge_lines: &[String],
    backoff_policy: &RecoveryBackoffPolicy,
    seed: Option<u64>,
    spread_permille: u32,
) -> Option<AutomaticRecoveryPlan> {
    if !enabled {
        return None;
    }
    let next_attempt = attempts_so_far.checked_add(1)?;
    let delay_millis = match seed {
        Some(seed) => {
            backoff_policy.jittered_delay_before_attempt(next_attempt, seed, spread_permille)?
        }
        None => backoff_policy.delay_before_attempt(next_attempt)?,
    };
    let rotated_bridge_lines = if manual_bridge_lines.len() > 1 {
        Some(match seed {
            Some(seed) => shuffled_bridge_lines(
                manual_bridge_lines,
                seed ^ u64::from(next_attempt).wrapping_mul(0xD6E8_FEB8_6659_FD93),
            ),
            None => rotate_bridge_lines(manual_bridge_lines),
        })
    } else {
        None
    };
    Some(AutomaticRecoveryPlan {
        next_attempt,
        delay_millis,
        rotated_bridge_lines,
    })
}

/// Decides whether the opt-in automatic recovery path may schedule another attempt.
///
/// Returns `None` when recovery is disabled, the backoff budget is exhausted, or the attempt
/// counter cannot advance. Manual bridge lines with more than one entry are rotated so the next
/// attempt starts with a different line.
pub fn plan_automatic_recovery(
    enabled: bool,
    attempts_so_far: u32,
    manual_bridge_lines: &[String],
    backoff_policy: &RecoveryBackoffPolicy,
) -> Option<AutomaticRecoveryPlan> {
    if !enabled {
        return None;
    }
    let next_attempt = attempts_so_far.checked_add(1)?;
    let delay_millis = backoff_policy.delay_before_attempt(next_attempt)?;
    let rotated_bridge_lines = if manual_bridge_lines.len() > 1 {
        Some(rotate_bridge_lines(manual_bridge_lines))
    } else {
        None
    };
    Some(AutomaticRecoveryPlan {
        next_attempt,
        delay_millis,
        rotated_bridge_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> RecoveryBackoffPolicy {
        RecoveryBackoffPolicy::new(1_000, 60_000, 3).unwrap()
    }

    fn lines() -> Vec<String> {
        vec![
            "line-a".to_owned(),
            "line-b".to_owned(),
            "line-c".to_owned(),
        ]
    }

    // Backoff --------------------------------------------------------------

    #[test]
    fn delays_grow_exponentially_and_saturate_at_maximum() {
        let policy = RecoveryBackoffPolicy::new(1_000, 5_000, 6).unwrap();
        assert_eq!(policy.delay_before_attempt(1), Some(1_000));
        assert_eq!(policy.delay_before_attempt(2), Some(2_000));
        assert_eq!(policy.delay_before_attempt(3), Some(4_000));
        assert_eq!(policy.delay_before_attempt(4), Some(5_000));
        assert_eq!(policy.delay_before_attempt(5), Some(5_000));
        assert_eq!(policy.delay_before_attempt(6), Some(5_000));
    }

    #[test]
    fn retry_budget_rejects_invalid_attempt_numbers() {
        let policy = RecoveryBackoffPolicy::new(1_000, 60_000, 3).unwrap();
        assert_eq!(policy.delay_before_attempt(0), None);
        assert_eq!(policy.delay_before_attempt(4), None);
    }

    #[test]
    fn configuration_rejects_invalid_bounds() {
        assert!(RecoveryBackoffPolicy::new(0, 60_000, 5).is_none());
        assert!(RecoveryBackoffPolicy::new(2_000, 1_000, 5).is_none());
        assert!(RecoveryBackoffPolicy::new(1_000, 60_000, 0).is_none());
    }

    #[test]
    fn large_delays_saturate_without_overflow() {
        let policy = RecoveryBackoffPolicy::new(u64::MAX / 3, u64::MAX, 5).unwrap();
        assert_eq!(policy.delay_before_attempt(1), Some(u64::MAX / 3));
        assert_eq!(policy.delay_before_attempt(2), Some(u64::MAX / 3 * 2));
        assert_eq!(policy.delay_before_attempt(3), Some(u64::MAX));
        assert_eq!(policy.delay_before_attempt(5), Some(u64::MAX));
    }

    // Rotation -------------------------------------------------------------

    #[test]
    fn empty_and_single_line_lists_are_unchanged() {
        assert!(rotate_bridge_lines(&[]).is_empty());
        let single = vec!["obfs4 192.0.2.1:443 AAAA".to_owned()];
        assert_eq!(rotate_bridge_lines(&single), single);
    }

    #[test]
    fn first_line_moves_to_the_end_without_loss() {
        let original = lines();
        let rotated = rotate_bridge_lines(&original);
        assert_eq!(rotated, ["line-b", "line-c", "line-a"]);
        assert_eq!(rotated.len(), original.len());
        for line in &original {
            assert!(rotated.contains(line));
        }
    }

    #[test]
    fn size_rotations_restore_the_original_order() {
        let original = lines();
        let mut current = original.clone();
        for _ in 0..original.len() {
            current = rotate_bridge_lines(&current);
        }
        assert_eq!(current, original);
    }

    // Planner --------------------------------------------------------------

    #[test]
    fn disabled_never_schedules() {
        assert!(plan_automatic_recovery(false, 0, &lines(), &policy()).is_none());
    }

    #[test]
    fn attempts_advance_and_use_the_backoff_delays() {
        let plan = plan_automatic_recovery(true, 2, &[], &policy()).unwrap();
        assert_eq!(plan.next_attempt, 3);
        assert_eq!(plan.delay_millis, 4_000);
        assert!(plan.rotated_bridge_lines.is_none());
    }

    #[test]
    fn exhausted_budget_and_counter_overflow_stop_scheduling() {
        assert!(plan_automatic_recovery(true, 3, &[], &policy()).is_none());
        assert!(plan_automatic_recovery(true, u32::MAX, &[], &policy()).is_none());
    }

    #[test]
    fn manual_bridge_lines_are_rotated_on_retry() {
        let plan = plan_automatic_recovery(true, 0, &lines(), &policy()).unwrap();
        let rotated = plan.rotated_bridge_lines.unwrap();
        assert_eq!(rotated, ["line-b", "line-c", "line-a"]);
    }

    #[test]
    fn single_line_lists_are_not_rotated() {
        let plan = plan_automatic_recovery(true, 0, &["only".to_owned()], &policy()).unwrap();
        assert!(plan.rotated_bridge_lines.is_none());
    }

    // Jittered recovery ----------------------------------------------------

    #[test]
    fn jittered_delay_stays_within_the_bounded_headroom() {
        let policy = RecoveryBackoffPolicy::new(1_000, 5_000, 6).unwrap();
        for seed in 0..64 {
            for attempt in 1..=6 {
                let base = policy.delay_before_attempt(attempt).unwrap();
                let delay = policy
                    .jittered_delay_before_attempt(attempt, seed, 250)
                    .unwrap();
                assert!(delay >= base, "delay {delay} fell below base {base}");
                assert!(delay <= 5_000);
                assert!(delay <= base + base / 4);
            }
        }
    }

    #[test]
    fn zero_spread_and_saturated_backoff_match_plain_backoff() {
        let policy = RecoveryBackoffPolicy::new(1_000, 5_000, 6).unwrap();
        assert_eq!(
            policy.jittered_delay_before_attempt(2, 9, 0),
            policy.delay_before_attempt(2)
        );
        assert_eq!(
            policy.jittered_delay_before_attempt(4, 9, 250),
            policy.delay_before_attempt(4)
        );
        assert_eq!(policy.jittered_delay_before_attempt(0, 9, 250), None);
        assert_eq!(policy.jittered_delay_before_attempt(7, 9, 250), None);
    }

    #[test]
    fn jittered_delay_is_deterministic_and_seed_sensitive() {
        let policy = RecoveryBackoffPolicy::new(1_000, 60_000, 6).unwrap();
        let same_a = policy.jittered_delay_before_attempt(3, 17, 500);
        let same_b = policy.jittered_delay_before_attempt(3, 17, 500);
        assert_eq!(same_a, same_b);
        let mut saw_difference = false;
        for seed in 0..32 {
            if policy.jittered_delay_before_attempt(3, seed, 500) != same_a {
                saw_difference = true;
                break;
            }
        }
        assert!(saw_difference);
    }

    #[test]
    fn shuffled_bridge_lines_preserve_every_line_and_order_is_seeded() {
        let original = lines();
        for seed in 0..16 {
            let shuffled = shuffled_bridge_lines(&original, seed);
            assert_eq!(shuffled.len(), original.len());
            for line in &original {
                assert!(shuffled.contains(line));
            }
            assert_eq!(shuffled, shuffled_bridge_lines(&original, seed));
        }
        assert!(shuffled_bridge_lines(&[], 1).is_empty());
        assert_eq!(
            shuffled_bridge_lines(&["only".to_owned()], 1),
            ["only".to_owned()]
        );
    }

    #[test]
    fn jittered_planner_without_seed_matches_plain_planner() {
        let policy = RecoveryBackoffPolicy::new(1_000, 60_000, 5).unwrap();
        assert_eq!(
            plan_automatic_recovery_jittered(true, 1, &lines(), &policy, None, 300),
            plan_automatic_recovery(true, 1, &lines(), &policy)
        );
        assert!(
            plan_automatic_recovery_jittered(false, 0, &lines(), &policy, Some(1), 300).is_none()
        );
        assert!(
            plan_automatic_recovery_jittered(true, 5, &lines(), &policy, Some(1), 300).is_none()
        );
    }

    #[test]
    fn jittered_planner_uses_bounded_delay_and_seeded_rotation() {
        let policy = RecoveryBackoffPolicy::new(1_000, 60_000, 5).unwrap();
        let plan = plan_automatic_recovery_jittered(true, 1, &lines(), &policy, Some(77), 400)
            .expect("scheduled retry");
        assert_eq!(plan.next_attempt, 2);
        assert!((2_000..=2_800).contains(&plan.delay_millis));
        let rotated = plan.rotated_bridge_lines.expect("rotated lines");
        let mut sorted_original = lines();
        let mut sorted_rotated = rotated.clone();
        sorted_original.sort();
        sorted_rotated.sort();
        assert_eq!(sorted_original, sorted_rotated);
    }
}
