//! User Progress Tracking
//!
//! Tracks learning progress for each question using spaced repetition.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Statistics for a single question (SM-2 algorithm data)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionStats {
    /// Easiness factor (EF) - starts at 2.5
    pub easiness: f32,
    /// Interval in days until next review
    pub interval: u16,
    /// Number of successful repetitions
    pub repetitions: u8,
    /// Day number when next review is due
    pub next_review: u32,
}

impl Default for QuestionStats {
    fn default() -> Self {
        Self {
            easiness: 2.5,
            interval: 0,
            repetitions: 0,
            next_review: 0,
        }
    }
}

impl QuestionStats {
    /// Create new stats for an unseen question
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if this question is due for review on the given day
    pub fn is_due(&self, today: u32) -> bool {
        self.next_review <= today
    }

    /// Check if this question has been seen at all
    pub fn is_new(&self) -> bool {
        self.repetitions == 0
    }
}

/// User progress for a category
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserProgress {
    /// Per-question statistics
    pub stats: HashMap<u32, QuestionStats>,
    /// Last day the user studied this category
    pub last_study_day: u32,
}

impl UserProgress {
    /// Create new empty progress
    pub fn new() -> Self {
        Self::default()
    }

    /// Get stats for a question, creating default if not exists
    pub fn get_stats(&self, question_id: u32) -> QuestionStats {
        self.stats.get(&question_id).cloned().unwrap_or_default()
    }

    /// Get mutable stats for a question, creating if not exists
    pub fn get_stats_mut(&mut self, question_id: u32) -> &mut QuestionStats {
        self.stats.entry(question_id).or_insert_with(QuestionStats::new)
    }

    /// Update stats for a question
    pub fn set_stats(&mut self, question_id: u32, stats: QuestionStats) {
        self.stats.insert(question_id, stats);
    }

    /// Get all questions due for review on the given day
    pub fn get_due_questions(&self, today: u32) -> Vec<u32> {
        self.stats
            .iter()
            .filter(|(_, stats)| stats.is_due(today))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Get new questions (never seen before) from a list
    pub fn get_new_questions(&self, all_questions: &[u32]) -> Vec<u32> {
        all_questions
            .iter()
            .filter(|&&id| !self.stats.contains_key(&id) || self.stats.get(&id).map_or(true, |s| s.is_new()))
            .copied()
            .collect()
    }

    /// Count questions by status
    pub fn count_status(&self, today: u32) -> (usize, usize, usize) {
        let mut due = 0;
        let mut learning = 0;
        let mut mastered = 0;

        for stats in self.stats.values() {
            if stats.is_due(today) {
                due += 1;
            } else if stats.repetitions < 3 {
                learning += 1;
            } else {
                mastered += 1;
            }
        }

        (due, learning, mastered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_question_stats_default() {
        let stats = QuestionStats::default();
        assert_eq!(stats.easiness, 2.5);
        assert_eq!(stats.interval, 0);
        assert!(stats.is_new());
        assert!(stats.is_due(0));
    }

    #[test]
    fn test_user_progress() {
        let mut progress = UserProgress::new();

        // Get stats for unseen question
        let stats = progress.get_stats(1);
        assert!(stats.is_new());

        // Update stats
        let mut stats = QuestionStats::new();
        stats.repetitions = 2;
        stats.next_review = 10;
        progress.set_stats(1, stats);

        // Check due questions
        assert!(progress.get_due_questions(5).is_empty());
        assert_eq!(progress.get_due_questions(10), vec![1]);
    }
}
