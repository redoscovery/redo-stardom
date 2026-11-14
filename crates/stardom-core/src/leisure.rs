//! Photo shoots (public, build popularity and image) and trips (private,
//! relieve stress and broaden the artist).

use serde::{Deserialize, Serialize};

use crate::artist::Artist;
use crate::persona::ImageTag;
use crate::stats::RecognitionTier;
use crate::training::SkillTarget;
use crate::types::{PhotoShootId, TripId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoShootDef {
    pub id: PhotoShootId,
    pub name: String,
    pub cost: i64,
    pub required_recognition_tier: RecognitionTier,
    pub popularity: i32,
    pub recognition: i64,
    pub stress: i32,
    /// Fixed image changes from the shoot's concept.
    pub image_changes: Vec<(ImageTag, i32)>,
    /// Each tag the equipped outfit raises also grows by this much, for good.
    pub outfit_image_gain: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripDef {
    pub id: TripId,
    pub name: String,
    pub cost: i64,
    pub stress_relief: i32,
    pub confidence: i32,
    pub image_changes: Vec<(ImageTag, i32)>,
    pub skill_gains: Vec<(SkillTarget, i32)>,
}

/// Apply a photo shoot. `outfit_tags` are the tags the equipped outfit raises.
pub fn apply_photo_shoot(artist: &mut Artist, shoot: &PhotoShootDef, outfit_tags: &[ImageTag]) {
    artist.stats.popularity = (artist.stats.popularity + shoot.popularity).clamp(0, 100);
    artist.stats.add_recognition(shoot.recognition);
    artist.stats.stress = (artist.stats.stress + shoot.stress).clamp(0, 100);
    for (tag, delta) in &shoot.image_changes {
        artist.image.adjust(*tag, *delta);
    }
    for tag in outfit_tags {
        artist.image.adjust(*tag, shoot.outfit_image_gain);
    }
}

pub fn apply_trip(artist: &mut Artist, trip: &TripDef) {
    artist.stats.stress = (artist.stats.stress - trip.stress_relief).max(0);
    artist.traits.confidence = (artist.traits.confidence + trip.confidence).clamp(0, 100);
    for (tag, delta) in &trip.image_changes {
        artist.image.adjust(*tag, *delta);
    }
    for (target, gain) in &trip.skill_gains {
        artist.skills.apply_gain(*target, *gain);
    }
}
