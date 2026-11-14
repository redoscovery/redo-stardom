use bevy::prelude::*;
use stardom_core::game::GameState;
use stardom_core::job::JobDef;
use stardom_core::leisure::{PhotoShootDef, TripDef};
use stardom_core::narrative::ScriptDef;
use stardom_core::training::TrainingDef;

/// Catalogs that live outside GameState (their defs are passed inline via GameCommand).
#[derive(Resource, Default)]
pub struct GameCatalogs {
    pub training: Vec<TrainingDef>,
    pub jobs: Vec<JobDef>,
    pub photo_shoots: Vec<PhotoShootDef>,
    pub trips: Vec<TripDef>,
}

fn try_load<T: serde::de::DeserializeOwned>(path: &str) -> Vec<T> {
    match std::fs::read_to_string(path) {
        Ok(data) => ron::from_str(&data).unwrap_or_else(|e| {
            eprintln!("Warning: failed to parse {}: {}", path, e);
            vec![]
        }),
        Err(_) => {
            eprintln!("Warning: could not read {}", path);
            vec![]
        }
    }
}

/// Load every `*.ron` in `dir` (each a `Vec<ScriptDef>`), in file-name order.
fn load_scripts(dir: &str) -> Vec<ScriptDef> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("Warning: could not read {}", dir);
        return vec![];
    };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ron"))
        .collect();
    paths.sort();
    paths
        .iter()
        .flat_map(|p| try_load::<ScriptDef>(&p.to_string_lossy()))
        .collect()
}

/// Load catalog data from RON files into GameState fields.
pub fn load_game_data(game: &mut GameState) {
    game.gig_catalog = try_load("data/gigs/default_gigs.ron");
    game.office_upgrades = try_load("data/offices/default_offices.ron");
    game.outfit_catalog = try_load("data/outfits/default_outfits.ron");
    game.prospects = try_load("data/artists/default_prospects.ron");
    game.crisis_catalog = try_load("data/crises/default_crises.ron");
    game.award_defs = try_load("data/awards/default_awards.ron");
    game.location_catalog = try_load("data/locations/default_locations.ron");
    game.script_catalog = load_scripts("data/scripts");
}

/// Load training and job catalogs that are stored as a separate Bevy resource.
pub fn load_catalogs() -> GameCatalogs {
    GameCatalogs {
        training: try_load("data/training/default_training.ron"),
        jobs: try_load("data/jobs/default_jobs.ron"),
        photo_shoots: try_load("data/photoshoots/default_photoshoots.ron"),
        trips: try_load("data/trips/default_trips.ron"),
    }
}
