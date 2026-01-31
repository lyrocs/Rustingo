//! Data Loader
//!
//! Loads learning data from SD card JSON files.

use crate::domain::{Category, LevelQuestions, UserProgress};
use crate::sdcard::SdCardOps;
use std::collections::HashMap;
use std::error::Error;

/// Data loader for SD card content
pub struct DataLoader;

impl DataLoader {
    /// Load all categories from categories.json
    pub fn load_categories<S: SdCardOps>(sd: &mut S) -> Result<Vec<Category>, Box<dyn Error>> {
        let json = sd.load_from_file("CATEGORY.JSN")?;
        let categories: Vec<Category> = serde_json::from_str(&json)?;
        log::info!("Loaded {} categories", categories.len());
        Ok(categories)
    }

    /// Load questions for a specific level
    pub fn load_level_questions<S: SdCardOps>(
        sd: &mut S,
        file_path: &str,
    ) -> Result<LevelQuestions, Box<dyn Error>> {
        // Convert path to 8.3 format
        let path = file_path.to_uppercase().replace(".JSON", ".JSN");
        let json = sd.load_from_file(&path)?;
        let questions: LevelQuestions = serde_json::from_str(&json)?;
        log::info!("Loaded {} questions from {}", questions.questions.len(), path);
        Ok(questions)
    }

    /// Load user progress for a category
    pub fn load_progress<S: SdCardOps>(
        sd: &mut S,
        category_id: &str,
    ) -> Result<UserProgress, Box<dyn Error>> {
        let filename = format!("{}/PROGRESS.JSN", category_id.to_uppercase());
        match sd.load_from_file(&filename) {
            Ok(json) => {
                let progress: UserProgress = serde_json::from_str(&json)?;
                log::info!("Loaded progress for {}: {} questions tracked", category_id, progress.stats.len());
                Ok(progress)
            }
            Err(_) => {
                log::info!("No progress file for {}, starting fresh", category_id);
                Ok(UserProgress::new())
            }
        }
    }

    /// Save user progress for a category
    pub fn save_progress<S: SdCardOps>(
        sd: &mut S,
        category_id: &str,
        progress: &UserProgress,
    ) -> Result<(), Box<dyn Error>> {
        let filename = format!("{}/PROGRESS.JSN", category_id.to_uppercase());
        let json = serde_json::to_string(progress)?;
        sd.save_to_file(&filename, &json)?;
        log::info!("Saved progress for {}", category_id);
        Ok(())
    }

    /// Load all progress for all categories
    pub fn load_all_progress<S: SdCardOps>(
        sd: &mut S,
        categories: &[Category],
    ) -> HashMap<String, UserProgress> {
        let mut progress_map = HashMap::new();

        for category in categories {
            match Self::load_progress(sd, &category.id) {
                Ok(progress) => {
                    progress_map.insert(category.id.clone(), progress);
                }
                Err(e) => {
                    log::warn!("Failed to load progress for {}: {:?}", category.id, e);
                    progress_map.insert(category.id.clone(), UserProgress::new());
                }
            }
        }

        progress_map
    }

    /// Create default categories if none exist
    pub fn create_default_categories() -> Vec<Category> {
        vec![
            Category {
                id: "rust".to_string(),
                name: "Rust Programming".to_string(),
                levels: vec![
                    crate::domain::Level::new(1, "Basics", "rust/level1.json"),
                    crate::domain::Level::new(2, "Ownership", "rust/level2.json"),
                ],
            },
            Category {
                id: "spanish".to_string(),
                name: "Spanish".to_string(),
                levels: vec![
                    crate::domain::Level::new(1, "Greetings", "spanish/level1.json"),
                ],
            },
        ]
    }

    /// Create default questions for Rust Level 1
    pub fn create_rust_level1_questions() -> LevelQuestions {
        use crate::domain::Question;

        LevelQuestions {
            questions: vec![
                Question::new(
                    1,
                    "What keyword declares an immutable variable?",
                    [
                        "let".to_string(),
                        "var".to_string(),
                        "const".to_string(),
                        "mut".to_string(),
                    ],
                    0,
                    "In Rust, 'let' declares a variable. By default, variables are immutable.",
                ),
                Question::new(
                    2,
                    "How do you make a variable mutable?",
                    [
                        "let mut x".to_string(),
                        "var x".to_string(),
                        "mutable x".to_string(),
                        "let x mut".to_string(),
                    ],
                    0,
                    "Use 'let mut' to declare a mutable variable.",
                ),
                Question::new(
                    3,
                    "What is the default integer type in Rust?",
                    [
                        "i32".to_string(),
                        "i64".to_string(),
                        "int".to_string(),
                        "i16".to_string(),
                    ],
                    0,
                    "The default integer type is i32 (32-bit signed integer).",
                ),
                Question::new(
                    4,
                    "Which keyword defines a function?",
                    [
                        "fn".to_string(),
                        "func".to_string(),
                        "def".to_string(),
                        "function".to_string(),
                    ],
                    0,
                    "Functions are defined with the 'fn' keyword.",
                ),
                Question::new(
                    5,
                    "What does the '!' in 'println!' indicate?",
                    [
                        "It's a macro".to_string(),
                        "It's a method".to_string(),
                        "It's an error".to_string(),
                        "It's a warning".to_string(),
                    ],
                    0,
                    "The '!' indicates that println! is a macro, not a function.",
                ),
            ],
        }
    }
}
