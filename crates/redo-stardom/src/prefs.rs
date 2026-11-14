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

#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub week_show: WeekShowMode,
}

impl Preferences {
    /// Read the preferences file; missing or invalid means defaults.
    pub fn load() -> Self {
        std::fs::read_to_string(PATH)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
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
        };
        let text = toml::to_string(&p).unwrap();
        assert_eq!(text.trim(), "week_show = \"all_at_once\"");
        let back: Preferences = toml::from_str(&text).unwrap();
        assert_eq!(back.week_show, WeekShowMode::AllAtOnce);
        let empty: Preferences = toml::from_str("").unwrap();
        assert_eq!(empty.week_show, WeekShowMode::OneByOne);
    }
}
