use serde::{Deserialize, Serialize};

use crate::gig::GigCategory;
pub use crate::types::LocationId;

/// What the player can do at a city-map location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocationService {
    Gigs(Vec<GigCategory>),
    Shop,
    Scout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocationDef {
    pub id: LocationId,
    pub slug: String,
    pub name: String,
    pub services: Vec<LocationService>,
    /// Speaker name of the person in charge; `None` for scouting spots.
    pub host: Option<String>,
    /// Line shown on entry when no script plays.
    pub greeting: String,
}

impl LocationDef {
    /// All gig categories offered here.
    pub fn gig_categories(&self) -> Vec<GigCategory> {
        self.services
            .iter()
            .flat_map(|s| match s {
                LocationService::Gigs(cats) => cats.clone(),
                _ => vec![],
            })
            .collect()
    }

    pub fn has_shop(&self) -> bool {
        self.services.contains(&LocationService::Shop)
    }

    pub fn has_scout(&self) -> bool {
        self.services.contains(&LocationService::Scout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_services_helpers() {
        let loc: LocationDef = ron::from_str(
            r#"LocationDef(
                id: LocationId(1),
                slug: "tv-station",
                name: "電視台",
                services: [Gigs([FilmTv, Variety])],
                host: Some("王製作"),
                greeting: "來啦。",
            )"#,
        )
        .unwrap();
        assert_eq!(
            loc.gig_categories(),
            vec![GigCategory::FilmTv, GigCategory::Variety]
        );
        assert!(!loc.has_shop());
        assert!(!loc.has_scout());
    }
}
