//! Rendering system
//!
//! Renders the current page based on app mode.

use bevy_ecs::prelude::*;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::{FONT_6X10, FONT_9X15, FONT_10X20}},
    pixelcolor::Rgb888,
    prelude::*,
    primitives::{Rectangle, PrimitiveStyle, RoundedRectangle},
    text::{Text, Alignment},
};

use crate::ecs::resources::{AppMode, AppState, DisplayResource, QuizView};
use crate::ui::colors::*;

/// System to render the display
pub fn render_system(
    mut display_res: NonSendMut<DisplayResource>,
    mut app_state: ResMut<AppState>,
) {
    // Skip rendering if screen is off
    if !app_state.screen_on {
        return;
    }

    // Only render if needed
    if !app_state.needs_redraw {
        return;
    }

    let display = &mut display_res.display;

    let result = match app_state.current_mode {
        AppMode::Home => render_home(display, &app_state),
        AppMode::LevelSelect => render_level_select(display, &app_state),
        AppMode::Quiz => render_quiz(display, &app_state),
        AppMode::Result => render_result(display, &app_state),
        AppMode::Summary => render_summary(display, &app_state),
    };

    if let Err(e) = result {
        log::error!("Render error: {:?}", e);
    }

    // Flush the display
    if let Err(e) = display.flush() {
        log::error!("Display flush error: {:?}", e);
    }

    app_state.needs_redraw = false;
}

/// Render home screen - category list
fn render_home(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let title_style = MonoTextStyle::new(&FONT_10X20, COLOR_TEXT);
    let item_style = MonoTextStyle::new(&FONT_9X15, COLOR_TEXT);

    // Title
    Text::new("RUSTINGO", Point::new(120, 30), title_style)
        .draw(display)?;

    // Subtitle
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);
    Text::new("Spaced Repetition Learning", Point::new(120, 50), sub_style)
        .draw(display)?;

    // Category list
    if app_state.categories.is_empty() {
        Text::new("No categories found", Point::new(120, 140), item_style)
            .draw(display)?;
        Text::new("Insert SD card with", Point::new(120, 160), sub_style)
            .draw(display)?;
        Text::new("CATEGORY.JSN file", Point::new(120, 175), sub_style)
            .draw(display)?;
    } else {
        for (i, category) in app_state.categories.iter().enumerate() {
            let y = 80 + (i as i32 * 40);

            // Category box (no selection highlighting, tap to select)
            RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(10, y - 5), Size::new(220, 30)),
                Size::new(5, 5),
            )
            .into_styled(PrimitiveStyle::with_fill(COLOR_ANSWER_BG))
            .draw(display)?;

            Text::new(&category.name, Point::new(20, y + 15), item_style)
                .draw(display)?;

            // Level count
            let level_text = format!("{} levels", category.levels.len());
            Text::new(&level_text, Point::new(200, y + 15), sub_style)
                .draw(display)?;
        }
    }

    // Instructions
    Text::new("Touch category to select", Point::new(20, 270), sub_style)
        .draw(display)?;

    Ok(())
}

/// Render level selection screen
fn render_level_select(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let title_style = MonoTextStyle::new(&FONT_9X15, COLOR_TEXT);
    let item_style = MonoTextStyle::new(&FONT_9X15, COLOR_TEXT);
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);

    // Category name as title
    if let Some(category) = app_state.current_category() {
        Text::new(&category.name, Point::new(120, 25), title_style)
            .draw(display)?;

        // Level list
        for (i, level) in category.levels.iter().enumerate() {
            let y = 60 + (i as i32 * 35);

            // Level box (no selection highlighting, tap to select)
            RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(10, y - 5), Size::new(220, 28)),
                Size::new(5, 5),
            )
            .into_styled(PrimitiveStyle::with_fill(COLOR_ANSWER_BG))
            .draw(display)?;

            let text = format!("Level {}: {}", level.id, level.name);
            Text::new(&text, Point::new(20, y + 15), item_style)
                .draw(display)?;
        }
    }

    // Instructions
    Text::new("Touch level to start", Point::new(20, 255), sub_style)
        .draw(display)?;
    Text::new("Boot: Back | Swipe Left: Home", Point::new(20, 270), sub_style)
        .draw(display)?;

    Ok(())
}

/// Render quiz question
fn render_quiz(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    match app_state.quiz_view {
        QuizView::Question => render_quiz_question(display, app_state),
        QuizView::Answers => render_quiz_answers(display, app_state),
    }
}

/// Render question view (full page)
fn render_quiz_question(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let title_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);
    let question_style = MonoTextStyle::new(&FONT_10X20, COLOR_TEXT);
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);

    // Progress indicator
    if let Some(ref session) = app_state.session {
        let (current, total) = session.progress();
        let progress_text = format!("Question {}/{}", current, total);
        Text::new(&progress_text, Point::new(120, 15), title_style)
            .draw(display)?;
    }

    // Question text with larger font
    if let Some(ref question) = app_state.current_question {
        // Word wrap the question (fewer chars per line due to larger font)
        let lines = word_wrap(&question.text, 20);
        let start_y = 60;
        for (i, line) in lines.iter().enumerate() {
            Text::new(line, Point::new(20, start_y + (i as i32 * 25)), question_style)
                .draw(display)?;
        }
    }

    // Instructions
    Text::new("Touch to see answers", Point::new(20, 250), sub_style)
        .draw(display)?;
    Text::new("Boot: Back | Swipe Left: Cancel", Point::new(20, 270), sub_style)
        .draw(display)?;

    Ok(())
}

/// Render answer selection view (full page)
fn render_quiz_answers(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let title_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);
    let answer_style = MonoTextStyle::new(&FONT_10X20, COLOR_TEXT);
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);

    // Progress indicator
    if let Some(ref session) = app_state.session {
        let (current, total) = session.progress();
        let progress_text = format!("Question {}/{}", current, total);
        Text::new(&progress_text, Point::new(120, 15), title_style)
            .draw(display)?;
    }

    // Title
    Text::new("Select Answer:", Point::new(20, 35), title_style)
        .draw(display)?;

    // Answer options (displayed in shuffled order)
    if let Some(ref question) = app_state.current_question {
        let start_y = 60;
        for display_idx in 0..4 {
            let original_idx = app_state.shuffled_answers[display_idx] as usize;
            let answer = &question.answers[original_idx];
            let y = start_y + (display_idx as i32 * 45);

            // Answer box (no selection highlighting, tap to select)
            RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(10, y), Size::new(220, 38)),
                Size::new(5, 5),
            )
            .into_styled(PrimitiveStyle::with_fill(COLOR_ANSWER_BG))
            .draw(display)?;

            // Answer text (larger font, shorter max length)
            let truncated = if answer.len() > 18 { format!("{}...", &answer[..15]) } else { answer.to_string() };
            Text::new(&truncated, Point::new(18, y + 26), answer_style)
                .draw(display)?;
        }
    }

    // Instructions
    Text::new("Touch answer to submit", Point::new(20, 250), sub_style)
        .draw(display)?;
    Text::new("Boot: Back | Swipe Left: Cancel", Point::new(20, 270), sub_style)
        .draw(display)?;

    Ok(())
}

/// Render result screen
fn render_result(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let result_color = if app_state.last_correct { COLOR_CORRECT } else { COLOR_WRONG };
    let result_text = if app_state.last_correct { "CORRECT!" } else { "WRONG" };

    let result_style = MonoTextStyle::new(&FONT_10X20, result_color);
    let text_style = MonoTextStyle::new(&FONT_9X15, COLOR_TEXT);
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);

    // Result header
    Text::new(result_text, Point::new(120, 40), result_style)
        .draw(display)?;

    let mut current_y = 70;

    // Show correct answer if wrong (with word wrapping)
    if !app_state.last_correct {
        if let Some(ref question) = app_state.current_question {
            Text::new("Correct Answer:", Point::new(20, current_y), sub_style)
                .draw(display)?;
            current_y += 20;

            // Word wrap the correct answer
            let answer_lines = word_wrap(question.correct_answer(), 25);
            for line in answer_lines.iter() {
                Text::new(line, Point::new(20, current_y), text_style)
                    .draw(display)?;
                current_y += 18;
            }
            current_y += 10;
        }
    }

    // Explanation
    if let Some(ref question) = app_state.current_question {
        Text::new("Explanation:", Point::new(20, current_y), sub_style)
            .draw(display)?;
        current_y += 15;

        let lines = word_wrap(&question.explanation, 28);
        for line in lines.iter() {
            Text::new(line, Point::new(20, current_y), sub_style)
                .draw(display)?;
            current_y += 12;
        }
    }

    // Continue prompt
    Text::new("Touch to continue", Point::new(20, 260), sub_style)
        .draw(display)?;

    Ok(())
}

/// Render summary screen
fn render_summary(
    display: &mut crate::display::St7789pDriver,
    app_state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    display.clear(COLOR_BG)?;

    let title_style = MonoTextStyle::new(&FONT_10X20, COLOR_TEXT);
    let stat_style = MonoTextStyle::new(&FONT_9X15, COLOR_TEXT);
    let sub_style = MonoTextStyle::new(&FONT_6X10, COLOR_DIM);

    Text::new("Session Complete!", Point::new(120, 40), title_style)
        .draw(display)?;

    if let Some(ref session) = app_state.session {
        let stats = session.session_stats();

        let correct_text = format!("Correct: {}", stats.correct_answers);
        let wrong_text = format!("Wrong: {}", stats.wrong_answers);
        let accuracy_text = format!("Accuracy: {:.0}%", stats.accuracy());

        Text::new(&correct_text, Point::new(120, 100), stat_style)
            .draw(display)?;
        Text::new(&wrong_text, Point::new(120, 130), stat_style)
            .draw(display)?;
        Text::new(&accuracy_text, Point::new(120, 160), stat_style)
            .draw(display)?;

        // Encouragement message
        let message = if stats.accuracy() >= 80.0 {
            "Great job!"
        } else if stats.accuracy() >= 60.0 {
            "Keep practicing!"
        } else {
            "Don't give up!"
        };
        Text::new(message, Point::new(120, 200), title_style)
            .draw(display)?;
    }

    Text::new("Touch to return home", Point::new(120, 260), sub_style)
        .draw(display)?;

    Ok(())
}

/// Simple word wrapping helper
fn word_wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_line = String::new();

    for word in text.split_whitespace() {
        if current_line.is_empty() {
            current_line = word.to_string();
        } else if current_line.len() + 1 + word.len() <= max_chars {
            current_line.push(' ');
            current_line.push_str(word);
        } else {
            lines.push(current_line);
            current_line = word.to_string();
        }
    }

    if !current_line.is_empty() {
        lines.push(current_line);
    }

    lines
}
