use crate::artist::Artist;
use crate::award::AwardDef;
use crate::calendar::{self, Calendar, WEEKS_PER_YEAR};
use crate::company::CompanyState;
use crate::config::Settings;
use crate::crisis::{self, CrisisDef};
use crate::daily::{self, ArtistWeek, DayResult, Delta, WeekKind};
use crate::gig::{GigCategory, GigDef, GigOutcome};
use crate::job::JobDef;
use crate::leisure::{self, PhotoShootDef, TripDef};
use crate::location::{LocationDef, LocationId};
use crate::narrative::{ScriptCondition, ScriptDef, ScriptEffect, ScriptId, ScriptTrigger, Stat};
use crate::office::{self, OfficeUpgradeDef};
use crate::outfit::OutfitDef;
use crate::persona::{ImageTag, ImageTags};
use crate::recruitment::{self, ArtistProspect};
use crate::scheduling;
use crate::stats::RecognitionTier;
use crate::training::TrainingDef;
use crate::types::{Activity, ArtistId, AwardId, GigId, Money, OutfitId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamePhase {
    MainGame,
    PostEnding,
    GameOver,
}

#[derive(Debug, Clone)]
pub enum GameCommand {
    AdvanceWeek,
    AssignTraining {
        artist_index: usize,
        training: TrainingDef,
    },
    AssignJob {
        artist_index: usize,
        job: JobDef,
    },
    AssignGig {
        artist_index: usize,
        gig: GigDef,
    },
    AssignRest {
        artist_index: usize,
    },
    AssignPhotoShoot {
        artist_index: usize,
        shoot: PhotoShootDef,
    },
    AssignTrip {
        artist_index: usize,
        trip: TripDef,
    },
    /// Pull out of an accepted gig: pay a penalty and lose some reputation.
    CancelGig {
        artist_index: usize,
    },
    UpgradeOffice,
    DowngradeOffice,
    /// The front ceremony in `pending_ceremonies` has been shown.
    DismissCeremony,
    RespondToCrisis {
        crisis_index: usize,
        choice: usize,
    },
    /// Renew a contract that has run out (`pending_renewals`): either on the
    /// artist's terms (`accept_demand`, lower commission) or on the old terms
    /// (the artist resents it).
    RenewContract {
        artist: ArtistId,
        accept_demand: bool,
    },
    /// Let an artist whose contract ran out leave the agency.
    ReleaseArtist {
        artist: ArtistId,
    },
    PurchaseOutfit {
        outfit_id: OutfitId,
    },
    EquipOutfit {
        artist_index: usize,
        outfit_id: OutfitId,
    },
    SignArtist {
        prospect_index: usize,
        commission_adjustment: i32,
        /// Stage name to debut under; `None` (or the real name) keeps the real name.
        stage_name: Option<String>,
    },
    /// Go to a city-map location; uses up one day. Ignored when no days are left.
    VisitLocation {
        location: LocationId,
    },
    /// Return to the office (costs no day).
    LeaveLocation,
    /// Apply the effects of a dialogue choice.
    ChooseDialogue {
        script_id: ScriptId,
        node_id: u32,
        choice: usize,
    },
    /// Remove the script from the queue and mark it seen.
    FinishScript {
        script_id: ScriptId,
    },
    /// The player's mini-game score (0..=1) for the artist's gig that
    /// finishes at the next AdvanceWeek.
    PerformGig {
        artist: ArtistId,
        kind: crate::minigame::MiniGameKind,
        score: f64,
    },
}

/// Maximum WeekStart scripts queued per week.
const MAX_WEEK_START_SCRIPTS: usize = 2;
/// The agency's share of a gig fee.
pub fn company_cut(pay: i64, commission_rate: f32) -> i64 {
    (pay as f64 * commission_rate as f64).round() as i64
}

/// Penalty for pulling out of an accepted gig: 30% of its base pay.
pub fn gig_cancel_penalty(gig: &GigDef) -> i64 {
    gig.base_pay * 3 / 10
}

/// Maximum gigs per category on the gig board.
const GIGS_PER_CATEGORY: usize = 3;

/// Longest stage name, in characters (fits the name plates and cards).
pub const MAX_STAGE_NAME_CHARS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub calendar: Calendar,
    pub company: CompanyState,
    pub artists: Vec<Artist>,
    pub phase: GamePhase,
    pub settings: Settings,
    #[serde(default)]
    pub pending_gigs: Vec<(usize, GigDef)>,
    #[serde(default)]
    pub office_upgrades: Vec<OfficeUpgradeDef>,
    #[serde(default)]
    pub active_crises: Vec<(usize, CrisisDef)>,
    #[serde(default)]
    pub awards_won: Vec<(ArtistId, AwardId)>,
    #[serde(default)]
    pub completed_gig_categories: Vec<(ArtistId, GigCategory)>,
    #[serde(default)]
    pub outfit_catalog: Vec<OutfitDef>,
    #[serde(default)]
    pub owned_outfits: Vec<OutfitId>,
    #[serde(default)]
    pub prospects: Vec<ArtistProspect>,
    #[serde(default)]
    pub script_catalog: Vec<ScriptDef>,
    #[serde(default)]
    pub gig_catalog: Vec<GigDef>,
    #[serde(default)]
    pub crisis_catalog: Vec<CrisisDef>,
    #[serde(default)]
    pub award_defs: Vec<AwardDef>,
    #[serde(default)]
    pub log: Vec<String>,
    #[serde(default)]
    pub location_catalog: Vec<LocationDef>,
    /// Location the manager is currently in, if any.
    #[serde(default)]
    pub current_visit: Option<LocationId>,
    /// Weekday (1..=7) on which `current_visit` started.
    #[serde(default)]
    pub visit_day: u32,
    /// Gigs currently on offer (refreshed on odd weeks).
    #[serde(default)]
    pub gig_board: Vec<GigId>,
    /// Scripts waiting to be played, in order.
    #[serde(default)]
    pub script_queue: Vec<ScriptId>,
    #[serde(default)]
    pub seen_scripts: Vec<ScriptId>,
    /// (award, year) pairs already held, so each award runs once a year.
    #[serde(default)]
    pub ceremonies_held: Vec<(AwardId, u32)>,
    /// Ceremonies waiting to be presented, oldest first.
    #[serde(default)]
    pub pending_ceremonies: Vec<Ceremony>,
    /// Artist cast as the subject of a queued `any_artist` script.
    #[serde(default)]
    pub script_cast: Vec<(ScriptId, ArtistId)>,
    /// `any_artist` scripts already played, per artist.
    #[serde(default)]
    pub seen_cast: Vec<(ScriptId, ArtistId)>,
    /// Absolute week each script last finished (for cooldowns).
    #[serde(default)]
    pub script_last_seen: Vec<(ScriptId, u32)>,
    /// Day-by-day logs of the activities assigned this week.
    #[serde(default)]
    pub week_log: Vec<ArtistWeek>,
    /// The finished week's logs, in roster order (for the presentation).
    #[serde(default)]
    pub last_week: Vec<ArtistWeek>,
    /// Artists whose contract has run out, waiting for the manager's decision.
    #[serde(default)]
    pub pending_renewals: Vec<ArtistId>,
    /// Mini-games played for gigs finishing at the next AdvanceWeek; gigs
    /// without one auto-resolve. Cleared every week.
    #[serde(default)]
    pub performances: Vec<crate::minigame::Performance>,
}

/// Result of one award night, for the presentation layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ceremony {
    pub award: String,
    /// Nominated artists of ours with their scores, best first.
    pub nominees: Vec<(String, i32)>,
    pub rival: String,
    pub rival_score: i32,
    /// Our winning artist, if any (otherwise the rival won).
    pub winner: Option<String>,
}

impl GameState {
    pub fn new(settings: Settings) -> Self {
        Self {
            calendar: Calendar::new(settings.goal_years),
            company: CompanyState::new(Money(settings.starting_balance), settings.max_artists),
            artists: Vec::new(),
            phase: GamePhase::MainGame,
            settings,
            pending_gigs: Vec::new(),
            office_upgrades: Vec::new(),
            active_crises: Vec::new(),
            awards_won: Vec::new(),
            completed_gig_categories: Vec::new(),
            outfit_catalog: Vec::new(),
            owned_outfits: Vec::new(),
            prospects: Vec::new(),
            script_catalog: Vec::new(),
            gig_catalog: Vec::new(),
            crisis_catalog: Vec::new(),
            award_defs: Vec::new(),
            log: Vec::new(),
            location_catalog: Vec::new(),
            current_visit: None,
            visit_day: 0,
            gig_board: Vec::new(),
            script_queue: Vec::new(),
            seen_scripts: Vec::new(),
            ceremonies_held: Vec::new(),
            pending_ceremonies: Vec::new(),
            script_cast: Vec::new(),
            seen_cast: Vec::new(),
            script_last_seen: Vec::new(),
            week_log: Vec::new(),
            last_week: Vec::new(),
            pending_renewals: Vec::new(),
            performances: Vec::new(),
        }
    }

    fn log(&mut self, msg: String) {
        self.log.push(msg);
    }

    pub fn process_command(&mut self, command: GameCommand) {
        // After game over only the ending dialogue may still run.
        if self.phase == GamePhase::GameOver
            && !matches!(
                command,
                GameCommand::ChooseDialogue { .. }
                    | GameCommand::FinishScript { .. }
                    | GameCommand::DismissCeremony
            )
        {
            return;
        }
        match command {
            GameCommand::AdvanceWeek => self.advance_week(),
            GameCommand::DismissCeremony => {
                if !self.pending_ceremonies.is_empty() {
                    self.pending_ceremonies.remove(0);
                }
            }
            GameCommand::AssignTraining {
                artist_index,
                training,
            } => {
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                {
                    let days = daily::roll_days(artist, self.settings.daily_rolls);
                    let (cost, logs) = daily::train_week(artist, &training, &days);
                    self.company.spend(Money(cost));
                    let id = artist.id;
                    self.week_log.push(ArtistWeek {
                        artist: id,
                        kind: WeekKind::Training(training.skill),
                        title: training.name.clone(),
                        days: logs,
                        gig_outcome: None,
                        scene: None,
                    });
                }
            }
            GameCommand::AssignJob { artist_index, job } => {
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                    && job.is_available(artist.stats.recognition_tier())
                {
                    let days = daily::roll_days(artist, self.settings.daily_rolls);
                    let (pay, logs) = daily::job_week(artist, &job, &days);
                    self.company.earn(Money(pay));
                    let id = artist.id;
                    self.week_log.push(ArtistWeek {
                        artist: id,
                        kind: WeekKind::Job(job.id),
                        title: job.name.clone(),
                        days: logs,
                        gig_outcome: None,
                        scene: job.scene.clone(),
                    });
                }
            }
            GameCommand::AssignGig { artist_index, gig } => {
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                    && artist.stats.recognition_tier() >= gig.required_recognition_tier
                {
                    scheduling::start_gig(artist, &gig);
                    self.gig_board.retain(|id| *id != gig.id);
                    self.pending_gigs.push((artist_index, gig));
                }
            }
            GameCommand::AssignRest { artist_index } => {
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                {
                    let before = artist.stats.stress;
                    scheduling::apply_rest(artist);
                    let week = daily::calm_week(
                        artist.id,
                        WeekKind::Rest,
                        "休息",
                        artist.stats.stress - before,
                    );
                    self.week_log.push(week);
                }
            }
            GameCommand::AssignPhotoShoot {
                artist_index,
                shoot,
            } => {
                let outfit_tags: Vec<ImageTag> = self
                    .artists
                    .get(artist_index)
                    .and_then(|a| a.equipped_outfit)
                    .and_then(|id| self.outfit_catalog.iter().find(|o| o.id == id))
                    .map(|o| {
                        o.image_modifiers
                            .iter()
                            .filter(|(_, d)| *d > 0)
                            .map(|(t, _)| *t)
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                    && artist.stats.recognition_tier() >= shoot.required_recognition_tier
                {
                    let (pop, rec) = (artist.stats.popularity, artist.stats.recognition);
                    leisure::apply_photo_shoot(artist, &shoot, &outfit_tags);
                    artist.current_activity = Activity::PhotoShoot;
                    self.company.spend(Money(shoot.cost));
                    // Fittings first, the shoot itself near the end of the week.
                    let mut week = ArtistWeek::plain(artist.id, WeekKind::PhotoShoot, &shoot.name);
                    week.days[5].deltas = vec![
                        Delta::Popularity(artist.stats.popularity - pop),
                        Delta::Recognition(artist.stats.recognition - rec),
                    ];
                    self.week_log.push(week);
                }
            }
            GameCommand::AssignTrip { artist_index, trip } => {
                if let Some(artist) = self.artists.get_mut(artist_index)
                    && !artist.is_locked()
                    && artist.current_activity == Activity::Idle
                {
                    let before = artist.stats.stress;
                    leisure::apply_trip(artist, &trip);
                    artist.current_activity = Activity::Travel;
                    self.company.spend(Money(trip.cost));
                    let week = daily::calm_week(
                        artist.id,
                        WeekKind::Trip(trip.id),
                        &trip.name,
                        artist.stats.stress - before,
                    );
                    self.week_log.push(week);
                }
            }
            GameCommand::CancelGig { artist_index } => {
                if let Some(pos) = self
                    .pending_gigs
                    .iter()
                    .position(|(i, _)| *i == artist_index)
                {
                    let (_, gig) = self.pending_gigs.remove(pos);
                    let penalty = gig_cancel_penalty(&gig);
                    self.company.spend(Money(penalty));
                    if let Some(artist) = self.artists.get_mut(artist_index) {
                        artist.locked_weeks = 0;
                        artist.current_activity = Activity::Idle;
                        artist.stats.reputation = (artist.stats.reputation - 5).max(-100);
                        let msg = format!(
                            "[取消通告] {} 退出「{}」，違約金 ${}",
                            artist.name, gig.name, penalty
                        );
                        self.log(msg);
                    }
                }
            }
            GameCommand::UpgradeOffice => {
                if let Some(upgrade) =
                    office::next_upgrade(self.company.office_tier, &self.office_upgrades)
                    && office::can_afford(self.company.balance, upgrade)
                {
                    let cost = upgrade.cost;
                    let tier = upgrade.tier;
                    self.company.spend(cost);
                    self.company.office_tier = tier;
                    self.sync_max_artists();
                }
            }
            GameCommand::DowngradeOffice => {
                let refund =
                    office::downgrade_refund(self.company.office_tier, &self.office_upgrades);
                if refund.0 > 0 {
                    self.company.earn(refund);
                    // Find previous tier: the tier just before current in upgrades list
                    let current = self.company.office_tier;
                    let prev_tier = self
                        .office_upgrades
                        .iter()
                        .rfind(|u| u.tier < current)
                        .map(|u| u.tier)
                        .unwrap_or(crate::company::OfficeTier::Starter);
                    self.company.office_tier = prev_tier;
                    self.sync_max_artists();
                }
            }
            GameCommand::RenewContract {
                artist,
                accept_demand,
            } => self.renew_contract(artist, accept_demand),
            GameCommand::ReleaseArtist { artist } => self.release_artist(artist),
            GameCommand::RespondToCrisis {
                crisis_index,
                choice,
            } => {
                if crisis_index < self.active_crises.len() {
                    let (artist_idx, crisis) = self.active_crises.remove(crisis_index);
                    if let Some(effect) = crisis.resolve(choice)
                        && let Some(artist) = self.artists.get_mut(artist_idx)
                    {
                        artist.stats.reputation += effect.reputation_change;
                        artist.stats.popularity += effect.popularity_change;
                        artist.stats.stress += effect.stress_change;
                        for (tag, delta) in &effect.image_tag_changes {
                            match tag {
                                crate::persona::ImageTag::Pure => artist.image.pure += delta,
                                crate::persona::ImageTag::Sexy => artist.image.sexy += delta,
                                crate::persona::ImageTag::Cool => artist.image.cool += delta,
                                crate::persona::ImageTag::Intellectual => {
                                    artist.image.intellectual += delta
                                }
                                crate::persona::ImageTag::Funny => artist.image.funny += delta,
                                crate::persona::ImageTag::Mysterious => {
                                    artist.image.mysterious += delta
                                }
                            }
                        }
                        artist.image.clamp();
                    }
                }
            }
            GameCommand::PurchaseOutfit { outfit_id } => {
                if let Some(outfit) = self.outfit_catalog.iter().find(|o| o.id == outfit_id)
                    && self.company.balance >= outfit.cost
                {
                    let cost = outfit.cost;
                    self.company.spend(cost);
                    self.owned_outfits.push(outfit_id);
                }
            }
            GameCommand::EquipOutfit {
                artist_index,
                outfit_id,
            } => {
                if self.owned_outfits.contains(&outfit_id)
                    && let Some(artist) = self.artists.get_mut(artist_index)
                {
                    artist.equipped_outfit = Some(outfit_id);
                }
            }
            GameCommand::SignArtist {
                prospect_index,
                commission_adjustment,
                stage_name,
            } => {
                if self.artists.len() < self.company.max_artists as usize
                    && prospect_index < self.prospects.len()
                {
                    let prospect = self.prospects.remove(prospect_index);
                    let negotiated = recruitment::negotiate_commission(
                        prospect.base_commission,
                        commission_adjustment,
                    );
                    let mut artist = prospect.definition.into_artist();
                    artist.commission_rate = negotiated;
                    artist.signed_week = self.calendar.total_weeks_elapsed;
                    if let Some(stage) = stage_name.as_deref()
                        && self.stage_name_problem(stage).is_none()
                    {
                        artist.take_stage_name(stage);
                    }
                    self.artists.push(artist);
                }
            }
            GameCommand::VisitLocation { location } => self.visit_location(location),
            GameCommand::LeaveLocation => {
                self.current_visit = None;
                // Unplayed visit scripts belong to that visit only.
                let catalog = &self.script_catalog;
                self.script_queue.retain(|id| {
                    !catalog
                        .iter()
                        .any(|s| s.id == *id && matches!(s.trigger, ScriptTrigger::Visit(_)))
                });
                let queue = &self.script_queue;
                self.script_cast.retain(|(id, _)| queue.contains(id));
            }
            GameCommand::ChooseDialogue {
                script_id,
                node_id,
                choice,
            } => self.choose_dialogue(script_id, node_id, choice),
            GameCommand::PerformGig {
                artist,
                kind,
                score,
            } => {
                self.performances.retain(|p| p.artist != artist);
                self.performances.push(crate::minigame::Performance {
                    artist,
                    kind,
                    score: score.clamp(0.0, 1.0),
                });
            }
            GameCommand::FinishScript { script_id } => {
                if let Some(pos) = self.script_queue.iter().position(|id| *id == script_id) {
                    self.script_queue.remove(pos);
                }
                if !self.seen_scripts.contains(&script_id) {
                    self.seen_scripts.push(script_id);
                }
                if let Some(pos) = self.script_cast.iter().position(|(id, _)| *id == script_id) {
                    let cast = self.script_cast.remove(pos);
                    if !self.seen_cast.contains(&cast) {
                        self.seen_cast.push(cast);
                    }
                }
                let week = self.calendar.total_weeks_elapsed;
                self.script_last_seen.retain(|(id, _)| *id != script_id);
                self.script_last_seen.push((script_id, week));
            }
        }
    }

    fn sync_max_artists(&mut self) {
        self.company.max_artists = self.settings.max_artists
            + office::max_artists_bonus(self.company.office_tier, &self.office_upgrades);
    }

    fn visit_location(&mut self, location: LocationId) {
        if self.calendar.day > 7 {
            return;
        }
        let Some(name) = self
            .location_catalog
            .iter()
            .find(|l| l.id == location)
            .map(|l| l.name.clone())
        else {
            return;
        };
        let day = self.calendar.day;
        self.current_visit = Some(location);
        self.visit_day = day;
        self.log(format!("{} 前往 {}", calendar::weekday_name(day), name));

        let mut candidates: Vec<&ScriptDef> = self
            .script_catalog
            .iter()
            .filter(|s| s.trigger == ScriptTrigger::Visit(location))
            .collect();
        candidates.sort_by_key(|s| std::cmp::Reverse(s.priority));
        let best = candidates
            .into_iter()
            .find_map(|s| self.cast_script(s).map(|cast| (s.id, cast)));
        if let Some((id, cast)) = best {
            self.enqueue_script(id, cast);
        }
        self.calendar.advance_day();
    }

    fn choose_dialogue(&mut self, script_id: ScriptId, node_id: u32, choice: usize) {
        let Some(script) = self.script_catalog.iter().find(|s| s.id == script_id) else {
            return;
        };
        let Some(effects) = script
            .get_node(node_id)
            .and_then(|n| n.choices.get(choice))
            .map(|c| c.effects.clone())
        else {
            return;
        };
        let subject = self.script_subject(script_id);
        for effect in effects {
            self.apply_script_effect(subject, &effect);
        }
    }

    /// Apply one script effect. Artist effects go to `subject`; an unsigned
    /// prospect subject only receives image changes.
    fn apply_script_effect(&mut self, subject: Option<ArtistId>, effect: &ScriptEffect) {
        if let ScriptEffect::AddMoney(amount) = effect {
            if *amount >= 0 {
                self.company.earn(Money(*amount));
            } else {
                self.company.spend(Money(-*amount));
            }
            return;
        }
        let Some(id) = subject else { return };
        if let Some(artist) = self.artists.iter_mut().find(|a| a.id == id) {
            match effect {
                ScriptEffect::ChangeReputation(d) => artist.stats.reputation += d,
                ScriptEffect::ChangePopularity(d) => artist.stats.popularity += d,
                ScriptEffect::ChangeStress(d) => artist.stats.stress += d,
                ScriptEffect::ChangeRecognition(d) => artist.stats.add_recognition(*d),
                ScriptEffect::ChangeImage(tag, d) => artist.image.adjust(*tag, *d),
                ScriptEffect::ChangeSkill(skill, d) if *d >= 0 => {
                    artist.skills.apply_gain(*skill, *d)
                }
                ScriptEffect::ChangeSkill(skill, d) => artist.skills.apply_loss(*skill, -d),
                ScriptEffect::ChangeAttribute(attr, d) => {
                    *attr.value_mut(&mut artist.base_attributes) += d;
                    artist.base_attributes.clamp();
                }
                ScriptEffect::ChangeConfidence(d) => {
                    artist.traits.confidence += d;
                    artist.traits.clamp();
                }
                ScriptEffect::ChangeRebellion(d) => {
                    artist.traits.rebellion += d;
                    artist.traits.clamp();
                }
                ScriptEffect::Disappear(weeks) => {
                    if !artist.is_locked() {
                        artist.locked_weeks = *weeks;
                        artist.current_activity = Activity::Missing;
                    }
                }
                ScriptEffect::AddMoney(_) => {}
            }
            artist.stats.clamp();
        } else if let ScriptEffect::ChangeImage(tag, d) = effect
            && let Some(p) = self.prospects.iter_mut().find(|p| p.definition.id == id)
        {
            p.definition.image.adjust(*tag, *d);
        }
    }

    /// Whether a script may be queued now, and with which subject: not
    /// queued, off cooldown, not seen (unless repeatable), and all conditions
    /// hold. `any_artist` scripts cast a random free artist meeting the subject
    /// conditions (once per artist unless repeatable). `None` = not eligible.
    fn cast_script(&self, script: &ScriptDef) -> Option<Option<ArtistId>> {
        if self.script_queue.contains(&script.id) {
            return None;
        }
        let now = self.calendar.total_weeks_elapsed;
        let cooling = self
            .script_last_seen
            .iter()
            .any(|(id, w)| *id == script.id && now < w + script.cooldown_weeks);
        if cooling {
            return None;
        }
        if !script.any_artist {
            let fresh = script.repeatable || !self.seen_scripts.contains(&script.id);
            return (fresh
                && script
                    .conditions
                    .iter()
                    .all(|c| self.condition_holds_for(c, script.subject)))
            .then_some(script.subject);
        }
        // Shared conditions (including chance rolls) are checked once.
        let shared_ok = script
            .conditions
            .iter()
            .filter(|c| !c.is_about_subject())
            .all(|c| self.condition_holds(c));
        if !shared_ok {
            return None;
        }
        let candidates: Vec<ArtistId> = self
            .artists
            .iter()
            .filter(|a| !a.is_locked())
            .filter(|a| script.repeatable || !self.seen_cast.contains(&(script.id, a.id)))
            .filter(|a| {
                script
                    .conditions
                    .iter()
                    .filter(|c| c.is_about_subject())
                    .all(|c| self.condition_holds_for(c, Some(a.id)))
            })
            .map(|a| a.id)
            .collect();
        if candidates.is_empty() {
            return None;
        }
        use rand::Rng;
        let pick = candidates[rand::rng().random_range(0..candidates.len())];
        Some(Some(pick))
    }

    fn enqueue_script(&mut self, id: ScriptId, cast: Option<ArtistId>) {
        self.script_queue.push(id);
        let any = self
            .script_catalog
            .iter()
            .any(|s| s.id == id && s.any_artist);
        if any && let Some(artist) = cast {
            self.script_cast.push((id, artist));
        }
    }

    /// The artist a script's effects and `{name}` refer to.
    pub fn script_subject(&self, id: ScriptId) -> Option<ArtistId> {
        self.script_cast
            .iter()
            .find(|(sid, _)| *sid == id)
            .map(|(_, a)| *a)
            .or_else(|| {
                self.script_catalog
                    .iter()
                    .find(|s| s.id == id)
                    .and_then(|s| s.subject)
            })
    }

    /// Script text with `{name}` replaced by the subject's name.
    pub fn script_text(&self, id: ScriptId, text: &str) -> String {
        if !text.contains("{name}") {
            return text.to_string();
        }
        let name = self
            .script_subject(id)
            .and_then(|a| self.artists.iter().find(|x| x.id == a))
            .map(|a| a.name.as_str())
            .unwrap_or("藝人");
        text.replace("{name}", name)
    }

    /// Evaluate a condition that is about the subject (others: `condition_holds`).
    fn condition_holds_for(&self, condition: &ScriptCondition, subject: Option<ArtistId>) -> bool {
        let stat = |stat: &Stat| -> Option<i64> {
            let a = self.artists.iter().find(|a| Some(a.id) == subject)?;
            Some(match stat {
                Stat::Recognition => a.stats.recognition,
                Stat::Popularity => a.stats.popularity as i64,
                Stat::Stress => a.stats.stress as i64,
                Stat::Reputation => a.stats.reputation as i64,
                Stat::Confidence => a.traits.confidence as i64,
                Stat::Rebellion => a.traits.rebellion as i64,
                Stat::Attribute(attr) => attr.value_from(&a.base_attributes) as i64,
                Stat::Skill(skill) => a.skills.get(*skill) as i64,
            })
        };
        match condition {
            ScriptCondition::SubjectAtLeast(s, n) => stat(s).is_some_and(|v| v >= *n),
            ScriptCondition::SubjectAtMost(s, n) => stat(s).is_some_and(|v| v <= *n),
            other => self.condition_holds(other),
        }
    }

    /// Evaluate a single script condition against the current state.
    pub fn condition_holds(&self, condition: &ScriptCondition) -> bool {
        let artist = |id: &ArtistId| self.artists.iter().find(|a| a.id == *id);
        match condition {
            ScriptCondition::MinWeek(w) => self.calendar.total_weeks_elapsed + 1 >= *w,
            ScriptCondition::ArtistSigned(id) => artist(id).is_some(),
            ScriptCondition::ArtistNotSigned(id) => artist(id).is_none(),
            ScriptCondition::ProspectPresent(id) => self
                .present_prospects()
                .iter()
                .any(|&i| self.prospects[i].definition.id == *id),
            ScriptCondition::PopularityAtLeast(id, n) => {
                artist(id).is_some_and(|a| a.stats.popularity >= *n)
            }
            ScriptCondition::StressAtLeast(id, n) => {
                artist(id).is_some_and(|a| a.stats.stress >= *n)
            }
            ScriptCondition::WeeksSinceSigned(id, n) => artist(id).is_some_and(|a| {
                self.calendar
                    .total_weeks_elapsed
                    .saturating_sub(a.signed_week)
                    >= *n
            }),
            ScriptCondition::Seen(sid) => self.seen_scripts.contains(sid),
            ScriptCondition::Bankrupt => self.company.is_bankrupt(),
            ScriptCondition::AwardsAtLeast(n) => self.awards_won.len() >= *n as usize,
            ScriptCondition::AwardWonBy(id) => self.awards_won.iter().any(|(a, _)| a == id),
            ScriptCondition::RecognitionAtLeast(id, n) => {
                artist(id).is_some_and(|a| a.stats.recognition >= *n)
            }
            ScriptCondition::Chance(pct) => {
                use rand::Rng;
                rand::rng().random_range(0..100) < *pct
            }
            ScriptCondition::MonthBetween(from, to) => {
                (*from..=*to).contains(&self.calendar.approximate_month())
            }
            // Subject conditions need a subject: see `condition_holds_for`.
            ScriptCondition::SubjectAtLeast(..) | ScriptCondition::SubjectAtMost(..) => false,
        }
    }

    /// Indices into `prospects` of those at the current visit location on the visit day.
    pub fn present_prospects(&self) -> Vec<usize> {
        let Some(slug) = self
            .current_visit
            .and_then(|id| self.location_catalog.iter().find(|l| l.id == id))
            .map(|l| l.slug.as_str())
        else {
            return vec![];
        };
        let week = self.calendar.total_weeks_elapsed;
        self.prospects
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.location == slug && p.available_day == self.visit_day && !p.is_locked(week)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Gigs on the board whose category is offered at `location`.
    pub fn gigs_at(&self, location: LocationId) -> Vec<&GigDef> {
        let Some(loc) = self.location_catalog.iter().find(|l| l.id == location) else {
            return vec![];
        };
        let cats = loc.gig_categories();
        self.gig_board
            .iter()
            .filter_map(|id| self.gig_catalog.iter().find(|g| g.id == *id))
            .filter(|g| cats.contains(&g.category))
            .collect()
    }

    /// Queue eligible WeekStart scripts, highest priority first (at most 2).
    /// Call at new game; `AdvanceWeek` calls it automatically.
    pub fn queue_week_start_scripts(&mut self) {
        let mut candidates: Vec<&ScriptDef> = self
            .script_catalog
            .iter()
            .filter(|s| s.trigger == ScriptTrigger::WeekStart)
            .collect();
        candidates.sort_by_key(|s| std::cmp::Reverse(s.priority));
        let picked: Vec<(ScriptId, Option<ArtistId>)> = candidates
            .into_iter()
            .filter_map(|s| self.cast_script(s).map(|cast| (s.id, cast)))
            .take(MAX_WEEK_START_SCRIPTS)
            .collect();
        for (id, cast) in picked {
            self.enqueue_script(id, cast);
        }
    }

    /// Image tags with the equipped outfit applied (what gigs and awards see).
    pub fn effective_image(&self, artist_index: usize) -> Option<ImageTags> {
        let artist = self.artists.get(artist_index)?;
        let outfit = artist
            .equipped_outfit
            .and_then(|id| self.outfit_catalog.iter().find(|o| o.id == id));
        Some(match outfit {
            Some(o) => o.apply_to_image(&artist.image),
            None => artist.image,
        })
    }

    /// The accepted gig that finishes at the next AdvanceWeek for this artist.
    pub fn gig_finishing(&self, artist_index: usize) -> Option<&GigDef> {
        let artist = self.artists.get(artist_index)?;
        if artist.locked_weeks > 1 {
            return None;
        }
        self.pending_gigs
            .iter()
            .find(|(i, _)| *i == artist_index)
            .map(|(_, g)| g)
    }

    /// Expected success ratio (score / par) before the random roll.
    pub fn gig_ratio(&self, artist_index: usize, gig: &GigDef) -> f64 {
        let (Some(artist), Some(image)) = (
            self.artists.get(artist_index),
            self.effective_image(artist_index),
        ) else {
            return 0.0;
        };
        let score = gig.calculate_success_score(
            &artist.skills,
            &image,
            &artist.personality,
            artist.stats.popularity,
        ) as f64
            + artist.base_attributes.charm as f64 * self.settings.gig_charm_weight;
        let par = self.settings.gig_par[gig.required_recognition_tier as usize].max(1) as f64;
        score / par * crate::gig::stress_factor(artist.stats.stress)
    }

    /// Queue the highest-priority eligible `Ending` script ahead of everything else,
    /// followed by each signed artist's epilogue (not after bankruptcy).
    pub fn queue_ending_script(&mut self) {
        let best = self
            .script_catalog
            .iter()
            .filter(|s| s.trigger == ScriptTrigger::Ending)
            .filter(|s| s.conditions.iter().all(|c| self.condition_holds(c)))
            .max_by_key(|s| s.priority)
            .map(|s| s.id);
        let Some(id) = best else { return };
        self.script_queue.insert(0, id);
        if self.phase == GamePhase::GameOver {
            return;
        }
        // One epilogue per signed artist, in roster order, right after the ending.
        let epilogues: Vec<ScriptId> = self
            .artists
            .iter()
            .filter_map(|artist| {
                self.script_catalog
                    .iter()
                    .filter(|s| {
                        s.trigger == ScriptTrigger::Epilogue && s.subject == Some(artist.id)
                    })
                    .filter(|s| {
                        s.conditions
                            .iter()
                            .all(|c| self.condition_holds_for(c, s.subject))
                    })
                    .max_by_key(|s| s.priority)
                    .map(|s| s.id)
            })
            .collect();
        for (i, e) in epilogues.into_iter().enumerate() {
            self.script_queue.insert(1 + i, e);
        }
    }

    /// Redraw the gig board: up to 3 random gigs per category from `gig_catalog`,
    /// among those at most one tier above the roster's best-known artist (so
    /// the board shows the next step up, not out-of-reach star gigs).
    /// Call at new game; `AdvanceWeek` calls it on odd weeks.
    pub fn refresh_gig_board(&mut self) {
        use rand::seq::IndexedRandom;
        let mut rng = rand::rng();
        let reach = self
            .artists
            .iter()
            .map(|a| a.stats.recognition_tier())
            .max()
            .unwrap_or(RecognitionTier::Unknown)
            .next();
        self.gig_board.clear();
        for cat in GigCategory::ALL {
            let ids: Vec<GigId> = self
                .gig_catalog
                .iter()
                .filter(|g| g.category == cat && g.required_recognition_tier <= reach)
                .map(|g| g.id)
                .collect();
            self.gig_board
                .extend(ids.choose_multiple(&mut rng, GIGS_PER_CATEGORY).copied());
        }
    }

    fn advance_week(&mut self) {
        let was_last_week_of_year = self.calendar.week == WEEKS_PER_YEAR;
        self.calendar.advance_week();

        self.log(format!(
            "--- 第 {} 年 第 {} 週 ---",
            self.calendar.year, self.calendar.week
        ));

        // Week logs for artists who were not assigned anything this week.
        for (i, artist) in self.artists.iter().enumerate() {
            if self.week_log.iter().any(|w| w.artist == artist.id) {
                continue;
            }
            let week = if let Some((_, gig)) = self.pending_gigs.iter().find(|(idx, _)| *idx == i) {
                ArtistWeek::plain(artist.id, WeekKind::Gig(gig.category), &gig.name)
            } else if artist.current_activity == Activity::Missing {
                ArtistWeek::plain(artist.id, WeekKind::Missing, "聯絡不上")
            } else {
                ArtistWeek::plain(artist.id, WeekKind::Idle, "待在公司")
            };
            self.week_log.push(week);
        }

        // Decrement gig lock timers
        for artist in &mut self.artists {
            if artist.locked_weeks > 0 {
                artist.locked_weeks -= 1;
            }
        }

        // Complete finished gigs (locked_weeks reached 0)
        if !self.pending_gigs.is_empty() {
            let mut pending = std::mem::take(&mut self.pending_gigs);
            pending.retain(|(idx, gig_def)| {
                let is_complete = self.artists.get(*idx).is_some_and(|a| a.locked_weeks == 0);
                if is_complete {
                    use rand::Rng;
                    let roll = rand::rng().random_range(0.9..1.1);
                    let after = self
                        .artists
                        .get(*idx)
                        .and_then(|a| self.performances.iter().find(|p| p.artist == a.id))
                        .map_or(crate::minigame::Aftermath::NONE, |p| {
                            crate::minigame::Aftermath::of(p.kind, p.score)
                        });
                    let ratio = self.gig_ratio(*idx, gig_def) * roll * after.ratio;
                    let outcome = GigOutcome::from_ratio(ratio);
                    let artist = &mut self.artists[*idx];
                    let (rec, pop) = (artist.stats.recognition, artist.stats.popularity);
                    let pay = scheduling::complete_gig(artist, gig_def, outcome, after.skill);
                    // the rest of the mini-game's aftermath
                    artist.traits.confidence =
                        (artist.traits.confidence + after.confidence).clamp(0, 100);
                    artist.stats.stress = (artist.stats.stress + after.stress).clamp(0, 100);
                    artist.stats.popularity =
                        (artist.stats.popularity + after.popularity).clamp(0, 100);
                    artist.stats.reputation =
                        (artist.stats.reputation + after.reputation).clamp(-100, 100);
                    // The agency keeps its commission; the rest is the artist's.
                    let cut = company_cut(pay, artist.commission_rate);
                    self.company.earn(Money(cut));
                    // The gig's last day carries its result.
                    if let Some(week) = self.week_log.iter_mut().find(|w| w.artist == artist.id) {
                        week.gig_outcome = Some(outcome);
                        if let Some(last) = week.days.last_mut() {
                            last.result = match outcome {
                                GigOutcome::Great => DayResult::Great,
                                GigOutcome::Failure => DayResult::Fail,
                                _ => DayResult::Good,
                            };
                            last.deltas = vec![
                                Delta::Money(cut),
                                Delta::Recognition(artist.stats.recognition - rec),
                                Delta::Popularity(artist.stats.popularity - pop),
                            ];
                            for (delta, v) in [
                                (Delta::Confidence(after.confidence), after.confidence),
                                (Delta::Stress(after.stress), after.stress),
                                (Delta::Reputation(after.reputation), after.reputation),
                            ] {
                                if v != 0 {
                                    last.deltas.push(delta);
                                }
                            }
                        }
                    }
                    // Track completed gig category (failed gigs don't count)
                    if outcome != GigOutcome::Failure {
                        self.completed_gig_categories
                            .push((artist.id, gig_def.category));
                    }
                    self.log.push(format!(
                        "[通告{}] {}「{}」，酬勞 ${}，公司抽成 ${}",
                        outcome.label(),
                        artist.name,
                        gig_def.name,
                        pay,
                        cut
                    ));
                    false
                } else {
                    true
                }
            });
            self.pending_gigs = pending;
        }

        // Hand the finished week's logs to the presentation, in roster order.
        let mut logs = std::mem::take(&mut self.week_log);
        logs.sort_by_key(|w| self.artists.iter().position(|a| a.id == w.artist));
        self.last_week = logs;
        self.performances.clear();

        // Aging, popularity decay, activity reset
        for artist in &mut self.artists {
            if was_last_week_of_year {
                artist.age += 1;

                // Age effect on Pure image tag (spec A.8)
                if artist.age > 25 {
                    let decay = ((artist.age - 25) as f64 * 0.3) as i32;
                    if decay > 0 && artist.image.pure > 0 {
                        artist.image.pure = (artist.image.pure - decay).max(0);
                    }
                }
            }
            let active = artist.current_activity.is_public();
            artist.inactive_weeks = if active { 0 } else { artist.inactive_weeks + 1 };
            artist
                .stats
                .apply_weekly_popularity_decay(active, artist.inactive_weeks);
            if !artist.is_locked() {
                artist.current_activity = Activity::Idle;
            }
        }

        // Deduct weekly office upkeep
        let upkeep = office::get_weekly_upkeep(self.company.office_tier, &self.office_upgrades)
            + Money(self.settings.base_weekly_upkeep);
        if upkeep.0 > 0 {
            self.company.spend(upkeep);
        }

        // Manager's week starts over
        self.current_visit = None;

        // Gig board refresh (every odd week)
        if self.calendar.week % 2 == 1 && !self.gig_catalog.is_empty() {
            self.refresh_gig_board();
            self.log(format!(
                "通告看板更新：本期共 {} 則通告",
                self.gig_board.len()
            ));
        }

        // Crisis random trigger (per non-locked artist)
        if !self.crisis_catalog.is_empty() {
            use rand::Rng;
            let mut rng = rand::rng();
            let crisis_catalog = self.crisis_catalog.clone();
            for i in 0..self.artists.len() {
                let artist = &self.artists[i];
                if artist.is_locked() {
                    continue;
                }
                let tier = artist.stats.recognition_tier();
                let rebellion = artist.traits.rebellion;
                let roll: u32 = rng.random_range(0..100);
                if crisis::roll_crisis_chance(self.settings.crisis_base_chance, rebellion, roll) {
                    let eligible: Vec<_> = crisis_catalog
                        .iter()
                        .filter(|c| c.can_trigger(tier))
                        .collect();
                    if !eligible.is_empty() {
                        let idx = rng.random_range(0..eligible.len());
                        let crisis = eligible[idx].clone();
                        let name = self.artists[i].name.clone();
                        self.log(format!("[危機] {} 遭遇了「{}」！", name, crisis.name));
                        self.active_crises.push((i, crisis));
                    }
                }
            }
        }

        // Award ceremonies: once a year, in the ceremony month. Our best
        // nominee wins if they beat the AI front-runner.
        let month = self.calendar.approximate_month();
        let year = self.calendar.year;
        let award_defs = self.award_defs.clone();
        for award in &award_defs {
            if award.ceremony_month != month || self.ceremonies_held.contains(&(award.id, year)) {
                continue;
            }
            self.ceremonies_held.push((award.id, year));
            let mut nominees: Vec<(usize, i32)> = (0..self.artists.len())
                .filter(|&i| {
                    let id = self.artists[i].id;
                    let categories: Vec<_> = self
                        .completed_gig_categories
                        .iter()
                        .filter(|(aid, _)| *aid == id)
                        .map(|(_, cat)| *cat)
                        .collect();
                    award.is_nominated(&categories)
                })
                .map(|i| {
                    let image = self.effective_image(i).unwrap_or(self.artists[i].image);
                    (i, award.calculate_score(&self.artists[i].skills, &image))
                })
                .collect();
            if nominees.is_empty() {
                continue;
            }
            nominees.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
            let (best, best_score) = nominees[0];
            let winner = award.is_winner(best_score).then_some(best);
            if let Some(i) = winner {
                self.awards_won.push((self.artists[i].id, award.id));
                self.artists[i]
                    .stats
                    .add_recognition(award.recognition_boost);
                self.artists[i].stats.reputation =
                    (self.artists[i].stats.reputation + award.reputation_boost).clamp(-100, 100);
                self.log(format!(
                    "[獎項] {} 獲得了「{}」！(分數：{} > {})",
                    self.artists[i].name, award.name, best_score, award.ai_competitor_score
                ));
            } else {
                self.log(format!(
                    "[獎項] 「{}」由{}獲得 (我方最高：{} < {})",
                    award.name, award.rival_name, best_score, award.ai_competitor_score
                ));
            }
            self.pending_ceremonies.push(Ceremony {
                award: award.name.clone(),
                nominees: nominees
                    .iter()
                    .map(|&(i, score)| (self.artists[i].name.clone(), score))
                    .collect(),
                rival: award.rival_name.clone(),
                rival_score: award.ai_competitor_score,
                winner: winner.map(|i| self.artists[i].name.clone()),
            });
        }

        // Bankruptcy — pending gigs count as pending income
        let has_pending_income = !self.pending_gigs.is_empty();
        self.company.update_bankruptcy_counter(has_pending_income);

        if self.company.is_bankrupt() {
            self.log("遊戲結束：公司破產！".to_string());
            self.phase = GamePhase::GameOver;
            self.queue_ending_script();
        } else if self.phase == GamePhase::MainGame && self.calendar.is_goal_period_over() {
            self.log("目標期間結束，進入後期階段。".to_string());
            self.phase = GamePhase::PostEnding;
            self.queue_ending_script();
        }

        if self.phase == GamePhase::MainGame {
            self.queue_contract_renewals();
        }
        if self.phase != GamePhase::GameOver {
            self.queue_week_start_scripts();
        }
    }

    /// Why `name` cannot be a new stage name, if it cannot: blank, too long,
    /// or already used by someone on the roster (stage or real name).
    pub fn stage_name_problem(&self, name: &str) -> Option<&'static str> {
        let name = name.trim();
        if name.is_empty() {
            return Some("名字不能空白");
        }
        if name.chars().count() > MAX_STAGE_NAME_CHARS {
            return Some("名字太長了（最多 6 個字）");
        }
        if self
            .artists
            .iter()
            .any(|a| a.name == name || a.real_name() == name)
        {
            return Some("公司裡已經有人叫這個名字");
        }
        None
    }

    /// The name to show for a script speaker: an artist's stage name when
    /// the script uses their real name.
    pub fn speaker_name(&self, speaker: &str) -> String {
        self.artists
            .iter()
            .find(|a| a.real_name() == speaker)
            .map_or_else(|| speaker.to_string(), |a| a.name.clone())
    }

    /// The real name behind a displayed name (a stage name maps back to
    /// its artist's real name; anything else is returned as is).
    pub fn real_name_of(&self, shown: &str) -> String {
        self.artists
            .iter()
            .find(|a| a.name == shown)
            .map_or_else(|| shown.to_string(), |a| a.real_name().to_string())
    }

    /// Absolute week the artist's contract runs out.
    pub fn contract_end(&self, artist: &Artist) -> u32 {
        if artist.contract_until == 0 {
            artist.signed_week + self.settings.contract_weeks
        } else {
            artist.contract_until
        }
    }

    fn queue_contract_renewals(&mut self) {
        let now = self.calendar.total_weeks_elapsed;
        let due: Vec<ArtistId> = self
            .artists
            .iter()
            .filter(|a| now >= self.contract_end(a) && !self.pending_renewals.contains(&a.id))
            .map(|a| a.id)
            .collect();
        for id in due {
            if let Some(a) = self.artists.iter().find(|a| a.id == id) {
                self.log(format!("[合約] {}的合約到期了，需要談續約。", a.name));
            }
            self.pending_renewals.push(id);
        }
    }

    fn renew_contract(&mut self, id: ArtistId, accept_demand: bool) {
        if !self.pending_renewals.contains(&id) {
            return;
        }
        let until = self.calendar.total_weeks_elapsed + self.settings.contract_weeks;
        let Some(artist) = self.artists.iter_mut().find(|a| a.id == id) else {
            return;
        };
        if accept_demand {
            artist.commission_rate = recruitment::renewal_demand(artist);
            artist.traits.confidence = (artist.traits.confidence + 3).clamp(0, 100);
        } else {
            artist.traits.rebellion = (artist.traits.rebellion + 10).clamp(0, 100);
            artist.stats.stress = (artist.stats.stress + 5).clamp(0, 100);
        }
        artist.contract_until = until;
        let line = format!(
            "[合約] {}續約一年，抽成 {:.0}%。",
            artist.name,
            artist.commission_rate * 100.0
        );
        self.pending_renewals.retain(|a| *a != id);
        self.log(line);
    }

    fn release_artist(&mut self, id: ArtistId) {
        if !self.pending_renewals.contains(&id) {
            return;
        }
        self.pending_renewals.retain(|a| *a != id);
        let Some(idx) = self.artists.iter().position(|a| a.id == id) else {
            return;
        };
        let artist = self.artists.remove(idx);
        // Index-based bookkeeping shifts down past the removed artist.
        self.pending_gigs.retain(|(i, _)| *i != idx);
        for (i, _) in &mut self.pending_gigs {
            if *i > idx {
                *i -= 1;
            }
        }
        self.active_crises.retain(|(i, _)| *i != idx);
        for (i, _) in &mut self.active_crises {
            if *i > idx {
                *i -= 1;
            }
        }
        self.log(format!("[合約] {}離開了公司。", artist.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::BaseAttributes;
    use crate::attribute::InnerTraits;
    use crate::award::AwardDef;
    use crate::company::OfficeTier;
    use crate::config::Settings;
    use crate::crisis::{CrisisChoice, CrisisDef};
    use crate::data_loader::ArtistDefinition;
    use crate::gig::{GigCategory, GigDef};
    use crate::job::JobDef;
    use crate::office::OfficeUpgradeDef;
    use crate::persona::{ImageTag, ImageTags, PersonalitySpectrums};
    use crate::recruitment::ArtistProspect;
    use crate::training::{PrimaryAttribute, SkillTarget, TrainingDef, TrainingTier};
    use crate::types::{ArtistId, AwardId, CrisisId, GigId, JobId, TrainingId};

    /// Default settings without the base rent, so balances only move by what a test does.
    fn default_game() -> GameState {
        GameState::new(Settings {
            base_weekly_upkeep: 0,
            daily_rolls: false,
            ..Settings::default()
        })
    }

    fn make_artist_with_popularity(pop: i32) -> Artist {
        let mut artist = Artist::new(
            ArtistId(1),
            "Test".to_string(),
            20,
            BaseAttributes::default(),
        );
        artist.stats.popularity = pop;
        artist
    }

    fn sample_training() -> TrainingDef {
        TrainingDef {
            id: TrainingId(1),
            name: "Vocal".to_string(),
            skill: SkillTarget::Vocal,
            tiers: vec![TrainingTier {
                cost: 8_000,
                base_gain: 40,
                stress_increase: 5,
                unlock_threshold: 0,
            }],
            primary_attribute: PrimaryAttribute::Empathy,
            secondary_attribute: None,
        }
    }

    fn sample_job() -> JobDef {
        JobDef {
            id: JobId(1),
            name: "Street".to_string(),
            pay: 600,
            skill_gains: vec![(SkillTarget::Vocal, 15)],
            skill_losses: vec![],
            recognition_gain: 3,
            stress_change: 3,
            required_recognition_tier: RecognitionTier::Unknown,
            scene: None,
        }
    }

    fn sample_gig() -> GigDef {
        GigDef {
            id: GigId(1),
            name: "Single".to_string(),
            category: GigCategory::Music,
            duration_weeks: 2,
            required_recognition_tier: RecognitionTier::Unknown,
            skill_weights: vec![(SkillTarget::Vocal, 1.0)],
            base_pay: 50_000,
            recognition_reward: 50,
            reputation_reward: 3,
            stress_cost: 10,
            ideal_image_tags: vec![],
            conflicting_image_tags: vec![],
            personality_preference: None,
            skill_gains: vec![(SkillTarget::Vocal, 30)],
        }
    }

    #[test]
    fn new_game_state() {
        let game = default_game();
        assert_eq!(game.calendar.year, 1);
        assert_eq!(game.calendar.week, 1);
        assert_eq!(game.company.balance, Money(1_000_000));
        assert!(game.artists.is_empty());
        assert_eq!(game.phase, GamePhase::MainGame);
    }

    #[test]
    fn advance_week_updates_calendar() {
        let mut game = default_game();
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.calendar.week, 2);
    }

    #[test]
    fn advance_week_decays_popularity() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        game.process_command(GameCommand::AdvanceWeek);
        // inactive_weeks becomes 1, apply_weekly_popularity_decay(false, 1)
        // base_decay=2, inactivity_penalty=2 (1 consecutive week) → 50-4=46
        assert_eq!(game.artists[0].stats.popularity, 46);
    }

    #[test]
    fn artists_age_on_year_rollover() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        // Advance to the last week of year 1 (week 52 is week 52)
        // Start at week 1; need to advance 51 times to reach week 52, then one more to trigger rollover
        for _ in 0..52 {
            game.process_command(GameCommand::AdvanceWeek);
        }
        assert_eq!(game.artists[0].age, 21);
    }

    #[test]
    fn game_phase_transitions() {
        let mut game = default_game(); // goal_years = 3
        for _ in 0..156 {
            game.process_command(GameCommand::AdvanceWeek);
        }
        assert_eq!(game.phase, GamePhase::PostEnding);
    }

    #[test]
    fn bankruptcy_ends_game() {
        let settings = Settings {
            starting_balance: -1,
            ..Settings::default()
        };
        let mut game = GameState::new(settings);
        // balance is -1 from the start; each week increments consecutive_negative_weeks
        // after 4 weeks: counter=4, is_bankrupt() → true → GameOver
        for _ in 0..4 {
            game.process_command(GameCommand::AdvanceWeek);
        }
        assert_eq!(game.phase, GamePhase::GameOver);
    }

    #[test]
    fn assign_training_deducts_cost() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.process_command(GameCommand::AssignTraining {
            artist_index: 0,
            training: sample_training(),
        });
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.company.balance, Money(1_000_000 - 8_000));
        assert_eq!(game.artists[0].skills.vocal, 40);
    }

    #[test]
    fn assign_job_earns_money() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.process_command(GameCommand::AssignJob {
            artist_index: 0,
            job: sample_job(),
        });
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.company.balance, Money(1_000_000 + 600));
        assert_eq!(game.artists[0].skills.vocal, 15);
    }

    #[test]
    fn assign_gig_locks_and_completes() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        // Tune par so the ratio sits at 1.1: a plain Success even after the ±10% roll.
        let tier = sample_gig().required_recognition_tier as usize;
        let ratio = game.gig_ratio(0, &sample_gig());
        game.settings.gig_par[tier] = (game.settings.gig_par[tier] as f64 * ratio / 1.1) as i32;
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: sample_gig(),
        });

        // Week 1: locked_weeks goes from 2 to 1
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.artists[0].locked_weeks, 1);
        assert_eq!(game.artists[0].current_activity, Activity::Gig);
        // Popularity: 50, gig is public so no inactivity penalty, base_decay -2 → 48

        // Week 2: gig completes (locked_weeks 1→0), rewards applied
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.artists[0].locked_weeks, 0);
        assert_eq!(game.artists[0].skills.vocal, 30);
        // Pay: base 50000, popularity was 48 at completion → modifier 1.0+(48-50)/200=0.99 → 49500;
        // the agency keeps its 30% commission.
        assert_eq!(game.company.balance, Money(1_000_000 + 14_850));
    }

    #[test]
    fn the_players_performance_lifts_or_sinks_the_gig() {
        // `target` is the gig's ratio before the ±10% roll
        let run = |target: f64, score: Option<f64>| {
            let mut game = default_game();
            game.artists.push(make_artist_with_popularity(50));
            let gig = GigDef {
                duration_weeks: 1,
                ..sample_gig()
            };
            let tier = gig.required_recognition_tier as usize;
            let ratio = game.gig_ratio(0, &gig);
            game.settings.gig_par[tier] =
                (game.settings.gig_par[tier] as f64 * ratio / target) as i32;
            game.process_command(GameCommand::AssignGig {
                artist_index: 0,
                gig,
            });
            assert!(game.gig_finishing(0).is_some());
            let id = game.artists[0].id;
            if let Some(score) = score {
                game.process_command(GameCommand::PerformGig {
                    artist: id,
                    kind: crate::minigame::MiniGameKind::Rhythm,
                    score,
                });
            }
            game.process_command(GameCommand::AdvanceWeek);
            assert!(game.performances.is_empty());
            game.last_week[0].gig_outcome
        };
        // nailed at 1.2: at least 1.2 × 0.9 × 1.3 ≈ 1.40, always Great
        assert_eq!(run(1.2, Some(1.0)), Some(GigOutcome::Great));
        // 1.0 on auto: 0.9..1.1, Success
        assert_eq!(run(1.0, None), Some(GigOutcome::Success));
        // flopped at 1.0: at most 1.1 × 0.7 = 0.77, Mediocre
        assert_eq!(run(1.0, Some(0.0)), Some(GigOutcome::Mediocre));
    }

    #[test]
    fn the_mini_game_carries_over_to_the_artist() {
        use crate::minigame::MiniGameKind;
        // (confidence, vocal, the gig day's deltas) after a one-week gig
        let run = |played: Option<(MiniGameKind, f64)>| {
            let mut game = default_game();
            game.artists.push(make_artist_with_popularity(50));
            let gig = GigDef {
                duration_weeks: 1,
                ..sample_gig()
            };
            game.process_command(GameCommand::AssignGig {
                artist_index: 0,
                gig,
            });
            if let Some((kind, score)) = played {
                let artist = game.artists[0].id;
                game.process_command(GameCommand::PerformGig {
                    artist,
                    kind,
                    score,
                });
            }
            game.process_command(GameCommand::AdvanceWeek);
            let a = &game.artists[0];
            let deltas = game.last_week[0].days.last().unwrap().deltas.clone();
            (a.traits.confidence, a.skills.vocal, deltas)
        };
        let (conf, vocal, deltas) = run(None);
        assert_eq!(vocal, 30);
        assert!(!deltas.iter().any(|d| matches!(d, Delta::Confidence(_))));
        // a perfect press conference: more confident, learned more, and it shows
        let (best_conf, best_vocal, best) = run(Some((MiniGameKind::Press, 1.0)));
        assert_eq!(best_conf, conf + 5);
        assert_eq!(best_vocal, 42);
        assert!(best.contains(&Delta::Confidence(5)));
        assert!(best.contains(&Delta::Stress(-3)));
        // a flop knocks the artist's confidence and learning
        let (flop_conf, flop_vocal, _) = run(Some((MiniGameKind::Pose, 0.0)));
        assert_eq!(flop_conf, conf - 5);
        assert_eq!(flop_vocal, 18);
    }

    #[test]
    fn only_a_gig_in_its_last_week_is_finishing() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: sample_gig(), // two weeks
        });
        assert!(game.gig_finishing(0).is_none());
        game.process_command(GameCommand::AdvanceWeek);
        assert!(game.gig_finishing(0).is_some());
    }

    #[test]
    fn gigs_and_jobs_above_the_artists_tier_are_refused() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0)); // Unknown
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: GigDef {
                required_recognition_tier: RecognitionTier::Rising,
                ..sample_gig()
            },
        });
        assert!(game.pending_gigs.is_empty());
        let job = JobDef {
            required_recognition_tier: RecognitionTier::Newcomer,
            ..sample_job()
        };
        game.process_command(GameCommand::AssignJob {
            artist_index: 0,
            job,
        });
        assert_eq!(game.artists[0].current_activity, Activity::Idle);
        assert_eq!(game.company.balance, Money(1_000_000));
    }

    fn game_with_contract(weeks: u32) -> GameState {
        let mut game = GameState::new(Settings {
            base_weekly_upkeep: 0,
            daily_rolls: false,
            contract_weeks: weeks,
            ..Settings::default()
        });
        game.artists.push(make_artist_with_popularity(0));
        game.artists[0].commission_rate = 0.30;
        game
    }

    #[test]
    fn contract_runs_out_and_waits_for_renewal() {
        let mut game = game_with_contract(2);
        game.process_command(GameCommand::AdvanceWeek);
        assert!(game.pending_renewals.is_empty());
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.pending_renewals, vec![ArtistId(1)]);
        // Still pending a week later, but not listed twice.
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.pending_renewals, vec![ArtistId(1)]);
    }

    #[test]
    fn renewal_on_the_artists_terms_lowers_the_commission() {
        let mut game = game_with_contract(1);
        game.artists[0].stats.recognition = 6_000; // Star: -0.10
        game.artists[0].traits.rebellion = 70; // rebellious: -0.05
        game.process_command(GameCommand::AdvanceWeek);
        game.process_command(GameCommand::RenewContract {
            artist: ArtistId(1),
            accept_demand: true,
        });
        assert!(game.pending_renewals.is_empty());
        assert!((game.artists[0].commission_rate - 0.15).abs() < 1e-6);
        assert_eq!(game.contract_end(&game.artists[0]), 2);
    }

    #[test]
    fn keeping_the_old_terms_upsets_the_artist() {
        let mut game = game_with_contract(1);
        let rebellion = game.artists[0].traits.rebellion;
        game.process_command(GameCommand::AdvanceWeek);
        game.process_command(GameCommand::RenewContract {
            artist: ArtistId(1),
            accept_demand: false,
        });
        assert!((game.artists[0].commission_rate - 0.30).abs() < 1e-6);
        assert_eq!(game.artists[0].traits.rebellion, rebellion + 10);
        assert!(game.pending_renewals.is_empty());
    }

    #[test]
    fn released_artist_leaves_and_indices_shift() {
        let mut game = game_with_contract(1);
        let mut second = make_artist_with_popularity(0);
        second.id = ArtistId(2);
        second.contract_until = 99;
        game.artists.push(second);
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.pending_renewals, vec![ArtistId(1)]);
        game.pending_gigs.push((0, sample_gig()));
        game.pending_gigs.push((1, sample_gig()));
        // Only artists whose contract ran out can be released.
        game.process_command(GameCommand::ReleaseArtist {
            artist: ArtistId(2),
        });
        assert_eq!(game.artists.len(), 2);
        game.process_command(GameCommand::ReleaseArtist {
            artist: ArtistId(1),
        });
        assert_eq!(game.artists.len(), 1);
        assert_eq!(game.artists[0].id, ArtistId(2));
        assert_eq!(game.pending_gigs.len(), 1);
        assert_eq!(game.pending_gigs[0].0, 0);
        assert!(game.pending_renewals.is_empty());
    }

    #[test]
    fn job_week_carries_the_jobs_scene() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.process_command(GameCommand::AssignJob {
            artist_index: 0,
            job: JobDef {
                scene: Some("act-diner".into()),
                ..sample_job()
            },
        });
        assert_eq!(game.week_log[0].scene.as_deref(), Some("act-diner"));
    }

    #[test]
    fn locked_artist_cannot_be_reassigned() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: sample_gig(),
        });
        game.process_command(GameCommand::AdvanceWeek);
        assert!(game.artists[0].is_locked());
        // Try training while locked — should be ignored
        game.process_command(GameCommand::AssignTraining {
            artist_index: 0,
            training: sample_training(),
        });
        game.process_command(GameCommand::AdvanceWeek);
        // Only gig rewards (30), no training gains
        assert_eq!(game.artists[0].skills.vocal, 30);
    }

    #[test]
    fn rest_reduces_stress() {
        let mut game = default_game();
        let mut artist = make_artist_with_popularity(0);
        artist.stats.stress = 40;
        game.artists.push(artist);
        game.process_command(GameCommand::AssignRest { artist_index: 0 });
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.artists[0].stats.stress, 20);
    }

    fn game_with_office_data() -> GameState {
        let mut game = default_game();
        game.office_upgrades = vec![
            OfficeUpgradeDef {
                tier: OfficeTier::Standard,
                cost: Money(500_000),
                max_artists_bonus: 1,
                training_cost_discount_pct: 5,
                weekly_upkeep: Money(2_000),
            },
            OfficeUpgradeDef {
                tier: OfficeTier::Premium,
                cost: Money(2_000_000),
                max_artists_bonus: 2,
                training_cost_discount_pct: 10,
                weekly_upkeep: Money(5_000),
            },
            OfficeUpgradeDef {
                tier: OfficeTier::Luxury,
                cost: Money(5_000_000),
                max_artists_bonus: 3,
                training_cost_discount_pct: 15,
                weekly_upkeep: Money(10_000),
            },
        ];
        game
    }

    #[test]
    fn office_upgrade_deducts_cost_and_increases_tier() {
        let mut game = game_with_office_data();
        assert_eq!(game.company.balance, Money(1_000_000));
        game.process_command(GameCommand::UpgradeOffice);
        assert_eq!(game.company.office_tier, OfficeTier::Standard);
        assert_eq!(game.company.balance, Money(500_000));
    }

    #[test]
    fn office_downgrade_refunds_40_pct() {
        let mut game = game_with_office_data();
        // Upgrade to Standard: 1M - 500K = 500K
        game.process_command(GameCommand::UpgradeOffice);
        assert_eq!(game.company.balance, Money(500_000));
        // Downgrade: refund 40% of 500K = 200K → 500K + 200K = 700K
        game.process_command(GameCommand::DowngradeOffice);
        assert_eq!(game.company.office_tier, OfficeTier::Starter);
        assert_eq!(game.company.balance, Money(700_000));
    }

    #[test]
    fn base_rent_is_paid_every_week() {
        let mut game = GameState::new(Settings::default());
        let rent = game.settings.base_weekly_upkeep;
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.company.balance, Money(1_000_000 - rent));
    }

    #[test]
    fn weekly_upkeep_deducted() {
        let mut game = game_with_office_data();
        game.process_command(GameCommand::UpgradeOffice); // Standard, upkeep 2000
        let balance_after_upgrade = game.company.balance;
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.company.balance, balance_after_upgrade - Money(2_000));
    }

    #[test]
    fn crisis_respond_applies_effects() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        let crisis = CrisisDef {
            id: CrisisId(1),
            name: "Scandal".to_string(),
            description: "A scandal has erupted.".to_string(),
            trigger_weight: 10,
            min_recognition_tier: RecognitionTier::Unknown,
            choices: vec![
                CrisisChoice {
                    label: "Deny".to_string(),
                    reputation_change: -5,
                    popularity_change: 10,
                    stress_change: 8,
                    image_tag_changes: vec![(ImageTag::Pure, -15)],
                },
                CrisisChoice {
                    label: "Apologize".to_string(),
                    reputation_change: 5,
                    popularity_change: -3,
                    stress_change: 3,
                    image_tag_changes: vec![],
                },
            ],
        };
        game.active_crises.push((0, crisis));

        let rep_before = game.artists[0].stats.reputation;
        let pop_before = game.artists[0].stats.popularity;
        let stress_before = game.artists[0].stats.stress;

        game.process_command(GameCommand::RespondToCrisis {
            crisis_index: 0,
            choice: 0,
        });

        assert_eq!(game.artists[0].stats.reputation, rep_before - 5);
        assert_eq!(game.artists[0].stats.popularity, pop_before + 10);
        assert_eq!(game.artists[0].stats.stress, stress_before + 8);
        assert!(game.active_crises.is_empty());
    }

    fn make_prospect() -> ArtistProspect {
        ArtistProspect {
            definition: ArtistDefinition {
                id: ArtistId(99),
                name: "Prospect".to_string(),
                starting_age: 20,
                base_attributes: BaseAttributes::default(),
                personality: PersonalitySpectrums::default(),
                traits: InnerTraits::default(),
                image: ImageTags::default(),
            },
            location: "Cafe".to_string(),
            available_day: 1,
            base_commission: 0.30,
            failed_attempts: 0,
            locked_until_week: 0,
        }
    }

    #[test]
    fn purchase_and_equip_outfit() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.outfit_catalog.push(OutfitDef {
            id: OutfitId(1),
            name: "Dress".into(),
            cost: Money(50_000),
            image_modifiers: vec![],
            trait_modifiers: vec![],
        });
        game.process_command(GameCommand::PurchaseOutfit {
            outfit_id: OutfitId(1),
        });
        assert_eq!(game.company.balance, Money(950_000));
        assert!(game.owned_outfits.contains(&OutfitId(1)));

        game.process_command(GameCommand::EquipOutfit {
            artist_index: 0,
            outfit_id: OutfitId(1),
        });
        assert_eq!(game.artists[0].equipped_outfit, Some(OutfitId(1)));
    }

    #[test]
    fn cannot_purchase_outfit_without_funds() {
        let mut game = default_game();
        game.outfit_catalog.push(OutfitDef {
            id: OutfitId(2),
            name: "Expensive".into(),
            cost: Money(2_000_000),
            image_modifiers: vec![],
            trait_modifiers: vec![],
        });
        game.process_command(GameCommand::PurchaseOutfit {
            outfit_id: OutfitId(2),
        });
        assert_eq!(game.company.balance, Money(1_000_000));
        assert!(game.owned_outfits.is_empty());
    }

    #[test]
    fn cannot_equip_unowned_outfit() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        // No outfit purchased — equip should be ignored
        game.process_command(GameCommand::EquipOutfit {
            artist_index: 0,
            outfit_id: OutfitId(5),
        });
        assert_eq!(game.artists[0].equipped_outfit, None);
    }

    #[test]
    fn signing_under_a_stage_name_keeps_the_real_name_for_scripts() {
        let mut game = default_game();
        game.prospects.push(make_prospect());
        let real = game.prospects[0].definition.name.clone();
        game.process_command(GameCommand::SignArtist {
            prospect_index: 0,
            commission_adjustment: 0,
            stage_name: Some("  星野  ".into()),
        });
        let a = &game.artists[0];
        assert_eq!(a.name, "星野");
        assert_eq!(a.real_name(), real);
        // scripts written with the real name show the stage name
        assert_eq!(game.speaker_name(&real), "星野");
        assert_eq!(game.speaker_name("周曉雯"), "周曉雯");
    }

    #[test]
    fn stage_names_must_be_short_unique_and_not_blank() {
        let mut game = default_game();
        let mut a = make_artist_with_popularity(0);
        a.take_stage_name("小雪");
        game.artists.push(a);
        assert!(game.stage_name_problem(" ").is_some());
        assert!(game.stage_name_problem("一二三四五六七").is_some());
        assert!(game.stage_name_problem("小雪").is_some());
        assert!(game.stage_name_problem("Test").is_some()); // real name
        assert_eq!(game.stage_name_problem("一二三四五六"), None);

        // a refused name signs under the real name
        game.prospects.push(make_prospect());
        let real = game.prospects[0].definition.name.clone();
        game.process_command(GameCommand::SignArtist {
            prospect_index: 0,
            commission_adjustment: 0,
            stage_name: Some("小雪".into()),
        });
        assert_eq!(game.artists[1].name, real);
        assert!(game.artists[1].real_name.is_empty());
    }

    #[test]
    fn sign_artist_from_prospects() {
        let mut game = default_game();
        game.prospects.push(make_prospect());
        game.process_command(GameCommand::SignArtist {
            prospect_index: 0,
            commission_adjustment: -5,
            stage_name: None,
        });
        assert_eq!(game.artists.len(), 1);
        assert!((game.artists[0].commission_rate - 0.25).abs() < 0.01);
        assert!(game.prospects.is_empty());
    }

    #[test]
    fn cannot_sign_over_max_artists() {
        let mut game = default_game(); // max_artists = 3
        for i in 0..3 {
            game.artists.push(Artist::new(
                ArtistId(i),
                format!("A{i}"),
                20,
                BaseAttributes::default(),
            ));
        }
        game.prospects.push(make_prospect());
        game.process_command(GameCommand::SignArtist {
            prospect_index: 0,
            commission_adjustment: 0,
            stage_name: None,
        });
        assert_eq!(game.artists.len(), 3);
        assert_eq!(game.prospects.len(), 1);
    }

    #[test]
    fn crisis_triggers_randomly() {
        let settings = Settings {
            crisis_base_chance: 100, // guaranteed trigger
            ..Settings::default()
        };
        let mut game = GameState::new(settings);
        game.artists.push(make_artist_with_popularity(0));
        game.crisis_catalog.push(CrisisDef {
            id: CrisisId(1),
            name: "Test Crisis".to_string(),
            description: "A test crisis.".to_string(),
            trigger_weight: 10,
            min_recognition_tier: RecognitionTier::Unknown,
            choices: vec![CrisisChoice {
                label: "Ok".to_string(),
                reputation_change: 0,
                popularity_change: 0,
                stress_change: 0,
                image_tag_changes: vec![],
            }],
        });
        game.process_command(GameCommand::AdvanceWeek);
        assert!(
            !game.active_crises.is_empty(),
            "Crisis should have triggered with 100% chance"
        );
        assert_eq!(game.active_crises[0].1.name, "Test Crisis");
    }

    #[test]
    fn award_ceremony_triggers() {
        let mut game = default_game();
        let mut artist = make_artist_with_popularity(50);
        artist.skills.poise = 5000;
        artist.image.sexy = 80;
        artist.image.cool = 60;
        game.artists.push(artist);

        // Award at month 1 (ceremony_month=1), no gig category required, low AI score
        game.award_defs.push(AwardDef {
            id: AwardId(1),
            name: "Test Award".to_string(),
            ceremony_month: 1,
            nomination_month: 1,
            scoring_skills: vec![(SkillTarget::Poise, 1.0)],
            scoring_image_tags: vec![(ImageTag::Sexy, 0.5), (ImageTag::Cool, 0.3)],
            requires_gig_category: None,
            ai_competitor_score: 100,
            recognition_boost: 500,
            reputation_boost: 5,
            rival_name: String::new(),
        });

        // Week 1 is month 1 — advance one week to trigger ceremony check
        game.process_command(GameCommand::AdvanceWeek);

        assert_eq!(game.awards_won.len(), 1);
        assert_eq!(game.awards_won[0], (ArtistId(1), AwardId(1)));
        // Recognition should have increased by 500
        assert!(game.artists[0].stats.recognition >= 500);
        assert_eq!(game.pending_ceremonies.len(), 1);
        assert_eq!(game.pending_ceremonies[0].winner.as_deref(), Some("Test"));

        // Still month 1 next week: the ceremony is not held again this year.
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.awards_won.len(), 1);
        game.process_command(GameCommand::DismissCeremony);
        assert!(game.pending_ceremonies.is_empty());
    }

    #[test]
    fn ceremony_has_one_winner_and_can_be_lost() {
        let mut game = default_game();
        for (id, poise) in [(1, 900), (2, 1500)] {
            let mut a = make_artist_with_popularity(50);
            a.id = ArtistId(id);
            a.name = format!("A{id}");
            a.skills.poise = poise;
            game.artists.push(a);
        }
        let award = |id, rival| AwardDef {
            id: AwardId(id),
            name: format!("Award {id}"),
            ceremony_month: 1,
            nomination_month: 1,
            scoring_skills: vec![(SkillTarget::Poise, 1.0)],
            scoring_image_tags: vec![],
            requires_gig_category: None,
            ai_competitor_score: rival,
            recognition_boost: 100,
            reputation_boost: 1,
            rival_name: "Rival".to_string(),
        };
        game.award_defs = vec![award(1, 1000), award(2, 2000)];
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.awards_won, vec![(ArtistId(2), AwardId(1))]);
        let c = &game.pending_ceremonies;
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].nominees[0].0, "A2");
        assert_eq!(c[1].winner, None);
    }

    #[test]
    fn age_decays_pure_image() {
        let mut game = default_game();
        let mut artist = make_artist_with_popularity(0);
        artist.age = 29; // Will become 30 on year rollover
        artist.image.pure = 50;
        game.artists.push(artist);

        // Advance to end of year (week 52 → triggers aging)
        for _ in 0..52 {
            game.process_command(GameCommand::AdvanceWeek);
        }

        // After aging to 30: decay = (30 - 25) * 0.3 = 1.5 → 1 as i32
        assert_eq!(game.artists[0].age, 30);
        assert!(
            game.artists[0].image.pure < 50,
            "Pure should have decayed from 50, got {}",
            game.artists[0].image.pure
        );
    }

    #[test]
    fn game_log_records_week_headers() {
        let mut game = default_game();
        game.process_command(GameCommand::AdvanceWeek);
        assert!(
            game.log.iter().any(|l| l.contains("第 1 年 第 2 週")),
            "Log should contain week header"
        );
    }

    #[test]
    fn gig_completion_after_multi_week() {
        // Assign a 3-week gig, advance 3 weeks, verify gig completes with rewards
        // and artist returns to Idle.
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        let gig = GigDef {
            id: GigId(2),
            name: "3-Week Drama".to_string(),
            category: GigCategory::FilmTv,
            duration_weeks: 3,
            required_recognition_tier: RecognitionTier::Unknown,
            skill_weights: vec![],
            base_pay: 60_000,
            recognition_reward: 30,
            reputation_reward: 2,
            stress_cost: 5,
            ideal_image_tags: vec![],
            conflicting_image_tags: vec![],
            personality_preference: None,
            skill_gains: vec![(SkillTarget::Acting, 20)],
        };
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig,
        });

        // After 2 weeks the gig should still be in progress
        game.process_command(GameCommand::AdvanceWeek);
        game.process_command(GameCommand::AdvanceWeek);
        assert!(
            game.artists[0].is_locked(),
            "artist should still be locked after 2 weeks"
        );
        assert_eq!(game.artists[0].current_activity, Activity::Gig);

        // Week 3: gig completes
        game.process_command(GameCommand::AdvanceWeek);
        assert!(
            !game.artists[0].is_locked(),
            "artist should be unlocked after 3 weeks"
        );
        assert_eq!(game.artists[0].current_activity, Activity::Idle);
        // Skill reward applied
        assert_eq!(game.artists[0].skills.acting, 20);
        // Gig pay credited — base_pay=60000, popularity ~50 → modifier ~1.0 → ~60000
        assert!(game.company.balance > Money(1_000_000));
        // Gig entry removed from pending list
        assert!(game.pending_gigs.is_empty());
    }

    #[test]
    fn no_artists_can_still_advance() {
        // An empty game (no artists) should be able to advance weeks without error.
        let mut game = default_game();
        assert!(game.artists.is_empty());
        for _ in 0..5 {
            game.process_command(GameCommand::AdvanceWeek);
        }
        assert_eq!(game.calendar.week, 6);
        assert_eq!(game.phase, GamePhase::MainGame);
    }

    // --- Locations, gig board, scripts ---

    use crate::location::{LocationDef, LocationService};
    use crate::narrative::{DialogueChoice, DialogueNode};

    fn cafe() -> LocationDef {
        LocationDef {
            id: LocationId(5),
            slug: "cafe".to_string(),
            name: "咖啡廳".to_string(),
            services: vec![LocationService::Scout],
            host: None,
            greeting: "...".to_string(),
        }
    }

    fn tv_station() -> LocationDef {
        LocationDef {
            id: LocationId(1),
            slug: "tv-station".to_string(),
            name: "電視台".to_string(),
            services: vec![LocationService::Gigs(vec![
                GigCategory::FilmTv,
                GigCategory::Variety,
            ])],
            host: Some("王製作".to_string()),
            greeting: "...".to_string(),
        }
    }

    #[test]
    fn bankruptcy_queues_bankrupt_ending_first() {
        let settings = Settings {
            starting_balance: -1,
            ..Settings::default()
        };
        let mut game = GameState::new(settings);
        let mut good = script(501, ScriptTrigger::Ending, vec![]);
        good.priority = 0;
        let mut bad = script(502, ScriptTrigger::Ending, vec![ScriptCondition::Bankrupt]);
        bad.priority = 100;
        game.script_catalog = vec![good, bad];
        for _ in 0..4 {
            game.process_command(GameCommand::AdvanceWeek);
        }
        assert_eq!(game.phase, GamePhase::GameOver);
        assert_eq!(game.script_queue, vec![ScriptId(502)]);
        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(502),
        });
        assert!(game.script_queue.is_empty());
    }

    #[test]
    fn goal_end_picks_ending_by_awards() {
        let mut game = default_game();
        let mut plain = script(501, ScriptTrigger::Ending, vec![]);
        plain.priority = 0;
        let mut star = script(
            503,
            ScriptTrigger::Ending,
            vec![ScriptCondition::AwardsAtLeast(1)],
        );
        star.priority = 50;
        let bankrupt = {
            let mut s = script(502, ScriptTrigger::Ending, vec![ScriptCondition::Bankrupt]);
            s.priority = 100;
            s
        };
        game.script_catalog = vec![plain, star, bankrupt];
        game.calendar.total_weeks_elapsed = game.calendar.goal_years * WEEKS_PER_YEAR - 1;
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.phase, GamePhase::PostEnding);
        assert_eq!(game.script_queue.first(), Some(&ScriptId(501)));

        game.script_queue.clear();
        game.awards_won.push((ArtistId(1), AwardId(1)));
        game.queue_ending_script();
        assert_eq!(game.script_queue.first(), Some(&ScriptId(503)));
    }

    #[test]
    fn gig_outcome_thresholds() {
        assert_eq!(GigOutcome::from_ratio(1.5), GigOutcome::Great);
        assert_eq!(GigOutcome::from_ratio(1.0), GigOutcome::Success);
        assert_eq!(GigOutcome::from_ratio(0.6), GigOutcome::Mediocre);
        assert_eq!(GigOutcome::from_ratio(0.2), GigOutcome::Failure);
    }

    #[test]
    fn outfit_raises_gig_ratio_through_image() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        let mut gig = sample_gig();
        gig.ideal_image_tags = vec![(ImageTag::Cool, 40)];
        gig.conflicting_image_tags = vec![];
        for (target, _) in &gig.skill_weights {
            game.artists[0].skills.apply_gain(*target, 500);
        }
        let before = game.gig_ratio(0, &gig);
        game.outfit_catalog.push(OutfitDef {
            id: OutfitId(9),
            name: "leather".to_string(),
            cost: Money(0),
            image_modifiers: vec![(ImageTag::Cool, 100)],
            trait_modifiers: vec![],
        });
        game.owned_outfits.push(OutfitId(9));
        game.process_command(GameCommand::EquipOutfit {
            artist_index: 0,
            outfit_id: OutfitId(9),
        });
        assert!(game.gig_ratio(0, &gig) > before);
    }

    #[test]
    fn high_stress_lowers_gig_ratio() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        let calm = game.gig_ratio(0, &sample_gig());
        game.artists[0].stats.stress = 90;
        assert!(game.gig_ratio(0, &sample_gig()) < calm);
    }

    #[test]
    fn cancel_gig_frees_artist_with_penalty() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(50));
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: sample_gig(),
        });
        let rep = game.artists[0].stats.reputation;
        game.process_command(GameCommand::CancelGig { artist_index: 0 });
        assert!(game.pending_gigs.is_empty());
        assert!(!game.artists[0].is_locked());
        assert_eq!(game.artists[0].current_activity, Activity::Idle);
        assert_eq!(game.artists[0].stats.reputation, rep - 5);
        assert_eq!(
            game.company.balance,
            Money(1_000_000 - gig_cancel_penalty(&sample_gig()))
        );
    }

    #[test]
    fn photo_shoot_grows_outfit_tags_and_popularity() {
        use crate::leisure::PhotoShootDef;
        use crate::types::PhotoShootId;
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(20));
        game.outfit_catalog.push(OutfitDef {
            id: OutfitId(9),
            name: "leather".to_string(),
            cost: Money(0),
            image_modifiers: vec![(ImageTag::Cool, 20), (ImageTag::Pure, -10)],
            trait_modifiers: vec![],
        });
        game.owned_outfits.push(OutfitId(9));
        game.process_command(GameCommand::EquipOutfit {
            artist_index: 0,
            outfit_id: OutfitId(9),
        });
        let cool = game.artists[0].image.cool;
        let pure = game.artists[0].image.pure;
        game.process_command(GameCommand::AssignPhotoShoot {
            artist_index: 0,
            shoot: PhotoShootDef {
                id: PhotoShootId(1),
                name: "shoot".to_string(),
                cost: 20_000,
                required_recognition_tier: RecognitionTier::Unknown,
                popularity: 5,
                recognition: 15,
                stress: 6,
                image_changes: vec![],
                outfit_image_gain: 2,
            },
        });
        assert_eq!(game.artists[0].stats.popularity, 25);
        assert_eq!(game.artists[0].image.cool, cool + 2);
        assert_eq!(game.artists[0].image.pure, pure);
        assert_eq!(game.artists[0].current_activity, Activity::PhotoShoot);
        assert_eq!(game.company.balance, Money(1_000_000 - 20_000));
    }

    #[test]
    fn trip_relieves_stress() {
        use crate::leisure::TripDef;
        use crate::types::TripId;
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(20));
        game.artists[0].stats.stress = 70;
        game.process_command(GameCommand::AssignTrip {
            artist_index: 0,
            trip: TripDef {
                id: TripId(1),
                name: "onsen".to_string(),
                cost: 15_000,
                stress_relief: 35,
                confidence: 2,
                image_changes: vec![],
                skill_gains: vec![],
            },
        });
        assert_eq!(game.artists[0].stats.stress, 35);
        assert_eq!(game.artists[0].current_activity, Activity::Travel);
    }

    #[test]
    fn goal_ending_queues_one_epilogue_per_artist() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(10));
        let mut b = make_artist_with_popularity(10);
        b.id = ArtistId(2);
        game.artists.push(b);
        let ending = script(501, ScriptTrigger::Ending, vec![]);
        let mut plain1 = script(601, ScriptTrigger::Epilogue, vec![]);
        plain1.subject = Some(ArtistId(1));
        let mut star1 = script(
            602,
            ScriptTrigger::Epilogue,
            vec![ScriptCondition::AwardWonBy(ArtistId(1))],
        );
        star1.subject = Some(ArtistId(1));
        star1.priority = 20;
        let mut plain2 = script(603, ScriptTrigger::Epilogue, vec![]);
        plain2.subject = Some(ArtistId(2));
        game.script_catalog = vec![ending, plain1, star1, plain2];
        game.awards_won.push((ArtistId(1), AwardId(1)));
        game.phase = GamePhase::PostEnding;
        game.queue_ending_script();
        assert_eq!(
            game.script_queue,
            vec![ScriptId(501), ScriptId(602), ScriptId(603)]
        );
    }

    fn two_artists() -> GameState {
        let mut game = default_game();
        for (id, name, rec) in [(1, "甲", 0), (2, "乙", 3_000)] {
            let mut a = make_artist_with_popularity(20);
            a.id = ArtistId(id);
            a.name = name.to_string();
            a.stats.recognition = rec;
            game.artists.push(a);
        }
        game
    }

    #[test]
    fn any_artist_event_casts_a_matching_artist_once() {
        let mut game = two_artists();
        let mut ev = script(
            700,
            ScriptTrigger::WeekStart,
            vec![ScriptCondition::SubjectAtLeast(Stat::Recognition, 2_000)],
        );
        ev.any_artist = true;
        ev.nodes[0].text = "{name}被粉絲認出來了".to_string();
        game.script_catalog = vec![ev];
        game.queue_week_start_scripts();
        assert_eq!(game.script_queue, vec![ScriptId(700)]);
        assert_eq!(game.script_subject(ScriptId(700)), Some(ArtistId(2)));
        assert_eq!(
            game.script_text(ScriptId(700), "{name}被粉絲認出來了"),
            "乙被粉絲認出來了"
        );

        game.process_command(GameCommand::ChooseDialogue {
            script_id: ScriptId(700),
            node_id: 0,
            choice: 0,
        });
        assert_eq!(game.artists[1].stats.stress, 10);
        assert_eq!(game.artists[0].stats.stress, 0);
        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(700),
        });
        assert!(game.script_cast.is_empty());

        // Once per artist: 乙 has seen it, 甲 does not qualify.
        game.queue_week_start_scripts();
        assert!(game.script_queue.is_empty());
        game.artists[0].stats.recognition = 2_500;
        game.queue_week_start_scripts();
        assert_eq!(game.script_subject(ScriptId(700)), Some(ArtistId(1)));
    }

    #[test]
    fn repeatable_event_waits_for_cooldown() {
        let mut game = two_artists();
        let mut ev = script(701, ScriptTrigger::WeekStart, vec![]);
        ev.any_artist = true;
        ev.repeatable = true;
        ev.cooldown_weeks = 3;
        game.script_catalog = vec![ev];
        game.queue_week_start_scripts();
        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(701),
        });
        game.calendar.total_weeks_elapsed += 2;
        game.queue_week_start_scripts();
        assert!(game.script_queue.is_empty());
        game.calendar.total_weeks_elapsed += 1;
        game.queue_week_start_scripts();
        assert_eq!(game.script_queue, vec![ScriptId(701)]);
    }

    #[test]
    fn month_condition_and_event_effects() {
        let mut game = two_artists();
        assert!(game.condition_holds(&ScriptCondition::MonthBetween(1, 2)));
        assert!(!game.condition_holds(&ScriptCondition::MonthBetween(7, 9)));

        let mut ev = script(800, ScriptTrigger::WeekStart, vec![]);
        ev.subject = Some(ArtistId(1));
        ev.nodes[0].choices[0].effects = vec![
            ScriptEffect::ChangeSkill(SkillTarget::Vocal, 50),
            ScriptEffect::ChangeAttribute(PrimaryAttribute::Charm, 5),
            ScriptEffect::ChangeConfidence(10),
            ScriptEffect::ChangeRebellion(-10),
            ScriptEffect::Disappear(2),
        ];
        game.script_catalog = vec![ev];
        game.queue_week_start_scripts();
        game.process_command(GameCommand::ChooseDialogue {
            script_id: ScriptId(800),
            node_id: 0,
            choice: 0,
        });
        let a = &game.artists[0];
        assert_eq!(a.skills.vocal, 50);
        assert_eq!(a.base_attributes.charm, 55);
        assert_eq!(a.traits.confidence, 60);
        assert_eq!(a.traits.rebellion, 20);
        assert_eq!(a.current_activity, Activity::Missing);
        // Missing artists cannot be scheduled until they are back.
        game.process_command(GameCommand::AssignRest { artist_index: 0 });
        assert_eq!(game.artists[0].current_activity, Activity::Missing);
        game.process_command(GameCommand::AdvanceWeek);
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.artists[0].current_activity, Activity::Idle);
    }

    fn script(id: u32, trigger: ScriptTrigger, conditions: Vec<ScriptCondition>) -> ScriptDef {
        ScriptDef {
            id: ScriptId(id),
            name: format!("s{id}"),
            trigger,
            nodes: vec![DialogueNode {
                id: 0,
                speaker: "經紀人".to_string(),
                text: "...".to_string(),
                choices: vec![DialogueChoice {
                    label: "ok".to_string(),
                    next_node: None,
                    effects: vec![
                        ScriptEffect::ChangeStress(10),
                        ScriptEffect::ChangeImage(ImageTag::Cool, 5),
                        ScriptEffect::AddMoney(-1_000),
                    ],
                }],
                next: None,
                condition: None,
            }],
            conditions,
            subject: Some(ArtistId(1)),
            repeatable: false,
            priority: 0,
            any_artist: false,
            cg: None,
            cooldown_weeks: 0,
        }
    }

    fn game_with_cafe_prospect() -> GameState {
        let mut game = default_game();
        game.location_catalog = vec![tv_station(), cafe()];
        let mut p = make_prospect();
        p.location = "cafe".to_string();
        p.available_day = 1;
        game.prospects.push(p);
        game
    }

    #[test]
    fn visit_consumes_day_and_is_rejected_when_out_of_days() {
        let mut game = game_with_cafe_prospect();
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(5),
        });
        assert_eq!(game.current_visit, Some(LocationId(5)));
        assert_eq!(game.calendar.day, 2);
        assert!(game.log.iter().any(|l| l == "星期一 前往 咖啡廳"));

        game.process_command(GameCommand::LeaveLocation);
        assert_eq!(game.current_visit, None);
        assert_eq!(game.calendar.day, 2, "leaving costs no day");

        game.calendar.day = 8;
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(1),
        });
        assert_eq!(game.current_visit, None);
        assert_eq!(game.calendar.day, 8);
    }

    #[test]
    fn visit_unknown_location_is_ignored() {
        let mut game = game_with_cafe_prospect();
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(99),
        });
        assert_eq!(game.current_visit, None);
        assert_eq!(game.calendar.day, 1);
    }

    #[test]
    fn present_prospects_uses_visit_day() {
        let mut game = game_with_cafe_prospect();
        assert!(game.present_prospects().is_empty(), "not visiting anywhere");
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(5),
        });
        // Day already advanced to 2, but the prospect (day 1) is still present.
        assert_eq!(game.present_prospects(), vec![0]);

        game.process_command(GameCommand::VisitLocation {
            location: LocationId(5),
        });
        assert!(game.present_prospects().is_empty(), "day 2 visit");

        game.process_command(GameCommand::VisitLocation {
            location: LocationId(1),
        });
        assert!(game.present_prospects().is_empty(), "wrong location");
    }

    #[test]
    fn advance_week_resets_day_and_visit() {
        let mut game = game_with_cafe_prospect();
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(5),
        });
        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.calendar.day, 1);
        assert_eq!(game.current_visit, None);
    }

    fn gig_of(id: u32, category: GigCategory) -> GigDef {
        GigDef {
            id: GigId(id),
            category,
            ..sample_gig()
        }
    }

    #[test]
    fn gig_board_refresh_caps_per_category_and_gigs_at_filters() {
        let mut game = default_game();
        game.location_catalog = vec![tv_station()];
        game.gig_catalog = vec![
            gig_of(1, GigCategory::FilmTv),
            gig_of(2, GigCategory::FilmTv),
            gig_of(3, GigCategory::FilmTv),
            gig_of(4, GigCategory::FilmTv),
            gig_of(5, GigCategory::Variety),
            gig_of(6, GigCategory::Music),
        ];
        game.refresh_gig_board();
        assert_eq!(game.gig_board.len(), 5); // 3 FilmTv + 1 Variety + 1 Music
        let at_tv = game.gigs_at(LocationId(1));
        assert_eq!(at_tv.len(), 4);
        assert!(at_tv.iter().all(|g| g.category != GigCategory::Music));
        assert!(game.gigs_at(LocationId(99)).is_empty());
    }

    #[test]
    fn gig_board_only_reaches_one_tier_above_the_roster() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0)); // Unknown
        game.gig_catalog = vec![
            GigDef {
                required_recognition_tier: RecognitionTier::Newcomer,
                ..gig_of(1, GigCategory::Music)
            },
            GigDef {
                required_recognition_tier: RecognitionTier::Star,
                ..gig_of(2, GigCategory::Music)
            },
        ];
        game.refresh_gig_board();
        assert_eq!(game.gig_board, vec![GigId(1)]);
        game.artists[0].stats.recognition = 3_000; // Established
        game.refresh_gig_board();
        assert_eq!(game.gig_board.len(), 2);
    }

    #[test]
    fn assign_gig_removes_it_from_board() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        game.gig_catalog = vec![sample_gig()];
        game.refresh_gig_board();
        assert_eq!(game.gig_board, vec![GigId(1)]);
        game.process_command(GameCommand::AssignGig {
            artist_index: 0,
            gig: sample_gig(),
        });
        assert!(game.gig_board.is_empty());
    }

    #[test]
    fn gig_board_refreshes_on_odd_weeks() {
        let mut game = default_game();
        game.gig_catalog = vec![sample_gig()];
        game.process_command(GameCommand::AdvanceWeek); // week 2
        assert!(game.gig_board.is_empty());
        game.process_command(GameCommand::AdvanceWeek); // week 3
        assert_eq!(game.gig_board, vec![GigId(1)]);
    }

    #[test]
    fn script_conditions_evaluate() {
        let mut game = game_with_cafe_prospect();
        let mut artist = make_artist_with_popularity(30);
        artist.stats.stress = 60;
        artist.signed_week = 2;
        game.artists.push(artist);
        game.calendar.total_weeks_elapsed = 5;
        let a = ArtistId(1);

        assert!(game.condition_holds(&ScriptCondition::MinWeek(6)));
        assert!(!game.condition_holds(&ScriptCondition::MinWeek(7)));
        assert!(game.condition_holds(&ScriptCondition::ArtistSigned(a)));
        assert!(!game.condition_holds(&ScriptCondition::ArtistNotSigned(a)));
        assert!(game.condition_holds(&ScriptCondition::ArtistNotSigned(ArtistId(99))));
        assert!(game.condition_holds(&ScriptCondition::PopularityAtLeast(a, 30)));
        assert!(!game.condition_holds(&ScriptCondition::PopularityAtLeast(a, 31)));
        assert!(game.condition_holds(&ScriptCondition::StressAtLeast(a, 60)));
        assert!(!game.condition_holds(&ScriptCondition::StressAtLeast(ArtistId(99), 0)));
        assert!(game.condition_holds(&ScriptCondition::WeeksSinceSigned(a, 3)));
        assert!(!game.condition_holds(&ScriptCondition::WeeksSinceSigned(a, 4)));
        assert!(!game.condition_holds(&ScriptCondition::Seen(ScriptId(1))));
        game.seen_scripts.push(ScriptId(1));
        assert!(game.condition_holds(&ScriptCondition::Seen(ScriptId(1))));
        assert!(game.condition_holds(&ScriptCondition::Chance(100)));
        assert!(!game.condition_holds(&ScriptCondition::Chance(0)));

        let present = ScriptCondition::ProspectPresent(ArtistId(99));
        assert!(!game.condition_holds(&present));
        game.current_visit = Some(LocationId(5));
        game.visit_day = 1;
        assert!(game.condition_holds(&present));
    }

    #[test]
    fn visit_queues_highest_priority_matching_script() {
        let mut game = game_with_cafe_prospect();
        let mut low = script(
            401,
            ScriptTrigger::Visit(LocationId(5)),
            vec![ScriptCondition::ProspectPresent(ArtistId(99))],
        );
        low.priority = 1;
        let mut high = script(402, ScriptTrigger::Visit(LocationId(5)), vec![]);
        high.priority = 5;
        let other = script(403, ScriptTrigger::Visit(LocationId(1)), vec![]);
        game.script_catalog = vec![low, high, other];
        game.process_command(GameCommand::VisitLocation {
            location: LocationId(5),
        });
        assert_eq!(game.script_queue, vec![ScriptId(402)]);

        // Leaving drops the unplayed visit script.
        game.process_command(GameCommand::LeaveLocation);
        assert!(game.script_queue.is_empty());
    }

    #[test]
    fn choose_dialogue_applies_effects_to_subject() {
        let mut game = default_game();
        let mut other = make_artist_with_popularity(0);
        other.id = ArtistId(2);
        game.artists.push(other);
        game.artists.push(make_artist_with_popularity(0));
        game.script_catalog = vec![script(1, ScriptTrigger::WeekStart, vec![])];

        game.process_command(GameCommand::ChooseDialogue {
            script_id: ScriptId(1),
            node_id: 0,
            choice: 0,
        });
        assert_eq!(game.artists[1].stats.stress, 10);
        assert_eq!(game.artists[1].image.cool, 5);
        assert_eq!(game.artists[0].stats.stress, 0, "non-subject untouched");
        assert_eq!(game.company.balance, Money(1_000_000 - 1_000));

        // Invalid choice index does nothing.
        game.process_command(GameCommand::ChooseDialogue {
            script_id: ScriptId(1),
            node_id: 0,
            choice: 3,
        });
        assert_eq!(game.artists[1].stats.stress, 10);
    }

    #[test]
    fn choose_dialogue_changes_unsigned_prospect_image() {
        let mut game = default_game();
        game.prospects.push(make_prospect());
        let mut s = script(1, ScriptTrigger::WeekStart, vec![]);
        s.subject = Some(ArtistId(99));
        game.script_catalog = vec![s];
        game.process_command(GameCommand::ChooseDialogue {
            script_id: ScriptId(1),
            node_id: 0,
            choice: 0,
        });
        assert_eq!(game.prospects[0].definition.image.cool, 5);
    }

    #[test]
    fn finish_script_marks_seen_and_non_repeatable_does_not_requeue() {
        let mut game = default_game();
        game.artists.push(make_artist_with_popularity(0));
        let once = script(1, ScriptTrigger::WeekStart, vec![]);
        let mut again = script(2, ScriptTrigger::WeekStart, vec![]);
        again.repeatable = true;
        game.script_catalog = vec![once, again];

        game.queue_week_start_scripts();
        assert_eq!(game.script_queue.len(), 2);
        // Already queued scripts are not queued twice.
        game.queue_week_start_scripts();
        assert_eq!(game.script_queue.len(), 2);

        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(1),
        });
        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(2),
        });
        game.process_command(GameCommand::FinishScript {
            script_id: ScriptId(2),
        });
        assert!(game.script_queue.is_empty());
        assert_eq!(game.seen_scripts, vec![ScriptId(1), ScriptId(2)]);

        game.process_command(GameCommand::AdvanceWeek);
        assert_eq!(game.script_queue, vec![ScriptId(2)]);
    }

    #[test]
    fn week_start_scripts_capped_and_sorted_by_priority() {
        let mut game = default_game();
        let mut scripts: Vec<ScriptDef> = (1..=3)
            .map(|i| script(i, ScriptTrigger::WeekStart, vec![]))
            .collect();
        scripts[0].priority = 1;
        scripts[1].priority = 9;
        scripts[2].priority = 5;
        game.script_catalog = scripts;
        game.queue_week_start_scripts();
        assert_eq!(game.script_queue, vec![ScriptId(2), ScriptId(3)]);
    }

    #[test]
    fn sign_artist_records_signed_week() {
        let mut game = default_game();
        game.calendar.total_weeks_elapsed = 7;
        game.prospects.push(make_prospect());
        game.process_command(GameCommand::SignArtist {
            prospect_index: 0,
            commission_adjustment: 0,
            stage_name: None,
        });
        assert_eq!(game.artists[0].signed_week, 7);
    }

    #[test]
    fn office_upgrade_raises_artist_cap() {
        let mut game = game_with_office_data();
        assert_eq!(game.company.max_artists, 3);
        game.process_command(GameCommand::UpgradeOffice);
        assert_eq!(game.company.max_artists, 4);
        game.process_command(GameCommand::DowngradeOffice);
        assert_eq!(game.company.max_artists, 3);
    }

    // --- Endings with the shipped data ---

    /// Every script in `data/scripts`, as the game loads them.
    fn shipped_scripts() -> Vec<ScriptDef> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/scripts");
        let mut out = vec![];
        for entry in std::fs::read_dir(dir).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            out.extend(ron::from_str::<Vec<ScriptDef>>(&text).unwrap());
        }
        out
    }

    /// The whole roster that has stories: the starting artist and every prospect.
    const CAST: [(u32, &str); 6] = [
        (1, "林夢華"),
        (10, "田中雪"),
        (11, "陳瑞克"),
        (12, "林美琳"),
        (13, "蘇芷晴"),
        (14, "高子翔"),
    ];

    fn ending_game() -> GameState {
        let mut game = default_game();
        game.script_catalog = shipped_scripts();
        for (id, name) in CAST {
            let mut a = make_artist_with_popularity(0);
            a.id = ArtistId(id);
            a.name = name.to_string();
            game.artists.push(a);
        }
        game
    }

    fn queued_names(game: &GameState) -> Vec<String> {
        game.script_queue
            .iter()
            .map(|id| {
                let s = game.script_catalog.iter().find(|s| s.id == *id).unwrap();
                s.name.clone()
            })
            .collect()
    }

    #[test]
    fn shipped_endings_follow_awards_and_bankruptcy() {
        for (awards, want) in [
            (0, "結局・還在路上"),
            (1, "結局・第一座獎盃"),
            (3, "結局・三冠之夜"),
        ] {
            let mut game = ending_game();
            for _ in 0..awards {
                game.awards_won.push((ArtistId(99), AwardId(1)));
            }
            game.phase = GamePhase::PostEnding;
            game.queue_ending_script();
            let names = queued_names(&game);
            assert_eq!(names[0], want, "{awards} awards");
            // then one epilogue per artist, in roster order
            let epilogues: Vec<String> = CAST.iter().map(|(_, n)| format!("尾聲・{n}")).collect();
            assert_eq!(names[1..], epilogues[..], "{awards} awards");
        }

        let mut game = ending_game();
        game.company.balance = Money(-1);
        game.company.consecutive_negative_weeks = 4;
        game.phase = GamePhase::GameOver;
        game.queue_ending_script();
        assert_eq!(queued_names(&game), vec!["結局・熄燈".to_string()]);
    }

    #[test]
    fn shipped_epilogues_pick_the_best_variant_per_artist() {
        let priority_of = |game: &GameState| -> Vec<i32> {
            game.script_queue[1..]
                .iter()
                .map(|id| {
                    game.script_catalog
                        .iter()
                        .find(|s| s.id == *id)
                        .unwrap()
                        .priority
                })
                .collect()
        };
        // plain
        let mut game = ending_game();
        game.phase = GamePhase::PostEnding;
        game.queue_ending_script();
        assert_eq!(priority_of(&game), vec![0; CAST.len()]);
        // famous
        let mut game = ending_game();
        for a in &mut game.artists {
            a.stats.recognition = 2_000;
        }
        game.phase = GamePhase::PostEnding;
        game.queue_ending_script();
        assert_eq!(priority_of(&game), vec![10; CAST.len()]);
        // award winners (beats fame)
        let mut game = ending_game();
        for a in &mut game.artists {
            a.stats.recognition = 2_000;
            game.awards_won.push((a.id, AwardId(1)));
        }
        game.phase = GamePhase::PostEnding;
        game.queue_ending_script();
        assert_eq!(priority_of(&game), vec![20; CAST.len()]);
    }
}
