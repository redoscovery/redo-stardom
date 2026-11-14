//! Background music. Every frame `play_bgm` works out what is on screen
//! (`Screen` → `pick` → a `Bgm` cue). A cue names one or more files under
//! `assets/audio/bgm/`, most specific first, and the first one that exists
//! plays on a loop; a cue with no file is silence. Replacing a track is just
//! dropping an `.ogg` with the right name into that folder (list and specs
//! in `docs/bgm.md`). The folder is read once at startup.

use bevy::audio::Volume;
use bevy::prelude::*;
use stardom_core::minigame::MiniGameKind;
use stardom_core::narrative::ScriptTrigger;
use std::collections::{HashMap, HashSet};

use crate::game_bridge::GameWorld;
use crate::prefs::Preferences;
use crate::scene::CurrentScene;
use crate::states::AppState;
use crate::ui::ending::EndingCard;
use crate::ui::minigame::MiniGameRun;
use crate::ui::week_report::WeekReport;
use crate::ui::week_show::WeekShow;

/// Folder under `assets/`.
const DIR: &str = "audio/bgm";
/// Music sits under the sound effects.
const VOLUME: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bgm {
    Title,
    Office,
    Map,
    /// At a location, by its slug.
    Location(String),
    /// The week's show and the report after it.
    Week,
    Crisis,
    Ceremony,
    Renewal,
    /// Ending and epilogue scripts and the ending card.
    Ending,
    /// A mini-game's title or result card.
    MiniGame,
    /// A mini-game being played.
    Playing(MiniGameKind),
}

impl Bgm {
    /// File names (without `.ogg`) to try, in order.
    pub fn files(&self) -> Vec<String> {
        let one = |s: &str| vec![s.to_string()];
        match self {
            Bgm::Title => one("title"),
            Bgm::Office => one("office"),
            Bgm::Map => one("map"),
            Bgm::Location(slug) => vec![format!("location-{slug}"), "location".into()],
            Bgm::Week => one("week"),
            Bgm::Crisis => one("crisis"),
            Bgm::Ceremony => one("ceremony"),
            Bgm::Renewal => vec!["renewal".into(), "office".into()],
            Bgm::Ending => one("ending"),
            Bgm::MiniGame => one("minigame"),
            Bgm::Playing(kind) => vec![format!("minigame-{}", kind.slug()), "minigame".into()],
        }
    }

    /// The first of `files` that is in `available`.
    pub fn resolve(&self, available: &HashSet<String>) -> Option<String> {
        self.files().into_iter().find(|f| available.contains(f))
    }
}

/// What is on screen, as far as the music cares.
#[derive(Debug, Default)]
pub struct Screen<'a> {
    pub menu: bool,
    /// A mini-game run is up; `Some(kind)` while one is being played.
    pub minigame: Option<Option<MiniGameKind>>,
    /// The week's show or report is up.
    pub week: bool,
    pub ceremony: bool,
    pub ending: bool,
    pub crisis: bool,
    pub renewal: bool,
    /// Slug of the location being visited, if any.
    pub location: Option<&'a str>,
    pub map: bool,
}

/// The cue for the front-most thing on screen (same order the modals stack).
pub fn pick(s: &Screen) -> Bgm {
    if s.menu {
        return Bgm::Title;
    }
    if let Some(kind) = s.minigame {
        return kind.map_or(Bgm::MiniGame, Bgm::Playing);
    }
    if s.week {
        return Bgm::Week;
    }
    if s.ceremony {
        return Bgm::Ceremony;
    }
    if s.ending {
        return Bgm::Ending;
    }
    if s.crisis {
        return Bgm::Crisis;
    }
    if s.renewal {
        return Bgm::Renewal;
    }
    if let Some(slug) = s.location {
        return Bgm::Location(slug.to_string());
    }
    if s.map { Bgm::Map } else { Bgm::Office }
}

/// The tracks found in `assets/audio/bgm/`, and the one playing.
#[derive(Resource, Default)]
pub struct BgmPlayer {
    available: HashSet<String>,
    /// Every track, loaded up front so a mini-game's music starts on time.
    handles: HashMap<String, Handle<AudioSource>>,
    /// File name and the entity playing it.
    current: Option<(String, Entity)>,
}

pub fn scan_bgm(mut commands: Commands, assets: Res<AssetServer>) {
    let dir = std::path::Path::new("assets").join(DIR);
    let available: HashSet<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension()? == "ogg").then(|| path.file_stem()?.to_str().map(String::from))?
        })
        .collect();
    let handles = available
        .iter()
        .map(|f| (f.clone(), assets.load(format!("{DIR}/{f}.ogg"))))
        .collect();
    commands.insert_resource(BgmPlayer {
        available,
        handles,
        current: None,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn play_bgm(
    mut commands: Commands,
    mut player: ResMut<BgmPlayer>,
    prefs: Res<Preferences>,
    state: Res<State<AppState>>,
    scene: Res<CurrentScene>,
    game: Option<Res<GameWorld>>,
    minigames: Option<Res<MiniGameRun>>,
    show: Option<Res<WeekShow>>,
    report: Option<Res<WeekReport>>,
    ending: Res<EndingCard>,
) {
    let menu = *state.get() == AppState::MainMenu;
    let game = game.as_ref().map(|g| &g.0).filter(|_| !menu);
    let location = match (&*scene, game) {
        (CurrentScene::Location(id), Some(g)) => g
            .location_catalog
            .iter()
            .find(|l| l.id == *id)
            .map(|l| l.slug.as_str()),
        _ => None,
    };
    let ending_script = game.is_some_and(|g| {
        g.script_queue.first().is_some_and(|id| {
            g.script_catalog.iter().any(|s| {
                s.id == *id && matches!(s.trigger, ScriptTrigger::Ending | ScriptTrigger::Epilogue)
            })
        })
    });
    let screen = Screen {
        menu: menu || game.is_none(),
        minigame: minigames.map(|m| m.playing_kind()),
        week: show.is_some() || report.is_some(),
        ceremony: game.is_some_and(|g| !g.pending_ceremonies.is_empty()),
        ending: ending_script || ending.showing(),
        crisis: game.is_some_and(|g| !g.active_crises.is_empty()),
        renewal: game.is_some_and(|g| !g.pending_renewals.is_empty()),
        location,
        map: *scene == CurrentScene::Map,
    };
    let want = if prefs.music {
        pick(&screen).resolve(&player.available)
    } else {
        None
    };
    if want.as_deref() == player.current.as_ref().map(|(f, _)| f.as_str()) {
        return;
    }
    if let Some((_, entity)) = player.current.take() {
        commands.entity(entity).despawn();
    }
    info!("bgm: {}", want.as_deref().unwrap_or("(silence)"));
    if let Some(file) = want
        && let Some(handle) = player.handles.get(&file).cloned()
    {
        let entity = commands
            .spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(VOLUME)),
            ))
            .id();
        player.current = Some((file, entity));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_front_most_screen_picks_the_music() {
        assert_eq!(pick(&Screen::default()), Bgm::Office);
        assert_eq!(
            pick(&Screen {
                map: true,
                ..default()
            }),
            Bgm::Map
        );
        assert_eq!(
            pick(&Screen {
                location: Some("cafe"),
                crisis: true,
                ..default()
            }),
            Bgm::Crisis
        );
        // the week report sits over the ceremony waiting behind it
        assert_eq!(
            pick(&Screen {
                week: true,
                ceremony: true,
                ..default()
            }),
            Bgm::Week
        );
        assert_eq!(
            pick(&Screen {
                minigame: Some(None),
                week: true,
                ..default()
            }),
            Bgm::MiniGame
        );
        assert_eq!(
            pick(&Screen {
                minigame: Some(Some(MiniGameKind::Rhythm)),
                ..default()
            }),
            Bgm::Playing(MiniGameKind::Rhythm)
        );
        assert_eq!(
            pick(&Screen {
                menu: true,
                ending: true,
                ..default()
            }),
            Bgm::Title
        );
    }

    #[test]
    fn a_missing_track_falls_back_or_stays_silent() {
        let have = |names: &[&str]| names.iter().map(|s| s.to_string()).collect();
        let tv = Bgm::Location("tv-station".into());
        assert_eq!(tv.resolve(&have(&["location"])), Some("location".into()));
        assert_eq!(
            tv.resolve(&have(&["location", "location-tv-station"])),
            Some("location-tv-station".into())
        );
        assert_eq!(tv.resolve(&have(&["office"])), None);
        assert_eq!(
            Bgm::Renewal.resolve(&have(&["office"])),
            Some("office".into())
        );
        assert_eq!(
            Bgm::Playing(MiniGameKind::Dash).resolve(&have(&["minigame"])),
            Some("minigame".into())
        );
    }

    /// Every location and mini-game has its own optional file name.
    #[test]
    fn specific_tracks_are_named_by_slug() {
        assert_eq!(
            Bgm::Playing(MiniGameKind::Rhythm).files()[0],
            "minigame-rhythm"
        );
        assert_eq!(
            Bgm::Location("record-company".into()).files()[0],
            "location-record-company"
        );
    }
}
