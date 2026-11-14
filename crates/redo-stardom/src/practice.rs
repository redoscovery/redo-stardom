//! Mini-game practice: `REDO_STARDOM_MINIGAME=<games> cargo run -p redo-stardom`
//! skips the menu and plays the named mini-games over and over, without
//! touching any save. `<games>` is `all` or slugs separated by commas
//! (`rhythm,press`, see `MiniGameKind::slug`). Optional:
//! `REDO_STARDOM_EASE` (0..=1, the artist's skill; default 0.5) and
//! `REDO_STARDOM_ARTIST` (whose action sheet to use; default 林夢華).

use bevy::prelude::*;
use stardom_core::minigame::MiniGameKind;
use stardom_core::types::ArtistId;

use crate::game_bridge::GameWorld;
use crate::states::AppState;
use crate::ui::minigame::{MiniGameRun, Stage};

pub struct PracticePlugin;

#[derive(Resource)]
struct Practice(Vec<Stage>);

impl Plugin for PracticePlugin {
    fn build(&self, app: &mut App) {
        let Ok(games) = std::env::var("REDO_STARDOM_MINIGAME") else {
            return;
        };
        let ease = std::env::var("REDO_STARDOM_EASE")
            .ok()
            .and_then(|e| e.parse::<f64>().ok())
            .unwrap_or(0.5)
            .clamp(0.0, 1.0);
        let artist = std::env::var("REDO_STARDOM_ARTIST").unwrap_or_else(|_| "林夢華".into());
        let stages = stages(&games, &artist, ease);
        if stages.is_empty() {
            let slugs: Vec<_> = MiniGameKind::ALL.iter().map(|k| k.slug()).collect();
            eprintln!(
                "REDO_STARDOM_MINIGAME: no game in {games:?}; use all or {}",
                slugs.join(",")
            );
            return;
        }
        app.insert_resource(Practice(stages))
            .add_systems(Update, start.run_if(resource_exists::<Practice>));
    }
}

/// The stages for `games` (`all` or comma-separated slugs; unknown ones skipped).
fn stages(games: &str, artist: &str, ease: f64) -> Vec<Stage> {
    let kinds: Vec<MiniGameKind> = if games.trim() == "all" {
        MiniGameKind::ALL.to_vec()
    } else {
        games
            .split(',')
            .filter_map(|s| MiniGameKind::from_slug(s.trim()))
            .collect()
    };
    kinds
        .into_iter()
        .map(|kind| Stage {
            artist: ArtistId(0),
            name: artist.to_string(),
            real_name: artist.to_string(),
            gig: "小遊戲練習".to_string(),
            kind,
            ease,
        })
        .collect()
}

/// Start a throwaway game with no scripts queued, and the practice run on top.
fn start(mut commands: Commands, practice: Res<Practice>, mut next: ResMut<NextState<AppState>>) {
    let (mut world, catalogs) = GameWorld::new_game();
    world.0.script_queue.clear();
    commands.insert_resource(world);
    commands.insert_resource(catalogs);
    if let Some(run) = MiniGameRun::practice(practice.0.clone()) {
        commands.insert_resource(run);
    }
    commands.remove_resource::<Practice>();
    next.set(AppState::InGame);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_picked_by_slug_or_all() {
        assert_eq!(stages("all", "林夢華", 0.5).len(), MiniGameKind::ALL.len());
        let picked = stages("press, rhythm,nope", "田中雪", 1.0);
        let kinds: Vec<_> = picked.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, vec![MiniGameKind::Press, MiniGameKind::Rhythm]);
        assert_eq!(picked[0].real_name, "田中雪");
        assert!(stages("nope", "林夢華", 0.5).is_empty());
    }
}
