//! Dev-only screenshot tour.
//!
//! Run with `REDO_STARDOM_SHOTS=<dir> cargo run -p redo-stardom` and the app
//! walks through every main screen, saves a PNG of each into `<dir>`, then exits.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use stardom_core::game::GameCommand;

use crate::data_loading::GameCatalogs;
use crate::game_bridge::GameWorld;
use crate::scene::CurrentScene;
use crate::states::AppState;
use crate::ui::advance::execute_week;
use crate::ui::avg::{Dialogue, LocationPanel};
use crate::ui::office::OfficeWindow;
use crate::ui::week_plan::{PlannedActivity, WeekPlan};
use crate::ui::week_report::WeekReport;

pub struct DevCapturePlugin;

impl Plugin for DevCapturePlugin {
    fn build(&self, app: &mut App) {
        if let Ok(dir) = std::env::var("REDO_STARDOM_SHOTS") {
            std::fs::create_dir_all(&dir).ok();
            app.insert_resource(Tour {
                dir,
                frame: 0,
                step: 0,
            })
            .add_systems(Update, tour);
        }
    }
}

#[derive(Resource)]
struct Tour {
    dir: String,
    frame: u32,
    step: usize,
}

/// Frames to wait after setting up a screen before capturing it.
const SETTLE: u32 = 40;

/// Skip every queued story script.
fn finish_scripts(game: &mut GameWorld) {
    while let Some(&script_id) = game.0.script_queue.first() {
        game.command(GameCommand::FinishScript { script_id });
    }
}

/// Go to a location by slug (on a day someone is there, if `meet` is given).
fn visit(game: &mut GameWorld, scene: &mut CurrentScene, slug: &str, meet: Option<&str>) {
    if let Some(day) = meet.and_then(|m| game.0.prospects.iter().find(|p| p.location == m)) {
        game.0.calendar.day = day.available_day;
    }
    if let Some(id) = game
        .0
        .location_catalog
        .iter()
        .find(|l| l.slug == slug)
        .map(|l| l.id)
    {
        game.command(GameCommand::VisitLocation { location: id });
        *scene = CurrentScene::Location(id);
    }
}

#[allow(clippy::too_many_arguments)]
fn tour(
    mut tour: ResMut<Tour>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
    game: Option<ResMut<GameWorld>>,
    mut scene: ResMut<CurrentScene>,
    mut window: ResMut<OfficeWindow>,
    mut dialogue: ResMut<Dialogue>,
    mut plan: ResMut<WeekPlan>,
    catalogs: Option<Res<GameCatalogs>>,
    mut exit: MessageWriter<AppExit>,
) {
    tour.frame += 1;
    if tour.frame < SETTLE {
        return;
    }
    tour.frame = 0;

    let shot = |commands: &mut Commands, dir: &str, name: &str| {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{dir}/{name}.png")));
    };
    let dir = tour.dir.clone();
    let mut game = game;

    match tour.step {
        0 => shot(&mut commands, &dir, "01-main-menu"),
        1 => {
            let (world, catalogs) = GameWorld::new_game();
            commands.insert_resource(world);
            commands.insert_resource(catalogs);
            next_state.set(AppState::InGame);
        }
        2 => shot(&mut commands, &dir, "02-opening-script"),
        3 => {
            if let Some(g) = game.as_deref_mut() {
                finish_scripts(g);
            }
            dialogue.reset();
        }
        4 => shot(&mut commands, &dir, "03-office"),
        5 => *window = OfficeWindow::Artist(0),
        6 => shot(&mut commands, &dir, "04-artist"),
        7 => {
            *window = OfficeWindow::None;
            *scene = CurrentScene::Map;
        }
        8 => shot(&mut commands, &dir, "05-map"),
        9 => {
            if let Some(g) = game.as_deref_mut() {
                visit(g, &mut scene, "cafe", Some("cafe"));
            }
        }
        10 => shot(&mut commands, &dir, "06-location-script"),
        11 => {
            if let Some(g) = game.as_deref_mut() {
                finish_scripts(g);
            }
            dialogue.reset();
        }
        12 => shot(&mut commands, &dir, "07-location-menu"),
        13 => {
            if let Some(g) = game.as_deref_mut() {
                g.command(GameCommand::LeaveLocation);
                visit(g, &mut scene, "tv-station", None);
                finish_scripts(g);
            }
            dialogue.reset();
            dialogue.panel = LocationPanel::Gigs;
        }
        14 => shot(&mut commands, &dir, "08-gigs"),
        15 => {
            // Back at the office: plan a week of training and settle it.
            dialogue.reset();
            *scene = CurrentScene::Office;
            if let Some(g) = game.as_mut() {
                g.command(GameCommand::LeaveLocation);
                let activity = catalogs
                    .and_then(|c| c.training.first().cloned())
                    .map(PlannedActivity::Training)
                    .unwrap_or(PlannedActivity::Rest);
                plan.assign(0, activity);
                let report = execute_week(g, &plan);
                plan.clear();
                commands.insert_resource(report);
            }
        }
        16 => shot(&mut commands, &dir, "09-week-report"),
        17 => {
            commands.remove_resource::<WeekReport>();
            if let Some(g) = game.as_deref_mut() {
                finish_scripts(g);
                if let Some(crisis) = g.0.crisis_catalog.first().cloned() {
                    g.0.active_crises.push((0, crisis));
                }
            }
        }
        18 => shot(&mut commands, &dir, "10-crisis"),
        _ => {
            exit.write(AppExit::Success);
        }
    }
    tour.step += 1;
}
