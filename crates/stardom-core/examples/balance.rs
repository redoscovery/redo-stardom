//! Balance simulation: plays the 3-year goal period with simple scripted
//! strategies and prints economy / progression statistics.
//!
//! Run from the repo root (data is read from `data/`):
//! `cargo run -p stardom-core --example balance --release [runs]`

use std::collections::BTreeMap;

use stardom_core::artist::Artist;
use stardom_core::attribute::BaseAttributes;
use stardom_core::config::Settings;
use stardom_core::game::{GameCommand, GamePhase, GameState};
use stardom_core::gig::{GigDef, GigOutcome};
use stardom_core::job::JobDef;
use stardom_core::stats::RecognitionTier;
use stardom_core::training::TrainingDef;
use stardom_core::types::ArtistId;

fn load<T: serde::de::DeserializeOwned>(path: &str) -> Vec<T> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    ron::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

struct Catalogs {
    training: Vec<TrainingDef>,
    jobs: Vec<JobDef>,
}

/// Same starting state as the app's "new game" (scripts left out).
fn new_game() -> GameState {
    let settings = std::fs::read_to_string("config/settings.toml")
        .ok()
        .and_then(|s| Settings::load_from_str(&s).ok())
        .unwrap_or_default();
    let mut g = GameState::new(settings);
    g.gig_catalog = load("data/gigs/default_gigs.ron");
    g.office_upgrades = load("data/offices/default_offices.ron");
    g.outfit_catalog = load("data/outfits/default_outfits.ron");
    g.prospects = load("data/artists/default_prospects.ron");
    g.crisis_catalog = load("data/crises/default_crises.ron");
    g.award_defs = load("data/awards/default_awards.ron");
    g.location_catalog = load("data/locations/default_locations.ron");
    let mut a = Artist::new(
        ArtistId(1),
        "林夢華".into(),
        18,
        BaseAttributes::new(60, 55, 70, 80),
    );
    a.stats.popularity = 10;
    g.artists.push(a);
    g.refresh_gig_board();
    g
}

#[derive(Clone, Copy, PartialEq)]
enum Strategy {
    /// Only training (rest when stressed): how far skills alone get.
    TrainOnly,
    /// Best gig on the board, else the best-paying job.
    GigFirst,
    /// Train until a gig is a likely success, then take it.
    Balanced,
}

#[derive(Default)]
struct Run {
    bankrupt_week: Option<u32>,
    balance: i64,
    min_balance: i64,
    recognition: Vec<i64>,
    tier_week: BTreeMap<String, Vec<u32>>,
    awards: usize,
    outcomes: BTreeMap<&'static str, u32>,
    gigs: u32,
    /// Balance at the end of each year.
    year_end: Vec<i64>,
    /// Money in (+) / out (-) by source.
    flows: BTreeMap<&'static str, i64>,
    /// Each artist's best skill at the end.
    top_skill: Vec<i32>,
}

/// Run a command and book its balance change under `kind`.
fn booked(g: &mut GameState, run: &mut Run, kind: &'static str, cmd: GameCommand) {
    let before = g.company.balance.0;
    g.process_command(cmd);
    *run.flows.entry(kind).or_default() += g.company.balance.0 - before;
}

fn weekly_plan(g: &mut GameState, cat: &Catalogs, strat: Strategy, i: usize, run: &mut Run) {
    let a = &g.artists[i];
    if a.is_locked() {
        return;
    }
    if a.stats.stress >= 60 {
        g.process_command(GameCommand::AssignRest { artist_index: i });
        return;
    }
    let tier = a.stats.recognition_tier();
    // Specialise: each artist sticks to one trainable skill (by roster slot).
    let specialty = cat.training[i % cat.training.len()].skill;
    // Best gig on the board this artist may take, by expected ratio; the
    // balanced manager prefers gigs that use the specialty (award nominations).
    let fits = |x: &GigDef| {
        x.skill_weights
            .first()
            .is_some_and(|(s, _)| *s == specialty)
    };
    let best_gig: Option<(GigDef, f64)> = g
        .gig_board
        .iter()
        .filter_map(|id| g.gig_catalog.iter().find(|x| x.id == *id))
        .filter(|x| x.required_recognition_tier <= tier)
        .map(|x| (x.clone(), g.gig_ratio(i, x)))
        .max_by(|a, b| {
            let value = |(x, r): &(GigDef, f64)| {
                let bonus = if strat == Strategy::Balanced && fits(x) {
                    2.0
                } else {
                    1.0
                };
                x.base_pay as f64 * r.min(1.3) * bonus
            };
            value(a).total_cmp(&value(b))
        });
    let train = || cat.training.get(i % cat.training.len()).cloned();
    let take_gig = match strat {
        Strategy::TrainOnly => None,
        Strategy::GigFirst => best_gig.clone(),
        Strategy::Balanced => best_gig.clone().filter(|(_, r)| *r >= 0.9),
    };
    if let Some((gig, _)) = take_gig {
        run.gigs += 1;
        g.process_command(GameCommand::AssignGig {
            artist_index: i,
            gig,
        });
        return;
    }
    if strat == Strategy::GigFirst {
        let job = cat
            .jobs
            .iter()
            .filter(|j| j.is_available(tier))
            .max_by_key(|j| j.pay)
            .cloned();
        if let Some(job) = job {
            booked(
                g,
                run,
                "打工",
                GameCommand::AssignJob {
                    artist_index: i,
                    job,
                },
            );
            return;
        }
    }
    if let Some(training) = train() {
        booked(
            g,
            run,
            "訓練",
            GameCommand::AssignTraining {
                artist_index: i,
                training,
            },
        );
    }
}

fn simulate(cat: &Catalogs, strat: Strategy, sign_all: bool) -> Run {
    let mut g = new_game();
    let mut run = Run {
        min_balance: i64::MAX,
        ..Default::default()
    };
    if sign_all {
        while !g.prospects.is_empty() && g.artists.len() < g.company.max_artists as usize {
            g.process_command(GameCommand::SignArtist {
                prospect_index: 0,
                commission_adjustment: 0,
                stage_name: None,
            });
        }
    }
    let mut seen_tier: Vec<RecognitionTier> = vec![RecognitionTier::Unknown; g.artists.len()];
    while g.phase == GamePhase::MainGame {
        for i in 0..g.artists.len() {
            weekly_plan(&mut g, cat, strat, i, &mut run);
        }
        let log_len = g.log.len();
        g.process_command(GameCommand::AdvanceWeek);
        if g.calendar.week == 1 {
            run.year_end.push(g.company.balance.0);
        }
        *run.flows.entry("房租").or_default() -= g.settings.base_weekly_upkeep;
        if std::env::var("BALANCE_DEBUG").is_ok() {
            for line in g.log[log_len..].iter().filter(|l| l.starts_with("[獎項]")) {
                eprintln!("w{} {line}", g.calendar.total_weeks_elapsed);
            }
        }
        for line in &g.log[log_len..] {
            if let Some(cut) = line.split("公司抽成 $").nth(1) {
                *run.flows.entry("通告").or_default() += cut.trim().parse::<i64>().unwrap_or(0);
            }
            for o in [
                GigOutcome::Great,
                GigOutcome::Success,
                GigOutcome::Mediocre,
                GigOutcome::Failure,
            ] {
                if line.starts_with(&format!("[通告{}]", o.label())) {
                    *run.outcomes.entry(o.label()).or_default() += 1;
                }
            }
        }
        // Resolve crises with the first choice; skip all scripts.
        // (After game over the core ignores crisis responses.)
        while !g.active_crises.is_empty() && g.phase != GamePhase::GameOver {
            g.process_command(GameCommand::RespondToCrisis {
                crisis_index: 0,
                choice: 0,
            });
        }
        g.script_queue.clear();
        g.pending_ceremonies.clear();
        run.min_balance = run.min_balance.min(g.company.balance.0);
        for (i, a) in g.artists.iter().enumerate() {
            let t = a.stats.recognition_tier();
            if t > seen_tier[i] {
                seen_tier[i] = t;
                run.tier_week
                    .entry(format!("{t:?}"))
                    .or_default()
                    .push(g.calendar.total_weeks_elapsed);
            }
        }
        if g.phase == GamePhase::GameOver {
            run.bankrupt_week = Some(g.calendar.total_weeks_elapsed);
        }
    }
    run.balance = g.company.balance.0;
    run.recognition = g.artists.iter().map(|a| a.stats.recognition).collect();
    run.awards = g.awards_won.len();
    run.top_skill = g
        .artists
        .iter()
        .map(|a| {
            [
                a.skills.vocal,
                a.skills.acting,
                a.skills.dance,
                a.skills.poise,
            ]
            .into_iter()
            .max()
            .unwrap_or(0)
        })
        .collect();
    run
}

fn main() {
    let runs: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    let cat = Catalogs {
        training: load("data/training/default_training.ron"),
        jobs: load("data/jobs/default_jobs.ron"),
    };
    for sign_all in [false, true] {
        for (name, strat) in [
            ("只訓練", Strategy::TrainOnly),
            ("通告優先", Strategy::GigFirst),
            ("訓練+通告", Strategy::Balanced),
        ] {
            let results: Vec<Run> = (0..runs).map(|_| simulate(&cat, strat, sign_all)).collect();
            let n = results.len() as f64;
            let avg = |f: &dyn Fn(&Run) -> f64| results.iter().map(f).sum::<f64>() / n;
            let bankrupt = results.iter().filter(|r| r.bankrupt_week.is_some()).count();
            println!(
                "## {}・{}（{} 局）",
                if sign_all { "滿編" } else { "單人" },
                name,
                runs
            );
            let year = |y: usize| avg(&|r| *r.year_end.get(y).unwrap_or(&r.balance) as f64);
            println!(
                "破產 {}/{}　年底資金 {:.0} / {:.0} / {:.0}　最低資金 {:.0}",
                bankrupt,
                runs,
                year(0),
                year(1),
                year(2),
                avg(&|r| r.min_balance as f64),
            );
            println!(
                "知名度（每人平均）{:.0}　最高 {}　獎項 {:.2}　通告 {:.1} 次",
                avg(&|r| r.recognition.iter().sum::<i64>() as f64 / r.recognition.len() as f64),
                results
                    .iter()
                    .flat_map(|r| r.recognition.iter())
                    .max()
                    .unwrap_or(&0),
                avg(&|r| r.awards as f64),
                avg(&|r| r.gigs as f64),
            );
            let mut outcomes: BTreeMap<&str, u32> = BTreeMap::new();
            let mut tiers: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for r in &results {
                for (k, v) in &r.outcomes {
                    *outcomes.entry(k).or_default() += v;
                }
                for (k, v) in &r.tier_week {
                    tiers.entry(k.clone()).or_default().extend(v);
                }
            }
            println!("通告結果 {outcomes:?}");
            let mut flows: BTreeMap<&str, i64> = BTreeMap::new();
            for r in &results {
                for (k, v) in &r.flows {
                    *flows.entry(k).or_default() += v;
                }
            }
            let flows: Vec<String> = flows
                .iter()
                .map(|(k, v)| format!("{k} {:+.0}", *v as f64 / n))
                .collect();
            println!(
                "三年收支 {}　專長技能平均 {:.0}",
                flows.join("　"),
                avg(&|r| r.top_skill.iter().sum::<i32>() as f64 / r.top_skill.len() as f64)
            );
            for (t, weeks) in &tiers {
                let mean = weeks.iter().sum::<u32>() as f64 / weeks.len() as f64;
                println!("  達到 {t}：{} 人次，平均第 {mean:.0} 週", weeks.len());
            }
            println!();
        }
    }
}
