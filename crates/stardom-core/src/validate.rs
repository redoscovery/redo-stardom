//! Content checks for the `data/` directory: every RON file parses as its
//! type, and cross-references hold (script speakers, node jumps, location
//! slugs, event pictures…). Used by the data test and by the data editor.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::award::AwardDef;
use crate::crisis::CrisisDef;
use crate::data_loader::ArtistDefinition;
use crate::gig::{GigCategory, GigDef};
use crate::job::JobDef;
use crate::leisure::{PhotoShootDef, TripDef};
use crate::location::LocationDef;
use crate::narrative::{ScriptCondition, ScriptDef, ScriptTrigger};
use crate::office::OfficeUpgradeDef;
use crate::outfit::OutfitDef;
use crate::recruitment::ArtistProspect;
use crate::stats::RecognitionTier;
use crate::training::TrainingDef;
use crate::types::ArtistId;

/// Names that may speak in scripts (besides `{name}` for scripts with a subject).
pub const SPEAKERS: [&str; 14] = [
    "經紀人",
    "周曉雯",
    "林夢華",
    "田中雪",
    "林美琳",
    "陳瑞克",
    "蘇芷晴",
    "高子翔",
    "王製作",
    "張企劃",
    "莉莎總監",
    "阿May店長",
    "粉絲",
    "記者",
];

/// Which type a data file holds, from its path relative to `data/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataKind {
    /// A single `ArtistDefinition` (not a list).
    SampleArtist,
    Prospects,
    Awards,
    Crises,
    Gigs,
    Jobs,
    Locations,
    Offices,
    Outfits,
    PhotoShoots,
    Scripts,
    Training,
    Trips,
}

impl DataKind {
    /// `rel` is like `gigs/default_gigs.ron`.
    pub fn of(rel: &str) -> Option<Self> {
        let dir = rel.split('/').next()?;
        Some(match (dir, rel) {
            (_, "artists/sample_artist.ron") => Self::SampleArtist,
            (_, "artists/default_prospects.ron") => Self::Prospects,
            ("awards", _) => Self::Awards,
            ("crises", _) => Self::Crises,
            ("gigs", _) => Self::Gigs,
            ("jobs", _) => Self::Jobs,
            ("locations", _) => Self::Locations,
            ("offices", _) => Self::Offices,
            ("outfits", _) => Self::Outfits,
            ("photoshoots", _) => Self::PhotoShoots,
            ("scripts", _) => Self::Scripts,
            ("training", _) => Self::Training,
            ("trips", _) => Self::Trips,
            _ => return None,
        })
    }
}

/// Every `.ron` file under `data/`, as (path relative to `data/`, full path), sorted.
pub fn data_files(data_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let Ok(dirs) = std::fs::read_dir(data_dir) else {
        return out;
    };
    for dir in dirs.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten().map(|e| e.path()) {
            if file.extension().is_some_and(|x| x == "ron") {
                let rel = format!(
                    "{}/{}",
                    dir.file_name().unwrap_or_default().to_string_lossy(),
                    file.file_name().unwrap_or_default().to_string_lossy()
                );
                out.push((rel, file));
            }
        }
    }
    out.sort();
    out
}

#[derive(Default)]
struct Data {
    prospects: Vec<ArtistProspect>,
    gigs: Vec<GigDef>,
    locations: Vec<LocationDef>,
    scripts: Vec<ScriptDef>,
    jobs: Vec<JobDef>,
}

fn parse<T: DeserializeOwned>(path: &Path, rel: &str, errors: &mut Vec<String>) -> Option<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            errors.push(format!("{rel}: {e}"));
            return None;
        }
    };
    match ron::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("{rel}: {e}"));
            None
        }
    }
}

/// Check the whole `data/` directory under the repo `root`. Returns one line
/// per problem; empty means everything is fine.
pub fn validate(root: &Path) -> Vec<String> {
    let mut errors = vec![];
    let mut data = Data::default();
    for (rel, path) in data_files(&root.join("data")) {
        let e = &mut errors;
        match DataKind::of(&rel) {
            Some(DataKind::SampleArtist) => drop(parse::<ArtistDefinition>(&path, &rel, e)),
            Some(DataKind::Prospects) => data.prospects = parse(&path, &rel, e).unwrap_or_default(),
            Some(DataKind::Gigs) => data.gigs = parse(&path, &rel, e).unwrap_or_default(),
            Some(DataKind::Locations) => data.locations = parse(&path, &rel, e).unwrap_or_default(),
            Some(DataKind::Scripts) => data
                .scripts
                .extend(parse::<Vec<ScriptDef>>(&path, &rel, e).unwrap_or_default()),
            Some(DataKind::Awards) => drop(parse::<Vec<AwardDef>>(&path, &rel, e)),
            Some(DataKind::Crises) => drop(parse::<Vec<CrisisDef>>(&path, &rel, e)),
            Some(DataKind::Jobs) => data.jobs = parse(&path, &rel, e).unwrap_or_default(),
            Some(DataKind::Offices) => drop(parse::<Vec<OfficeUpgradeDef>>(&path, &rel, e)),
            Some(DataKind::Outfits) => drop(parse::<Vec<OutfitDef>>(&path, &rel, e)),
            Some(DataKind::Training) => drop(parse::<Vec<TrainingDef>>(&path, &rel, e)),
            Some(DataKind::PhotoShoots) => drop(parse::<Vec<PhotoShootDef>>(&path, &rel, e)),
            Some(DataKind::Trips) => drop(parse::<Vec<TripDef>>(&path, &rel, e)),
            None => e.push(format!(
                "{rel}: unknown data file (register it in validate::DataKind)"
            )),
        }
    }
    check(root, &data, &mut errors);
    errors
}

fn check(root: &Path, data: &Data, errors: &mut Vec<String>) {
    let mut fail = |ok: bool, msg: String| {
        if !ok {
            errors.push(msg);
        }
    };

    // Locations: 7 with unique ids and slugs; prospects point at a slug.
    let slugs: HashSet<&str> = data.locations.iter().map(|l| l.slug.as_str()).collect();
    let loc_ids: HashSet<_> = data.locations.iter().map(|l| l.id).collect();
    fail(
        data.locations.len() == 7,
        format!("locations: expected 7, found {}", data.locations.len()),
    );
    fail(
        slugs.len() == data.locations.len(),
        "locations: duplicate slug".into(),
    );
    fail(
        loc_ids.len() == data.locations.len(),
        "locations: duplicate id".into(),
    );
    for p in &data.prospects {
        fail(
            slugs.contains(p.location.as_str()),
            format!(
                "prospect {}: unknown location {}",
                p.definition.name, p.location
            ),
        );
    }

    // Gigs: every category has gigs; every gig location has an Unknown-tier gig.
    let gig_ids: HashSet<_> = data.gigs.iter().map(|g| g.id).collect();
    fail(
        gig_ids.len() == data.gigs.len(),
        "gigs: duplicate GigId".into(),
    );
    for cat in GigCategory::ALL {
        fail(
            data.gigs.iter().any(|g| g.category == cat),
            format!("gigs: no {cat:?} gig"),
        );
    }
    for loc in &data.locations {
        let cats = loc.gig_categories();
        if !cats.is_empty() {
            fail(
                data.gigs.iter().any(|g| {
                    cats.contains(&g.category)
                        && g.required_recognition_tier == RecognitionTier::Unknown
                }),
                format!("{} has no Unknown-tier gig", loc.name),
            );
        }
    }

    // Scripts
    let script_ids: HashSet<_> = data.scripts.iter().map(|s| s.id).collect();
    fail(
        script_ids.len() == data.scripts.len(),
        "scripts: duplicate ScriptId".into(),
    );
    for j in &data.jobs {
        if let Some(scene) = &j.scene {
            let path = root.join(format!("assets/sprites/events/{scene}.png"));
            fail(
                path.exists(),
                format!("{}: missing scene {}", j.name, path.display()),
            );
        }
    }
    // Every recruitable artist gets a meeting scene and an epilogue.
    for p in &data.prospects {
        let id = p.definition.id;
        let name = &p.definition.name;
        let has = |want: fn(&ScriptTrigger) -> bool| {
            data.scripts
                .iter()
                .any(|s| s.subject == Some(id) && want(&s.trigger))
        };
        fail(
            has(|t| matches!(t, ScriptTrigger::Visit(_))),
            format!("prospect {name}: no meeting script (Visit trigger with subject)"),
        );
        fail(
            has(|t| matches!(t, ScriptTrigger::Epilogue)),
            format!("prospect {name}: no epilogue"),
        );
    }
    let mut artist_ids: HashSet<ArtistId> =
        data.prospects.iter().map(|p| p.definition.id).collect();
    artist_ids.insert(ArtistId(1));
    for s in &data.scripts {
        let name = &s.name;
        let node_ids: HashSet<u32> = s.nodes.iter().map(|n| n.id).collect();
        fail(
            node_ids.len() == s.nodes.len(),
            format!("{name}: duplicate node id"),
        );
        if s.repeatable && s.any_artist {
            fail(
                s.cooldown_weeks > 0,
                format!("{name}: repeatable event needs a cooldown"),
            );
        }
        if let Some(cg) = &s.cg {
            let path = root.join(format!("assets/sprites/events/{cg}.png"));
            fail(
                path.exists(),
                format!("{name}: missing CG {}", path.display()),
            );
        }
        let has_subject = s.any_artist || s.subject.is_some();
        for n in &s.nodes {
            fail(
                SPEAKERS.contains(&n.speaker.as_str()) || (has_subject && n.speaker == "{name}"),
                format!("{name}: unknown speaker {}", n.speaker),
            );
            let targets = n
                .next
                .iter()
                .chain(n.choices.iter().flat_map(|c| &c.next_node));
            for t in targets {
                fail(
                    node_ids.contains(t),
                    format!("{name}: node {} jumps to missing node {t}", n.id),
                );
            }
        }
        if let Some(subject) = s.subject {
            fail(
                artist_ids.contains(&subject),
                format!("{name}: unknown subject"),
            );
        }
        if s.trigger == ScriptTrigger::Epilogue {
            fail(
                s.subject.is_some(),
                format!("{name}: epilogue needs a subject"),
            );
        }
        if let ScriptTrigger::Visit(loc) = s.trigger {
            fail(loc_ids.contains(&loc), format!("{name}: unknown location"));
        }
        for c in &s.conditions {
            match c {
                ScriptCondition::Seen(id) => fail(
                    script_ids.contains(id),
                    format!("{name}: Seen unknown script"),
                ),
                ScriptCondition::ArtistSigned(id)
                | ScriptCondition::ArtistNotSigned(id)
                | ScriptCondition::ProspectPresent(id)
                | ScriptCondition::PopularityAtLeast(id, _)
                | ScriptCondition::StressAtLeast(id, _)
                | ScriptCondition::WeeksSinceSigned(id, _)
                | ScriptCondition::AwardWonBy(id)
                | ScriptCondition::RecognitionAtLeast(id, _) => fail(
                    artist_ids.contains(id),
                    format!("{name}: condition on unknown artist"),
                ),
                ScriptCondition::MonthBetween(from, to) => fail(
                    1 <= *from && from <= to && *to <= 12,
                    format!("{name}: bad month range"),
                ),
                ScriptCondition::SubjectAtLeast(..) | ScriptCondition::SubjectAtMost(..) => fail(
                    has_subject,
                    format!("{name}: subject condition without a subject"),
                ),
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
            fail(
                (6..=14).contains(&s.nodes.len()),
                format!("{name}: {} nodes (want 6–14)", s.nodes.len()),
            );
            fail(
                s.nodes
                    .iter()
                    .any(|n| n.choices.iter().any(|c| !c.effects.is_empty())),
                format!("{name}: needs a choice with effects"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn all_data_files_parse_and_cross_reference() {
        let errors = validate(&root());
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    #[test]
    fn every_data_file_has_a_kind() {
        let files = data_files(&root().join("data"));
        assert!(files.len() > 10);
        for (rel, _) in files {
            assert!(DataKind::of(&rel).is_some(), "{rel}");
        }
    }

    #[test]
    fn missing_job_scene_is_reported() {
        let data = Data {
            jobs: ron::from_str(
                r#"[JobDef(id: JobId(1), name: "x", pay: 0, skill_gains: [], skill_losses: [],
                    recognition_gain: 0, stress_change: 0, required_recognition_tier: Unknown,
                    scene: Some("act-nowhere"))]"#,
            )
            .unwrap(),
            ..Data::default()
        };
        let mut errors = vec![];
        check(&root(), &data, &mut errors);
        assert!(
            errors.iter().any(|e| e.contains("missing scene")),
            "{errors:?}"
        );
    }

    #[test]
    fn prospect_without_story_is_reported() {
        let mut data = Data::default();
        let text =
            std::fs::read_to_string(root().join("data/artists/default_prospects.ron")).unwrap();
        data.prospects = ron::from_str(&text).unwrap();
        let mut errors = vec![];
        check(&root(), &data, &mut errors);
        assert!(
            errors.iter().any(|e| e.contains("no meeting script")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.contains("no epilogue")),
            "{errors:?}"
        );
    }

    #[test]
    fn broken_jump_is_reported() {
        let mut data = Data::default();
        let script: Vec<ScriptDef> = ron::from_str(
            r#"[ScriptDef(id: ScriptId(1), name: "x", trigger: Ending, conditions: [],
                subject: None, repeatable: false, priority: 0,
                nodes: [DialogueNode(id: 0, speaker: "經紀人", text: "", choices: [],
                    next: Some(5), condition: None)])]"#,
        )
        .unwrap();
        data.scripts = script;
        let mut errors = vec![];
        check(&root(), &data, &mut errors);
        assert!(
            errors.iter().any(|e| e.contains("missing node 5")),
            "{errors:?}"
        );
    }
}
