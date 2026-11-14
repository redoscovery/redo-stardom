use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, EguiTextureHandle, egui};

use crate::scene::{CurrentScene, Layouts};
use crate::states::AppState;

pub mod advance;
pub mod avg;
pub mod ceremony;
pub mod city_map;
pub mod display;
pub mod ending;
pub mod events;
pub mod main_menu;
pub mod office;
pub mod panels;
pub mod theme;
pub mod week_plan;
pub mod week_report;
pub mod widgets;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<week_plan::WeekPlan>()
            .init_resource::<office::OfficeWindow>()
            .init_resource::<avg::Dialogue>()
            .init_resource::<ending::EndingCard>()
            .init_resource::<ceremony::CeremonyClock>();

        // Main menu (only in MainMenu state)
        app.add_plugins(main_menu::MainMenuPlugin);
        app.add_systems(OnEnter(AppState::InGame), reset_session);
        app.add_systems(Update, register_portraits);

        // InGame overlays on top of the pixel scene. Each system returns early
        // when its scene is not active; modals (events, week report) come last.
        app.add_systems(
            EguiPrimaryContextPass,
            (
                office::office_ui,
                city_map::city_map_ui,
                avg::avg_ui,
                ending::ending_ui,
                ceremony::ceremony_ui,
                events::events_ui,
                week_report::week_report_ui,
            )
                .chain()
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// Fresh UI state for a new game.
fn reset_session(
    mut scene: ResMut<CurrentScene>,
    mut plan: ResMut<week_plan::WeekPlan>,
    mut window: ResMut<office::OfficeWindow>,
    mut dialogue: ResMut<avg::Dialogue>,
    mut ending: ResMut<ending::EndingCard>,
) {
    *scene = CurrentScene::Office;
    *plan = default();
    *window = default();
    dialogue.reset();
    *ending = default();
}

/// Hand the painted portraits to egui once they have loaded, so windows can
/// show the same faces as the scenes.
/// Display name and its portrait image, waiting to finish loading.
type PendingPortrait = (String, Handle<Image>);

fn register_portraits(
    mut contexts: EguiContexts,
    layouts: Res<Layouts>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    // Strong handles keep the images loading/loaded between frames.
    mut pending: Local<Option<Vec<PendingPortrait>>>,
) {
    let list = pending.get_or_insert_with(|| {
        layouts
            .characters
            .0
            .iter()
            .map(|(name, slug)| {
                let path = format!("sprites/characters/{slug}-portrait.png");
                (name.clone(), assets.load(path))
            })
            .collect()
    });
    list.retain(|(name, handle)| {
        let Some(image) = images.get(handle) else {
            return true;
        };
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let texture = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
        widgets::register_portrait(name, texture, size);
        false
    });
}
