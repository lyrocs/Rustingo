//! Color Definitions
//!
//! Standard color palette for the learning app.

use embedded_graphics::pixelcolor::Rgb888;

// Background and basic colors
pub const COLOR_BG: Rgb888 = Rgb888::new(15, 20, 30);           // Dark blue-gray
pub const COLOR_TEXT: Rgb888 = Rgb888::new(240, 240, 245);      // Off-white
pub const COLOR_DIM: Rgb888 = Rgb888::new(150, 160, 170);       // Dimmed text

// Interactive elements
pub const COLOR_SELECTED: Rgb888 = Rgb888::new(40, 50, 80);     // Dark blue highlight
pub const COLOR_ACCENT: Rgb888 = Rgb888::new(70, 130, 220);     // Bright blue
pub const COLOR_ANSWER_BG: Rgb888 = Rgb888::new(30, 35, 45);    // Dark answer box

// Feedback colors
pub const COLOR_CORRECT: Rgb888 = Rgb888::new(80, 220, 100);    // Green
pub const COLOR_WRONG: Rgb888 = Rgb888::new(240, 80, 80);       // Red
