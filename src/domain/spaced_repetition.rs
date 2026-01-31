//! SM-2 Spaced Repetition Algorithm
//!
//! Implements the SuperMemo 2 algorithm for scheduling review intervals.
//! Based on: https://www.supermemo.com/en/archives1990-2015/english/ol/sm2

use super::QuestionStats;

/// Update question statistics after an answer
///
/// # Arguments
/// * `stats` - Current question statistics to update
/// * `quality` - Answer quality (0-5): 0-2 = wrong, 3-5 = correct
/// * `today` - Current day number (for scheduling next review)
///
/// # Quality ratings
/// * 0 - Complete blackout
/// * 1 - Wrong, remembered after seeing answer
/// * 2 - Wrong, answer seemed easy to recall
/// * 3 - Correct with serious difficulty
/// * 4 - Correct after hesitation
/// * 5 - Perfect response
pub fn update_stats(stats: &mut QuestionStats, quality: u8, today: u32) {
    let q = quality.min(5);

    if q >= 3 {
        // Correct answer
        match stats.repetitions {
            0 => stats.interval = 1,
            1 => stats.interval = 6,
            _ => {
                let new_interval = (stats.interval as f32 * stats.easiness).round() as u16;
                stats.interval = new_interval.max(1);
            }
        }
        stats.repetitions += 1;
    } else {
        // Wrong answer - reset
        stats.repetitions = 0;
        stats.interval = 1;
    }

    // Update easiness factor (EF)
    // EF' = EF + (0.1 - (5 - q) * (0.08 + (5 - q) * 0.02))
    let q_f = q as f32;
    let delta = 0.1 - (5.0 - q_f) * (0.08 + (5.0 - q_f) * 0.02);
    stats.easiness = (stats.easiness + delta).max(1.3);

    // Schedule next review
    stats.next_review = today + stats.interval as u32;
}

/// Calculate quality score from answer result and response time
///
/// # Arguments
/// * `correct` - Whether the answer was correct
/// * `time_ms` - Time taken to answer in milliseconds
///
/// # Returns
/// Quality score 0-5 for SM-2 algorithm
pub fn quality_from_answer(correct: bool, time_ms: u32) -> u8 {
    if !correct {
        // Wrong answer - give partial credit based on how close they got
        // For now, just return 1 (remembered after seeing answer)
        return 1;
    }

    // Correct answer - rate based on response time
    if time_ms < 3000 {
        5 // Perfect, fast response
    } else if time_ms < 8000 {
        4 // Correct after hesitation
    } else {
        3 // Correct with difficulty
    }
}

/// Calculate optimal study set for a session
///
/// Returns a mix of due reviews and new questions.
///
/// # Arguments
/// * `due_questions` - Questions due for review
/// * `new_questions` - Questions not yet seen
/// * `max_total` - Maximum questions for the session
/// * `max_new` - Maximum new questions to introduce
pub fn select_study_set(
    due_questions: &[u32],
    new_questions: &[u32],
    max_total: usize,
    max_new: usize,
) -> Vec<u32> {
    let mut result = Vec::with_capacity(max_total);

    // First, add due questions (priority)
    let due_count = due_questions.len().min(max_total);
    result.extend_from_slice(&due_questions[..due_count]);

    // Then add new questions up to limit
    let remaining = max_total.saturating_sub(result.len());
    let new_count = new_questions.len().min(remaining).min(max_new);
    result.extend_from_slice(&new_questions[..new_count]);

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_stats_correct() {
        let mut stats = QuestionStats::default();
        let today = 0;

        // First correct answer
        update_stats(&mut stats, 5, today);
        assert_eq!(stats.interval, 1);
        assert_eq!(stats.repetitions, 1);
        assert_eq!(stats.next_review, 1);

        // Second correct answer
        update_stats(&mut stats, 5, 1);
        assert_eq!(stats.interval, 6);
        assert_eq!(stats.repetitions, 2);
        assert_eq!(stats.next_review, 7);

        // Third correct answer
        update_stats(&mut stats, 5, 7);
        assert!(stats.interval > 6); // Should increase with EF
        assert_eq!(stats.repetitions, 3);
    }

    #[test]
    fn test_update_stats_wrong() {
        let mut stats = QuestionStats::default();
        stats.repetitions = 3;
        stats.interval = 15;
        stats.easiness = 2.7;

        // Wrong answer resets
        update_stats(&mut stats, 1, 20);
        assert_eq!(stats.repetitions, 0);
        assert_eq!(stats.interval, 1);
        assert_eq!(stats.next_review, 21);
        assert!(stats.easiness < 2.7); // EF decreases
    }

    #[test]
    fn test_quality_from_answer() {
        assert_eq!(quality_from_answer(false, 1000), 1);
        assert_eq!(quality_from_answer(true, 1000), 5); // Fast
        assert_eq!(quality_from_answer(true, 5000), 4); // Medium
        assert_eq!(quality_from_answer(true, 10000), 3); // Slow
    }

    #[test]
    fn test_select_study_set() {
        let due = vec![1, 2, 3, 4, 5];
        let new = vec![10, 11, 12, 13, 14];

        let set = select_study_set(&due, &new, 10, 3);
        assert_eq!(set.len(), 8); // 5 due + 3 new
        assert!(set.contains(&1));
        assert!(set.contains(&10));
        assert!(!set.contains(&14)); // Only 3 new allowed
    }
}
