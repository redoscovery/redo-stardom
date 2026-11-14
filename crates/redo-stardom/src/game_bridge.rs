use bevy::prelude::*;
use stardom_core::config::Settings;
use stardom_core::game::{GameCommand, GameState};

use crate::data_loading::{self, GameCatalogs};

/// Number of save slots; files live in `saves/slotN.ron`, relative to the
/// working directory (repo root) like `data/`.
pub const SAVE_SLOTS: usize = 3;

fn slot_path(slot: usize) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("saves/slot{}.ron", slot + 1))
}

fn read_slot(slot: usize) -> Result<GameState, String> {
    stardom_core::save::load_from_file(&slot_path(slot)).map_err(|e| format!("{e:?}"))
}

/// `config/settings.toml` (relative to the cwd like `data/`); fields left out
/// keep their defaults. A missing or broken file falls back to the defaults.
fn load_settings() -> Settings {
    let path = "config/settings.toml";
    match std::fs::read_to_string(path) {
        Ok(text) => Settings::load_from_str(&text).unwrap_or_else(|e| {
            eprintln!("warning: {path}: {e}; using the default settings");
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

#[derive(Resource)]
pub struct GameWorld(pub GameState);

/// Cached per-slot summaries; set to `None` after saving to re-read them.
#[derive(Resource, Default)]
pub struct SaveSlots(pub Option<Vec<Option<String>>>);

impl SaveSlots {
    pub fn get(&mut self) -> &[Option<String>] {
        self.0.get_or_insert_with(GameWorld::slot_summaries)
    }
}

impl GameWorld {
    pub fn new_game() -> (Self, GameCatalogs) {
        let mut state = GameState::new(load_settings());

        // Load all catalog data from RON files
        data_loading::load_game_data(&mut state);
        let catalogs = data_loading::load_catalogs();

        // Add a sample artist so the game starts with something to interact with
        let mut sample = stardom_core::artist::Artist::new(
            stardom_core::types::ArtistId(1),
            "林夢華".to_string(),
            18,
            stardom_core::attribute::BaseAttributes::new(60, 55, 70, 80),
        );
        // Set interesting initial personality and image values
        sample.personality.social = 35;
        sample.personality.thinking = -20;
        sample.personality.action = 15;
        sample.personality.stance = -40;
        sample.image.pure = 45;
        sample.image.cool = 30;
        sample.image.mysterious = 20;
        sample.stats.popularity = 10;
        sample.signed_week = 0;
        state.artists.push(sample);

        // Needs the starting artist in place for the opening scripts' conditions.
        state.refresh_gig_board();
        state.queue_week_start_scripts();

        (Self(state), catalogs)
    }

    /// One line per slot describing its save (`None` = empty or unreadable).
    pub fn slot_summaries() -> Vec<Option<String>> {
        (0..SAVE_SLOTS)
            .map(|slot| {
                let g = read_slot(slot).ok()?;
                Some(format!(
                    "第 {} 年 {} 週・{}・藝人 {} 位",
                    g.calendar.year,
                    g.calendar.week,
                    crate::ui::widgets::money(g.company.balance.0),
                    g.artists.len()
                ))
            })
            .collect()
    }

    pub fn save(&self, slot: usize) -> Result<(), String> {
        let path = slot_path(slot);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        stardom_core::save::save_to_file(&self.0, &path).map_err(|e| format!("{e:?}"))
    }

    /// Load a saved game; training and job catalogs are re-read from `data/`.
    pub fn load(slot: usize) -> Result<(Self, GameCatalogs), String> {
        Ok((Self(read_slot(slot)?), data_loading::load_catalogs()))
    }

    pub fn command(&mut self, cmd: GameCommand) {
        self.0.process_command(cmd);
    }
}
