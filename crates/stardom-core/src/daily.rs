//! Day-by-day resolution of a week's activity, for the "this week" presentation.
//!
//! Training and part-time jobs roll each of the 7 days: a great day yields
//! extra, a failed day yields nothing and adds stress. What the presentation
//! shows is exactly what is applied. Other activities log flavour days.

use serde::{Deserialize, Serialize};

use crate::artist::Artist;
use crate::gig::{GigCategory, GigOutcome};
use crate::job::JobDef;
use crate::training::{SkillTarget, TrainingDef};
use crate::types::{Activity, ArtistId, JobId, TripId};

pub const DAYS_PER_WEEK: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DayResult {
    Great,
    Good,
    Fail,
    /// No roll (rest, travel, a gig day in progress…).
    Plain,
}

impl DayResult {
    /// Share of a day's nominal gain.
    fn factor(self) -> f64 {
        match self {
            Self::Great => 1.5,
            Self::Good | Self::Plain => 1.0,
            Self::Fail => 0.0,
        }
    }
}

/// One number that changed on a day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Delta {
    Skill(SkillTarget, i32),
    Stress(i32),
    Money(i64),
    Recognition(i64),
    Popularity(i32),
    Reputation(i32),
    Confidence(i32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayLog {
    pub result: DayResult,
    pub deltas: Vec<Delta>,
}

/// What kind of scene the presentation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeekKind {
    Training(SkillTarget),
    Job(JobId),
    Gig(GigCategory),
    PhotoShoot,
    Trip(TripId),
    Rest,
    Missing,
    Idle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtistWeek {
    pub artist: ArtistId,
    pub kind: WeekKind,
    /// Activity name (training course, job, gig…).
    pub title: String,
    pub days: Vec<DayLog>,
    /// Set on the week a gig finishes.
    #[serde(default)]
    pub gig_outcome: Option<GigOutcome>,
    /// Scene override from the data (jobs), else the show picks by `kind`.
    #[serde(default)]
    pub scene: Option<String>,
}

impl ArtistWeek {
    pub fn plain(artist: ArtistId, kind: WeekKind, title: &str) -> Self {
        Self {
            artist,
            kind,
            title: title.to_string(),
            days: (0..DAYS_PER_WEEK)
                .map(|_| DayLog {
                    result: DayResult::Plain,
                    deltas: vec![],
                })
                .collect(),
            gig_outcome: None,
            scene: None,
        }
    }
}

/// Roll the week's days. Stress and stamina raise the failure odds,
/// confidence raises the odds of a great day. `roll = false` makes every day
/// a plain success (tests, deterministic simulation).
pub fn roll_days(artist: &Artist, roll: bool) -> [DayResult; DAYS_PER_WEEK] {
    if !roll {
        return [DayResult::Good; DAYS_PER_WEEK];
    }
    let (fail, great) = day_odds(artist);
    use rand::Rng;
    let mut rng = rand::rng();
    std::array::from_fn(|_| {
        let r: f64 = rng.random();
        if r < fail {
            DayResult::Fail
        } else if r < fail + great {
            DayResult::Great
        } else {
            DayResult::Good
        }
    })
}

/// (fail chance, great chance) for one day.
pub fn day_odds(artist: &Artist) -> (f64, f64) {
    let stress = artist.stats.stress as f64;
    let stamina = artist.base_attributes.stamina as f64;
    let confidence = artist.traits.confidence as f64;
    let fail =
        (0.10 + (stress - 40.0).max(0.0) / 100.0 - (stamina - 50.0) / 250.0).clamp(0.03, 0.6);
    let great = (0.15 + (confidence - 50.0) / 200.0).clamp(0.05, 0.35);
    (fail, great)
}

/// Spread `total` over the days, scaled by each day's result. Rounds on the
/// running sum, so plain days add up to exactly `total`.
fn spread(total: i64, days: &[DayResult]) -> Vec<i64> {
    let per_day = total as f64 / days.len() as f64;
    let mut acc = 0.0;
    let mut given = 0;
    days.iter()
        .map(|d| {
            acc += per_day * d.factor();
            let now = acc.round() as i64;
            let today = now - given;
            given = now;
            today
        })
        .collect()
}

/// Extra stress from each failed day.
const FAIL_STRESS: i32 = 2;

/// Apply a week of training day by day. Returns (cost, day logs).
pub fn train_week(
    artist: &mut Artist,
    training: &TrainingDef,
    days: &[DayResult; DAYS_PER_WEEK],
) -> (i64, Vec<DayLog>) {
    let current = artist.skills.get(training.skill);
    let tier = training.best_tier_index(current);
    let effect = training.calculate_effect(tier, &artist.base_attributes, artist.stats.stress);
    let gains = spread(effect.skill_gain as i64, days);
    let stress = spread(
        effect.stress_increase as i64,
        &[DayResult::Good; DAYS_PER_WEEK],
    );
    let mut logs = Vec::with_capacity(DAYS_PER_WEEK);
    for (i, day) in days.iter().enumerate() {
        let gain = gains[i] as i32;
        let st = stress[i] as i32
            + if *day == DayResult::Fail {
                FAIL_STRESS
            } else {
                0
            };
        artist.skills.apply_gain(training.skill, gain);
        artist.stats.stress = (artist.stats.stress + st).clamp(0, 100);
        let mut deltas = vec![];
        if gain != 0 {
            deltas.push(Delta::Skill(training.skill, gain));
        }
        if st != 0 {
            deltas.push(Delta::Stress(st));
        }
        logs.push(DayLog {
            result: *day,
            deltas,
        });
    }
    artist.current_activity = Activity::Training;
    (effect.cost, logs)
}

/// Apply a week of a part-time job day by day. Returns (pay, day logs).
pub fn job_week(
    artist: &mut Artist,
    job: &JobDef,
    days: &[DayResult; DAYS_PER_WEEK],
) -> (i64, Vec<DayLog>) {
    let effect = job.calculate_effect();
    let pay = spread(effect.pay, days);
    let recognition = spread(effect.recognition_gain, days);
    let gains: Vec<(SkillTarget, Vec<i64>)> = effect
        .skill_gains
        .iter()
        .map(|(s, g)| (*s, spread(*g as i64, days)))
        .collect();
    let stress = spread(
        effect.stress_change as i64,
        &[DayResult::Good; DAYS_PER_WEEK],
    );
    let mut logs = Vec::with_capacity(DAYS_PER_WEEK);
    for (i, day) in days.iter().enumerate() {
        let mut deltas = vec![];
        for (skill, per_day) in &gains {
            let g = per_day[i] as i32;
            if g != 0 {
                artist.skills.apply_gain(*skill, g);
                deltas.push(Delta::Skill(*skill, g));
            }
        }
        if recognition[i] != 0 {
            artist.stats.add_recognition(recognition[i]);
            deltas.push(Delta::Recognition(recognition[i]));
        }
        let st = stress[i] as i32
            + if *day == DayResult::Fail {
                FAIL_STRESS
            } else {
                0
            };
        if st != 0 {
            artist.stats.stress = (artist.stats.stress + st).clamp(0, 100);
            deltas.push(Delta::Stress(st));
        }
        if pay[i] != 0 {
            deltas.push(Delta::Money(pay[i]));
        }
        logs.push(DayLog {
            result: *day,
            deltas,
        });
    }
    // Losses (e.g. a job that wears a skill down) apply once.
    for (target, loss) in &effect.skill_losses {
        artist.skills.apply_loss(*target, *loss);
    }
    artist.current_activity = Activity::PartTimeJob;
    (pay.iter().sum(), logs)
}

/// Rest/travel style week: one total stress change spread over plain days.
pub fn calm_week(artist: ArtistId, kind: WeekKind, title: &str, stress_change: i32) -> ArtistWeek {
    let mut week = ArtistWeek::plain(artist, kind, title);
    let per_day = spread(stress_change as i64, &[DayResult::Plain; DAYS_PER_WEEK]);
    for (day, d) in week.days.iter_mut().zip(per_day) {
        if d != 0 {
            day.deltas.push(Delta::Stress(d as i32));
        }
    }
    week
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::BaseAttributes;
    use crate::training::{PrimaryAttribute, TrainingTier};
    use crate::types::TrainingId;

    fn artist() -> Artist {
        Artist::new(ArtistId(1), "A".into(), 20, BaseAttributes::default())
    }

    fn vocal() -> TrainingDef {
        TrainingDef {
            id: TrainingId(1),
            name: "Vocal".into(),
            skill: SkillTarget::Vocal,
            tiers: vec![TrainingTier {
                cost: 7000,
                base_gain: 70,
                stress_increase: 7,
                unlock_threshold: 0,
            }],
            primary_attribute: PrimaryAttribute::Charm,
            secondary_attribute: None,
        }
    }

    #[test]
    fn training_week_sums_daily_gains() {
        let mut a = artist();
        let days = [
            DayResult::Great,
            DayResult::Good,
            DayResult::Fail,
            DayResult::Good,
            DayResult::Good,
            DayResult::Good,
            DayResult::Good,
        ];
        let (cost, logs) = train_week(&mut a, &vocal(), &days);
        assert_eq!(cost, 7000);
        assert_eq!(logs.len(), 7);
        // 70/7 = 10 per day: great 15, fail 0, five good days 50.
        assert_eq!(a.skills.vocal, 65);
        let shown: i32 = logs
            .iter()
            .flat_map(|l| &l.deltas)
            .map(|d| match d {
                Delta::Skill(_, g) => *g,
                _ => 0,
            })
            .sum();
        assert_eq!(shown, a.skills.vocal);
        // 7 base stress + 2 for the failed day.
        assert_eq!(a.stats.stress, 9);
        assert_eq!(logs[2].deltas, vec![Delta::Stress(3)]);
    }

    #[test]
    fn stress_raises_failure_odds() {
        let mut a = artist();
        let (calm_fail, _) = day_odds(&a);
        a.stats.stress = 90;
        let (tense_fail, _) = day_odds(&a);
        assert!(tense_fail > calm_fail + 0.3);
    }

    #[test]
    fn no_roll_means_all_good_days() {
        assert_eq!(roll_days(&artist(), false), [DayResult::Good; 7]);
    }
}
