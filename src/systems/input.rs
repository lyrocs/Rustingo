//! Input handling system
//!
//! Handles button presses and touch events for navigation.

use bevy_ecs::prelude::*;

use crate::data::DataLoader;
use crate::domain::{QuizSession, LevelQuestions};
use crate::domain::spaced_repetition::select_study_set;
use crate::ecs::resources::{AppMode, AppState, DisplayResource, InputEventChannel, PendingInputEvents, SdCardWrapper};
use crate::input_thread::{InputEvent, SwipeDirection};

/// System to handle input events
///
/// Button behavior:
/// - BOOT: Cycle through options (answers, categories, levels)
/// - Touch: Confirm selection
/// - Swipe Left: Back navigation
/// - PWR: Toggle screen on/off
pub fn input_system(
    input_channel: Res<InputEventChannel>,
    mut app_state: ResMut<AppState>,
    mut pending_events: ResMut<PendingInputEvents>,
    mut display_res: NonSendMut<DisplayResource>,
    mut sd_card: Option<NonSendMut<SdCardWrapper>>,
) {
    // Clear any leftover events from previous frame
    pending_events.events.clear();

    // Collect all input events from the channel
    while let Ok(event) = input_channel.receiver.try_recv() {
        match event {
            InputEvent::PowerPressed => {
                log::info!("[SYSTEM] PWR button pressed");
            }
            InputEvent::PowerReleased => {
                // PWR button toggles screen on/off
                app_state.screen_on = !app_state.screen_on;
                log::info!("[SYSTEM] Screen toggled: {}", if app_state.screen_on { "ON" } else { "OFF" });

                if app_state.screen_on {
                    if let Err(e) = display_res.display.display_on() {
                        log::error!("Failed to turn display on: {:?}", e);
                    }
                    app_state.needs_redraw = true;
                } else {
                    if let Err(e) = display_res.display.display_off() {
                        log::error!("Failed to turn display off: {:?}", e);
                    }
                }
            }
            InputEvent::BootPressed => {
                if !app_state.screen_on {
                    continue;
                }

                // BOOT button cycles through options
                match app_state.current_mode {
                    AppMode::Home => {
                        app_state.cycle_category();
                        log::info!("Selected category: {}", app_state.selected_category);
                    }
                    AppMode::LevelSelect => {
                        app_state.cycle_level();
                        log::info!("Selected level: {}", app_state.selected_level);
                    }
                    AppMode::Quiz => {
                        app_state.cycle_answer();
                        log::info!("Selected answer: {}", app_state.selected_answer);
                    }
                    _ => {}
                }
            }
            InputEvent::BootReleased => {
                // Ignore boot release
            }
            InputEvent::Touch { x, y } => {
                if !app_state.screen_on {
                    continue;
                }

                log::info!("[SYSTEM] Touch at ({}, {})", x, y);

                // Touch confirms selection
                match app_state.current_mode {
                    AppMode::Home => {
                        // Select category, go to level select
                        if !app_state.categories.is_empty() {
                            app_state.selected_level = 0;
                            app_state.current_mode = AppMode::LevelSelect;
                            app_state.needs_redraw = true;
                            log::info!("Entering level select for category: {:?}",
                                app_state.current_category().map(|c| &c.name));
                        }
                    }
                    AppMode::LevelSelect => {
                        // Start quiz session
                        if let Some(level) = app_state.current_level() {
                            log::info!("Starting quiz for level: {}", level.name);

                            // Load questions for the level
                            let questions = if let Some(ref mut sd) = sd_card {
                                DataLoader::load_level_questions(sd.as_mut(), &level.file)
                                    .unwrap_or_else(|e| {
                                        log::warn!("Failed to load questions: {:?}, using defaults", e);
                                        DataLoader::create_rust_level1_questions()
                                    })
                            } else {
                                DataLoader::create_rust_level1_questions()
                            };

                            // Get question IDs to study
                            let all_ids = questions.question_ids();
                            let category_id = app_state.current_category().map(|c| c.id.clone());

                            let study_set = if let (Some(cat_id), Some(progress)) =
                                (category_id.as_ref(), app_state.progress.get(category_id.as_ref().unwrap_or(&String::new())))
                            {
                                let due = progress.get_due_questions(app_state.today);
                                let new = progress.get_new_questions(&all_ids);
                                select_study_set(&due, &new, 10, 5)
                            } else {
                                // No progress, take first 5 questions
                                all_ids.into_iter().take(5).collect()
                            };

                            if study_set.is_empty() {
                                log::info!("No questions to study!");
                            } else {
                                // Create session
                                let session = QuizSession::new(study_set, app_state.today);

                                // Get first question
                                let first_id = session.current_question_id();
                                let first_question = first_id.and_then(|id| {
                                    questions.get_question(id).cloned()
                                });

                                app_state.session = Some(session);
                                app_state.current_questions = Some(questions);
                                app_state.current_question = first_question;
                                app_state.selected_answer = 0;
                                app_state.answer_start_time = std::time::Instant::now();
                                app_state.shuffle_answers(); // Randomize answer order
                                app_state.current_mode = AppMode::Quiz;
                                app_state.needs_redraw = true;
                            }
                        }
                    }
                    AppMode::Quiz => {
                        // Submit answer - extract data first to avoid borrow conflicts
                        let category_id = app_state.current_category().map(|c| c.id.clone());
                        let selected_display_idx = app_state.selected_answer;
                        // Map display index back to original answer index
                        let original_answer_idx = app_state.shuffled_answers[selected_display_idx as usize];
                        let question = app_state.current_question.clone();

                        if let (Some(cat_id), Some(question)) = (category_id, question) {
                            // Ensure progress entry exists
                            if !app_state.progress.contains_key(&cat_id) {
                                app_state.progress.insert(cat_id.clone(), Default::default());
                            }

                            // Temporarily take ownership of session to avoid borrow conflicts
                            if let Some(mut session) = app_state.session.take() {
                                let progress = app_state.progress.get_mut(&cat_id).expect("Progress should exist");
                                let correct = session.submit_answer(original_answer_idx, &question, progress);

                                // Put session back
                                app_state.session = Some(session);
                                app_state.last_correct = correct;
                                app_state.current_mode = AppMode::Result;
                                app_state.needs_redraw = true;
                                log::info!("Answer submitted: {}", if correct { "CORRECT" } else { "WRONG" });
                            }
                        }
                    }
                    AppMode::Result => {
                        // Move to next question or summary - extract data first to avoid borrow conflicts
                        let is_complete = if let Some(ref mut session) = app_state.session {
                            session.next_question();
                            session.is_complete()
                        } else {
                            true
                        };

                        if is_complete {
                            app_state.current_mode = AppMode::Summary;
                        } else {
                            // Get next question
                            let next_question = if let (Some(ref session), Some(ref questions)) =
                                (&app_state.session, &app_state.current_questions) {
                                let next_id = session.current_question_id();
                                next_id.and_then(|id| questions.get_question(id).cloned())
                            } else {
                                None
                            };

                            app_state.current_question = next_question;
                            app_state.selected_answer = 0;
                            app_state.answer_start_time = std::time::Instant::now();
                            app_state.shuffle_answers(); // Randomize answer order
                            app_state.current_mode = AppMode::Quiz;
                        }
                        app_state.needs_redraw = true;
                    }
                    AppMode::Summary => {
                        // Return to home
                        app_state.session = None;
                        app_state.current_question = None;
                        app_state.current_questions = None;
                        app_state.current_mode = AppMode::Home;
                        app_state.needs_redraw = true;
                    }
                }
            }
            InputEvent::Swipe { direction } => {
                if !app_state.screen_on {
                    continue;
                }

                if direction == SwipeDirection::Left {
                    // Back navigation
                    match app_state.current_mode {
                        AppMode::LevelSelect => {
                            app_state.current_mode = AppMode::Home;
                            app_state.needs_redraw = true;
                        }
                        AppMode::Quiz | AppMode::Result | AppMode::Summary => {
                            // Cancel quiz, return home
                            app_state.session = None;
                            app_state.current_question = None;
                            app_state.current_questions = None;
                            app_state.current_mode = AppMode::Home;
                            app_state.needs_redraw = true;
                        }
                        _ => {}
                    }
                    log::info!("Swipe left - back navigation to {:?}", app_state.current_mode);
                }
            }
            InputEvent::TouchRelease => {
                // Ignore touch release
            }
        }
    }
}
