//! Auto-save system
//!
//! Handles automatic saving of progress after important events.

use bevy_ecs::prelude::*;
use std::time::{Duration, Instant};

use crate::data::DataLoader;
use crate::ecs::resources::{AppState, SdCardWrapper};

/// Auto-save resource
#[derive(Resource)]
pub struct AutoSaveState {
    pub last_save_time: Instant,
    pub save_interval: Duration,
    pub save_requested: bool,
}

impl Default for AutoSaveState {
    fn default() -> Self {
        Self {
            last_save_time: Instant::now(),
            save_interval: Duration::from_secs(30), // Save every 30 seconds
            save_requested: false,
        }
    }
}

impl AutoSaveState {
    /// Request an immediate auto-save
    pub fn request_save(&mut self) {
        self.save_requested = true;
    }
}

/// Auto-save system - saves progress periodically or on request
pub fn autosave_system(
    mut autosave_state: ResMut<AutoSaveState>,
    app_state: Res<AppState>,
    mut sd_card: Option<NonSendMut<SdCardWrapper>>,
) {
    let Some(ref mut sd) = sd_card else {
        return;
    };

    if !sd.is_mounted() {
        return;
    }

    // Check if it's time for periodic save
    let should_periodic_save = autosave_state.last_save_time.elapsed() >= autosave_state.save_interval;

    // Save if requested or periodic interval reached
    if autosave_state.save_requested || should_periodic_save {
        // Save progress for each category
        for (category_id, progress) in &app_state.progress {
            if let Err(e) = DataLoader::save_progress(sd.as_mut(), category_id, progress) {
                log::error!("Failed to save progress for {}: {:?}", category_id, e);
            }
        }

        // Reset save state
        autosave_state.save_requested = false;
        autosave_state.last_save_time = Instant::now();

        if should_periodic_save {
            log::info!("Periodic auto-save completed");
        }
    }
}
