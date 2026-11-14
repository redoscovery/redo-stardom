//! Dev-only screenshot tour.
//!
//! Run with `REDO_STARDOM_SHOTS=<dir> cargo run -p redo-stardom` and the app
//! walks through every main screen, saves a PNG of each into `<dir>`, then exits.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy_egui::EguiContexts;

use stardom_core::game::GameCommand;
use stardom_core::minigame::{MiniGame, MiniGameKind};

use crate::data_loading::GameCatalogs;
use crate::game_bridge::GameWorld;
use crate::scene::CurrentScene;
use crate::states::AppState;
use crate::ui::advance::execute_week;
use crate::ui::avg::{Dialogue, LocationPanel};
use crate::ui::ceremony::CeremonyClock;
use crate::ui::ending::EndingCard;
use crate::ui::minigame::{MiniGameRun, Stage};
use crate::ui::office::OfficeWindow;
use crate::ui::week_plan::{PlannedActivity, WeekPlan};
use crate::ui::week_report::WeekReport;
use crate::ui::week_show::WeekShow;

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

fn kind_slug(kind: MiniGameKind) -> &'static str {
    match kind {
        MiniGameKind::Rhythm => "rhythm",
        MiniGameKind::Buzzer => "buzzer",
        MiniGameKind::Pose => "pose",
        MiniGameKind::Mark => "mark",
        MiniGameKind::Autograph => "autograph",
        MiniGameKind::Press => "press",
        MiniGameKind::Dodge => "dodge",
        MiniGameKind::Dash => "dash",
    }
}

/// A made-up finishing gig for the first artist.
fn demo_stage(game: &Option<ResMut<GameWorld>>, kind: MiniGameKind) -> Stage {
    let artist = game.as_ref().and_then(|g| g.0.artists.first());
    Stage {
        artist: artist.map_or(stardom_core::types::ArtistId(0), |a| a.id),
        name: artist.map_or_else(String::new, |a| a.name.clone()),
        real_name: artist.map_or_else(String::new, |a| a.real_name().to_string()),
        gig: "綜藝節目通告".to_string(),
        kind,
        ease: 0.5,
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
    mut ending: ResMut<EndingCard>,
    mut clock: ResMut<CeremonyClock>,
    catalogs: Option<Res<GameCatalogs>>,
    mut contexts: EguiContexts,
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
                    .as_ref()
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
        19 => {
            // An award night our artist wins, already at the reveal.
            if let Some(g) = game.as_deref_mut() {
                g.0.active_crises.clear();
                let name = g.0.artists[0].name.clone();
                g.0.pending_ceremonies.push(stardom_core::game::Ceremony {
                    award: "年度最佳音樂獎".to_string(),
                    nominees: vec![(name.clone(), 4210)],
                    rival: "天后 江雨晴".to_string(),
                    rival_score: 4000,
                    winner: Some(name),
                });
            }
            clock.skip = true;
        }
        20 => shot(&mut commands, &dir, "11-ceremony"),
        21 => {
            // Jump to the end of the goal period with one award won.
            if let Some(g) = game.as_deref_mut() {
                g.command(GameCommand::DismissCeremony);
                g.0.awards_won
                    .push((g.0.artists[0].id, stardom_core::types::AwardId(1)));
                g.0.phase = stardom_core::game::GamePhase::PostEnding;
                g.0.queue_ending_script();
            }
            dialogue.reset();
        }
        22 => shot(&mut commands, &dir, "12-ending-script"),
        23 => {
            // Finish the ending itself; the artist's epilogue follows.
            if let Some(g) = game.as_deref_mut()
                && let Some(&id) = g.0.script_queue.first()
            {
                if let Some(s) = g.0.script_catalog.iter().find(|s| s.id == id) {
                    ending.hold(&s.name);
                }
                g.command(GameCommand::FinishScript { script_id: id });
            }
            dialogue.reset();
        }
        24 => shot(&mut commands, &dir, "13-epilogue"),
        25 => {
            if let Some(g) = game.as_deref_mut() {
                finish_scripts(g);
            }
            ending.release();
        }
        26 => shot(&mut commands, &dir, "14-ending-card"),
        27 => {
            // A bigger office with everyone signed, to check seats and poses.
            *ending = EndingCard::default();
            if let Some(g) = game.as_deref_mut() {
                g.0.company.office_tier = stardom_core::company::OfficeTier::Premium;
                g.0.company.max_artists = 5;
                while !g.0.prospects.is_empty() && g.0.artists.len() < 5 {
                    let before = g.0.artists.len();
                    g.command(GameCommand::SignArtist {
                        prospect_index: 0,
                        commission_adjustment: 0,
                        stage_name: None,
                    });
                    if g.0.artists.len() == before {
                        break;
                    }
                }
                finish_scripts(g);
                plan.assign(1, PlannedActivity::Rest);
                if let Some(t) = catalogs.as_ref().and_then(|c| c.training.first().cloned()) {
                    plan.assign(2, PlannedActivity::Training(t));
                }
                if let Some(a) = g.0.artists.get_mut(3) {
                    a.stats.stress = 80;
                }
            }
        }
        28 => shot(&mut commands, &dir, "15-office-premium"),
        29 => {
            // A random event with a picture, cast on the first artist.
            if let Some(g) = game.as_deref_mut() {
                finish_scripts(g);
                let id = stardom_core::narrative::ScriptId(702);
                let artist = g.0.artists[0].id;
                g.0.script_queue.push(id);
                g.0.script_cast.push((id, artist));
            }
            dialogue.reset();
        }
        30 => shot(&mut commands, &dir, "16-event-cg"),
        31 => {
            // A full week played day by day: training, a job and a rest.
            dialogue.reset();
            *scene = CurrentScene::Office;
            if let Some(g) = game.as_mut() {
                finish_scripts(g);
                g.0.phase = stardom_core::game::GamePhase::MainGame;
                plan.clear();
                if let Some(c) = catalogs.as_ref() {
                    for (i, t) in c.training.iter().take(3).enumerate() {
                        plan.assign(i, PlannedActivity::Training(t.clone()));
                    }
                    if let Some(j) = c.jobs.first() {
                        plan.assign(3, PlannedActivity::Job(j.clone()));
                    }
                }
                plan.assign(4, PlannedActivity::Rest);
                let report = execute_week(g, &plan);
                plan.clear();
                if let Some(mut show) = WeekShow::from_game(
                    &g.0,
                    "第一年 第一週 行程".into(),
                    crate::prefs::WeekShowMode::AllAtOnce,
                ) {
                    show.skip_to_day(1.0);
                    commands.insert_resource(show);
                }
                commands.insert_resource(report);
            }
        }
        32 => shot(&mut commands, &dir, "17-week-show"),
        33 => {
            // The same week played one artist at a time (the default).
            commands.remove_resource::<WeekShow>();
            if let Some(g) = game.as_deref()
                && let Some(mut show) = WeekShow::from_game(
                    &g.0,
                    "第一年 第一週 行程".into(),
                    crate::prefs::WeekShowMode::OneByOne,
                )
            {
                show.skip_to_day(1.0);
                commands.insert_resource(show);
            }
        }
        34 => shot(&mut commands, &dir, "18-week-show-single"),
        35 => {
            // A contract that ran out: the renewal talk.
            commands.remove_resource::<WeekShow>();
            commands.remove_resource::<WeekReport>();
            if let Some(g) = game.as_mut() {
                g.0.active_crises.clear();
                g.0.pending_ceremonies.clear();
                if let Some(a) = g.0.artists.first_mut() {
                    a.stats.recognition = 2_500;
                    a.commission_rate = 0.30;
                    let id = a.id;
                    g.0.pending_renewals.push(id);
                }
            }
        }
        36 => shot(&mut commands, &dir, "19-renewal"),
        37 => {
            // Signing a prospect: the stage-name box.
            if let Some(g) = game.as_mut() {
                g.0.pending_renewals.clear();
                g.0.company.max_artists = 8;
                let found = g.0.prospects.first().map(|p| {
                    (
                        p.location.clone(),
                        p.definition.id,
                        p.definition.name.clone(),
                    )
                });
                if let Some((slug, id, name)) = found {
                    *scene = CurrentScene::Map;
                    g.command(GameCommand::LeaveLocation);
                    visit(g, &mut scene, &slug, Some(&slug));
                    finish_scripts(g);
                    dialogue.reset();
                    dialogue.panel = LocationPanel::Recruit;
                    if let Ok(ctx) = contexts.ctx_mut() {
                        crate::ui::panels::start_naming(ctx, id, &name);
                    }
                }
            }
        }
        38 => shot(&mut commands, &dir, "20-stage-name"),
        39 => {
            // A gig wrapping up: its mini-game, from the title card on.
            if let Some(g) = game.as_mut() {
                g.command(GameCommand::LeaveLocation);
            }
            *scene = CurrentScene::Office;
            dialogue.reset();
            if let Some(run) = MiniGameRun::new(vec![demo_stage(&game, MiniGameKind::Rhythm)]) {
                commands.insert_resource(run);
            }
        }
        40 => shot(&mut commands, &dir, "21-minigame-intro"),
        41..=56 => {
            // Every game mid-play: odd steps set it up, even steps capture.
            let n = (tour.step - 41) / 2;
            let kind = MiniGameKind::ALL[n];
            if tour.step % 2 == 1 {
                let mut mg = MiniGame::new(kind, 7, 0.5);
                match &mut mg {
                    MiniGame::Rhythm(r) => {
                        r.update(3.0);
                        let first = r.notes[0].arrow;
                        r.time = r.notes[0].time;
                        r.press(first);
                    }
                    MiniGame::Buzzer(b) => {
                        b.results.push(Some(0.31));
                        b.time = b.lit_at + 0.05;
                    }
                    MiniGame::Pose(p) => {
                        p.time = 3.0;
                        p.entered = 1;
                    }
                    MiniGame::Mark(m) => m.results.push((m.mark, 1.0)),
                    MiniGame::Autograph(a) => {
                        for _ in 0..20 {
                            a.press();
                        }
                    }
                    MiniGame::Press(_) => {}
                    MiniGame::Dodge(d) => d.update(d.flashes[0].time - 0.3),
                    MiniGame::Dash(d) => d.update(d.approach * 0.5),
                }
                let stage = demo_stage(&game, kind);
                commands.insert_resource(MiniGameRun::playing(stage, mg, false));
            } else {
                shot(
                    &mut commands,
                    &dir,
                    &format!("{}-minigame-{}", 22 + n, kind_slug(kind)),
                );
            }
        }
        57 => {
            let mut mg = MiniGame::new(MiniGameKind::Mark, 7, 0.5);
            if let MiniGame::Mark(m) = &mut mg {
                for _ in 0..3 {
                    m.results.push((m.mark, 0.9));
                }
            }
            let stage = demo_stage(&game, MiniGameKind::Mark);
            commands.insert_resource(MiniGameRun::playing(stage, mg, true));
        }
        58 => shot(&mut commands, &dir, "30-minigame-result"),
        _ => {
            exit.write(AppExit::Success);
        }
    }
    tour.step += 1;
}
