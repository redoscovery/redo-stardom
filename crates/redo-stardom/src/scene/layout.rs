//! Scene layout data (hotspots, seat anchors, art paths) loaded from `assets/scenes/*.ron`.
//! Coordinates are canvas pixels (512×384, top-left origin).

use bevy::prelude::*;
use serde::Deserialize;
use stardom_core::company::OfficeTier;

#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct Rect4 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct TierLayout {
    pub tier: OfficeTier,
    pub background: String,
    pub keys: String,
    /// Glass area of the lounge window.
    pub window: Rect4,
    /// Bottom-centre anchor of each seated artist.
    pub seats: Vec<(f32, f32)>,
    pub whiteboard_rows: Vec<Rect4>,
    /// Bottom-centre anchor of each trophy slot.
    pub trophy_slots: Vec<(f32, f32)>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct OfficeLayout {
    /// Desk props: sprite top-left = hotspot top-left.
    pub calendar: Rect4,
    pub ledger: Rect4,
    pub keys: Rect4,
    /// Secretary sprite bottom-centre and its click area.
    pub secretary: (f32, f32),
    pub secretary_hit: Rect4,
    pub secretary_cell: (u32, u32),
    pub seated_cell: (u32, u32),
    pub tiers: Vec<TierLayout>,
}

impl OfficeLayout {
    pub fn tier(&self, tier: OfficeTier) -> &TierLayout {
        self.tiers
            .iter()
            .find(|t| t.tier == tier)
            .unwrap_or(&self.tiers[0])
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct MapSpot {
    pub slug: String,
    pub rect: Rect4,
}

#[derive(Deserialize, Clone, Debug)]
pub struct MapLayout {
    pub background: String,
    pub spots: Vec<MapSpot>,
}

/// Display name → art slug (portrait `<slug>-portrait.png`, seated `<slug>-seated.png`).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Characters(pub Vec<(String, String)>);

impl Characters {
    pub fn slug(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, s)| s.as_str())
    }
}

#[derive(Resource, Clone, Debug)]
pub struct Layouts {
    pub office: OfficeLayout,
    pub map: MapLayout,
    pub characters: Characters,
}

fn load<T: serde::de::DeserializeOwned>(path: &str) -> T {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    ron::from_str(&text).unwrap_or_else(|e| panic!("parse {path}: {e}"))
}

impl Layouts {
    /// Loaded from the working directory (run from the repo root, like `data/`).
    pub fn load() -> Self {
        Self {
            office: load("assets/scenes/office.ron"),
            map: load("assets/scenes/map.ron"),
            characters: load("assets/scenes/characters.ron"),
        }
    }
}
