//! Executes the planned week and builds the week report.

use bevy::prelude::*;
use stardom_core::game::GameCommand;

use crate::game_bridge::GameWorld;

use super::week_plan::{PlannedActivity, WeekPlan};
use super::week_report::{ReportEntry, WeekReport};
use super::week_show::WeekShow;
use crate::prefs::WeekShowMode;

/// Run the planned week and queue its show and report.
pub(crate) fn start_week(
    commands: &mut Commands,
    game: &mut ResMut<GameWorld>,
    plan: &mut WeekPlan,
    mode: WeekShowMode,
) {
    let report = execute_week(game, plan);
    let title = report.title.replace("結算", "行程");
    if let Some(show) = WeekShow::from_game(&game.0, title, mode) {
        commands.insert_resource(show);
    }
    commands.insert_resource(report);
    plan.clear();
}

pub(crate) fn execute_week(game: &mut ResMut<GameWorld>, plan: &WeekPlan) -> WeekReport {
    // Snapshot before executing
    let snapshots: Vec<_> = game
        .0
        .artists
        .iter()
        .map(|a| (a.name.clone(), a.skills, a.stats))
        .collect();
    let balance_before = game.0.company.balance.0;
    let title = format!(
        "第{}年 第{}週 結算",
        game.0.calendar.year, game.0.calendar.week
    );

    // Execute planned activities
    for (idx, activity) in &plan.assignments {
        match activity {
            PlannedActivity::Training(t) => game.command(GameCommand::AssignTraining {
                artist_index: *idx,
                training: t.clone(),
            }),
            PlannedActivity::Job(j) => game.command(GameCommand::AssignJob {
                artist_index: *idx,
                job: j.clone(),
            }),
            PlannedActivity::Gig(g) => game.command(GameCommand::AssignGig {
                artist_index: *idx,
                gig: g.clone(),
            }),
            PlannedActivity::PhotoShoot(s) => game.command(GameCommand::AssignPhotoShoot {
                artist_index: *idx,
                shoot: s.clone(),
            }),
            PlannedActivity::Trip(t) => game.command(GameCommand::AssignTrip {
                artist_index: *idx,
                trip: t.clone(),
            }),
            PlannedActivity::Rest => game.command(GameCommand::AssignRest { artist_index: *idx }),
        }
    }

    // Advance the week
    game.command(GameCommand::AdvanceWeek);

    // Build report by comparing before/after
    let balance_after = game.0.company.balance.0;
    let net = balance_after - balance_before;

    let mut entries = Vec::new();

    for (idx, (name, old_skills, old_stats)) in snapshots.iter().enumerate() {
        if let Some(artist) = game.0.artists.get(idx) {
            let activity_label = plan
                .assignments
                .get(&idx)
                .map(|a| a.label())
                .unwrap_or_else(|| "(通告中)".to_string());

            let mut stat_changes = Vec::new();

            // Skill changes
            let skill_pairs = [
                ("歌藝", old_skills.vocal, artist.skills.vocal),
                ("演技", old_skills.acting, artist.skills.acting),
                ("舞藝", old_skills.dance, artist.skills.dance),
                ("儀態", old_skills.poise, artist.skills.poise),
                ("口才", old_skills.eloquence, artist.skills.eloquence),
                ("創作", old_skills.creativity, artist.skills.creativity),
            ];
            for (skill_name, old, new) in skill_pairs {
                let diff = new - old;
                if diff != 0 {
                    stat_changes.push((skill_name.to_string(), format!("{:+}", diff)));
                }
            }

            // Stat changes
            let stress_diff = artist.stats.stress - old_stats.stress;
            if stress_diff != 0 {
                stat_changes.push(("壓力".to_string(), format!("{:+}", stress_diff)));
            }
            let pop_diff = artist.stats.popularity - old_stats.popularity;
            if pop_diff != 0 {
                stat_changes.push(("人氣".to_string(), format!("{:+}", pop_diff)));
            }
            let rep_diff = artist.stats.reputation - old_stats.reputation;
            if rep_diff != 0 {
                stat_changes.push(("風評".to_string(), format!("{:+}", rep_diff)));
            }
            let rec_diff = artist.stats.recognition - old_stats.recognition;
            if rec_diff != 0 {
                stat_changes.push(("知名度".to_string(), format!("{:+}", rec_diff)));
            }

            entries.push(ReportEntry {
                artist_name: name.clone(),
                stress: artist.stats.stress,
                activity: activity_label,
                stat_changes,
            });
        }
    }

    let total_income = net.max(0);
    let total_expenses = (-net).max(0);

    WeekReport {
        title,
        entries,
        total_income,
        total_expenses,
    }
}
