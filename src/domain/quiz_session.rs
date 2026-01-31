//! Quiz Session State Machine
//!
//! Manages the state of an active quiz session.

use super::{Question, QuestionStats, UserProgress};
use super::spaced_repetition::{quality_from_answer, update_stats};
use std::time::Instant;

/// Current state of a quiz session
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuizState {
    /// Showing a question, waiting for answer
    Question,
    /// Showing result of last answer
    Result,
    /// Quiz complete, showing summary
    Complete,
}

/// Session statistics
#[derive(Debug, Clone, Default)]
pub struct SessionStats {
    pub total_questions: usize,
    pub correct_answers: usize,
    pub wrong_answers: usize,
    pub total_time_ms: u32,
}

impl SessionStats {
    pub fn accuracy(&self) -> f32 {
        if self.total_questions == 0 {
            0.0
        } else {
            (self.correct_answers as f32 / self.total_questions as f32) * 100.0
        }
    }
}

/// An active quiz session
pub struct QuizSession {
    /// Questions to study in this session (IDs)
    question_ids: Vec<u32>,
    /// Current question index
    current_index: usize,
    /// Current session state
    state: QuizState,
    /// Time when current question was shown
    question_start_time: Instant,
    /// Whether the last answer was correct
    last_answer_correct: bool,
    /// The last selected answer index
    last_answer_index: u8,
    /// Session statistics
    stats: SessionStats,
    /// Current day number (for scheduling)
    today: u32,
}

impl QuizSession {
    /// Create a new quiz session
    ///
    /// # Arguments
    /// * `question_ids` - List of question IDs to study
    /// * `today` - Current day number for spaced repetition
    pub fn new(question_ids: Vec<u32>, today: u32) -> Self {
        Self {
            question_ids,
            current_index: 0,
            state: QuizState::Question,
            question_start_time: Instant::now(),
            last_answer_correct: false,
            last_answer_index: 0,
            stats: SessionStats::default(),
            today,
        }
    }

    /// Get current state
    pub fn state(&self) -> QuizState {
        self.state
    }

    /// Get current question ID (None if complete)
    pub fn current_question_id(&self) -> Option<u32> {
        if self.current_index < self.question_ids.len() {
            Some(self.question_ids[self.current_index])
        } else {
            None
        }
    }

    /// Get progress (current, total)
    pub fn progress(&self) -> (usize, usize) {
        (self.current_index + 1, self.question_ids.len())
    }

    /// Check if session is complete
    pub fn is_complete(&self) -> bool {
        self.state == QuizState::Complete
    }

    /// Was the last answer correct?
    pub fn last_answer_correct(&self) -> bool {
        self.last_answer_correct
    }

    /// Get the last answer index
    pub fn last_answer_index(&self) -> u8 {
        self.last_answer_index
    }

    /// Get session statistics
    pub fn session_stats(&self) -> &SessionStats {
        &self.stats
    }

    /// Submit an answer for the current question
    ///
    /// # Arguments
    /// * `answer_index` - Index of the selected answer (0-3)
    /// * `question` - The current question
    /// * `progress` - User progress to update
    ///
    /// # Returns
    /// true if the answer was correct
    pub fn submit_answer(
        &mut self,
        answer_index: u8,
        question: &Question,
        progress: &mut UserProgress,
    ) -> bool {
        if self.state != QuizState::Question {
            return false;
        }

        let time_ms = self.question_start_time.elapsed().as_millis() as u32;
        let correct = question.is_correct(answer_index);

        // Update session stats
        self.stats.total_questions += 1;
        self.stats.total_time_ms += time_ms;
        if correct {
            self.stats.correct_answers += 1;
        } else {
            self.stats.wrong_answers += 1;
        }

        // Update spaced repetition stats
        let quality = quality_from_answer(correct, time_ms);
        let stats = progress.get_stats_mut(question.id);
        update_stats(stats, quality, self.today);
        progress.last_study_day = self.today;

        // Update session state
        self.last_answer_correct = correct;
        self.last_answer_index = answer_index;
        self.state = QuizState::Result;

        correct
    }

    /// Move to next question or complete
    pub fn next_question(&mut self) {
        if self.state != QuizState::Result {
            return;
        }

        self.current_index += 1;

        if self.current_index >= self.question_ids.len() {
            self.state = QuizState::Complete;
        } else {
            self.state = QuizState::Question;
            self.question_start_time = Instant::now();
        }
    }

    /// Restart the session with the same questions
    pub fn restart(&mut self) {
        self.current_index = 0;
        self.state = QuizState::Question;
        self.question_start_time = Instant::now();
        self.stats = SessionStats::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_question(id: u32) -> Question {
        Question::new(
            id,
            "Test question",
            [
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
            0, // A is correct
            "Explanation",
        )
    }

    #[test]
    fn test_quiz_session_flow() {
        let mut session = QuizSession::new(vec![1, 2], 0);
        let mut progress = UserProgress::new();
        let q1 = make_question(1);
        let q2 = make_question(2);

        // Initial state
        assert_eq!(session.state(), QuizState::Question);
        assert_eq!(session.current_question_id(), Some(1));
        assert_eq!(session.progress(), (1, 2));

        // Answer first question correctly
        assert!(session.submit_answer(0, &q1, &mut progress));
        assert_eq!(session.state(), QuizState::Result);
        assert!(session.last_answer_correct());

        // Move to next
        session.next_question();
        assert_eq!(session.state(), QuizState::Question);
        assert_eq!(session.current_question_id(), Some(2));

        // Answer second question wrong
        assert!(!session.submit_answer(1, &q2, &mut progress));
        assert!(!session.last_answer_correct());

        // Complete
        session.next_question();
        assert_eq!(session.state(), QuizState::Complete);
        assert!(session.is_complete());

        // Check stats
        let stats = session.session_stats();
        assert_eq!(stats.total_questions, 2);
        assert_eq!(stats.correct_answers, 1);
        assert_eq!(stats.wrong_answers, 1);
        assert_eq!(stats.accuracy(), 50.0);
    }
}
