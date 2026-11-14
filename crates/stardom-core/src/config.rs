use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub goal_years: u32,
    pub retirement_age: u32,
    pub max_artists: u32,
    pub starting_balance: i64,
    #[serde(default = "default_crisis_base_chance")]
    pub crisis_base_chance: u32,
    /// Par success score per required recognition tier (Unknown..Superstar);
    /// score / par decides the gig outcome.
    #[serde(default = "default_gig_par")]
    pub gig_par: [i32; 6],
    /// Charm counts this much toward every gig's score (stage presence).
    #[serde(default = "default_gig_charm_weight")]
    pub gig_charm_weight: f64,
    /// Rent, utilities and staff, paid every week on top of the office tier's upkeep.
    #[serde(default = "default_base_weekly_upkeep")]
    pub base_weekly_upkeep: i64,
    /// Roll each day of training and jobs for success; off = every day is a
    /// plain success (deterministic tests and simulation).
    #[serde(default = "default_true")]
    pub daily_rolls: bool,
    /// Length of an artist contract (and of each renewal), in weeks.
    #[serde(default = "default_contract_weeks")]
    pub contract_weeks: u32,
}

fn default_contract_weeks() -> u32 {
    52
}

fn default_true() -> bool {
    true
}

fn default_base_weekly_upkeep() -> i64 {
    7_000
}

fn default_crisis_base_chance() -> u32 {
    5
}

fn default_gig_par() -> [i32; 6] {
    [80, 300, 1_000, 2_500, 5_000, 9_000]
}

fn default_gig_charm_weight() -> f64 {
    0.5
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            goal_years: 3,
            retirement_age: 40,
            max_artists: 3,
            starting_balance: 1_000_000,
            crisis_base_chance: 5,
            gig_par: default_gig_par(),
            gig_charm_weight: default_gig_charm_weight(),
            base_weekly_upkeep: default_base_weekly_upkeep(),
            daily_rolls: true,
            contract_weeks: default_contract_weeks(),
        }
    }
}

impl Settings {
    pub fn load_from_str(toml_str: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(toml_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings() {
        let s = Settings::default();
        assert_eq!(s.goal_years, 3);
        assert_eq!(s.retirement_age, 40);
        assert_eq!(s.max_artists, 3);
        assert_eq!(s.starting_balance, 1_000_000);
    }

    #[test]
    fn load_from_toml_string() {
        let toml_str = r#"
goal_years = 5
retirement_age = 45
max_artists = 6
starting_balance = 2000000
crisis_base_chance = 10
"#;
        let s = Settings::load_from_str(toml_str).unwrap();
        assert_eq!(s.goal_years, 5);
        assert_eq!(s.retirement_age, 45);
        assert_eq!(s.max_artists, 6);
        assert_eq!(s.starting_balance, 2_000_000);
        assert_eq!(s.crisis_base_chance, 10);
    }

    #[test]
    fn fields_left_out_keep_their_defaults() {
        let s = Settings::load_from_str("starting_balance = 50_000_000\n").unwrap();
        assert_eq!(s.starting_balance, 50_000_000);
        assert_eq!(s.goal_years, 3);
        assert_eq!(s.contract_weeks, 52);
        assert!(s.daily_rolls);
    }

    #[test]
    fn the_shipped_settings_file_parses() {
        let text = include_str!("../../../config/settings.toml");
        Settings::load_from_str(text).unwrap();
    }
}
