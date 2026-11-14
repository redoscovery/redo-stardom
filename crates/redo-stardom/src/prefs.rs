//! Player preferences for how the game is presented (not game rules, so they
//! live in the app and are not part of save games).
//! Stored in `config/preferences.toml`, relative to the cwd like `data/`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const PATH: &str = "config/preferences.toml";

/// How the "this week" show plays the artists' weeks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeekShowMode {
    /// One artist's week after another, each on a big stage.
    #[default]
    OneByOne,
    /// Everyone's week at the same time, in a grid.
    AllAtOnce,
}

impl WeekShowMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::OneByOne => "逐位播放",
            Self::AllAtOnce => "一次全部",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::OneByOne => Self::AllAtOnce,
            Self::AllAtOnce => Self::OneByOne,
        }
    }
}

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub week_show: WeekShowMode,
    /// Sound effects on.
    pub sound: bool,
    /// Background music on.
    pub music: bool,
    /// Play a mini-game for each gig that wraps up (otherwise auto-resolve).
    pub minigames: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            week_show: WeekShowMode::default(),
            sound: true,
            music: true,
            minigames: true,
        }
    }
}

impl Preferences {
    /// Read the preferences file; missing or invalid means defaults.
    /// `REDO_STARDOM_MUTE` turns sound and music off for this run (not saved).
    pub fn load() -> Self {
        let mut prefs: Self = std::fs::read_to_string(PATH)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        if std::env::var_os("REDO_STARDOM_MUTE").is_some() {
            prefs.sound = false;
            prefs.music = false;
        }
        prefs
    }

    pub fn save(&self) {
        let Ok(text) = toml::to_string(self) else {
            return;
        };
        if let Err(e) = std::fs::write(PATH, text) {
            eprintln!("could not write {PATH}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_one_by_one_and_round_trips() {
        assert_eq!(Preferences::default().week_show, WeekShowMode::OneByOne);
        let p = Preferences {
            week_show: WeekShowMode::AllAtOnce,
            sound: false,
            music: false,
            minigames: false,
        };
        let text = toml::to_string(&p).unwrap();
        assert_eq!(
            text.trim(),
            "week_show = \"all_at_once\"\nsound = false\nmusic = false\nminigames = false"
        );
        let back: Preferences = toml::from_str(&text).unwrap();
        assert_eq!(back.week_show, WeekShowMode::AllAtOnce);
        assert!(!back.sound);
        assert!(!back.music);
        assert!(!back.minigames);
        // an old file without `sound`, `music` or `minigames` keeps them on
        let old: Preferences = toml::from_str("week_show = \"one_by_one\"").unwrap();
        assert_eq!(old.week_show, WeekShowMode::OneByOne);
        assert!(old.sound);
        assert!(old.music);
        assert!(old.minigames);
    }
}
