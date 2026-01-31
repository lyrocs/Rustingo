//! Question definitions
//!
//! Represents a single quiz question with multiple choice answers.

use serde::{Deserialize, Serialize};

/// A quiz question with 4 answer options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    /// Unique identifier within the level
    pub id: u32,
    /// The question text
    pub text: String,
    /// Four answer options
    pub answers: [String; 4],
    /// Index of the correct answer (0-3)
    pub correct: u8,
    /// Explanation shown after answering
    pub explanation: String,
}

impl Question {
    /// Create a new question
    pub fn new(
        id: u32,
        text: impl Into<String>,
        answers: [String; 4],
        correct: u8,
        explanation: impl Into<String>,
    ) -> Self {
        assert!(correct < 4, "correct answer index must be 0-3");
        Self {
            id,
            text: text.into(),
            answers,
            correct,
            explanation: explanation.into(),
        }
    }

    /// Check if the given answer index is correct
    pub fn is_correct(&self, answer_index: u8) -> bool {
        answer_index == self.correct
    }

    /// Get the correct answer text
    pub fn correct_answer(&self) -> &str {
        &self.answers[self.correct as usize]
    }
}

/// Container for questions loaded from a level file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelQuestions {
    pub questions: Vec<Question>,
}

impl LevelQuestions {
    /// Create an empty level
    pub fn new() -> Self {
        Self {
            questions: Vec::new(),
        }
    }

    /// Get a question by ID
    pub fn get_question(&self, id: u32) -> Option<&Question> {
        self.questions.iter().find(|q| q.id == id)
    }

    /// Get all question IDs
    pub fn question_ids(&self) -> Vec<u32> {
        self.questions.iter().map(|q| q.id).collect()
    }
}

impl Default for LevelQuestions {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_question_creation() {
        let q = Question::new(
            1,
            "What keyword declares an immutable variable?",
            [
                "let".to_string(),
                "var".to_string(),
                "const".to_string(),
                "mut".to_string(),
            ],
            0,
            "In Rust, 'let' declares a variable.",
        );

        assert_eq!(q.id, 1);
        assert!(q.is_correct(0));
        assert!(!q.is_correct(1));
        assert_eq!(q.correct_answer(), "let");
    }
}
