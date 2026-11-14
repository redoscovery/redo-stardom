pub mod artist;
pub mod attribute;
pub mod award;
pub mod calendar;
pub mod company;
pub mod config;
pub mod crisis;
pub mod data_loader;
pub mod game;
pub mod gig;
pub mod gig_pool;
pub mod job;
pub mod leisure;
pub mod location;
pub mod minigame;
pub mod narrative;
pub mod office;
pub mod outfit;
pub mod persona;
pub mod recruitment;
pub mod save;
pub mod scheduling;
pub mod stats;
pub mod training;
pub mod types;

#[cfg(test)]
mod integration_tests {
    use crate::config::Settings;
    use crate::data_loader::load_artist_definition;
    use crate::game::{GameCommand, GamePhase, GameState};
    use crate::job::JobDef;
    use crate::save::{load_from_string, save_to_string};
    use crate::stats::RecognitionTier;
    use crate::training::{PrimaryAttribute, SkillTarget, TrainingDef, TrainingTier};
    use crate::types::{JobId, Money, TrainingId};

    #[test]
    fn full_game_loop_with_activities() {
        let mut game = GameState::new(Settings::default());

        let ron_str = r#"
            ArtistDefinition(
                id: ArtistId(1),
                name: "Luna Star",
                starting_age: 18,
                base_attributes: BaseAttributes(stamina: 60, intellect: 55, empathy: 70, charm: 80),
                personality: PersonalitySpectrums(social: 30, thinking: -20, action: 10, stance: -40),
                traits: InnerTraits(confidence: 55, rebellion: 25),
                image: ImageTags(pure: 60, sexy: 20, cool: 40, intellectual: 30, funny: 10, mysterious: 50),
            )
        "#;
        let def = load_artist_definition(ron_str).unwrap();
        game.artists.push(def.into_artist());

        let training = TrainingDef {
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
        };

        let job = JobDef {
            id: JobId(1),
            name: "Street".to_string(),
            pay: 1_000,
            skill_gains: vec![(SkillTarget::Vocal, 10)],
            skill_losses: vec![],
            recognition_gain: 5,
            stress_change: 3,
            required_recognition_tier: RecognitionTier::Unknown,
        };

        // Alternate training, jobs, and rest for 10 weeks
        for i in 0..10 {
            if i % 3 == 2 {
                game.process_command(GameCommand::AssignRest { artist_index: 0 });
            } else if i % 3 == 0 {
                game.process_command(GameCommand::AssignTraining {
                    artist_index: 0,
                    training: training.clone(),
                });
            } else {
                game.process_command(GameCommand::AssignJob {
                    artist_index: 0,
                    job: job.clone(),
                });
            }
            game.process_command(GameCommand::AdvanceWeek);
        }

        // Artist should have gained skills
        assert!(game.artists[0].skills.vocal > 0);
        // Company balance should have changed (training costs - job income)
        assert_ne!(game.company.balance, Money(1_000_000));
        // Stress should be managed due to rest weeks
        assert!(game.artists[0].stats.stress < 50);
        // Game should still be in main phase
        assert_eq!(game.phase, GamePhase::MainGame);
    }

    #[test]
    fn save_and_load_preserves_artist_state() {
        let ron_str = r#"
            ArtistDefinition(
                id: ArtistId(1),
                name: "Luna Star",
                starting_age: 18,
                base_attributes: BaseAttributes(stamina: 60, intellect: 55, empathy: 70, charm: 80),
                personality: PersonalitySpectrums(social: 30, thinking: -20, action: 10, stance: -40),
                traits: InnerTraits(confidence: 55, rebellion: 25),
                image: ImageTags(pure: 60, sexy: 20, cool: 40, intellectual: 30, funny: 10, mysterious: 50),
            )
        "#;
        let def = load_artist_definition(ron_str).unwrap();

        let mut game = GameState::new(Settings::default());
        game.artists.push(def.into_artist());

        // Advance a few weeks so state is non-trivial
        for _ in 0..3 {
            game.process_command(GameCommand::AdvanceWeek);
        }

        let serialized = save_to_string(&game).expect("serialize");
        let loaded: GameState = load_from_string(&serialized).expect("deserialize");

        assert_eq!(loaded.artists.len(), 1);
        assert_eq!(loaded.artists[0].name, "Luna Star");
        assert_eq!(loaded.artists[0].age, game.artists[0].age);
        assert_eq!(
            loaded.artists[0].stats.popularity,
            game.artists[0].stats.popularity
        );
        assert_eq!(loaded.calendar.week, game.calendar.week);
        assert_eq!(loaded.company.balance, game.company.balance);
        assert_eq!(loaded.phase, GamePhase::MainGame);
    }
}

/// Parses every RON file under the workspace `data/` directory and checks
/// cross-references, so content mistakes fail `cargo test` instead of
/// silently loading as empty catalogs at runtime.
#[cfg(test)]
mod data_files {
    use crate::award::AwardDef;
    use crate::crisis::CrisisDef;
    use crate::data_loader::ArtistDefinition;
    use crate::gig::{GigCategory, GigDef};
    use crate::job::JobDef;
    use crate::location::LocationDef;
    use crate::narrative::{ScriptCondition, ScriptDef, ScriptTrigger};
    use crate::office::OfficeUpgradeDef;
    use crate::outfit::OutfitDef;
    use crate::recruitment::ArtistProspect;
    use crate::stats::RecognitionTier;
    use crate::training::TrainingDef;
    use crate::types::ArtistId;
    use serde::de::DeserializeOwned;
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    const SPEAKERS: [&str; 10] = [
        "經紀人",
        "周曉雯",
        "林夢華",
        "田中雪",
        "林美琳",
        "陳瑞克",
        "王製作",
        "張企劃",
        "莉莎總監",
        "阿May店長",
    ];

    fn data_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
    }

    fn parse<T: DeserializeOwned>(path: &Path) -> T {
        let text = std::fs::read_to_string(path).unwrap();
        ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    fn ron_files(dir: &Path) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "ron"))
            .collect();
        files.sort();
        files
    }

    #[derive(Default)]
    struct Data {
        prospects: Vec<ArtistProspect>,
        gigs: Vec<GigDef>,
        locations: Vec<LocationDef>,
        scripts: Vec<ScriptDef>,
    }

    fn load_all() -> Data {
        let mut data = Data::default();
        let root = data_dir();
        let mut subdirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for dir in subdirs {
            for file in ron_files(&dir) {
                let name = format!(
                    "{}/{}",
                    dir.file_name().unwrap().to_string_lossy(),
                    file.file_name().unwrap().to_string_lossy()
                );
                match name.as_str() {
                    "artists/sample_artist.ron" => {
                        parse::<ArtistDefinition>(&file);
                    }
                    "artists/default_prospects.ron" => data.prospects = parse(&file),
                    "gigs/default_gigs.ron" => data.gigs = parse(&file),
                    "locations/default_locations.ron" => data.locations = parse(&file),
                    _ if name.starts_with("scripts/") => {
                        data.scripts.extend(parse::<Vec<ScriptDef>>(&file))
                    }
                    _ if name.starts_with("awards/") => drop(parse::<Vec<AwardDef>>(&file)),
                    _ if name.starts_with("crises/") => drop(parse::<Vec<CrisisDef>>(&file)),
                    _ if name.starts_with("jobs/") => drop(parse::<Vec<JobDef>>(&file)),
                    _ if name.starts_with("offices/") => {
                        drop(parse::<Vec<OfficeUpgradeDef>>(&file))
                    }
                    _ if name.starts_with("outfits/") => drop(parse::<Vec<OutfitDef>>(&file)),
                    _ if name.starts_with("training/") => drop(parse::<Vec<TrainingDef>>(&file)),
                    _ if name.starts_with("photoshoots/") => {
                        drop(parse::<Vec<crate::leisure::PhotoShootDef>>(&file))
                    }
                    _ if name.starts_with("trips/") => {
                        drop(parse::<Vec<crate::leisure::TripDef>>(&file))
                    }
                    _ => panic!("unregistered data file {name}: add it to this test"),
                }
            }
        }
        data
    }

    #[test]
    fn all_data_files_parse_and_cross_reference() {
        let data = load_all();

        // Locations: 7 with unique ids and slugs; prospects point at a slug.
        assert_eq!(data.locations.len(), 7);
        let slugs: HashSet<&str> = data.locations.iter().map(|l| l.slug.as_str()).collect();
        let loc_ids: HashSet<_> = data.locations.iter().map(|l| l.id).collect();
        assert_eq!(slugs.len(), 7);
        assert_eq!(loc_ids.len(), 7);
        for p in &data.prospects {
            assert!(slugs.contains(p.location.as_str()), "{}", p.location);
        }

        // Gigs: every category has gigs, every gig location has a newcomer-friendly gig.
        for cat in GigCategory::ALL {
            assert!(data.gigs.iter().any(|g| g.category == cat), "{cat:?}");
        }
        for loc in &data.locations {
            let cats = loc.gig_categories();
            if !cats.is_empty() {
                assert!(
                    data.gigs.iter().any(|g| cats.contains(&g.category)
                        && g.required_recognition_tier == RecognitionTier::Unknown),
                    "{} has no Unknown-tier gig",
                    loc.name
                );
            }
        }

        // Scripts
        let script_ids: HashSet<_> = data.scripts.iter().map(|s| s.id).collect();
        assert_eq!(script_ids.len(), data.scripts.len(), "duplicate ScriptId");
        let mut artist_ids: HashSet<ArtistId> =
            data.prospects.iter().map(|p| p.definition.id).collect();
        artist_ids.insert(ArtistId(1));
        for s in &data.scripts {
            let node_ids: HashSet<u32> = s.nodes.iter().map(|n| n.id).collect();
            assert_eq!(
                node_ids.len(),
                s.nodes.len(),
                "{}: duplicate node id",
                s.name
            );
            for n in &s.nodes {
                assert!(
                    SPEAKERS.contains(&n.speaker.as_str()),
                    "{}: {}",
                    s.name,
                    n.speaker
                );
                let targets = n
                    .next
                    .iter()
                    .chain(n.choices.iter().flat_map(|c| &c.next_node));
                for t in targets {
                    assert!(node_ids.contains(t), "{}: node {} -> {t}", s.name, n.id);
                }
            }
            if let Some(subject) = s.subject {
                assert!(artist_ids.contains(&subject), "{}: subject", s.name);
            }
            if s.trigger == ScriptTrigger::Epilogue {
                assert!(s.subject.is_some(), "{}: epilogue needs a subject", s.name);
            }
            if let ScriptTrigger::Visit(loc) = s.trigger {
                assert!(loc_ids.contains(&loc), "{}: location", s.name);
            }
            for c in &s.conditions {
                match c {
                    ScriptCondition::Seen(id) => assert!(script_ids.contains(id), "{}", s.name),
                    ScriptCondition::ArtistSigned(id)
                    | ScriptCondition::ArtistNotSigned(id)
                    | ScriptCondition::ProspectPresent(id)
                    | ScriptCondition::PopularityAtLeast(id, _)
                    | ScriptCondition::StressAtLeast(id, _)
                    | ScriptCondition::WeeksSinceSigned(id, _)
                    | ScriptCondition::AwardWonBy(id)
                    | ScriptCondition::RecognitionAtLeast(id, _) => {
                        assert!(artist_ids.contains(id), "{}", s.name)
                    }
                    ScriptCondition::MinWeek(_)
                    | ScriptCondition::Chance(_)
                    | ScriptCondition::Bankrupt
                    | ScriptCondition::AwardsAtLeast(_) => {}
                }
            }
            if matches!(
                s.trigger,
                ScriptTrigger::Visit(_) | ScriptTrigger::WeekStart
            ) {
                assert!(
                    (6..=14).contains(&s.nodes.len()),
                    "{}: {} nodes",
                    s.name,
                    s.nodes.len()
                );
                assert!(
                    s.nodes
                        .iter()
                        .any(|n| n.choices.iter().any(|c| !c.effects.is_empty())),
                    "{}: needs a choice with effects",
                    s.name
                );
            }
        }
    }
}
