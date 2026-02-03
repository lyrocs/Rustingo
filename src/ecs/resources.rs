//! ECS Resources for Rustingo
//!
//! Resources for the learning app ECS architecture.

use bevy_ecs::prelude::*;
use crossbeam_channel::Receiver;
use std::collections::HashMap;
use std::time::Instant;

use crate::display::St7789pDriver;
use crate::domain::{Category, Question, QuizSession, UserProgress, LevelQuestions};
use crate::input_thread::InputEvent;

/// Display resource - NonSend because it contains non-thread-safe SPI operations
pub struct DisplayResource<'a> {
    pub display: St7789pDriver<'a>,
}

/// Shared I2C resource - provides access to the static I2C driver
pub struct SharedI2cResource;

impl SharedI2cResource {
    pub fn get(&self) -> Option<&'static mut esp_idf_svc::hal::i2c::I2cDriver<'static>> {
        unsafe { crate::drivers::sd_cs_pin::get_shared_i2c() }
    }
}

/// SD card resource for save/load
pub struct SdCardWrapper {
    sd_ops: std::rc::Rc<std::cell::RefCell<Box<dyn crate::sdcard::SdCardOps>>>,
}

impl Clone for SdCardWrapper {
    fn clone(&self) -> Self {
        Self {
            sd_ops: std::rc::Rc::clone(&self.sd_ops),
        }
    }
}

impl SdCardWrapper {
    pub fn new(sd_ops: Box<dyn crate::sdcard::SdCardOps>) -> Self {
        Self {
            sd_ops: std::rc::Rc::new(std::cell::RefCell::new(sd_ops)),
        }
    }

    pub fn is_mounted(&self) -> bool {
        self.sd_ops.borrow().is_mounted()
    }

    pub fn save_to_file(&mut self, filename: &str, data: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().save_to_file(filename, data)
    }

    pub fn load_from_file(&mut self, filename: &str) -> Result<String, Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().load_from_file(filename)
    }

    pub fn file_exists(&mut self, filename: &str) -> bool {
        self.sd_ops.borrow_mut().file_exists(filename)
    }
}

impl crate::sdcard::SdCardOps for SdCardWrapper {
    fn is_mounted(&self) -> bool {
        self.sd_ops.borrow().is_mounted()
    }

    fn save_to_file(&mut self, filename: &str, data: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().save_to_file(filename, data)
    }

    fn load_from_file(&mut self, filename: &str) -> Result<String, Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().load_from_file(filename)
    }

    fn load_binary_file(&mut self, filename: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().load_binary_file(filename)
    }

    fn load_binary_range(&mut self, filename: &str, offset: u32, length: usize) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.sd_ops.borrow_mut().load_binary_range(filename, offset, length)
    }

    fn file_exists(&mut self, filename: &str) -> bool {
        self.sd_ops.borrow_mut().file_exists(filename)
    }
}

/// Input event channel resource
#[derive(Resource)]
pub struct InputEventChannel {
    pub receiver: Receiver<InputEvent>,
}

/// Pending input events resource
#[derive(Resource, Default)]
pub struct PendingInputEvents {
    pub events: Vec<InputEvent>,
}

/// Application modes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Home screen - category list
    Home,
    /// Level selection within a category
    LevelSelect,
    /// Active quiz - question display
    Quiz,
    /// Showing result of last answer
    Result,
    /// Session summary
    Summary,
}

/// Quiz view state (question or answers)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuizView {
    /// Viewing the question
    Question,
    /// Viewing/selecting answers
    Answers,
}

/// App state resource
#[derive(Resource)]
pub struct AppState {
    /// Whether the display needs a redraw
    pub needs_redraw: bool,
    /// Current application mode
    pub current_mode: AppMode,
    /// Current FPS
    pub fps: f32,
    /// Frame counter for FPS calculation
    pub frame_count: u32,
    /// Last FPS update time
    pub last_fps_update: Instant,
    /// Screen on/off state
    pub screen_on: bool,

    // Home screen state
    /// Available categories
    pub categories: Vec<Category>,
    /// Currently selected category index
    pub selected_category: usize,

    // Level select state
    /// Currently selected level index
    pub selected_level: usize,

    // Quiz state
    /// Active quiz session
    pub session: Option<QuizSession>,
    /// Current question being displayed
    pub current_question: Option<Question>,
    /// Currently selected answer (0-3)
    pub selected_answer: u8,
    /// When the current question was shown
    pub answer_start_time: Instant,
    /// Questions for the current level
    pub current_questions: Option<LevelQuestions>,
    /// Shuffled answer indices for current question [0-3]
    pub shuffled_answers: [u8; 4],
    /// Current quiz view (question or answers)
    pub quiz_view: QuizView,

    // Result state
    /// Whether the last answer was correct
    pub last_correct: bool,

    // Progress tracking
    /// User progress per category
    pub progress: HashMap<String, UserProgress>,

    // Day tracking for spaced repetition
    /// Current day number (from RTC or simulated)
    pub today: u32,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            needs_redraw: true,
            current_mode: AppMode::Home,
            fps: 0.0,
            frame_count: 0,
            last_fps_update: Instant::now(),
            screen_on: true,

            categories: Vec::new(),
            selected_category: 0,

            selected_level: 0,

            session: None,
            current_question: None,
            selected_answer: 0,
            answer_start_time: Instant::now(),
            current_questions: None,
            shuffled_answers: [0, 1, 2, 3],
            quiz_view: QuizView::Question,

            last_correct: false,

            progress: HashMap::new(),

            today: 0,
        }
    }
}

impl AppState {
    /// Get the currently selected category
    pub fn current_category(&self) -> Option<&Category> {
        self.categories.get(self.selected_category)
    }

    /// Get the currently selected level
    pub fn current_level(&self) -> Option<&crate::domain::Level> {
        self.current_category()
            .and_then(|cat| cat.levels.get(self.selected_level))
    }

    /// Get progress for the current category
    pub fn current_progress(&self) -> Option<&UserProgress> {
        self.current_category()
            .and_then(|cat| self.progress.get(&cat.id))
    }

    /// Get mutable progress for the current category
    pub fn current_progress_mut(&mut self) -> Option<&mut UserProgress> {
        if let Some(cat) = self.categories.get(self.selected_category) {
            self.progress.get_mut(&cat.id)
        } else {
            None
        }
    }

    /// Cycle to next answer option
    pub fn cycle_answer(&mut self) {
        self.selected_answer = (self.selected_answer + 1) % 4;
        self.needs_redraw = true;
    }

    /// Cycle to next category
    pub fn cycle_category(&mut self) {
        if !self.categories.is_empty() {
            self.selected_category = (self.selected_category + 1) % self.categories.len();
            self.needs_redraw = true;
        }
    }

    /// Cycle to next level
    pub fn cycle_level(&mut self) {
        if let Some(cat) = self.current_category() {
            if !cat.levels.is_empty() {
                self.selected_level = (self.selected_level + 1) % cat.levels.len();
                self.needs_redraw = true;
            }
        }
    }

    /// Shuffle answer order for current question
    pub fn shuffle_answers(&mut self) {
        use std::time::SystemTime;

        // Use system time as seed for randomization
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;

        // Simple Fisher-Yates shuffle
        self.shuffled_answers = [0, 1, 2, 3];
        let mut rng_state = seed;

        for i in (1..4).rev() {
            // Simple LCG random number generator
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (rng_state % (i as u64 + 1)) as usize;
            self.shuffled_answers.swap(i, j);
        }
    }
}
