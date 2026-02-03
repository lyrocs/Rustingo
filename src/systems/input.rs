//! Input handling system
//!
//! Handles button presses and touch events for navigation.

use bevy_ecs::prelude::*;

use crate::data::DataLoader;
use crate::domain::{QuizSession, LevelQuestions};
use crate::domain::spaced_repetition::select_study_set;
use crate::ecs::resources::{AppMode, AppState, DisplayResource, InputEventChannel, PendingInputEvents, SdCardWrapper, QuizView};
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

                // BOOT button is now back button
                match app_state.current_mode {
                    AppMode::LevelSelect => {
                        // Go back to home
                        app_state.current_mode = AppMode::Home;
                        app_state.needs_redraw = true;
                        log::info!("Boot button - back to home");
                    }
                    AppMode::Quiz => {
                        // Boot button goes back to question view when on answers
                        if app_state.quiz_view == QuizView::Answers {
                            app_state.quiz_view = QuizView::Question;
                            app_state.needs_redraw = true;
                            log::info!("Boot button - back to question view");
                        }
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
                        // Detect which category was touched
                        // Categories start at y=80, each is 40px tall with 30px height box
                        let start_y = 80;
                        let category_spacing = 40;
                        let mut touched_category: Option<usize> = None;

                        for (i, _) in app_state.categories.iter().enumerate() {
                            let box_y = start_y + (i as i32 * category_spacing) - 5;
                            let box_y_end = box_y + 30;

                            if y >= box_y as u16 && y <= box_y_end as u16 && x >= 10 && x <= 230 {
                                touched_category = Some(i);
                                break;
                            }
                        }

                        if let Some(category_idx) = touched_category {
                            // Touch directly selects category and goes to level select
                            app_state.selected_category = category_idx;
                            app_state.selected_level = 0;
                            app_state.current_mode = AppMode::LevelSelect;
                            app_state.needs_redraw = true;
                            log::info!("Category {} touched, entering level select: {:?}",
                                category_idx,
                                app_state.current_category().map(|c| &c.name));
                        }
                    }
                    AppMode::LevelSelect => {
                        // Detect which level was touched
                        // Levels start at y=60, each is 35px tall with 28px height box
                        let start_y = 60;
                        let level_spacing = 35;
                        let mut touched_level: Option<usize> = None;

                        if let Some(category) = app_state.current_category() {
                            for (i, _) in category.levels.iter().enumerate() {
                                let box_y = start_y + (i as i32 * level_spacing) - 5;
                                let box_y_end = box_y + 28;

                                if y >= box_y as u16 && y <= box_y_end as u16 && x >= 10 && x <= 230 {
                                    touched_level = Some(i);
                                    break;
                                }
                            }
                        }

                        // Start quiz session for touched level
                        if let Some(level_idx) = touched_level {
                            app_state.selected_level = level_idx;
                        }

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
                                app_state.quiz_view = QuizView::Question; // Start with question view
                                app_state.current_mode = AppMode::Quiz;
                                app_state.needs_redraw = true;
                            }
                        }
                    }
                    AppMode::Quiz => {
                        match app_state.quiz_view {
                            QuizView::Question => {
                                // Viewing question, touch advances to answers
                                app_state.quiz_view = QuizView::Answers;
                                app_state.needs_redraw = true;
                                log::info!("Switched to answer view");
                            }
                            QuizView::Answers => {
                                // Detect which answer was touched
                                // Answer boxes start at y=60, each is 45px tall with 38px height
                                let start_y = 60;
                                let answer_height = 45;
                                let mut touched_answer: Option<u8> = None;

                                for i in 0..4 {
                                    let box_y = start_y + (i * answer_height);
                                    let box_y_end = box_y + 38; // box height

                                    if y >= box_y as u16 && y <= box_y_end as u16 && x >= 10 && x <= 230 {
                                        touched_answer = Some(i as u8);
                                        break;
                                    }
                                }

                                if let Some(selected_display_idx) = touched_answer {
                                    // Submit the touched answer
                                    let category_id = app_state.current_category().map(|c| c.id.clone());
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
                                            log::info!("Answer {} touched and submitted: {}", selected_display_idx, if correct { "CORRECT" } else { "WRONG" });
                                        }
                                    }
                                }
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
                            app_state.quiz_view = QuizView::Question; // Start with question view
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

                match direction {
                    SwipeDirection::Left => {
                        // Back navigation / cancel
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
                    SwipeDirection::Right => {
                        // In quiz, swipe right goes back to question view
                        if app_state.current_mode == AppMode::Quiz && app_state.quiz_view == QuizView::Answers {
                            app_state.quiz_view = QuizView::Question;
                            app_state.needs_redraw = true;
                            log::info!("Swipe right - back to question view");
                        }
                    }
                    _ => {}
                }
            }
            InputEvent::TouchRelease => {
                // Ignore touch release
            }
        }
    }
}
