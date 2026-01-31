//! Category and Level definitions
//!
//! Categories organize questions into topics (e.g., "Rust", "Spanish")
//! Levels organize questions within a category by difficulty.

use serde::{Deserialize, Serialize};

/// A learning category (e.g., "Rust Programming", "Spanish")
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    /// Unique identifier (e.g., "rust", "spanish")
    pub id: String,
    /// Display name (e.g., "Rust Programming")
    pub name: String,
    /// Available levels within this category
    pub levels: Vec<Level>,
}

impl Category {
    /// Create a new category
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            levels: Vec::new(),
        }
    }

    /// Add a level to the category
    pub fn add_level(&mut self, level: Level) {
        self.levels.push(level);
    }

    /// Get a level by ID
    pub fn get_level(&self, level_id: u8) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == level_id)
    }
}

/// A level within a category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Level {
    /// Level number (1, 2, 3, ...)
    pub id: u8,
    /// Display name (e.g., "Basics", "Ownership")
    pub name: String,
    /// Path to the questions file (e.g., "rust/level1.json")
    pub file: String,
}

impl Level {
    /// Create a new level
    pub fn new(id: u8, name: impl Into<String>, file: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            file: file.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_category_creation() {
        let mut category = Category::new("rust", "Rust Programming");
        category.add_level(Level::new(1, "Basics", "rust/level1.json"));
        category.add_level(Level::new(2, "Ownership", "rust/level2.json"));

        assert_eq!(category.id, "rust");
        assert_eq!(category.levels.len(), 2);
        assert!(category.get_level(1).is_some());
        assert!(category.get_level(3).is_none());
    }
}
