//! Scene transition: a short, stepped fade in from black whenever the
//! player moves between the office, the city map and a location.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::scene::CurrentScene;

/// Fade length in seconds, split into a few hard steps like a PC-98
/// palette fade rather than a smooth blend.
const DURATION: f64 = 0.32;
const STEPS: f64 = 4.0;

/// Black overlay opacity `elapsed` seconds after a scene change.
pub fn fade_alpha(elapsed: f64) -> f32 {
    if !(0.0..DURATION).contains(&elapsed) {
        return 0.0;
    }
    let step = (elapsed / DURATION * STEPS).floor();
    (1.0 - step / STEPS) as f32
}

/// The last scene seen and when it changed (`None` before the first frame).
#[derive(Default)]
pub struct Fade {
    scene: Option<CurrentScene>,
    since: f64,
}

pub fn transition_ui(mut contexts: EguiContexts, scene: Res<CurrentScene>, mut fade: Local<Fade>) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let now = ctx.input(|i| i.time);
    if fade.scene != Some(*scene) {
        // No fade for the very first scene of a session.
        fade.since = if fade.scene.is_some() {
            now
        } else {
            now - DURATION
        };
        fade.scene = Some(*scene);
    }
    let alpha = fade_alpha(now - fade.since);
    if alpha <= 0.0 {
        return;
    }
    ctx.request_repaint();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("scene_fade"),
    ));
    painter.rect_filled(
        ctx.content_rect(),
        0.0,
        egui::Color32::from_black_alpha((alpha * 255.0) as u8),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_steps_down_from_black_and_ends() {
        assert_eq!(fade_alpha(0.0), 1.0);
        assert_eq!(fade_alpha(DURATION * 0.3), 0.75);
        assert_eq!(fade_alpha(DURATION * 0.99), 0.25);
        assert_eq!(fade_alpha(DURATION), 0.0);
        assert_eq!(fade_alpha(-1.0), 0.0);
    }
}
