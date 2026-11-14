//! Sound effects. UI code queues a sound through the egui context
//! (`audio::play(ctx, Sfx::Click)`), so plain egui functions such as
//! `widgets::game_button` can make noise without Bevy parameters;
//! `play_sfx` plays whatever was queued this frame.
//!
//! The sounds are synthesized by `tools/sfx.py` into `assets/audio/se/`.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use std::collections::HashMap;

use crate::prefs::Preferences;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    Click,
    Blip,
    Confirm,
    Stamp,
    Great,
    Fail,
    Cash,
    Alarm,
    Fanfare,
}

impl Sfx {
    pub const ALL: [Sfx; 9] = [
        Sfx::Click,
        Sfx::Blip,
        Sfx::Confirm,
        Sfx::Stamp,
        Sfx::Great,
        Sfx::Fail,
        Sfx::Cash,
        Sfx::Alarm,
        Sfx::Fanfare,
    ];

    /// Asset path under `assets/`.
    pub fn path(self) -> String {
        let name = match self {
            Sfx::Click => "click",
            Sfx::Blip => "blip",
            Sfx::Confirm => "confirm",
            Sfx::Stamp => "stamp",
            Sfx::Great => "great",
            Sfx::Fail => "fail",
            Sfx::Cash => "cash",
            Sfx::Alarm => "alarm",
            Sfx::Fanfare => "fanfare",
        };
        format!("audio/se/{name}.ogg")
    }
}

fn queue_id() -> egui::Id {
    egui::Id::new("sfx_queue")
}

/// Ask for `sfx` to play this frame.
pub fn play(ctx: &egui::Context, sfx: Sfx) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Sfx>>(queue_id()).push(sfx));
}

/// Play `sfx` once for `key`: later calls with the same key do nothing
/// (for "the first frame this crisis is shown" and similar).
pub fn play_once(ctx: &egui::Context, key: impl std::hash::Hash, sfx: Sfx) {
    let id = egui::Id::new(("sfx_once", key));
    let first = ctx.data_mut(|d| {
        let seen = d.get_temp_mut_or_default::<bool>(id);
        !std::mem::replace(seen, true)
    });
    if first {
        play(ctx, sfx);
    }
}

/// Take this frame's queue, each sound once, in first-asked order.
fn take(ctx: &egui::Context) -> Vec<Sfx> {
    let mut queued = ctx.data_mut(|d| d.remove_temp::<Vec<Sfx>>(queue_id()).unwrap_or_default());
    let mut seen = vec![];
    queued.retain(|s| {
        let new = !seen.contains(s);
        seen.push(*s);
        new
    });
    queued
}

#[derive(Resource)]
pub struct SfxBank(HashMap<Sfx, Handle<AudioSource>>);

pub fn load_sfx(mut commands: Commands, assets: Res<AssetServer>) {
    let bank = Sfx::ALL
        .into_iter()
        .map(|s| (s, assets.load(s.path())))
        .collect();
    commands.insert_resource(SfxBank(bank));
}

/// Runs last in the UI chain.
pub fn play_sfx(
    mut commands: Commands,
    mut contexts: EguiContexts,
    bank: Option<Res<SfxBank>>,
    prefs: Res<Preferences>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let queued = take(ctx);
    if !prefs.sound {
        return;
    }
    let Some(bank) = bank else { return };
    for sfx in queued {
        if let Some(handle) = bank.0.get(&sfx) {
            commands.spawn((AudioPlayer::new(handle.clone()), PlaybackSettings::DESPAWN));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_file_exists() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for s in Sfx::ALL {
            assert!(assets.join(s.path()).exists(), "{}", s.path());
        }
    }

    #[test]
    fn queue_plays_each_sound_once_per_frame() {
        let ctx = egui::Context::default();
        play(&ctx, Sfx::Click);
        play(&ctx, Sfx::Stamp);
        play(&ctx, Sfx::Click);
        assert_eq!(take(&ctx), vec![Sfx::Click, Sfx::Stamp]);
        assert!(take(&ctx).is_empty());
    }

    #[test]
    fn play_once_only_plays_the_first_time() {
        let ctx = egui::Context::default();
        play_once(&ctx, ("crisis", 3), Sfx::Alarm);
        assert_eq!(take(&ctx), vec![Sfx::Alarm]);
        // the next frame, the same crisis stays quiet; a new one rings
        play_once(&ctx, ("crisis", 3), Sfx::Alarm);
        assert!(take(&ctx).is_empty());
        play_once(&ctx, ("crisis", 4), Sfx::Alarm);
        assert_eq!(take(&ctx), vec![Sfx::Alarm]);
    }
}
